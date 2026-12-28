use crate::bot_api::{BotApi, binding_string};
use crate::languages::engine_for;
use crate::model::{ChatEvent, RoomData};
use crate::runtime::drain_outbox;
use engine::{Effect, Event as EngineEvent};
use worker::{DurableObject, Env, Request, Response, Result, State, Storage, durable_object};

const DATA_KEY: &str = "room";
const DEFAULT_MAX_SENDS: usize = 20;

fn now_seconds() -> i64 {
    (worker::Date::now().as_millis() / 1_000) as i64
}

/// One Durable Object instance per Telegram chat. It owns the chat's current
/// game, its persisted Telegram outbox, and the single alarm used for both
/// game deadlines and outbox draining.
#[durable_object]
pub struct ChatRoom {
    state: State,
    env: Env,
}

impl DurableObject for ChatRoom {
    fn new(state: State, env: Env) -> Self {
        Self { state, env }
    }

    async fn fetch(&self, request: Request) -> Result<Response> {
        let room = self.active_room();
        self.state
            .block_concurrency_while(async move { Ok(room.handle_fetch(request).await) })
            .await?
    }

    async fn alarm(&self) -> Result<Response> {
        let room = self.active_room();
        self.state
            .block_concurrency_while(async move { Ok(room.handle_alarm().await) })
            .await?
    }
}

impl ChatRoom {
    fn active_room(&self) -> ActiveRoom {
        ActiveRoom {
            storage: self.state.storage(),
            env: self.env.clone(),
        }
    }
}

/// Owned per-event context moved into `block_concurrency_while`.
///
/// The Durable Object may interleave events while a handler awaits a Telegram
/// fetch unless concurrency is blocked. Running the entire load -> engine ->
/// persist -> drain sequence under the block keeps the persisted game and
/// outbox consistent.
struct ActiveRoom {
    storage: Storage,
    env: Env,
}

impl ActiveRoom {
    async fn handle_fetch(&self, mut request: Request) -> Result<Response> {
        let body = request.text().await?;
        let event: ChatEvent = match serde_json::from_str(&body) {
            Ok(event) => event,
            Err(error) => {
                worker::console_error!("invalid chat event: {error}");
                return Response::error("invalid chat event", 400);
            }
        };
        match self.handle_event(event).await {
            Ok(()) => Response::ok("ok"),
            Err(error) => {
                worker::console_error!("chat event failed: {error}");
                Response::error(error.to_string(), 500)
            }
        }
    }

    async fn handle_alarm(&self) -> Result<Response> {
        let now = now_seconds();
        let mut data = self.load().await?;
        let mut dirty = false;

        // Fire the engine timer only when the stored deadline is actually due.
        // This also makes alarms used solely to drain the outbox harmless.
        if let Some(deadline) = data.game_alarm
            && deadline <= now
        {
            let engine = engine_for(&self.env, &data.settings.language).await;
            let mut slot = data.game.take();
            let timer_accepted = slot
                .as_ref()
                .is_some_and(|game| game.is_active() && game.deadline == Some(deadline));
            if timer_accepted && let Some(game) = slot.as_ref() {
                let timer = EngineEvent::Timer {
                    game_id: game.id.clone(),
                    deadline,
                    token: game.phase_token,
                };
                let effects =
                    engine.handle_with_settings(&mut slot, &mut data.settings, timer, now);
                let explicit_alarm = effects
                    .iter()
                    .any(|effect| matches!(effect, Effect::SetAlarm { .. } | Effect::ClearAlarm));
                data.apply_effects(&effects);
                data.game = slot;
                // If a timer produced no explicit alarm change, fall back to
                // the game's own deadline instead of re-firing the old one.
                if !explicit_alarm {
                    data.reconcile_game_alarm();
                }
            } else {
                data.game = slot;
                // If the engine rejected a stale timer, do not spin on the
                // same past deadline forever. Otherwise keep the game's actual
                // remaining deadline (if any).
                if data.game_alarm == Some(deadline) {
                    data.reconcile_game_alarm();
                }
            }
            dirty = true;
        }

        if self.drain_ready(&mut data, now).await {
            dirty = true;
        }

        if dirty {
            self.save(&data).await?;
        }
        self.schedule_alarm(&data).await?;
        Response::empty()
    }

    async fn handle_event(&self, event: ChatEvent) -> Result<()> {
        let now = now_seconds();
        let mut data = self.load().await?;
        let engine = engine_for(&self.env, &data.settings.language).await;

        if data.process_chat_event(&engine, event, now) {
            // Persist the engine transition before doing network I/O so a crash
            // cannot replay a timer or lose queued side effects.
            self.save(&data).await?;
        }

        // A duplicate update is usually a Telegram retry. It still resumes
        // draining and alarm scheduling if the previous attempt failed midway.
        let drain_now = now_seconds();
        let mut dirty = false;
        if self.drain_ready(&mut data, drain_now).await {
            dirty = true;
        }
        if dirty {
            self.save(&data).await?;
        }
        self.schedule_alarm(&data).await?;
        Ok(())
    }

    /// Drain queued Telegram calls when ready. Returns whether `data` changed.
    async fn drain_ready(&self, data: &mut RoomData, now: i64) -> bool {
        if !data.outbox_ready(now) {
            return false;
        }
        match BotApi::from_env(&self.env) {
            Ok(api) => {
                let budget = self.max_sends();
                drain_outbox(&api, data, now, budget).await;
            }
            Err(error) => {
                worker::console_error!("Telegram client unavailable: {error}");
                data.mark_outbox_failure(now, Some(60));
            }
        }
        true
    }

    async fn load(&self) -> Result<RoomData> {
        let raw = self.storage.get::<String>(DATA_KEY).await?;
        match raw {
            None => Ok(RoomData::default()),
            Some(json) => serde_json::from_str(&json)
                .map_err(|error| worker::Error::RustError(format!("corrupt room state: {error}"))),
        }
    }

    async fn save(&self, data: &RoomData) -> Result<()> {
        let json = serde_json::to_string(data)
            .map_err(|error| worker::Error::RustError(format!("serialize room state: {error}")))?;
        self.storage.put(DATA_KEY, json).await
    }

    async fn schedule_alarm(&self, data: &RoomData) -> Result<()> {
        let now = now_seconds();
        match data.next_alarm_at(now) {
            Some(target) => {
                let now_ms = worker::Date::now().as_millis() as i64;
                let delay_ms = target.saturating_mul(1_000).saturating_sub(now_ms).max(0);
                self.storage.set_alarm(delay_ms).await
            }
            None => self.storage.delete_alarm().await,
        }
    }

    fn max_sends(&self) -> usize {
        binding_string(&self.env, "MAX_SENDS_PER_RUN")
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(DEFAULT_MAX_SENDS)
            .clamp(1, 40)
    }
}
