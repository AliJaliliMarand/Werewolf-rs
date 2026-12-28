use domain::GameMode;
use engine::{Effect, Game, GameConfig, GameRng, MediaAttachment, MediaKind};
use serde_json::json;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::future::Future;
use std::task::{Context, Poll, Waker};
use telegram::{
    AnswerCallbackQueryRequest, Chat, ChatType, DeleteMessageRequest, EditMessageTextRequest,
    InlineKeyboardButton, InlineKeyboardMarkup, Message, SendAnimationRequest, SendMessageRequest,
    SendStickerRequest, TelegramApiError, TelegramClient, TelegramError, Update,
};
use werewolf_worker::model::{
    ChatEvent, Outbound, RoomData, chat_event_from_update, language_asset_path, requires_admin,
};
use werewolf_worker::runtime::{
    FailureDisposition, build_send_message, drain_outbox, failure_disposition,
};

fn parse_update(value: serde_json::Value) -> Update {
    serde_json::from_value(value).unwrap()
}

fn block_on<F: Future>(future: F) -> F::Output {
    let waker = Waker::noop();
    let mut context = Context::from_waker(waker);
    let mut future = std::pin::pin!(future);
    match future.as_mut().poll(&mut context) {
        Poll::Ready(output) => output,
        Poll::Pending => panic!("test future unexpectedly pending"),
    }
}

#[derive(Default)]
struct FakeTelegram {
    calls: RefCell<Vec<&'static str>>,
    fail_next: RefCell<VecDeque<TelegramError>>,
}

impl FakeTelegram {
    fn new(fail_next: impl IntoIterator<Item = TelegramError>) -> Self {
        Self {
            calls: RefCell::new(Vec::new()),
            fail_next: RefCell::new(fail_next.into_iter().collect()),
        }
    }

    fn record(&self, method: &'static str) -> Result<(), TelegramError> {
        self.calls.borrow_mut().push(method);
        match self.fail_next.borrow_mut().pop_front() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }
}

impl TelegramClient for FakeTelegram {
    async fn send_message(&self, _request: SendMessageRequest) -> Result<Message, TelegramError> {
        self.record("sendMessage")?;
        Ok(Message {
            message_id: 1,
            from: None,
            chat: Chat {
                id: 1,
                chat_type: ChatType::Private,
                title: None,
                username: None,
            },
            date: 0,
            text: None,
            caption: None,
            animation: None,
            sticker: None,
            reply_to_message: None,
        })
    }

    async fn edit_message_text(
        &self,
        _request: EditMessageTextRequest,
    ) -> Result<(), TelegramError> {
        self.record("editMessageText")
    }

    async fn answer_callback_query(
        &self,
        _request: AnswerCallbackQueryRequest,
    ) -> Result<(), TelegramError> {
        self.record("answerCallbackQuery")
    }

    async fn delete_message(&self, _request: DeleteMessageRequest) -> Result<(), TelegramError> {
        self.record("deleteMessage")
    }

    async fn send_animation(
        &self,
        _request: SendAnimationRequest,
    ) -> Result<Message, TelegramError> {
        self.record("sendAnimation")?;
        Ok(empty_message())
    }

    async fn send_sticker(&self, _request: SendStickerRequest) -> Result<Message, TelegramError> {
        self.record("sendSticker")?;
        Ok(empty_message())
    }
}

fn empty_message() -> Message {
    Message {
        message_id: 1,
        from: None,
        chat: Chat {
            id: 1,
            chat_type: ChatType::Private,
            title: None,
            username: None,
        },
        date: 0,
        text: None,
        caption: None,
        animation: None,
        sticker: None,
        reply_to_message: None,
    }
}

