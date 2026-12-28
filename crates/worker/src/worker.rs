use crate::bot_api::{BotApi, binding_string};
use crate::model::{chat_event_from_update, requires_admin};
use telegram::Update;
use worker::wasm_bindgen::JsValue;
use worker::{
    Context, Env, Headers, Method, Request, RequestInit, Response, Result, console_error,
    console_warn, event,
};

/// Telegram webhook endpoint. Telegram retries non-2xx responses, so malformed
/// payloads return 400 and Durable Object failures return 502.
#[event(fetch)]
pub async fn fetch(mut request: Request, env: Env, _ctx: Context) -> Result<Response> {
    let path = request.path();
    if request.method() == Method::Get && (path == "/" || path == "/health") {
        return Response::ok("werewolf bot is running");
    }
    if request.method() != Method::Post || (path != "/" && path != "/webhook") {
        return Response::error("not found", 404);
    }

    if let Some(expected) = binding_string(&env, "WEBHOOK_SECRET") {
        let actual = request.headers().get("x-telegram-bot-api-secret-token")?;
        if actual.as_deref() != Some(expected.as_str()) {
            return Response::error("unauthorized", 401);
        }
    }

    let body = request.text().await?;
    let update: Update = match serde_json::from_str(&body) {
        Ok(update) => update,
        Err(error) => {
            console_warn!("rejecting invalid Telegram update: {error}");
            return Response::error("invalid update", 400);
        }
    };

    let is_admin = match requires_admin(&update) {
        Some((chat_id, user_id)) => match BotApi::from_env(&env) {
            Ok(api) => api.is_admin(chat_id, user_id).await,
            Err(error) => {
                console_warn!("cannot check group admin: {error}");
                false
            }
        },
        None => false,
    };

    let Some(event) = chat_event_from_update(update, is_admin) else {
        return Response::ok("ok");
    };
    let chat_id = event.chat_id();
    let payload = serde_json::to_string(&event)
        .map_err(|error| worker::Error::RustError(error.to_string()))?;

    let headers = Headers::new();
    headers.set("content-type", "application/json")?;
    let mut init = RequestInit::new();
    init.with_method(Method::Post);
    init.with_headers(headers);
    init.with_body(Some(JsValue::from_str(&payload)));
    let request = Request::new_with_init("https://chat-room/event", &init)?;

    let namespace = env.durable_object("CHAT_ROOM")?;
    let stub = namespace.get_by_name(&chat_id.to_string())?;
    let mut response = stub.fetch_with_request(request).await?;
    if response.status_code() == 200 {
        Response::ok("ok")
    } else {
        let status = response.status_code();
        let detail = response.text().await.unwrap_or_default();
        console_error!("chat room returned {status}: {detail}");
        Response::error("chat room failed", 502)
    }
}
