use engine::Engine;
use werewolf_worker::model::{ChatEvent, RoomData};

const NOW: i64 = 1_700_000_000;

fn message(update_id: i64, text: &str) -> ChatEvent {
    ChatEvent::Message {
        update_id,
        chat_id: -900,
        chat_title: "Friends".to_owned(),
        user_id: 7,
        user_name: "Ada".to_owned(),
        username: Some("ada".to_owned()),
        is_group: true,
        is_admin: true,
        text: text.to_owned(),
        media: None,
    }
}

#[test]
fn a_late_startgame_update_is_not_dropped_after_a_newer_update() {
    let engine = Engine::embedded_english();
    let mut room = RoomData::default();

    // Simulate webhook requests reaching the same Durable Object out of order.
    assert!(room.process_chat_event(&engine, message(702, "/unknown"), NOW));
    assert!(room.process_chat_event(&engine, message(701, "/startgame"), NOW + 1));

    assert!(room.game.is_some(), "the older /startgame update must run");
    assert_eq!(room.last_update_id, Some(702));

    // A Telegram retry for an already-applied update must not run twice.
    assert!(!room.process_chat_event(&engine, message(701, "/startgame"), NOW + 2));
}

#[test]
fn unseen_older_update_is_accepted_but_a_duplicate_is_not() {
    let engine = Engine::embedded_english();
    let mut room = RoomData::default();

    assert!(room.process_chat_event(&engine, message(900, "/unknown"), NOW));
    assert!(room.process_chat_event(&engine, message(898, "/unknown"), NOW + 1));
    assert!(room.process_chat_event(&engine, message(899, "/unknown"), NOW + 2));
    assert!(!room.process_chat_event(&engine, message(898, "/unknown"), NOW + 3));
}