#[test]
fn extracts_message_and_callback_events() {
    let message_update = parse_update(json!({
        "update_id": 42,
        "message": {
            "message_id": 7,
            "from": {"id": 100, "first_name": "Ada", "last_name": "Lovelace", "username": "ada"},
            "chat": {"id": -900, "type": "supergroup", "title": "Friends"},
            "date": 1700000000,
            "text": "/startgame"
        }
    }));
    let event = chat_event_from_update(message_update, false).unwrap();
    assert_eq!(event.chat_id(), -900);
    assert_eq!(event.update_id(), 42);
    match &event {
        ChatEvent::Message {
            chat_title,
            user_name,
            is_group,
            is_admin,
            text,
            ..
        } => {
            assert_eq!(chat_title, "Friends");
            assert_eq!(user_name, "Ada Lovelace");
            assert!(is_group);
            assert!(!is_admin);
            assert_eq!(text, "/startgame");
        }
        _ => panic!("expected message event"),
    }

    let callback_update = parse_update(json!({
        "update_id": 43,
        "callback_query": {
            "id": "cb-1",
            "from": {"id": 5, "first_name": "Bob", "username": "bob"},
            "message": {
                "message_id": 9,
                "chat": {"id": -900, "type": "group", "title": "Friends"},
                "text": "Choose"
            },
            "data": "join|game-id"
        }
    }));
    let event = chat_event_from_update(callback_update, false).unwrap();
    assert_eq!(event.chat_id(), -900);
    match &event {
        ChatEvent::Callback {
            callback_id,
            user_id,
            user_name,
            data,
            ..
        } => {
            assert_eq!(callback_id, "cb-1");
            assert_eq!(*user_id, 5);
            assert_eq!(user_name, "Bob");
            assert_eq!(data, "join|game-id");
        }
        _ => panic!("expected callback event"),
    }
}

#[test]
fn ignores_bot_messages_and_non_text_updates() {
    let bot_message = parse_update(json!({
        "update_id": 1,
        "message": {
            "message_id": 2,
            "from": {"id": 100, "is_bot": true, "first_name": "Bot"},
            "chat": {"id": -1, "type": "group", "title": "G"},
            "text": "/startgame"
        }
    }));
    assert!(chat_event_from_update(bot_message, false).is_none());

    let photo_message = parse_update(json!({
        "update_id": 2,
        "message": {
            "message_id": 3,
            "from": {"id": 100, "first_name": "Ada"},
            "chat": {"id": -1, "type": "group", "title": "G"}
        }
    }));
    assert!(chat_event_from_update(photo_message, false).is_none());

    let callback_without_message = parse_update(json!({
        "update_id": 3,
        "callback_query": {
            "id": "cb-2",
            "from": {"id": 5, "first_name": "Bob"},
            "data": "join|game-id"
        }
    }));
    assert!(chat_event_from_update(callback_without_message, false).is_none());
}

#[test]
fn extracts_media_commands_from_caption_and_reply() {
    let gif_update = parse_update(json!({
        "update_id": 70,
        "message": {
            "message_id": 10,
            "from": {"id": 7, "first_name": "Admin"},
            "chat": {"id": -900, "type": "supergroup", "title": "Friends"},
            "caption": "/setgif start",
            "animation": {"file_id": "gif-1", "file_unique_id": "unique-gif-1"}
        }
    }));
    assert_eq!(requires_admin(&gif_update), Some((-900, 7)));
    let event = chat_event_from_update(gif_update, true).unwrap();
    match &event {
        ChatEvent::Message {
            text,
            media,
            is_admin,
            ..
        } => {
            assert_eq!(text, "/setgif start");
            assert_eq!(
                media,
                &Some(MediaAttachment {
                    file_id: "gif-1".to_owned(),
                    kind: MediaKind::Animation,
                })
            );
            assert!(is_admin);
        }
        _ => panic!("expected message event"),
    }

    let sticker_update = parse_update(json!({
        "update_id": 71,
        "message": {
            "message_id": 11,
            "from": {"id": 7, "first_name": "Admin"},
            "chat": {"id": -900, "type": "supergroup", "title": "Friends"},
            "text": "/setgif chaos",
            "reply_to_message": {
                "message_id": 9,
                "chat": {"id": -900, "type": "supergroup", "title": "Friends"},
                "sticker": {"file_id": "sticker-1", "file_unique_id": "unique-sticker-1"}
            }
        }
    }));
    assert_eq!(requires_admin(&sticker_update), Some((-900, 7)));
    let event = chat_event_from_update(sticker_update, true).unwrap();
    match event.into_engine_event() {
        engine::Event::Message(message) => {
            assert_eq!(message.text, "/setgif chaos");
            assert_eq!(
                message.media,
                Some(MediaAttachment {
                    file_id: "sticker-1".to_owned(),
                    kind: MediaKind::Sticker,
                })
            );
        }
        _ => panic!("expected engine message event"),
    }

    let cleargif = parse_update(json!({
        "update_id": 72,
        "message": {
            "message_id": 12,
            "from": {"id": 7, "first_name": "Admin"},
            "chat": {"id": -900, "type": "supergroup", "title": "Friends"},
            "caption": "/cleargif start@my_bot"
        }
    }));
    assert_eq!(requires_admin(&cleargif), Some((-900, 7)));
}

