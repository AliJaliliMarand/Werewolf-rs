use crate::config::MediaAttachment;
use serde::{Deserialize, Serialize};
use telegram::InlineKeyboardMarkup;

pub const CALLBACK_JOIN: &str = "join";
pub const CALLBACK_VOTE: &str = "vote";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    SendMessage {
        chat_id: i64,
        text: String,
        markup: Option<InlineKeyboardMarkup>,
        disable_notification: bool,
    },
    /// Send a previously captured Telegram GIF/animation or sticker.
    SendMedia {
        chat_id: i64,
        media: MediaAttachment,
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
    /// The Worker should `setAlarm` on the Durable Object for this timestamp
    /// (unix seconds). A later effect replaces an earlier alarm.
    SetAlarm {
        at: i64,
    },
    /// The Worker should delete any scheduled alarm.
    ClearAlarm,
}

impl Effect {
    pub fn send(chat_id: i64, text: impl Into<String>) -> Self {
        Self::SendMessage {
            chat_id,
            text: text.into(),
            markup: None,
            disable_notification: false,
        }
    }

    pub fn send_with_markup(
        chat_id: i64,
        text: impl Into<String>,
        markup: InlineKeyboardMarkup,
    ) -> Self {
        Self::SendMessage {
            chat_id,
            text: text.into(),
            markup: Some(markup),
            disable_notification: false,
        }
    }

    pub fn notify(chat_id: i64, text: impl Into<String>) -> Self {
        Self::SendMessage {
            chat_id,
            text: text.into(),
            markup: None,
            disable_notification: true,
        }
    }

    pub fn edit(
        chat_id: i64,
        message_id: i32,
        text: impl Into<String>,
        markup: Option<InlineKeyboardMarkup>,
    ) -> Self {
        Self::EditMessage {
            chat_id,
            message_id,
            text: text.into(),
            markup,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallbackAction {
    Join {
        game_id: String,
    },
    Vote {
        chat_id: i64,
        game_id: String,
        qtype: domain::QuestionType,
        choice: VoteChoice,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoteChoice {
    Player(i64),
    Skip,
    Spark,
    Reveal,
    Peace,
    Yes,
    No,
}

impl VoteChoice {
    pub fn as_id(self) -> i64 {
        match self {
            VoteChoice::Player(id) => id,
            VoteChoice::Skip => -1,
            VoteChoice::Spark => -2,
            VoteChoice::Reveal => -3,
            VoteChoice::Peace => -4,
            VoteChoice::Yes => -5,
            VoteChoice::No => -6,
        }
    }

    pub fn from_id(id: i64) -> Self {
        match id {
            -1 => VoteChoice::Skip,
            -2 => VoteChoice::Spark,
            -3 => VoteChoice::Reveal,
            -4 => VoteChoice::Peace,
            -5 => VoteChoice::Yes,
            -6 => VoteChoice::No,
            other => VoteChoice::Player(other),
        }
    }
}

pub fn join_callback_data(game_id: &str) -> String {
    format!("{CALLBACK_JOIN}|{game_id}")
}

pub fn vote_callback_data(
    chat_id: i64,
    game_id: &str,
    qtype: domain::QuestionType,
    choice: VoteChoice,
) -> String {
    format!(
        "{CALLBACK_VOTE}|{chat_id}|{game_id}|{}|{}",
        qtype.id(),
        choice.as_id()
    )
}

pub fn parse_callback_data(data: &str) -> Option<CallbackAction> {
    let mut parts = data.split('|');
    match parts.next()? {
        CALLBACK_JOIN => {
            let game_id = parts.next()?.to_owned();
            if parts.next().is_some() || game_id.is_empty() {
                return None;
            }
            Some(CallbackAction::Join { game_id })
        }
        CALLBACK_VOTE => {
            let chat_id: i64 = parts.next()?.parse().ok()?;
            let game_id = parts.next()?.to_owned();
            let qtype = domain::QuestionType::from_id(parts.next()?.parse().ok()?)?;
            let choice = VoteChoice::from_id(parts.next()?.parse().ok()?);
            if parts.next().is_some() || game_id.is_empty() {
                return None;
            }
            Some(CallbackAction::Vote {
                chat_id,
                game_id,
                qtype,
                choice,
            })
        }
        _ => None,
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct UpdateEvent {
    pub is_group: bool,
    pub is_admin: bool,
}

/// Chat/group id embedded in a game or config callback, used by the Worker to
/// route private menu callbacks back to the owning chat's Durable Object.
pub fn callback_chat_id(data: &str) -> Option<i64> {
    if let Some(action) = parse_callback_data(data) {
        return match action {
            CallbackAction::Vote { chat_id, .. } => Some(chat_id),
            CallbackAction::Join { .. } => None,
        };
    }
    crate::config::parse_config_callback(data).and_then(|callback| callback.chat_id())
}
