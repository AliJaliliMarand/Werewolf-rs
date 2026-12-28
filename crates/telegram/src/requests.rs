use crate::InlineKeyboardMarkup;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ParseMode {
    #[serde(rename = "HTML")]
    Html,
    #[serde(rename = "MarkdownV2")]
    MarkdownV2,
}

#[derive(Debug, Clone, Serialize)]
pub struct SendMessageRequest {
    pub chat_id: i64,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parse_mode: Option<ParseMode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_markup: Option<InlineKeyboardMarkup>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disable_notification: Option<bool>,
}

impl SendMessageRequest {
    pub const METHOD: &'static str = "sendMessage";

    pub fn new(chat_id: i64, text: impl Into<String>) -> Self {
        Self {
            chat_id,
            text: text.into(),
            parse_mode: None,
            reply_markup: None,
            disable_notification: None,
        }
    }

    pub fn parse_mode(mut self, parse_mode: ParseMode) -> Self {
        self.parse_mode = Some(parse_mode);
        self
    }

    pub fn html(self) -> Self {
        self.parse_mode(ParseMode::Html)
    }

    pub fn reply_markup(mut self, markup: InlineKeyboardMarkup) -> Self {
        self.reply_markup = (!markup.is_empty()).then_some(markup);
        self
    }

    pub fn disable_notification(mut self, disable: bool) -> Self {
        self.disable_notification = Some(disable);
        self
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct EditMessageTextRequest {
    pub chat_id: i64,
    pub message_id: i32,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parse_mode: Option<ParseMode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_markup: Option<InlineKeyboardMarkup>,
}

impl EditMessageTextRequest {
    pub const METHOD: &'static str = "editMessageText";

    pub fn new(chat_id: i64, message_id: i32, text: impl Into<String>) -> Self {
        Self {
            chat_id,
            message_id,
            text: text.into(),
            parse_mode: None,
            reply_markup: None,
        }
    }

    pub fn html(mut self) -> Self {
        self.parse_mode = Some(ParseMode::Html);
        self
    }

    pub fn reply_markup(mut self, markup: InlineKeyboardMarkup) -> Self {
        self.reply_markup = (!markup.is_empty()).then_some(markup);
        self
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct AnswerCallbackQueryRequest {
    pub callback_query_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub show_alert: Option<bool>,
}

impl AnswerCallbackQueryRequest {
    pub const METHOD: &'static str = "answerCallbackQuery";

    pub fn new(callback_query_id: impl Into<String>) -> Self {
        Self {
            callback_query_id: callback_query_id.into(),
            text: None,
            show_alert: None,
        }
    }

    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }

    pub fn show_alert(mut self, show: bool) -> Self {
        self.show_alert = Some(show);
        self
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct SendAnimationRequest {
    pub chat_id: i64,
    pub animation: String,
}

impl SendAnimationRequest {
    pub const METHOD: &'static str = "sendAnimation";

    pub fn new(chat_id: i64, animation: impl Into<String>) -> Self {
        Self {
            chat_id,
            animation: animation.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct SendStickerRequest {
    pub chat_id: i64,
    pub sticker: String,
}

impl SendStickerRequest {
    pub const METHOD: &'static str = "sendSticker";

    pub fn new(chat_id: i64, sticker: impl Into<String>) -> Self {
        Self {
            chat_id,
            sticker: sticker.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct DeleteMessageRequest {
    pub chat_id: i64,
    pub message_id: i32,
}

impl DeleteMessageRequest {
    pub const METHOD: &'static str = "deleteMessage";

    pub fn new(chat_id: i64, message_id: i32) -> Self {
        Self {
            chat_id,
            message_id,
        }
    }
}

/// Envelope returned by Telegram Bot API methods.
#[derive(Debug, Clone, Deserialize)]
pub struct TelegramApiResponse<T> {
    pub ok: bool,
    pub result: Option<T>,
    pub description: Option<String>,
    pub error_code: Option<i64>,
    pub parameters: Option<TelegramResponseParameters>,
}

impl<T> TelegramApiResponse<T> {
    pub fn into_result(self) -> Result<T, TelegramApiError> {
        if self.ok
            && let Some(result) = self.result
        {
            return Ok(result);
        }
        Err(TelegramApiError {
            code: self.error_code.unwrap_or(0),
            description: self
                .description
                .unwrap_or_else(|| "Telegram API request failed".to_owned()),
            retry_after: self
                .parameters
                .and_then(|parameters| parameters.retry_after),
        })
    }
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
pub struct TelegramResponseParameters {
    #[serde(default)]
    pub retry_after: Option<i64>,
    #[serde(default)]
    pub migrate_to_chat_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelegramApiError {
    pub code: i64,
    pub description: String,
    pub retry_after: Option<i64>,
}

impl std::fmt::Display for TelegramApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Telegram API error {}: {}", self.code, self.description)
    }
}

impl std::error::Error for TelegramApiError {}