#[test]
fn media_effects_queue_and_dispatch_animations_and_stickers() {
    let gif = MediaAttachment {
        file_id: "gif-1".to_owned(),
        kind: MediaKind::Animation,
    };
    let sticker = MediaAttachment {
        file_id: "sticker-1".to_owned(),
        kind: MediaKind::Sticker,
    };
    let mut data = RoomData::default();
    data.apply_effects(&[
        Effect::SendMedia {
            chat_id: -900,
            media: gif.clone(),
        },
        Effect::send(-900, "hello"),
        Effect::SendMedia {
            chat_id: -900,
            media: sticker.clone(),
        },
    ]);
    assert_eq!(data.outbox.len(), 3);
    assert_eq!(
        data.outbox[0].outbound,
        Outbound::SendMedia {
            chat_id: -900,
            file_id: "gif-1".to_owned(),
            kind: MediaKind::Animation,
        }
    );
    assert_eq!(
        data.outbox[2].outbound,
        Outbound::SendMedia {
            chat_id: -900,
            file_id: "sticker-1".to_owned(),
            kind: MediaKind::Sticker,
        }
    );

    let client = FakeTelegram::new([]);
    assert_eq!(block_on(drain_outbox(&client, &mut data, 100, 5)), 3);
    assert!(data.outbox.is_empty());
    assert_eq!(
        *client.calls.borrow(),
        vec!["sendAnimation", "sendMessage", "sendSticker"]
    );
}

#[test]
fn only_group_admin_commands_ask_for_admin_status() {
    let update = parse_update(json!({
        "update_id": 1,
        "message": {
            "message_id": 2,
            "from": {"id": 10, "first_name": "Admin"},
            "chat": {"id": -5, "type": "supergroup", "title": "Friends"},
            "text": "/forcestart@my_bot"
        }
    }));
    assert_eq!(requires_admin(&update), Some((-5, 10)));

    let extend = parse_update(json!({
        "update_id": 2,
        "message": {
            "message_id": 3,
            "from": {"id": 11, "first_name": "Player"},
            "chat": {"id": -5, "type": "group", "title": "Friends"},
            "text": "/EXTEND 30"
        }
    }));
    assert_eq!(requires_admin(&extend), Some((-5, 11)));

    let private = parse_update(json!({
        "update_id": 3,
        "message": {
            "message_id": 4,
            "from": {"id": 11, "first_name": "Player"},
            "chat": {"id": 11, "type": "private"},
            "text": "/forcestart"
        }
    }));
    assert_eq!(requires_admin(&private), None);

    let start = parse_update(json!({
        "update_id": 4,
        "message": {
            "message_id": 5,
            "from": {"id": 11, "first_name": "Player"},
            "chat": {"id": -5, "type": "group", "title": "Friends"},
            "text": "/startgame"
        }
    }));
    assert_eq!(requires_admin(&start), None);
}

