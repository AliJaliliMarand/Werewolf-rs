use engine::CallbackEvent;
use engine::{
    Effect, Engine, Event as EngineEvent, Game, GroupSettings, MediaAttachment, MediaKind,
    MessageEvent,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, VecDeque};
use telegram::{InlineKeyboardMarkup, Update};

/// Number of highest-valued per-chat update IDs retained for exact deduplication.
/// Older IDs are rejected using `retired_update_id_floor`.
const PROCESSED_UPDATE_ID_WINDOW: usize = 512;

/// Engine input forwarded from the webhook Worker to the chat Durable Object.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChatEvent {
    Message {
        update_id: i64,
        chat_id: i64,
        chat_title: String,
        user_id: i64,
        user_name: String,
        username: Option<String>,
        is_group: bool,
        is_admin: bool,
        text: String,
        #[serde(default)]
        media: Option<MediaAttachment>,
    },
    Callback {
        update_id: i64,
        /// Owning chat used for Durable Object routing (the embedded group id
        /// for private menus).
        chat_id: i64,
        /// Chat containing the callback message (private for inline menus).
        message_chat_id: i64,
        message_id: i32,
        user_id: i64,
        user_name: String,
        username: Option<String>,
        callback_id: String,
        data: String,
        is_admin: bool,
    },
}

impl ChatEvent {
    pub fn chat_id(&self) -> i64 {
        match self {
            Self::Message { chat_id, .. } | Self::Callback { chat_id, .. } => *chat_id,
        }
    }

    pub fn update_id(&self) -> i64 {
        match self {
            Self::Message { update_id, .. } | Self::Callback { update_id, .. } => *update_id,
        }
    }

    pub fn into_engine_event(self) -> EngineEvent {
        match self {
            Self::Message {
                chat_id,
                chat_title,
                user_id,
                user_name,
                username,
                is_group,
                is_admin,
                text,
                media,
                ..
            } => EngineEvent::Message(MessageEvent {
                chat_id,
                chat_title,
                user_id,
                user_name,
                username,
                is_group,
                is_admin,
                text,
                media,
            }),
            Self::Callback {
                message_chat_id,
                message_id,
                user_id,
                user_name,
                username,
                callback_id,
                data,
                is_admin,
                ..
            } => EngineEvent::Callback(CallbackEvent {
                chat_id: message_chat_id,
                message_id,
                user_id,
                user_name,
                username,
                callback_id,
                data,
                is_admin,
            }),
        }
    }
}

fn media_from_message(message: &telegram::Message) -> Option<MediaAttachment> {
    if let Some(animation) = message.animation.as_ref()
        && !animation.file_id.is_empty()
    {
        return Some(MediaAttachment {
            file_id: animation.file_id.clone(),
            kind: MediaKind::Animation,
        });
    }
    if let Some(sticker) = message.sticker.as_ref()
        && !sticker.file_id.is_empty()
    {
        return Some(MediaAttachment {
            file_id: sticker.file_id.clone(),
            kind: MediaKind::Sticker,
        });
    }
    None
}

/// Extract an engine event from a Telegram update. Returns `None` for updates
/// the bot does not handle (bot messages, non-command media without captions,
/// edits, etc.).
pub fn chat_event_from_update(update: Update, is_admin: bool) -> Option<ChatEvent> {
    let update_id = update.update_id;
    if let Some(message) = update.message {
        let user = message.from.clone()?;
        if user.is_bot {
            return None;
        }
        let text = message.text.clone().or_else(|| message.caption.clone())?;
        let media = media_from_message(&message).or_else(|| {
            message
                .reply_to_message
                .as_deref()
                .and_then(media_from_message)
        });
        Some(ChatEvent::Message {
            update_id,
            chat_id: message.chat.id,
            chat_title: chat_title(&message.chat),
            user_id: user.id,
            user_name: user.display_name(),
            username: user.username,
            is_group: message.chat.is_group(),
            is_admin,
            text,
            media,
        })
    } else {
        let callback = update.callback_query?;
        if callback.from.is_bot {
            return None;
        }
        let message = callback.message?;
        let data = callback.data.unwrap_or_default();
        let chat_id = engine::callback_chat_id(&data).unwrap_or(message.chat.id);
        Some(ChatEvent::Callback {
            update_id,
            chat_id,
            message_chat_id: message.chat.id,
            message_id: message.message_id,
            user_id: callback.from.id,
            user_name: callback.from.display_name(),
            username: callback.from.username,
            callback_id: callback.id,
            data,
            is_admin,
        })
    }
}

