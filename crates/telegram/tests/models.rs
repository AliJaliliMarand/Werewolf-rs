use telegram::{
    AnswerCallbackQueryRequest, ChatType, InlineKeyboardButton, InlineKeyboardMarkup, ParseMode,
    SendAnimationRequest, SendMessageRequest, SendStickerRequest, Update,
};

#[test]
fn deserializes_message_update_and_command() {
    let json = r#"{
        "update_id": 42,
        "message": {
            "message_id": 7,
            "from": {"id": 100, "is_bot": false, "first_name": "Ada", "last_name": "Lovelace"},
            "chat": {"id": -900, "type": "supergroup", "title": "Friends"},
            "date": 1700000000,
            "text": "/start@my_bot"
        }
    }"#;
    let update: Update = serde_json::from_str(json).unwrap();
    let message = update.message.unwrap();
    assert_eq!(update.update_id, 42);
    assert_eq!(message.chat.chat_type, ChatType::Supergroup);
    assert!(message.chat.is_group());
    assert_eq!(message.command(), Some(("start", "")));
    assert!(message.is_for_bot("my_bot"));
    assert!(!message.is_for_bot("other_bot"));
    assert_eq!(message.from.unwrap().display_name(), "Ada Lovelace");
}

#[test]
fn deserializes_media_captions_as_commands() {
    let animation_update: Update = serde_json::from_str(
        r#"{
            "update_id": 43,
            "message": {
                "message_id": 8,
                "from": {"id": 100, "first_name": "Ada"},
                "chat": {"id": -900, "type": "supergroup", "title": "Friends"},
                "caption": "/setgif@my_bot start",
                "animation": {"file_id": "gif-1", "file_unique_id": "u1"}
            }
        }"#,
    )
    .unwrap();
    let message = animation_update.message.unwrap();
    assert_eq!(message.command(), Some(("setgif", "start")));
    assert!(message.is_for_bot("my_bot"));
    assert!(!message.is_for_bot("other_bot"));
    assert_eq!(
        message
            .animation
            .as_ref()
            .map(|animation| animation.file_id.as_str()),
        Some("gif-1")
    );
    assert_eq!(message.caption.as_deref(), Some("/setgif@my_bot start"));

    let sticker_update: Update = serde_json::from_str(
        r#"{
            "update_id": 44,
            "message": {
                "message_id": 9,
                "from": {"id": 100, "first_name": "Ada"},
                "chat": {"id": -900, "type": "supergroup", "title": "Friends"},
                "sticker": {"file_id": "sticker-1", "file_unique_id": "u2"}
            }
        }"#,
    )
    .unwrap();
    let message = sticker_update.message.unwrap();
    assert_eq!(message.command(), None);
    assert_eq!(
        message
            .sticker
            .as_ref()
            .map(|sticker| sticker.file_id.as_str()),
        Some("sticker-1")
    );
}

#[test]
fn serializes_send_animation_and_sticker_requests() {
    let animation = serde_json::to_value(SendAnimationRequest::new(-100, "gif-1")).unwrap();
    assert_eq!(
        animation,
        serde_json::json!({"chat_id": -100, "animation": "gif-1"})
    );
    let sticker = serde_json::to_value(SendStickerRequest::new(-100, "sticker-1")).unwrap();
    assert_eq!(
        sticker,
        serde_json::json!({"chat_id": -100, "sticker": "sticker-1"})
    );
}

#[test]
fn deserializes_callback_query_and_rejects_unknown_chat_type() {
    let json = r#"{
        "update_id": 1,
        "callback_query": {
            "id": "cb-1",
            "from": {"id": 5, "first_name": "Bob"},
            "message": {
                "message_id": 9,
                "chat": {"id": 5, "type": "private"},
                "text": "Choose"
            },
            "data": "vote|1|abc|Detect|123"
        }
    }"#;
    let update: Update = serde_json::from_str(json).unwrap();
    let callback = update.callback_query.unwrap();
    assert_eq!(callback.data.as_deref(), Some("vote|1|abc|Detect|123"));
    assert_eq!(callback.message.unwrap().chat.chat_type, ChatType::Private);

    let weird: telegram::Chat = serde_json::from_str(r#"{"id":1,"type":"sender"}"#).unwrap();
    assert_eq!(weird.chat_type, ChatType::Unknown);
}

#[test]
fn serializes_send_message_with_inline_keyboard() {
    let markup = InlineKeyboardMarkup::new().row(vec![
        InlineKeyboardButton::callback("Yes", "vote|1|abc|Mayor|yes"),
        InlineKeyboardButton::url("Help", "https://example.com/help"),
    ]);
    let request = SendMessageRequest::new(-100, "Vote now!")
        .parse_mode(ParseMode::Html)
        .reply_markup(markup);
    let value = serde_json::to_value(&request).unwrap();
    assert_eq!(value["chat_id"], -100);
    assert_eq!(value["text"], "Vote now!");
    assert_eq!(value["parse_mode"], "HTML");
    assert_eq!(
        value["reply_markup"]["inline_keyboard"][0][0]["callback_data"],
        "vote|1|abc|Mayor|yes"
    );
    assert_eq!(
        value["reply_markup"]["inline_keyboard"][0][1]["url"],
        "https://example.com/help"
    );
    assert!(
        value["reply_markup"]["inline_keyboard"][0][1]
            .get("callback_data")
            .is_none()
    );
}

#[test]
fn answer_callback_omits_empty_optional_fields() {
    let request = AnswerCallbackQueryRequest::new("cb-1");
    let value = serde_json::to_value(request).unwrap();
    assert_eq!(value, serde_json::json!({"callback_query_id": "cb-1"}));
}

#[test]
fn keyboard_roundtrips_through_json() {
    let markup = InlineKeyboardMarkup::new().row(vec![
        InlineKeyboardButton::callback("Yes", "vote|1|abc|Mayor|yes"),
        InlineKeyboardButton::url("Help", "https://example.com/help"),
    ]);
    let encoded = serde_json::to_string(&markup).unwrap();
    let decoded: InlineKeyboardMarkup = serde_json::from_str(&encoded).unwrap();
    assert_eq!(decoded, markup);
}

#[test]
fn api_error_exposes_retry_after() {
    let response: telegram::TelegramApiResponse<serde_json::Value> =
        serde_json::from_str(
            r#"{"ok":false,"error_code":429,"description":"Too Many Requests","parameters":{"retry_after":7}}"#,
        )
        .unwrap();
    let error = response.into_result().unwrap_err();
    assert_eq!(error.code, 429);
    assert_eq!(error.retry_after, Some(7));
}