#[test]
fn converts_effects_and_builds_html_messages() {
    let markup =
        InlineKeyboardMarkup::new().row(vec![InlineKeyboardButton::callback("Join", "join|game")]);
    let effects = vec![
        Effect::send_with_markup(10, "<b>Hello</b>", markup.clone()),
        Effect::notify(11, "quiet"),
        Effect::AnswerCallback {
            callback_id: "cb".to_owned(),
            text: Some("ok".to_owned()),
            alert: true,
        },
        Effect::DeleteMessage {
            chat_id: 10,
            message_id: 4,
        },
        Effect::SetAlarm { at: 1000 },
        Effect::ClearAlarm,
    ];
    let mut data = RoomData::default();
    data.apply_effects(&effects);
    let outbox: Vec<_> = data
        .outbox
        .iter()
        .map(|entry| entry.outbound.clone())
        .collect();
    assert_eq!(outbox.len(), 4);
    assert_eq!(
        outbox[0],
        Outbound::SendMessage {
            chat_id: 10,
            text: "<b>Hello</b>".to_owned(),
            markup: Some(markup.clone()),
            disable_notification: false,
        }
    );
    assert_eq!(
        outbox[1],
        Outbound::SendMessage {
            chat_id: 11,
            text: "quiet".to_owned(),
            markup: None,
            disable_notification: true,
        }
    );
    assert_eq!(data.game_alarm, None);

    let request = build_send_message(10, "<b>Hello</b>", Some(&markup), false);
    let value = serde_json::to_value(&request).unwrap();
    assert_eq!(value["parse_mode"], "HTML");
    assert_eq!(
        value["reply_markup"],
        serde_json::to_value(&markup).unwrap()
    );
    assert!(value.get("disable_notification").is_none());

    let quiet = build_send_message(10, "quiet", None, true);
    let value = serde_json::to_value(&quiet).unwrap();
    assert_eq!(value["disable_notification"], true);
    assert!(value.get("reply_markup").is_none());

    let callback = AnswerCallbackQueryRequest::new("cb")
        .text("ok")
        .show_alert(true);
    let value = serde_json::to_value(callback).unwrap();
    assert_eq!(value["show_alert"], true);
}

#[test]
fn alarm_is_earliest_of_game_and_outbox_deadlines() {
    let mut data = RoomData {
        game_alarm: Some(500),
        ..RoomData::default()
    };
    assert_eq!(data.next_alarm_at(100), Some(500));

    data.enqueue(Outbound::DeleteMessage {
        chat_id: 1,
        message_id: 2,
    });
    assert!(data.outbox_ready(100));
    assert_eq!(data.next_alarm_at(100), Some(100));

    data.defer_outbox(100);
    assert_eq!(data.outbox_retry_at, Some(101));
    assert!(!data.outbox_ready(100));
    assert_eq!(data.next_alarm_at(100), Some(101));

    data.game_alarm = Some(50);
    assert_eq!(data.next_alarm_at(100), Some(50));

    data.mark_outbox_sent();
    assert!(data.outbox.is_empty());
    assert_eq!(data.next_alarm_at(100), Some(50));

    data.game_alarm = None;
    assert_eq!(data.next_alarm_at(100), None);
}

#[test]
fn failed_outbox_entries_back_off_and_permanent_errors_drop() {
    let mut data = RoomData::default();
    data.enqueue(Outbound::DeleteMessage {
        chat_id: 1,
        message_id: 1,
    });
    data.mark_outbox_failure(100, None);
    assert_eq!(data.outbox_retry_at, Some(101));
    assert_eq!(data.outbox[0].attempts, 1);
    data.mark_outbox_failure(100, None);
    assert_eq!(data.outbox_retry_at, Some(102));
    assert_eq!(data.outbox[0].attempts, 2);
    data.mark_outbox_failure(100, Some(30));
    assert_eq!(data.outbox_retry_at, Some(130));

    data.defer_outbox(200);
    assert_eq!(data.outbox_retry_at, Some(201));
    data.drop_failed_outbox_item();
    assert!(data.outbox.is_empty());
    assert_eq!(data.outbox_retry_at, None);

    let api_error = |code: i64, retry_after: Option<i64>| {
        telegram::TelegramError::Api(telegram::TelegramApiError {
            code,
            description: "error".to_owned(),
            retry_after,
        })
    };
    assert_eq!(
        failure_disposition(&api_error(429, Some(9))),
        FailureDisposition::Retry {
            retry_after: Some(9)
        }
    );
    assert_eq!(
        failure_disposition(&api_error(502, None)),
        FailureDisposition::Retry { retry_after: None }
    );
    assert_eq!(
        failure_disposition(&api_error(400, None)),
        FailureDisposition::Drop
    );
    assert_eq!(
        failure_disposition(&telegram::TelegramError::Transport("offline".to_owned())),
        FailureDisposition::Retry { retry_after: None }
    );
}

