//! Telegram Bot API data models, keyboards, request builders, and an async
//! client abstraction. HTTP transport is supplied by the embedding crate
//! (the Cloudflare Worker uses `worker::Fetch`).

mod client;
mod keyboard;
mod models;
mod requests;

pub use client::{TelegramClient, TelegramError};
pub use keyboard::{InlineKeyboardButton, InlineKeyboardMarkup};
pub use models::{Animation, CallbackQuery, Chat, ChatType, Message, Sticker, Update, User};
pub use requests::{
    AnswerCallbackQueryRequest, DeleteMessageRequest, EditMessageTextRequest, ParseMode,
    SendAnimationRequest, SendMessageRequest, SendStickerRequest, TelegramApiError,
    TelegramApiResponse, TelegramResponseParameters,
};