/// Commands/callbacks whose `is_admin` flag is decided by Telegram's
/// `getChatMember` for the group embedded in the update.
pub fn requires_admin(update: &Update) -> Option<(i64, i64)> {
    if let Some(query) = update.callback_query.as_ref() {
        let data = query.data.as_deref()?;
        return match engine::parse_config_callback(data)? {
            engine::ConfigCallback::Done { .. } | engine::ConfigCallback::Dummy => None,
            parsed => parsed.chat_id().map(|chat_id| (chat_id, query.from.id)),
        };
    }
    let message = update.message.as_ref()?;
    if !message.chat.is_group() {
        return None;
    }
    let user = message.from.as_ref()?;
    let (command, _) = message.command()?;
    if command.eq_ignore_ascii_case("forcestart")
        || command.eq_ignore_ascii_case("extend")
        || command.eq_ignore_ascii_case("config")
        || command.eq_ignore_ascii_case("setgif")
        || command.eq_ignore_ascii_case("setmedia")
        || command.eq_ignore_ascii_case("cleargif")
        || command.eq_ignore_ascii_case("clearmedia")
        || command.eq_ignore_ascii_case("gifs")
        || command.eq_ignore_ascii_case("media")
    {
        Some((message.chat.id, user.id))
    } else {
        None
    }
}

fn chat_title(chat: &telegram::Chat) -> String {
    chat.title
        .clone()
        .filter(|title| !title.is_empty())
        .or_else(|| chat.username.clone().filter(|name| !name.is_empty()))
        .unwrap_or_else(|| format!("Chat {}", chat.id))
}

/// URL path segment for a language XML asset. Language file names contain
/// spaces, punctuation, and non-ASCII characters, so percent-encode every
/// byte except RFC 3986 unreserved characters.
pub fn language_asset_path(file_name: &str) -> String {
    let mut encoded = String::new();
    for byte in file_name.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(*byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    format!("/{encoded}.xml")
}

/// A Telegram API side effect waiting to be delivered. The engine is
/// synchronous and pure; the Durable Object persists these in its outbox.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Outbound {
    SendMessage {
        chat_id: i64,
        text: String,
        markup: Option<InlineKeyboardMarkup>,
        disable_notification: bool,
    },
    SendMedia {
        chat_id: i64,
        file_id: String,
        kind: MediaKind,
    },
    AnswerCallback {
        callback_id: String,
        text: Option<String>,
        alert: bool,
    },
    DeleteMessage {
        chat_id: i64,
        message_id: i32,
    },
    EditMessage {
        chat_id: i64,
        message_id: i32,
        text: String,
        markup: Option<InlineKeyboardMarkup>,
    },
}