#[test]
fn drain_outbox_respects_budget_backoff_and_retry_after() {
    let mut data = RoomData::default();
    for message_id in 1..=3 {
        data.enqueue(Outbound::DeleteMessage {
            chat_id: 10,
            message_id,
        });
    }
    let rate_limit = TelegramError::Api(TelegramApiError {
        code: 429,
        description: "Too Many Requests".to_owned(),
        retry_after: Some(5),
    });
    let client = FakeTelegram::new([rate_limit]);

    assert_eq!(block_on(drain_outbox(&client, &mut data, 100, 5)), 1);
    assert_eq!(data.outbox.len(), 3);
    assert_eq!(data.outbox.front().unwrap().attempts, 1);
    assert_eq!(data.outbox_retry_at, Some(105));
    assert_eq!(data.next_alarm_at(100), Some(105));
    assert_eq!(*client.calls.borrow(), vec!["deleteMessage"]);

    // Still backing off: no API calls.
    assert_eq!(block_on(drain_outbox(&client, &mut data, 100, 5)), 0);
    assert_eq!(client.calls.borrow().len(), 1);

    // Budget of two drains two entries and defers the last one by one second.
    assert_eq!(block_on(drain_outbox(&client, &mut data, 105, 2)), 2);
    assert_eq!(data.outbox.len(), 1);
    assert_eq!(data.outbox_retry_at, Some(106));
    assert_eq!(data.next_alarm_at(105), Some(106));
    assert_eq!(client.calls.borrow().len(), 3);

    assert_eq!(block_on(drain_outbox(&client, &mut data, 106, 2)), 1);
    assert!(data.outbox.is_empty());
    assert_eq!(data.next_alarm_at(106), None);
    assert_eq!(client.calls.borrow().len(), 4);
}

#[test]
fn drain_outbox_drops_permanent_errors_and_continues() {
    let mut data = RoomData::default();
    for message_id in 1..=2 {
        data.enqueue(Outbound::DeleteMessage {
            chat_id: 10,
            message_id,
        });
    }
    let blocked = TelegramError::Api(TelegramApiError {
        code: 403,
        description: "Forbidden: bot was blocked by the user".to_owned(),
        retry_after: None,
    });
    let client = FakeTelegram::new([blocked]);

    assert_eq!(block_on(drain_outbox(&client, &mut data, 100, 5)), 2);
    assert!(data.outbox.is_empty());
    assert_eq!(data.outbox_retry_at, None);
    assert_eq!(data.outbox_failures, 0);
    assert_eq!(client.calls.borrow().len(), 2);
}

#[test]
fn reconcile_game_alarm_follows_game_deadline() {
    let mut data = RoomData {
        game_alarm: Some(10),
        ..RoomData::default()
    };
    data.reconcile_game_alarm();
    assert_eq!(data.game_alarm, None);

    let mut game = Game::new(
        "game-2".to_owned(),
        10,
        "Friends".to_owned(),
        GameMode::Normal,
        GameConfig::defaults(),
        GameRng::new(7),
        1_700_000_000,
    );
    game.deadline = Some(1_700_000_180);
    data.game = Some(game.clone());
    data.reconcile_game_alarm();
    assert_eq!(data.game_alarm, Some(1_700_000_180));

    game.deadline = None;
    data.game = Some(game);
    data.reconcile_game_alarm();
    assert_eq!(data.game_alarm, None);
}

#[test]
fn room_data_roundtrips_as_json() {
    let config = GameConfig::defaults();
    let game = Game::new(
        "game-1".to_owned(),
        10,
        "Friends".to_owned(),
        GameMode::Normal,
        config,
        GameRng::new(42),
        1_700_000_000,
    );
    let mut data = RoomData {
        game: Some(game),
        game_alarm: Some(1_700_000_180),
        last_update_id: Some(99),
        ..RoomData::default()
    };
    data.enqueue(Outbound::SendMessage {
        chat_id: 10,
        text: "hello".to_owned(),
        markup: Some(
            InlineKeyboardMarkup::new()
                .row(vec![InlineKeyboardButton::callback("Join", "join|game-1")]),
        ),
        disable_notification: false,
    });
    data.outbox_retry_at = Some(1_700_000_001);

    let encoded = serde_json::to_string(&data).unwrap();
    let decoded: RoomData = serde_json::from_str(&encoded).unwrap();
    assert_eq!(decoded.game.as_ref().unwrap().id, "game-1");
    assert_eq!(decoded.game_alarm, Some(1_700_000_180));
    assert_eq!(decoded.last_update_id, Some(99));
    assert_eq!(decoded.outbox.len(), 1);
    assert_eq!(decoded.outbox_retry_at, Some(1_700_000_001));
}

