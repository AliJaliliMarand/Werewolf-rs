use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use telegram::{
    AnswerCallbackQueryRequest, DeleteMessageRequest, EditMessageTextRequest, Message,
    SendAnimationRequest, SendMessageRequest, SendStickerRequest, TelegramApiResponse,
    TelegramClient, TelegramError,
};
use worker::wasm_bindgen::JsValue;
use worker::{Env, Fetch, Headers, Method, Request, RequestInit, Result as WorkerResult};

const DEFAULT_API_BASE: &str = "https://api.telegram.org";

/// Read a Cloudflare binding from either a secret or a plain environment
/// variable. This keeps `wrangler dev`/`.dev.vars` and production secrets
/// working with the same code.
pub fn binding_string(env: &Env, name: &str) -> Option<String> {
    if let Ok(secret) = env.secret(name) {
        let value = secret.to_string();
        if !value.is_empty() {
            return Some(value);
        }
    }
    if let Ok(var) = env.var(name) {
        let value = var.to_string();
        if !value.is_empty() {
            return Some(value);
        }
    }
    None
}

/// Telegram Bot API client implemented with the Workers runtime `fetch`.
#[derive(Clone, Debug)]
pub struct BotApi {
    token: String,
    base_url: String,
}

impl BotApi {
    pub fn from_env(env: &Env) -> WorkerResult<Self> {
        let token = binding_string(env, "TELEGRAM_BOT_TOKEN")
            .ok_or_else(|| worker::Error::RustError("missing TELEGRAM_BOT_TOKEN binding".into()))?;
        let base_url =
            binding_string(env, "TELEGRAM_API_BASE").unwrap_or_else(|| DEFAULT_API_BASE.to_owned());
        Ok(Self { token, base_url })
    }

    async fn call<T: DeserializeOwned>(
        &self,
        method: &str,
        payload: &impl Serialize,
    ) -> Result<T, TelegramError> {
        let url = format!(
            "{}/bot{}/{}",
            self.base_url.trim_end_matches('/'),
            self.token,
            method
        );
        let body = serde_json::to_string(payload)
            .map_err(|error| TelegramError::Decode(error.to_string()))?;
        let headers = Headers::new();
        headers
            .set("content-type", "application/json")
            .map_err(|error| TelegramError::Transport(error.to_string()))?;
        let mut init = RequestInit::new();
        init.with_method(Method::Post);
        init.with_headers(headers);
        init.with_body(Some(JsValue::from_str(&body)));
        let request = Request::new_with_init(&url, &init)
            .map_err(|error| TelegramError::Transport(error.to_string()))?;
        let mut response = Fetch::Request(request)
            .send()
            .await
            .map_err(|error| TelegramError::Transport(error.to_string()))?;
        let text = response
            .text()
            .await
            .map_err(|error| TelegramError::Transport(error.to_string()))?;
        let envelope: TelegramApiResponse<T> = serde_json::from_str(&text)
            .map_err(|error| TelegramError::Decode(format!("{error}: {text}")))?;
        envelope.into_result().map_err(TelegramError::Api)
    }

    pub async fn is_admin(&self, chat_id: i64, user_id: i64) -> bool {
        #[derive(Serialize)]
        struct GetChatMember {
            chat_id: i64,
            user_id: i64,
        }
        #[derive(Deserialize)]
        struct ChatMember {
            status: String,
        }
        match self
            .call::<ChatMember>("getChatMember", &GetChatMember { chat_id, user_id })
            .await
        {
            Ok(member) => matches!(member.status.as_str(), "administrator" | "creator"),
            Err(error) => {
                worker::console_warn!("getChatMember failed: {error}");
                false
            }
        }
    }
}

impl TelegramClient for BotApi {
    async fn send_message(&self, request: SendMessageRequest) -> Result<Message, TelegramError> {
        self.call(SendMessageRequest::METHOD, &request).await
    }

    async fn edit_message_text(
        &self,
        request: EditMessageTextRequest,
    ) -> Result<(), TelegramError> {
        let _: Value = self.call(EditMessageTextRequest::METHOD, &request).await?;
        Ok(())
    }

    async fn answer_callback_query(
        &self,
        request: AnswerCallbackQueryRequest,
    ) -> Result<(), TelegramError> {
        let _: Value = self
            .call(AnswerCallbackQueryRequest::METHOD, &request)
            .await?;
        Ok(())
    }

    async fn delete_message(&self, request: DeleteMessageRequest) -> Result<(), TelegramError> {
        let _: Value = self.call(DeleteMessageRequest::METHOD, &request).await?;
        Ok(())
    }

    async fn send_animation(
        &self,
        request: SendAnimationRequest,
    ) -> Result<Message, TelegramError> {
        self.call(SendAnimationRequest::METHOD, &request).await
    }

    async fn send_sticker(&self, request: SendStickerRequest) -> Result<Message, TelegramError> {
        self.call(SendStickerRequest::METHOD, &request).await
    }
}
