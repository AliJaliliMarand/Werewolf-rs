use crate::config::{GroupSettings, MediaAttachment, MediaSituation, parse_config_callback};
use crate::effect::{CallbackAction, Effect, parse_callback_data};
use crate::lobby;
use crate::menu;
use crate::phases;
use crate::rng::{GameRng, generate_game_id, seed_from_game};
use crate::state::Game;
use domain::{GameMode, GameState};
use lang::{LanguageCatalog, Locale};

/// Pure game engine. All state lives in the supplied [`Game`]; the engine only
/// holds the locale and returns side effects for the host to execute.
#[derive(Clone, Debug)]
pub struct Engine {
    pub(crate) locale: Locale,
}

#[derive(Debug, Clone)]
pub struct MessageEvent {
    pub chat_id: i64,
    pub chat_title: String,
    pub user_id: i64,
    pub user_name: String,
    pub username: Option<String>,
    pub is_group: bool,
    pub is_admin: bool,
    pub text: String,
    /// Attached GIF or sticker when the admin is configuring media.
    pub media: Option<MediaAttachment>,
}

#[derive(Debug, Clone)]
pub struct CallbackEvent {
    /// Chat containing the callback message (private for inline menus sent to a
    /// player or admin). Config/game callbacks embed the owning group id in
    /// their data.
    pub chat_id: i64,
    pub message_id: i32,
    pub user_id: i64,
    pub user_name: String,
    pub username: Option<String>,
    pub callback_id: String,
    pub data: String,
    pub is_admin: bool,
}

#[derive(Debug, Clone)]
pub enum Event {
    Message(MessageEvent),
    Callback(CallbackEvent),
    /// Fired by the host when the Durable Object alarm for the current phase
    /// expires. Stale alarms are ignored using `game_id`/`deadline`/`token`.
    Timer {
        game_id: String,
        deadline: i64,
        token: u64,
    },
}

impl Engine {
    pub fn new(locale: Locale) -> Self {
        Self { locale }
    }

    /// Engine using the embedded master English strings (the serverless
    /// default).
    pub fn embedded_english() -> Self {
        let catalog =
            LanguageCatalog::english_only().expect("embedded English language file must be valid");
        let mut rng = GameRng::new(0);
        let locale = catalog
            .select_locale("English", false, &mut rng)
            .expect("English locale must exist");
        Self::new(locale)
    }

    pub fn locale(&self) -> &Locale {
        &self.locale
    }

    pub(crate) fn say(&self, game: &mut Game, key: &str, args: &[&str]) -> String {
        menu::t(&self.locale, &mut game.rng, key, args)
    }

    pub(crate) fn send_key(
        &self,
        game: &mut Game,
        effects: &mut Vec<Effect>,
        chat_id: i64,
        key: &str,
        args: &[&str],
    ) {
        let text = self.say(game, key, args);
        effects.push(Effect::send(chat_id, text));
    }

    pub(crate) fn answer(
        &self,
        effects: &mut Vec<Effect>,
        callback_id: &str,
        text: Option<String>,
        alert: bool,
    ) {
        effects.push(Effect::AnswerCallback {
            callback_id: callback_id.to_owned(),
            text,
            alert,
        });
    }

    /// Acknowledge an accepted gameplay choice like C# `ReplyToCallback`:
    /// answer the callback silently, replace the original prompt message with
    /// the confirmation text, and omit the reply markup so the buttons
    /// disappear.
    pub(crate) fn accept_choice(
        &self,
        effects: &mut Vec<Effect>,
        event: &CallbackEvent,
        text: impl Into<String>,
    ) {
        self.answer(effects, &event.callback_id, None, false);
        effects.push(Effect::edit(
            event.chat_id,
            event.message_id,
            text.into(),
            None,
        ));
    }

    /// Queue configured media for `situation`, if the group has any.
    pub(crate) fn push_situation_media(
        &self,
        game: &Game,
        effects: &mut Vec<Effect>,
        chat_id: i64,
        situation: MediaSituation,
    ) {
        if let Some(media) = game.config.media.get(situation).cloned() {
            effects.push(Effect::SendMedia { chat_id, media });
        }
    }

    /// Queue configured media followed by the situation's normal text.
    pub(crate) fn send_with_situation(
        &self,
        game: &Game,
        effects: &mut Vec<Effect>,
        chat_id: i64,
        situation: MediaSituation,
        text: String,
    ) {
        self.push_situation_media(game, effects, chat_id, situation);
        effects.push(Effect::send(chat_id, text));
    }

    fn media_label(&self, situation: MediaSituation) -> String {
        let mut rng = GameRng::new(0);
        menu::media_situation_label(&self.locale, &mut rng, situation)
    }