#[test]
fn private_menu_callbacks_route_to_embedded_group_and_check_group_admin() {
    let vote_update = parse_update(json!({
        "update_id": 50,
        "callback_query": {
            "id": "cb-vote",
            "from": {"id": 5, "first_name": "Bob"},
            "message": {
                "message_id": 77,
                "chat": {"id": 5, "type": "private", "first_name": "Bob"},
                "text": "Choose"
            },
            "data": "vote|-900|game-1|1|2"
        }
    }));
    assert_eq!(requires_admin(&vote_update), None);
    let event = chat_event_from_update(vote_update, false).unwrap();
    assert_eq!(event.chat_id(), -900);
    match &event {
        ChatEvent::Callback {
            chat_id,
            message_chat_id,
            message_id,
            is_admin,
            data,
            ..
        } => {
            assert_eq!(*chat_id, -900);
            assert_eq!(*message_chat_id, 5);
            assert_eq!(*message_id, 77);
            assert!(!*is_admin);
            assert_eq!(data, "vote|-900|game-1|1|2");
        }
        _ => panic!("expected callback"),
    }
    match event.into_engine_event() {
        engine::Event::Callback(callback) => {
            assert_eq!(callback.chat_id, 5);
            assert_eq!(callback.message_id, 77);
            assert_eq!(callback.data, "vote|-900|game-1|1|2");
        }
        _ => panic!("expected engine callback"),
    }

    let config_update = parse_update(json!({
        "update_id": 51,
        "callback_query": {
            "id": "cb-config",
            "from": {"id": 7, "first_name": "Admin"},
            "message": {
                "message_id": 88,
                "chat": {"id": 7, "type": "private", "first_name": "Admin"},
                "text": "Config"
            },
            "data": "setmaxplayer|-900|10"
        }
    }));
    assert_eq!(requires_admin(&config_update), Some((-900, 7)));
    let event = chat_event_from_update(config_update, true).unwrap();
    assert_eq!(event.chat_id(), -900);
    match &event {
        ChatEvent::Callback {
            message_chat_id,
            message_id,
            is_admin,
            ..
        } => {
            assert_eq!(*message_chat_id, 7);
            assert_eq!(*message_id, 88);
            assert!(*is_admin);
        }
        _ => panic!("expected callback"),
    }

    let config_command = parse_update(json!({
        "update_id": 52,
        "message": {
            "message_id": 89,
            "from": {"id": 7, "first_name": "Admin"},
            "chat": {"id": -900, "type": "supergroup", "title": "Friends"},
            "text": "/config"
        }
    }));
    assert_eq!(requires_admin(&config_command), Some((-900, 7)));
}

#[test]
fn language_asset_paths_are_url_encoded() {
    assert_eq!(language_asset_path("English"), "/English.xml");
    assert_eq!(
        language_asset_path("Bahasa Indo(Amnesia)"),
        "/Bahasa%20Indo%28Amnesia%29.xml"
    );
    assert_eq!(
        language_asset_path("Cantonese - CU"),
        "/Cantonese%20-%20CU.xml"
    );
    assert_eq!(
        language_asset_path("廣東話"),
        "/%E5%BB%A3%E6%9D%B1%E8%A9%B1.xml"
    );
    assert_eq!(
        language_asset_path("Persian Normal"),
        "/Persian%20Normal.xml"
    );
    assert_eq!(language_asset_path("persian NSFW"), "/persian%20NSFW.xml");
}

