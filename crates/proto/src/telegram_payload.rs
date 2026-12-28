//! Wire representations of Telegram objects embedded inside protocol messages.
//!
//! The C# implementation uses `Telegram.Bot.Types` (`User`, `Chat`, `Update`,
//! `CallbackQuery`). Those objects are serialized as ordinary JSON with many
//! fields whose exact set depends on the Telegram Bot API version. Keeping the
//! raw JSON value preserves all fields, including unknown ones, without making
//! `proto` depend on a particular Telegram client.

pub type TelegramUser = serde_json::Value;
pub type TelegramChat = serde_json::Value;
pub type TelegramUpdate = serde_json::Value;
pub type TelegramCallbackQuery = serde_json::Value;