    fn media_kind_label(&self, kind: crate::config::MediaKind) -> String {
        let mut rng = GameRng::new(0);
        menu::media_kind_label(&self.locale, &mut rng, kind)
    }

    /// Convenience entry point for callers without persistent group settings
    /// (used by tests and timers). Persistent hosts should call
    /// [`Engine::handle_with_settings`].
    pub fn handle(&self, slot: &mut Option<Game>, event: Event, now: i64) -> Vec<Effect> {
        let mut settings = GroupSettings::default();
        self.handle_with_settings(slot, &mut settings, event, now)
    }

    /// Main entry point. Returns every side effect in order; the host is
    /// responsible for sending Telegram requests, persisting `slot` and
    /// `settings`, and arming/clearing alarms.
    pub fn handle_with_settings(
        &self,
        slot: &mut Option<Game>,
        settings: &mut GroupSettings,
        event: Event,
        now: i64,
    ) -> Vec<Effect> {
        match event {
            Event::Message(message) => self.handle_message(slot, settings, message, now),
            Event::Callback(callback) => self.handle_callback(slot, settings, callback, now),
            Event::Timer {
                game_id,
                deadline,
                token,
            } => {
                let Some(game) = slot.as_mut() else {
                    return Vec::new();
                };
                if !game.is_active()
                    || game.id != game_id
                    || game.deadline != Some(deadline)
                    || game.phase_token != token
                {
                    return Vec::new();
                }
                phases::handle_timer(self, game, now)
            }
        }
    }