impl Outbound {
    pub fn from_effect(effect: &Effect) -> Option<Self> {
        match effect {
            Effect::SendMessage {
                chat_id,
                text,
                markup,
                disable_notification,
            } => Some(Self::SendMessage {
                chat_id: *chat_id,
                text: text.clone(),
                markup: markup.clone(),
                disable_notification: *disable_notification,
            }),
            Effect::SendMedia { chat_id, media } => Some(Self::SendMedia {
                chat_id: *chat_id,
                file_id: media.file_id.clone(),
                kind: media.kind,
            }),
            Effect::AnswerCallback {
                callback_id,
                text,
                alert,
            } => Some(Self::AnswerCallback {
                callback_id: callback_id.clone(),
                text: text.clone(),
                alert: *alert,
            }),
            Effect::DeleteMessage {
                chat_id,
                message_id,
            } => Some(Self::DeleteMessage {
                chat_id: *chat_id,
                message_id: *message_id,
            }),
            Effect::EditMessage {
                chat_id,
                message_id,
                text,
                markup,
            } => Some(Self::EditMessage {
                chat_id: *chat_id,
                message_id: *message_id,
                text: text.clone(),
                markup: markup.clone(),
            }),
            Effect::SetAlarm { .. } | Effect::ClearAlarm => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutboxEntry {
    pub outbound: Outbound,
    pub attempts: u32,
}

impl OutboxEntry {
    pub fn new(outbound: Outbound) -> Self {
        Self {
            outbound,
            attempts: 0,
        }
    }
}

/// Durable state stored as one JSON document in the room's Durable Object
/// storage. Keeping the game, outbox, and alarm bookkeeping together makes a
/// save atomic and easy to inspect.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RoomData {
    pub game: Option<Game>,
    #[serde(default)]
    pub settings: GroupSettings,
    #[serde(default)]
    pub outbox: VecDeque<OutboxEntry>,
    /// Unix seconds before which failed outbox entries should not be retried.
    #[serde(default)]
    pub outbox_retry_at: Option<i64>,
    #[serde(default)]
    pub outbox_failures: u32,
    /// The game deadline requested by the engine (`Effect::SetAlarm`).
    #[serde(default)]
    pub game_alarm: Option<i64>,
    /// Highest Telegram update id accepted for this chat. Kept for backwards
    /// compatibility and as a diagnostic high-water mark; it is not, by
    /// itself, used to reject lower IDs because webhook deliveries can race.
    #[serde(default)]
    pub last_update_id: Option<i64>,
    /// Exact deduplication set for the most recent accepted update IDs. Keeping
    /// this bounded allows a previously unseen late update to be accepted.
    #[serde(default)]
    pub processed_update_ids: BTreeSet<i64>,
    /// IDs at or below this floor have fallen outside the retained dedupe
    /// window (or were covered by the pre-upgrade high-water mark).
    #[serde(default)]
    pub retired_update_id_floor: Option<i64>,
}

impl RoomData {
    /// Apply one webhook event through the engine. Returns `false` for a
    /// duplicate or too-old Telegram update (but leaves the room unchanged for
    /// retry draining). A bounded set, rather than a strict high-water check,
    /// allows unseen late updates to be accepted without replaying IDs that
    /// are still in the deduplication window. Persisted settings are threaded
    /// into the engine so `/config` mutations and new games use the same state.
    pub fn process_chat_event(&mut self, engine: &Engine, event: ChatEvent, now: i64) -> bool {
        let update_id = event.update_id();
        if !self.accept_update_id(update_id) {
            return false;
        }
        let mut slot = self.game.take();
        let effects = engine.handle_with_settings(
            &mut slot,
            &mut self.settings,
            event.into_engine_event(),
            now,
        );
        self.game = slot;
        self.apply_effects(&effects);
        true
    }

    /// Record an update ID exactly once while retaining a bounded window.
    ///
    /// Older persisted RoomData documents only contain `last_update_id`. On
    /// the first event after upgrade, that old high-water mark becomes a
    /// conservative floor: IDs at or below it cannot safely be distinguished
    /// from events already processed by the old implementation.
    fn accept_update_id(&mut self, update_id: i64) -> bool {
        if self.processed_update_ids.is_empty() && self.retired_update_id_floor.is_none() {
            self.retired_update_id_floor = self.last_update_id;
        }

        if self
            .retired_update_id_floor
            .is_some_and(|floor| update_id <= floor)
            || self.processed_update_ids.contains(&update_id)
        {
            return false;
        }

        self.processed_update_ids.insert(update_id);
        self.last_update_id = Some(
            self.last_update_id
                .map_or(update_id, |last| last.max(update_id)),
        );

        while self.processed_update_ids.len() > PROCESSED_UPDATE_ID_WINDOW {
            if let Some(retired_id) = self.processed_update_ids.pop_first() {
                self.retired_update_id_floor = Some(
                    self.retired_update_id_floor
                        .map_or(retired_id, |floor| floor.max(retired_id)),
                );
            }
        }

        true
    }

    /// Convert engine effects into outbox entries and alarm bookkeeping.
    pub fn apply_effects(&mut self, effects: &[Effect]) {
        for effect in effects {
            match effect {
                Effect::SetAlarm { at } => self.game_alarm = Some(*at),
                Effect::ClearAlarm => self.game_alarm = None,
                other => {
                    if let Some(outbound) = Outbound::from_effect(other) {
                        self.outbox.push_back(OutboxEntry::new(outbound));
                    }
                }
            }
        }
    }

    pub fn enqueue(&mut self, outbound: Outbound) {
        self.outbox.push_back(OutboxEntry::new(outbound));
    }

    /// Align `game_alarm` with the game's own deadline when the engine did not
    /// emit an explicit alarm effect (for example, a rejected stale timer).
    pub fn reconcile_game_alarm(&mut self) {
        self.game_alarm = self
            .game
            .as_ref()
            .filter(|game| game.is_active())
            .and_then(|game| game.deadline);
    }

    pub fn outbox_ready(&self, now: i64) -> bool {
        !self.outbox.is_empty() && self.outbox_retry_at.is_none_or(|at| at <= now)
    }

    /// Mark the head entry delivered.
    pub fn mark_outbox_sent(&mut self) {
        if self.outbox.pop_front().is_some() {
            self.outbox_failures = 0;
            self.outbox_retry_at = None;
        }
    }

    /// Pause delivery after using this invocation's send budget.
    pub fn defer_outbox(&mut self, now: i64) {
        if !self.outbox.is_empty() {
            self.outbox_retry_at = Some(now.saturating_add(1));
        }
    }

    /// Keep the head entry and retry with exponential backoff or Telegram's
    /// requested `retry_after`.
    pub fn mark_outbox_failure(&mut self, now: i64, retry_after: Option<i64>) {
        if self.outbox.is_empty() {
            return;
        }
        self.outbox_failures = self.outbox_failures.saturating_add(1);
        if let Some(entry) = self.outbox.front_mut() {
            entry.attempts = entry.attempts.saturating_add(1);
        }
        let exponential = backoff_seconds(self.outbox_failures);
        let delay = retry_after.unwrap_or(exponential).clamp(1, 3_600);
        self.outbox_retry_at = Some(now.saturating_add(delay));
    }

    /// Drop an entry that Telegram rejected permanently.
    pub fn drop_failed_outbox_item(&mut self) {
        self.outbox.pop_front();
        self.outbox_failures = 0;
        self.outbox_retry_at = None;
    }

    /// Earliest time the Durable Object alarm should fire, in Unix seconds.
    pub fn next_alarm_at(&self, now: i64) -> Option<i64> {
        let outbox_alarm = if self.outbox.is_empty() {
            None
        } else {
            Some(self.outbox_retry_at.unwrap_or(now))
        };
        match (self.game_alarm, outbox_alarm) {
            (Some(game), Some(outbox)) => Some(game.min(outbox)),
            (Some(game), None) => Some(game),
            (None, Some(outbox)) => Some(outbox),
            (None, None) => None,
        }
    }
}

fn backoff_seconds(failures: u32) -> i64 {
    let exponent = failures.saturating_sub(1).min(6);
    1_i64 << exponent
}

#[cfg(test)]
mod update_id_tests {
    use super::{PROCESSED_UPDATE_ID_WINDOW, RoomData};

    #[test]
    fn accepts_out_of_order_ids_but_rejects_replays() {
        let mut room = RoomData::default();

        assert!(room.accept_update_id(702));
        assert!(room.accept_update_id(701));
        assert!(!room.accept_update_id(702));
        assert!(!room.accept_update_id(701));
        assert_eq!(room.last_update_id, Some(702));
    }

    #[test]
    fn migrates_the_legacy_high_water_mark_conservatively() {
        let mut room: RoomData = serde_json::from_str(r#"{"last_update_id":700}"#).unwrap();

        // The old schema cannot tell which IDs <= 700 were already processed.
        // Treating that range as retired avoids replaying historical commands.
        assert!(!room.accept_update_id(700));
        assert!(!room.accept_update_id(699));
        assert!(room.accept_update_id(701));
        assert!(room.accept_update_id(702));
        assert!(!room.accept_update_id(701));
    }

    #[test]
    fn keeps_the_deduplication_window_bounded() {
        let mut room = RoomData::default();

        for update_id in 1..=(PROCESSED_UPDATE_ID_WINDOW as i64 + 1) {
            assert!(room.accept_update_id(update_id));
        }

        assert_eq!(room.processed_update_ids.len(), PROCESSED_UPDATE_ID_WINDOW);
        assert_eq!(room.retired_update_id_floor, Some(1));
        assert!(!room.accept_update_id(1));
        assert!(!room.accept_update_id(2));
        assert!(room.accept_update_id(PROCESSED_UPDATE_ID_WINDOW as i64 + 2));
        assert!(room.processed_update_ids.len() <= PROCESSED_UPDATE_ID_WINDOW);
    }

    #[test]
    fn persists_deduplication_window_across_room_reload() {
        let mut room = RoomData::default();
        assert!(room.accept_update_id(702));
        assert!(room.accept_update_id(701));

        let encoded = serde_json::to_string(&room).unwrap();
        let mut restored: RoomData = serde_json::from_str(&encoded).unwrap();

        assert!(!restored.accept_update_id(701));
        assert!(restored.accept_update_id(700));
    }
}
