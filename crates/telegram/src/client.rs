use crate::models::Message;
use crate::requests::{
    AnswerCallbackQueryRequest, DeleteMessageRequest, EditMessageTextRequest, SendAnimationRequest,
    SendMessageRequest, SendStickerRequest, TelegramApiError,
};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TelegramError {
    #[error(transparent)]
    Api(#[from] TelegramApiError),

    #[error("transport error: {0}")]
    Transport(String),

    #[error("could not decode Telegram response: {0}")]
    Decode(String),
}

/// Async Bot API client used by the engine driver.
///
/// The Worker implements this with `worker::Fetch`; tests can use a fake.
#[allow(async_fn_in_trait)]
pub trait TelegramClient {
    async fn send_message(&self, request: SendMessageRequest) -> Result<Message, TelegramError>;

    async fn edit_message_text(&self, request: EditMessageTextRequest)
    -> Result<(), TelegramError>;

    async fn answer_callback_query(
        &self,
        request: AnswerCallbackQueryRequest,
    ) -> Result<(), TelegramError>;

    async fn delete_message(&self, request: DeleteMessageRequest) -> Result<(), TelegramError>;

    async fn send_animation(&self, request: SendAnimationRequest)
    -> Result<Message, TelegramError>;

    async fn send_sticker(&self, request: SendStickerRequest) -> Result<Message, TelegramError>;
}