    fn handle_message(
        &self,
        slot: &mut Option<Game>,
        settings: &mut GroupSettings,
        event: MessageEvent,
        now: i64,
    ) -> Vec<Effect> {
        let text = event.text.trim();
        let Some(rest) = text.strip_prefix('/') else {
            return Vec::new();
        };
        let mut parts = rest.split_whitespace();
        let command = parts
            .next()
            .unwrap_or("")
            .split('@')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        let args: Vec<&str> = parts.collect();

        let has_live_game = slot.as_ref().is_some_and(|game| game.is_active());

        match command.as_str() {
            "config" => {
                if !event.is_group {
                    return vec![Effect::send(
                        event.chat_id,
                        menu::t(&self.locale, &mut GameRng::new(0), "StartFromGroup", &[]),
                    )];
                }
                if !event.is_admin {
                    return vec![Effect::send(
                        event.chat_id,
                        menu::t(&self.locale, &mut GameRng::new(0), "GroupAdminOnly", &[]),
                    )];
                }
                let text = menu::t(&self.locale, &mut GameRng::new(0), "WhatToDo", &[]);
                let markup = menu::config_main_markup(&self.locale, event.chat_id);
                vec![Effect::send_with_markup(event.user_id, text, markup)]
            }
            "startgame" | "startchaos" => {
                if !event.is_group {
                    return vec![Effect::send(
                        event.chat_id,
                        menu::t(&self.locale, &mut GameRng::new(0), "StartFromGroup", &[]),
                    )];
                }
                if has_live_game {
                    let game = slot.as_mut().expect("checked above");
                    if game.is_joining() {
                        let mut effects = Vec::new();
                        self.send_join_button(game, &mut effects);
                        effects
                    } else {
                        vec![Effect::send(
                            event.chat_id,
                            self.say(game, "NoJoinGameRunning", &[]),
                        )]
                    }
                } else {
                    let requested_mode = if command == "startchaos" {
                        GameMode::Chaos
                    } else {
                        GameMode::Normal
                    };
                    let (mode, config) = settings.start_config(requested_mode, event.chat_id, now);
                    let game = lobby::create_lobby(
                        &event.chat_id,
                        &event.chat_title,
                        mode,
                        config,
                        &event.user_name,
                        now,
                    );
                    let mut effects = Vec::new();
                    let key = if mode == GameMode::Chaos {
                        "PlayerStartedChaosGame"
                    } else {
                        "PlayerStartedGame"
                    };
                    let mut game = game;
                    let started = self.say(&mut game, key, &[&menu::html_name(&event.user_name)]);
                    let markup = menu::join_markup(&self.locale, &mut game.rng, &game.id);
                    let situation = if mode == GameMode::Chaos {
                        MediaSituation::StartChaos
                    } else {
                        MediaSituation::StartGame
                    };
                    self.push_situation_media(&game, &mut effects, event.chat_id, situation);
                    effects.push(Effect::send_with_markup(event.chat_id, started, markup));
                    if let Some(deadline) = game.deadline {
                        game.phase_token = game.phase_token.wrapping_add(1);
                        effects.push(Effect::SetAlarm { at: deadline });
                    }
                    *slot = Some(game);
                    effects
                }
            }
            "join" => {
                let Some(game) = slot.as_mut().filter(|game| game.is_active()) else {
                    let text = menu::t(&self.locale, &mut GameRng::new(0), "NoGame", &[]);
                    return vec![Effect::send(event.chat_id, text)];
                };
                if !game.is_joining() {
                    let text = self.say(game, "NoJoinGameRunning", &[]);
                    return vec![Effect::send(event.chat_id, text)];
                }
                let mut effects = Vec::new();
                self.send_join_button(game, &mut effects);
                effects
            }
            "forcestart" => {
                let Some(game) = slot.as_mut().filter(|game| game.is_active()) else {
                    let text = menu::t(self_locale(self), &mut GameRng::new(0), "NoGame", &[]);
                    return vec![Effect::send(event.chat_id, text)];
                };
                if !game.is_joining() {
                    let text = self.say(game, "NoJoinGameRunning", &[]);
                    return vec![Effect::send(event.chat_id, text)];
                }
                if !event.is_admin {
                    let text = self.say(game, "GroupAdminOnly", &[]);
                    return vec![Effect::send(event.chat_id, text)];
                }
                lobby::start_game(self, game, now)
            }
            "players" => {
                let Some(game) = slot.as_mut().filter(|game| game.is_active()) else {
                    let text = menu::t(self_locale(self), &mut GameRng::new(0), "NoGame", &[]);
                    return vec![Effect::send(event.chat_id, text)];
                };
                let mut effects = Vec::new();
                lobby::send_player_list(self, game, &mut effects);
                effects
            }
            "flee" => {
                let Some(game) = slot.as_mut().filter(|game| game.is_active()) else {
                    let text = menu::t(self_locale(self), &mut GameRng::new(0), "NoGame", &[]);
                    return vec![Effect::send(event.chat_id, text)];
                };
                let mut effects = Vec::new();
                lobby::flee_player(
                    self,
                    game,
                    event.user_id,
                    &event.user_name,
                    now,
                    &mut effects,
                );
                effects
            }
            "extend" => {
                let Some(game) = slot.as_mut().filter(|game| game.is_active()) else {
                    let text = menu::t(self_locale(self), &mut GameRng::new(0), "NoGame", &[]);
                    return vec![Effect::send(event.chat_id, text)];
                };
                let seconds = args
                    .first()
                    .and_then(|value| value.parse::<i64>().ok())
                    .unwrap_or(30);
                let mut effects = Vec::new();
                lobby::extend_time(
                    self,
                    game,
                    event.user_id,
                    event.is_admin,
                    seconds,
                    now,
                    &mut effects,
                );
                effects
            }
            "stopwaiting" => {
                let mut effects = Vec::new();
                let chat = menu::html_name(&event.chat_title);
                let text = menu::t(
                    &self.locale,
                    &mut GameRng::new(0),
                    "DeletedFromWaitList",
                    &[&chat],
                );
                effects.push(Effect::send(event.user_id, text));
                effects
            }
            "setgif" | "setmedia" => {
                if !event.is_group {
                    let text = menu::t(&self.locale, &mut GameRng::new(0), "StartFromGroup", &[]);
                    return vec![Effect::send(event.chat_id, text)];
                }
                if !event.is_admin {
                    let text = menu::t(&self.locale, &mut GameRng::new(0), "GroupAdminOnly", &[]);
                    return vec![Effect::send(event.chat_id, text)];
                }
                let Some(situation) = args.first().and_then(|key| MediaSituation::from_key(key))
                else {
                    let list = MediaSituation::ALL
                        .iter()
                        .map(|situation| situation.key())
                        .collect::<Vec<_>>()
                        .join(", ");
                    let text = menu::t(&self.locale, &mut GameRng::new(0), "MediaUsage", &[&list]);
                    return vec![Effect::send(event.chat_id, text)];
                };
                let Some(media) = event.media.clone() else {
                    let label = self.media_label(situation);
                    let text = menu::t(
                        &self.locale,
                        &mut GameRng::new(0),
                        "MediaUsageSituation",
                        &[&label, situation.key()],
                    );
                    return vec![Effect::send(event.chat_id, text)];
                };
                settings.media.set(situation, media.clone());
                let label = self.media_label(situation);
                let kind = self.media_kind_label(media.kind);
                let text = menu::t(
                    &self.locale,
                    &mut GameRng::new(0),
                    "MediaSetA",
                    &[&label, &kind],
                );
                vec![Effect::send(event.chat_id, text)]
            }
            "cleargif" | "clearmedia" => {
                if !event.is_group {
                    let text = menu::t(&self.locale, &mut GameRng::new(0), "StartFromGroup", &[]);
                    return vec![Effect::send(event.chat_id, text)];
                }
                if !event.is_admin {
                    let text = menu::t(&self.locale, &mut GameRng::new(0), "GroupAdminOnly", &[]);
                    return vec![Effect::send(event.chat_id, text)];
                }
                let Some(situation) = args.first().and_then(|key| MediaSituation::from_key(key))
                else {
                    let list = MediaSituation::ALL
                        .iter()
                        .map(|situation| situation.key())
                        .collect::<Vec<_>>()
                        .join(", ");
                    let text = menu::t(&self.locale, &mut GameRng::new(0), "MediaUsage", &[&list]);
                    return vec![Effect::send(event.chat_id, text)];
                };
                let label = self.media_label(situation);
                let removed = settings.media.remove(situation).is_some();
                let key = if removed {
                    "MediaClearedA"
                } else {
                    "MediaNotSetA"
                };
                let text = menu::t(&self.locale, &mut GameRng::new(0), key, &[&label]);
                vec![Effect::send(event.chat_id, text)]
            }
            "gifs" | "media" => {
                if !event.is_group {
                    let text = menu::t(&self.locale, &mut GameRng::new(0), "StartFromGroup", &[]);
                    return vec![Effect::send(event.chat_id, text)];
                }
                if !event.is_admin {
                    let text = menu::t(&self.locale, &mut GameRng::new(0), "GroupAdminOnly", &[]);
                    return vec![Effect::send(event.chat_id, text)];
                }
                if settings.media.is_empty() {
                    let text = menu::t(&self.locale, &mut GameRng::new(0), "MediaListEmpty", &[]);
                    return vec![Effect::send(event.chat_id, text)];
                }
                let entries: Vec<String> = settings
                    .media
                    .entries
                    .iter()
                    .map(|(situation, media)| {
                        format!(
                            "{}: {}",
                            self.media_label(*situation),
                            self.media_kind_label(media.kind)
                        )
                    })
                    .collect();
                let list = entries.join("\n");
                let text = menu::t(&self.locale, &mut GameRng::new(0), "MediaList", &[&list]);
                vec![Effect::send(event.chat_id, text)]
            }
            _ => Vec::new(),
        }
    }