#[test]
fn room_data_persists_config_and_applies_it_to_new_games() {
    let engine = engine::Engine::embedded_english();
    let mut data = RoomData::default();

    let config_event = ChatEvent::Callback {
        update_id: 1,
        chat_id: -900,
        message_chat_id: 7,
        message_id: 88,
        user_id: 7,
        user_name: "Admin".to_owned(),
        username: Some("admin".to_owned()),
        callback_id: "cb-config".to_owned(),
        data: "setmaxplayer|-900|10".to_owned(),
        is_admin: true,
    };
    assert!(data.process_chat_event(&engine, config_event, 1_700_000_000));
    assert_eq!(data.settings.max_players, 10);

    let language_index = lang::builtin_language_index("FrenchAmnesia").unwrap();
    let language_event = ChatEvent::Callback {
        update_id: 2,
        chat_id: -900,
        message_chat_id: 7,
        message_id: 88,
        user_id: 7,
        user_name: "Admin".to_owned(),
        username: Some("admin".to_owned()),
        callback_id: "cb-lang".to_owned(),
        data: format!("setlang|-900|file|{language_index}"),
        is_admin: true,
    };
    assert!(data.process_chat_event(&engine, language_event, 1_700_000_001));
    assert_eq!(data.settings.language, "FrenchAmnesia");

    let encoded = serde_json::to_string(&data).unwrap();
    let mut restored: RoomData = serde_json::from_str(&encoded).unwrap();
    assert_eq!(restored.settings.max_players, 10);
    assert_eq!(restored.settings.language, "FrenchAmnesia");

    let start_event = ChatEvent::Message {
        update_id: 3,
        chat_id: -900,
        chat_title: "Friends".to_owned(),
        user_id: 7,
        user_name: "Admin".to_owned(),
        username: Some("admin".to_owned()),
        is_group: true,
        is_admin: true,
        text: "/startgame".to_owned(),
        media: None,
    };
    assert!(restored.process_chat_event(&engine, start_event, 1_700_000_010));
    let game = restored.game.as_ref().expect("game");
    assert_eq!(game.config.max_players, 10);
    assert_eq!(game.config.language, "FrenchAmnesia");
    assert_eq!(restored.settings.max_players, 10);
    assert_eq!(restored.settings.language, "FrenchAmnesia");
}

#[test]
fn language_callbacks_require_group_admin_check() {
    let lang_update = parse_update(json!({
        "update_id": 60,
        "callback_query": {
            "id": "cb-lang",
            "from": {"id": 7, "first_name": "Admin"},
            "message": {
                "message_id": 90,
                "chat": {"id": 7, "type": "private", "first_name": "Admin"},
                "text": "What Language?"
            },
            "data": "lang|-900"
        }
    }));
    assert_eq!(requires_admin(&lang_update), Some((-900, 7)));
    let event = chat_event_from_update(lang_update, true).unwrap();
    assert_eq!(event.chat_id(), -900);

    let setlang_update = parse_update(json!({
        "update_id": 61,
        "callback_query": {
            "id": "cb-setlang",
            "from": {"id": 7, "first_name": "Admin"},
            "message": {
                "message_id": 90,
                "chat": {"id": 7, "type": "private", "first_name": "Admin"},
                "text": "What Variant?"
            },
            "data": "setlang|-900|file|15"
        }
    }));
    assert_eq!(requires_admin(&setlang_update), Some((-900, 7)));
    let event = chat_event_from_update(setlang_update, true).unwrap();
    assert_eq!(event.chat_id(), -900);
}

#[test]
fn edit_message_effects_are_queued_and_executed() {
    let markup =
        InlineKeyboardMarkup::new().row(vec![InlineKeyboardButton::callback("Back", "back")]);
    let mut data = RoomData::default();
    data.apply_effects(&[
        Effect::edit(7, 50, "Thank you", None),
        Effect::edit(7, 50, "Menu", Some(markup.clone())),
    ]);
    assert_eq!(data.outbox.len(), 2);
    assert_eq!(
        data.outbox[0].outbound,
        Outbound::EditMessage {
            chat_id: 7,
            message_id: 50,
            text: "Thank you".to_owned(),
            markup: None,
        }
    );
    assert_eq!(
        data.outbox[1].outbound,
        Outbound::EditMessage {
            chat_id: 7,
            message_id: 50,
            text: "Menu".to_owned(),
            markup: Some(markup),
        }
    );

    let client = FakeTelegram::new([]);
    assert_eq!(block_on(drain_outbox(&client, &mut data, 100, 5)), 2);
    assert!(data.outbox.is_empty());
    assert_eq!(
        *client.calls.borrow(),
        vec!["editMessageText", "editMessageText"]
    );
}