    fn send_join_button(&self, game: &mut Game, effects: &mut Vec<Effect>) {
        let text = self.say(game, "JoinByButton", &[]);
        let markup = menu::join_markup(&self.locale, &mut game.rng, &game.id);
        effects.push(Effect::send_with_markup(game.chat_id, text, markup));
    }

    fn handle_callback(
        &self,
        slot: &mut Option<Game>,
        settings: &mut GroupSettings,
        event: CallbackEvent,
        now: i64,
    ) -> Vec<Effect> {
        if let Some(callback) = parse_config_callback(&event.data) {
            return self.handle_config_callback(settings, &event, callback, now);
        }
        let Some(action) = parse_callback_data(&event.data) else {
            return Vec::new();
        };
        let Some(game) = slot.as_mut().filter(|game| game.is_active()) else {
            let mut effects = Vec::new();
            self.answer(&mut effects, &event.callback_id, None, false);
            return effects;
        };

        match action {
            CallbackAction::Join { game_id } => {
                lobby::handle_join(self, game, &game_id, &event, now)
            }
            CallbackAction::Vote {
                chat_id,
                game_id,
                qtype,
                choice,
            } => {
                if game.chat_id != chat_id || game.id != game_id || game.state != GameState::Running
                {
                    let mut effects = Vec::new();
                    self.answer(&mut effects, &event.callback_id, None, false);
                    return effects;
                }
                phases::handle_vote(self, game, &event, qtype, choice, now)
            }
        }
    }
}

fn self_locale(engine: &Engine) -> &Locale {
    &engine.locale
}

impl Effect {
    /// Convenience constructor for group announcements.
    pub fn alert(chat_id: i64, text: impl Into<String>) -> Self {
        Self::send(chat_id, text)
    }
}

pub(crate) fn next_phase_token(game: &mut Game) -> u64 {
    game.phase_token = game.phase_token.wrapping_add(1);
    game.phase_token
}

pub(crate) fn new_game_id(chat_id: i64, now: i64, salt: u64) -> String {
    let seed = seed_from_game(&format!("{chat_id}:{now}:{salt}"), chat_id, now);
    generate_game_id(seed)
}

pub(crate) fn set_phase_timer(game: &mut Game, deadline: i64, effects: &mut Vec<Effect>) {
    let token = next_phase_token(game);
    game.deadline = Some(deadline);
    effects.push(Effect::SetAlarm { at: deadline });
    let _ = token;
}
