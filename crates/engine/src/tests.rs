use super::*;
use crate::config::GameConfig;
use crate::effect::{CallbackAction, Effect, join_callback_data, vote_callback_data};
use crate::phases;
use crate::rng::GameRng;
use crate::state::Game;
use domain::{GameMode, GameState, GameTime, QuestionType, Role, Team};
use lang::{builtin_base_names, builtin_language, builtin_language_index, builtin_variants};

const NOW: i64 = 1_700_000_000;

fn engine() -> Engine {
    Engine::embedded_english()
}

fn message(chat_id: i64, user_id: i64, name: &str, text: &str, admin: bool) -> Event {
    Event::Message(MessageEvent {
        chat_id,
        chat_title: "Test Group".to_owned(),
        user_id,
        user_name: name.to_owned(),
        username: Some(name.to_ascii_lowercase()),
        is_group: true,
        is_admin: admin,
        text: text.to_owned(),
        media: None,
    })
}

fn media_message(
    chat_id: i64,
    user_id: i64,
    name: &str,
    text: &str,
    admin: bool,
    media: crate::config::MediaAttachment,
) -> Event {
    Event::Message(MessageEvent {
        chat_id,
        chat_title: "Test Group".to_owned(),
        user_id,
        user_name: name.to_owned(),
        username: Some(name.to_ascii_lowercase()),
        is_group: true,
        is_admin: admin,
        text: text.to_owned(),
        media: Some(media),
    })
}

fn callback(chat_id: i64, user_id: i64, name: &str, data: &str) -> Event {
    Event::Callback(CallbackEvent {
        chat_id,
        message_id: 1,
        user_id,
        user_name: name.to_owned(),
        username: Some(name.to_ascii_lowercase()),
        callback_id: format!("cb-{user_id}"),
        data: data.to_owned(),
        is_admin: true,
    })
}

fn texts(effects: &[Effect]) -> Vec<String> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::SendMessage { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn send_targets(effects: &[Effect]) -> Vec<i64> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::SendMessage { chat_id, .. } => Some(*chat_id),
            _ => None,
        })
        .collect()
}

fn fire_timer(engine: &Engine, slot: &mut Option<Game>, now: i64) -> Vec<Effect> {
    let game = slot.as_ref().expect("game");
    let deadline = game.deadline.expect("deadline");
    let token = game.phase_token;
    let game_id = game.id.clone();
    engine.handle(
        slot,
        Event::Timer {
            game_id,
            deadline,
            token,
        },
        now,
    )
}

fn custom_game(roles: &[Role]) -> Game {
    let config = GameConfig::defaults();
    let mut game = Game::new(
        "test-game".to_owned(),
        10,
        "Test Group".to_owned(),
        GameMode::Normal,
        config,
        GameRng::new(42),
        NOW,
    );
    game.state = GameState::Running;
    game.time = GameTime::Night;
    game.day = 1;
    game.started_at = NOW;
    game.deadline = None;
    for (index, role) in roles.iter().enumerate() {
        let id = 300 + index as i64;
        game.add_player(id, format!("P{index}"), None);
        if let Some(player) = game.player_mut(id) {
            player.role = *role;
        }
    }
    game.possible_roles = roles.to_vec();
    game
}

#[test]
fn lobby_starts_game_and_cycles_through_phases() {
    let engine = engine();
    let mut slot = None;
    let effects = engine.handle(
        &mut slot,
        message(10, 100, "Admin", "/startgame", true),
        NOW,
    );
    let game_id = slot.as_ref().unwrap().id.clone();
    assert_eq!(slot.as_ref().unwrap().state, GameState::Joining);
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::SetAlarm { .. }))
    );
    assert!(matches!(
        effects.last(),
        Some(Effect::SetAlarm { at }) if *at == NOW + 180
    ));

    // Duplicate join is rejected.
    for index in 0..5 {
        let user_id = 200 + index;
        engine.handle(
            &mut slot,
            callback(
                10,
                user_id,
                &format!("Player{index}"),
                &join_callback_data(&game_id),
            ),
            NOW + 1,
        );
    }
    assert_eq!(slot.as_ref().unwrap().state, GameState::Joining);
    engine.handle(
        &mut slot,
        message(10, 100, "Admin", "/forcestart", true),
        NOW + 2,
    );
    assert_eq!(slot.as_ref().unwrap().state, GameState::Running);
    assert_eq!(slot.as_ref().unwrap().players.len(), 5);
    assert_eq!(slot.as_ref().unwrap().day, 1);
    assert_eq!(slot.as_ref().unwrap().time, GameTime::Night);
    assert!(slot.as_ref().unwrap().deadline.is_some());

    // Night -> Day.
    let night_deadline = slot.as_ref().unwrap().deadline.unwrap();
    let effects = fire_timer(&engine, &mut slot, night_deadline);
    assert!(!effects.is_empty());
    assert_eq!(slot.as_ref().unwrap().time, GameTime::Day);

    // Day -> Lynch.
    let day_deadline = slot.as_ref().unwrap().deadline.unwrap();
    let effects = fire_timer(&engine, &mut slot, day_deadline);
    assert!(!effects.is_empty());
    assert_eq!(slot.as_ref().unwrap().time, GameTime::Lynch);

    // Lynch -> Night of the next day, or game ends if roles are unbalanced.
    let lynch_deadline = slot.as_ref().unwrap().deadline.unwrap();
    let _ = fire_timer(&engine, &mut slot, lynch_deadline);
    let game = slot.as_ref().unwrap();
    if game.state == GameState::Running {
        assert_eq!(game.time, GameTime::Night);
        assert_eq!(game.day, 2);
    } else {
        assert_eq!(game.state, GameState::Dead);
        assert!(game.winner.is_some());
    }
}

#[test]
fn lobby_join_validation_flee_extend_and_force_start() {
    let engine = engine();
    let mut slot = None;
    engine.handle(
        &mut slot,
        message(11, 100, "Admin", "/startgame", true),
        NOW,
    );
    let game_id = slot.as_ref().unwrap().id.clone();

    // Bad name is rejected.
    let effects = engine.handle(
        &mut slot,
        callback(11, 201, "/skip", &join_callback_data(&game_id)),
        NOW + 1,
    );
    assert!(texts(&effects).iter().any(|text| !text.is_empty()));
    assert!(slot.as_ref().unwrap().players.is_empty());

    // Join with spaces trimmed.
    engine.handle(
        &mut slot,
        callback(11, 201, "  Alice  ", &join_callback_data(&game_id)),
        NOW + 2,
    );
    assert_eq!(slot.as_ref().unwrap().players[0].name, "Alice");
    let first_deadline = slot.as_ref().unwrap().deadline.unwrap();
    assert_eq!(first_deadline, NOW + 180 + 30);

    // Duplicate join does not add a second player.
    engine.handle(
        &mut slot,
        callback(11, 201, "Alice", &join_callback_data(&game_id)),
        NOW + 3,
    );
    assert_eq!(slot.as_ref().unwrap().players.len(), 1);

    // Extend requires extend permission for non-admins.
    let effects = engine.handle(
        &mut slot,
        message(11, 201, "Alice", "/extend 30", false),
        NOW + 4,
    );
    assert!(texts(&effects).iter().any(|text| !text.is_empty()));
    assert_eq!(slot.as_ref().unwrap().deadline, Some(first_deadline));

    // Admin extend works and clamps to max join window.
    let effects = engine.handle(
        &mut slot,
        message(11, 100, "Admin", "/extend 600", true),
        NOW + 5,
    );
    assert!(!effects.is_empty());
    assert_eq!(
        slot.as_ref().unwrap().deadline,
        Some(NOW + 180 + 30 + slot.as_ref().unwrap().config.max_extend_seconds)
    );

    // Flee removes a joining player.
    let effects = engine.handle(
        &mut slot,
        message(11, 201, "Alice", "/flee", false),
        NOW + 6,
    );
    assert!(!effects.is_empty());
    assert!(slot.as_ref().unwrap().players.is_empty());

    // Forcestart with too few players ends the lobby.
    let effects = engine.handle(
        &mut slot,
        message(11, 100, "Admin", "/forcestart", true),
        NOW + 7,
    );
    assert!(!effects.is_empty());
    assert_eq!(slot.as_ref().unwrap().state, GameState::Dead);

    // Non-admin cannot force start.
    let mut slot = None;
    engine.handle(
        &mut slot,
        message(12, 100, "Admin", "/startgame", true),
        NOW,
    );
    let game_id = slot.as_ref().unwrap().id.clone();
    for index in 0..5 {
        engine.handle(
            &mut slot,
            callback(
                12,
                200 + index,
                &format!("P{index}"),
                &join_callback_data(&game_id),
            ),
            NOW + index,
        );
    }
    // Game started at five, so create a new lobby for the admin check.
    let mut slot = None;
    engine.handle(
        &mut slot,
        message(13, 100, "Admin", "/startgame", true),
        NOW,
    );
    let effects = engine.handle(
        &mut slot,
        message(13, 201, "Bob", "/forcestart", false),
        NOW + 1,
    );
    assert!(texts(&effects).iter().any(|text| !text.is_empty()));
    assert_eq!(slot.as_ref().unwrap().state, GameState::Joining);
}

#[test]
fn stale_timer_is_ignored() {
    let engine = engine();
    let mut slot = None;
    engine.handle(
        &mut slot,
        message(20, 100, "Admin", "/startgame", true),
        NOW,
    );
    let game = slot.as_ref().unwrap();
    let event = Event::Timer {
        game_id: game.id.clone(),
        deadline: game.deadline.unwrap(),
        token: game.phase_token + 99,
    };
    let effects = engine.handle(&mut slot, event, NOW + 1);
    assert!(effects.is_empty());
    assert_eq!(slot.as_ref().unwrap().state, GameState::Joining);
}

#[test]
fn night_role_actions_and_auto_advance() {
    let engine = engine();
    let mut game = custom_game(&[
        Role::Wolf,
        Role::Seer,
        Role::Villager,
        Role::Villager,
        Role::Villager,
    ]);
    let wolf_id = 300;
    let seer_id = 301;
    let victim_id = 302;
    let mut effects = Vec::new();
    phases::start_night(&engine, &mut game, NOW, &mut effects);
    assert_eq!(game.time, GameTime::Night);
    assert_eq!(
        game.player(wolf_id).unwrap().current_question,
        Some(QuestionType::Kill)
    );
    assert_eq!(
        game.player(seer_id).unwrap().current_question,
        Some(QuestionType::See)
    );
    assert_eq!(game.player(victim_id).unwrap().current_question, None);

    let mut slot = Some(game);
    let wolf_vote = vote_callback_data(
        10,
        "test-game",
        QuestionType::Kill,
        VoteChoice::Player(victim_id),
    );
    let effects = engine.handle(
        &mut slot,
        callback(wolf_id, wolf_id, "P0", &wolf_vote),
        NOW + 1,
    );
    assert!(!effects.is_empty());
    assert_eq!(slot.as_ref().unwrap().time, GameTime::Night);
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::AnswerCallback { text: None, .. }))
    );
    assert!(effects.iter().any(|effect| matches!(
        effect,
        Effect::EditMessage {
            chat_id,
            message_id: 1,
            text,
            markup: None,
        } if *chat_id == wolf_id && text == "Choice accepted. - P2"
    )));

    let seer_vote = vote_callback_data(
        10,
        "test-game",
        QuestionType::See,
        VoteChoice::Player(wolf_id),
    );
    let effects = engine.handle(
        &mut slot,
        callback(seer_id, seer_id, "P1", &seer_vote),
        NOW + 2,
    );
    assert!(effects.iter().any(|effect| matches!(
        effect,
        Effect::EditMessage {
            chat_id,
            message_id: 1,
            text,
            markup: None,
        } if *chat_id == seer_id && text == "Choice accepted. - P0"
    )));
    assert!(!effects.is_empty());
    let game = slot.as_ref().unwrap();
    assert_eq!(game.time, GameTime::Day);
    assert!(game.player(victim_id).unwrap().is_dead);
    assert!(game.player(wolf_id).unwrap().is_alive());
}

#[test]
fn lynch_vote_kills_target_and_double_vote_works() {
    let engine = engine();
    let mut game = custom_game(&[
        Role::Villager,
        Role::Villager,
        Role::Villager,
        Role::Villager,
        Role::Wolf,
    ]);
    game.time = GameTime::Day;
    game.deadline = Some(NOW + 1);
    let mut effects = Vec::new();
    phases::enter_lynch(&engine, &mut game, NOW, &mut effects);
    assert_eq!(game.time, GameTime::Lynch);
    let target_id = 301;
    let mut slot = Some(game);
    for voter in [300, 302, 303, 304] {
        let data = vote_callback_data(
            10,
            "test-game",
            QuestionType::Lynch,
            VoteChoice::Player(target_id),
        );
        let effects = engine.handle(&mut slot, callback(10, voter, "Voter", &data), NOW + voter);
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::AnswerCallback { .. })),
            "callback should be acknowledged"
        );
    }
    let skip = vote_callback_data(10, "test-game", QuestionType::Lynch, VoteChoice::Skip);
    let effects = engine.handle(
        &mut slot,
        callback(target_id, target_id, "Target", &skip),
        NOW + 1,
    );
    assert!(effects.iter().any(|effect| matches!(
        effect,
        Effect::EditMessage {
            chat_id,
            message_id: 1,
            text,
            markup: None,
        } if *chat_id == target_id && text == "Choice accepted. - Skip"
    )));
    // All five alive players have voted; the lynch resolves immediately.
    let game = slot.as_ref().unwrap();
    assert_eq!(game.time, GameTime::Night);
    assert!(game.player(target_id).unwrap().is_dead);
}

#[test]
fn special_day_actions_update_game_flags() {
    let engine = engine();
    let mut game = custom_game(&[
        Role::Mayor,
        Role::Pacifist,
        Role::Blacksmith,
        Role::Sandman,
        Role::Troublemaker,
    ]);
    game.time = GameTime::Day;
    game.day = 1;
    let mut effects = Vec::new();
    phases::start_day(&engine, &mut game, NOW, &mut effects);
    assert_eq!(
        game.player(300).unwrap().current_question,
        Some(QuestionType::Mayor)
    );
    assert_eq!(
        game.player(301).unwrap().current_question,
        Some(QuestionType::Pacifist)
    );
    let mut slot = Some(game);

    let reveal = vote_callback_data(10, "test-game", QuestionType::Mayor, VoteChoice::Reveal);
    let effects = engine.handle(&mut slot, callback(10, 300, "P0", &reveal), NOW + 1);
    assert!(!effects.is_empty());
    assert!(slot.as_ref().unwrap().player(300).unwrap().has_used_ability);

    let peace = vote_callback_data(10, "test-game", QuestionType::Pacifist, VoteChoice::Peace);
    engine.handle(&mut slot, callback(10, 301, "P1", &peace), NOW + 2);
    assert!(slot.as_ref().unwrap().pacifist_skip);

    let spread = vote_callback_data(10, "test-game", QuestionType::SpreadSilver, VoteChoice::Yes);
    engine.handle(&mut slot, callback(10, 302, "P2", &spread), NOW + 3);
    assert!(slot.as_ref().unwrap().silver_spread);

    let sleep = vote_callback_data(10, "test-game", QuestionType::Sandman, VoteChoice::Yes);
    engine.handle(&mut slot, callback(10, 303, "P3", &sleep), NOW + 4);
    assert!(slot.as_ref().unwrap().sandman_sleep);

    let trouble = vote_callback_data(10, "test-game", QuestionType::Trouble, VoteChoice::Yes);
    engine.handle(&mut slot, callback(10, 304, "P4", &trouble), NOW + 5);
    assert!(slot.as_ref().unwrap().double_lynch);
    assert!(!slot.as_ref().unwrap().pacifist_skip);
}

#[test]
fn win_condition_and_serialization_roundtrip() {
    let engine = engine();
    let mut game = custom_game(&[Role::Wolf, Role::Villager]);
    let json = serde_json::to_string(&game).expect("serialize");
    let restored: Game = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(game, restored);

    let mut effects = Vec::new();
    let ended = crate::win::check_for_game_end(&engine, &mut game, false, NOW + 5, &mut effects);
    assert!(ended);
    assert_eq!(game.state, GameState::Dead);
    assert_eq!(game.winner, Some(Team::Wolf));
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::ClearAlarm))
    );
    assert!(!texts(&effects).is_empty());
}

#[test]
fn freezing_guardian_angel_disables_protection() {
    let engine = engine();
    let mut game = custom_game(&[
        Role::SnowWolf,
        Role::GuardianAngel,
        Role::Wolf,
        Role::Villager,
        Role::Villager,
        Role::Villager,
    ]);
    let snow = 300;
    let ga = 301;
    let wolf = 302;
    let victim = 303;
    game.player_mut(snow).unwrap().choice = ga;
    game.player_mut(ga).unwrap().choice = victim;
    game.player_mut(wolf).unwrap().choice = victim;
    let mut effects = Vec::new();
    crate::night::resolve_night(&engine, &mut game, NOW + 1, &mut effects);
    assert!(game.player(ga).unwrap().frozen);
    assert!(
        game.player(victim).unwrap().is_dead,
        "frozen Guardian Angel must not block the wolf kill"
    );
}

#[test]
fn revealed_mayor_vote_counts_twice() {
    let engine = engine();
    let mut game = custom_game(&[
        Role::Mayor,
        Role::Villager,
        Role::Villager,
        Role::Villager,
        Role::Villager,
        Role::Villager,
        Role::Wolf,
    ]);
    game.player_mut(300).unwrap().has_used_ability = true;
    game.time = GameTime::Day;
    game.deadline = Some(NOW + 1);
    let mut effects = Vec::new();
    phases::enter_lynch(&engine, &mut game, NOW, &mut effects);
    let mut slot = Some(game);
    let votes = [
        (300, 305),
        (304, 305),
        (301, 303),
        (302, 303),
        (303, -1),
        (305, -1),
        (306, -1),
    ];
    for (index, (voter, choice)) in votes.into_iter().enumerate() {
        let data = vote_callback_data(
            10,
            "test-game",
            QuestionType::Lynch,
            VoteChoice::from_id(choice),
        );
        engine.handle(
            &mut slot,
            callback(10, voter, "Voter", &data),
            NOW + index as i64 + 1,
        );
    }
    let game = slot.as_ref().unwrap();
    assert_eq!(game.state, GameState::Running);
    assert!(
        game.player(305).unwrap().is_dead,
        "mayor's vote breaks the tie"
    );
    assert!(game.player(303).unwrap().is_alive());
}

#[test]
fn callback_parsing_and_invalid_votes() {
    assert_eq!(
        effect::parse_callback_data("join|abc"),
        Some(CallbackAction::Join {
            game_id: "abc".to_owned()
        })
    );
    assert!(effect::parse_callback_data("vote|10|abc|999|-1").is_none());
    assert!(effect::parse_callback_data("join|").is_none());
    assert!(effect::parse_callback_data("other|abc").is_none());

    let data = vote_callback_data(10, "abc", QuestionType::Lynch, VoteChoice::Skip);
    assert_eq!(
        effect::parse_callback_data(&data),
        Some(CallbackAction::Vote {
            chat_id: 10,
            game_id: "abc".to_owned(),
            qtype: QuestionType::Lynch,
            choice: VoteChoice::Skip,
        })
    );
    let _ = send_targets;
}

fn callback_with(chat_id: i64, message_id: i32, user_id: i64, is_admin: bool, data: &str) -> Event {
    Event::Callback(CallbackEvent {
        chat_id,
        message_id,
        user_id,
        user_name: "Admin".to_owned(),
        username: Some("admin".to_owned()),
        callback_id: format!("cb-{user_id}"),
        data: data.to_owned(),
        is_admin,
    })
}

fn button_data(effect: &Effect) -> Vec<String> {
    let markup = match effect {
        Effect::SendMessage { markup, .. } | Effect::EditMessage { markup, .. } => markup.as_ref(),
        _ => None,
    };
    markup
        .map(|markup| {
            markup
                .inline_keyboard
                .iter()
                .flatten()
                .filter_map(|button| button.callback_data.clone())
                .collect()
        })
        .unwrap_or_default()
}

use crate::config::GroupSettings;
use crate::config::{GroupMode, ShowRolesEnd};
use domain::{GroupConfig, RoleSet};

#[test]
fn config_command_is_group_admin_only_and_opens_private_menu() {
    let engine = engine();
    let mut settings = GroupSettings::default();
    let mut slot = None;

    let private = engine.handle_with_settings(
        &mut slot,
        &mut settings,
        Event::Message(MessageEvent {
            chat_id: 7,
            chat_title: "Admin".to_owned(),
            user_id: 7,
            user_name: "Admin".to_owned(),
            username: Some("admin".to_owned()),
            is_group: false,
            is_admin: false,
            text: "/config".to_owned(),
            media: None,
        }),
        NOW,
    );
    assert_eq!(
        texts(&private),
        vec!["You must start a game from within a group chat!"]
    );

    let denied = engine.handle_with_settings(
        &mut slot,
        &mut settings,
        message(-100, 8, "Player", "/config", false),
        NOW,
    );
    assert_eq!(
        texts(&denied),
        vec!["Only a group admin can run this command."]
    );
    assert_eq!(send_targets(&denied), vec![-100]);

    let effects = engine.handle_with_settings(
        &mut slot,
        &mut settings,
        message(-100, 7, "Admin", "/config", true),
        NOW,
    );
    assert_eq!(send_targets(&effects), vec![7]);
    assert_eq!(texts(&effects), vec!["What would you like to do?"]);
    let data: Vec<String> = button_data(&effects[0])
        .into_iter()
        .map(|value| value.to_ascii_lowercase())
        .collect();
    assert!(data.contains(&"timers|-100".to_owned()));
    assert!(data.contains(&"roleconfig|-100".to_owned()));
    assert!(data.contains(&"mechanics|-100".to_owned()));
    assert!(data.contains(&"groupsettings|-100".to_owned()));
    assert!(data.contains(&"done".to_owned()));
}

#[test]
fn config_callbacks_mutate_settings_and_new_games_use_them() {
    let engine = engine();
    let mut settings = GroupSettings::default();
    let mut slot = None;
    let group = -100;

    let prompt = engine.handle_with_settings(
        &mut slot,
        &mut settings,
        callback_with(7, 50, 7, true, &format!("maxplayer|{group}")),
        NOW,
    );
    assert_eq!(prompt.len(), 2);
    assert!(matches!(prompt[0], Effect::AnswerCallback { .. }));
    let data = button_data(&prompt[1]);
    assert!(data.contains(&format!("setmaxplayer|{group}|35")));
    assert!(data.contains(&format!("setmaxplayer|{group}|cancel")));

    let denied = engine.handle_with_settings(
        &mut slot,
        &mut settings,
        callback_with(7, 50, 8, false, &format!("setmaxplayer|{group}|10")),
        NOW,
    );
    assert!(matches!(
        denied.as_slice(),
        [Effect::AnswerCallback { alert: true, .. }]
    ));
    assert_eq!(settings.max_players, 35);

    let effects = engine.handle_with_settings(
        &mut slot,
        &mut settings,
        callback_with(7, 50, 7, true, &format!("setmaxplayer|{group}|10")),
        NOW,
    );
    assert_eq!(settings.max_players, 10);
    assert!(matches!(
        effects.get(1),
        Some(Effect::EditMessage {
            chat_id: 7,
            message_id: 50,
            ..
        })
    ));
    assert!(button_data(&effects[1]).contains(&format!("maxplayer|{group}")));

    engine.handle_with_settings(
        &mut slot,
        &mut settings,
        callback_with(7, 50, 7, true, &format!("setmode|{group}|Chaos")),
        NOW,
    );
    assert_eq!(settings.group_mode, GroupMode::Chaos);

    let day = engine.handle_with_settings(
        &mut slot,
        &mut settings,
        callback_with(7, 50, 7, true, &format!("setday|{group}|30")),
        NOW,
    );
    assert_eq!(settings.day_seconds, 30);
    assert!(
        day.iter().any(|effect| matches!(
            effect,
            Effect::AnswerCallback { text: Some(text), .. } if text == "Base day time set to 90 seconds"
        )),
        "{day:?}"
    );

    let flee_prompt = engine.handle_with_settings(
        &mut slot,
        &mut settings,
        callback_with(7, 50, 7, true, &format!("flee|{group}")),
        NOW,
    );
    assert!(button_data(&flee_prompt[1]).contains(&format!("setflee|{group}|true")));
    assert!(button_data(&flee_prompt[1]).contains(&format!("setflee|{group}|false")));

    engine.handle_with_settings(
        &mut slot,
        &mut settings,
        callback_with(7, 50, 7, true, &format!("setflee|{group}|false")),
        NOW,
    );
    assert!(!settings.group().contains(GroupConfig::ALLOW_FLEE));

    engine.handle_with_settings(
        &mut slot,
        &mut settings,
        callback_with(7, 50, 7, true, &format!("setendroles|{group}|Living")),
        NOW,
    );
    assert_eq!(settings.show_roles_end, ShowRolesEnd::Living);

    let start = engine.handle_with_settings(
        &mut slot,
        &mut settings,
        message(group, 7, "Admin", "/startgame", true),
        NOW,
    );
    let game = slot.as_ref().expect("game");
    assert_eq!(game.mode, GameMode::Chaos);
    assert_eq!(game.config.max_players, 10);
    assert_eq!(game.config.day_seconds, 30);
    assert_eq!(game.config.show_roles_end, ShowRolesEnd::Living);
    assert!(!game.config.allow_flee());
    assert!(matches!(
        start.last(),
        Some(Effect::SetAlarm { at }) if *at == NOW + 180
    ));
}

#[test]
fn config_role_callbacks_toggle_and_validate() {
    let engine = engine();
    let mut settings = GroupSettings::default();
    let mut slot = None;
    let group = -100;

    let toggle = engine.handle_with_settings(
        &mut slot,
        &mut settings,
        callback_with(
            7,
            60,
            7,
            true,
            &format!("togglerole|{group}|{}", Role::Drunk.bit()),
        ),
        NOW,
    );
    let roles = settings.role_set();
    assert!(roles.contains(Role::Drunk));
    assert!(!roles.has_valid_flag());
    assert!(matches!(
        toggle.first(),
        Some(Effect::AnswerCallback { .. })
    ));
    assert!(matches!(toggle.get(1), Some(Effect::EditMessage { .. })));

    engine.handle_with_settings(
        &mut slot,
        &mut settings,
        callback_with(7, 60, 7, true, &format!("togglerole|{group}|enableall")),
        NOW,
    );
    assert_eq!(settings.role_flags, RoleSet::VALID.to_db());

    let valid = engine.handle_with_settings(
        &mut slot,
        &mut settings,
        callback_with(7, 60, 7, true, &format!("validateroles|{group}")),
        NOW,
    );
    assert!(settings.role_set().has_valid_flag());
    assert!(valid.iter().any(|effect| matches!(
        effect,
        Effect::AnswerCallback {
            text: Some(text),
            alert: true,
            ..
        } if text.contains("role configuration is valid")
    )));
    assert!(matches!(valid.get(1), Some(Effect::EditMessage { .. })));

    engine.handle_with_settings(
        &mut slot,
        &mut settings,
        callback_with(7, 60, 7, true, &format!("togglerole|{group}|disableall")),
        NOW,
    );
    let roles = settings.role_set();
    assert!(!roles.has_valid_flag());
    for role in Role::ALL
        .into_iter()
        .filter(|role| role.info().can_be_disabled)
    {
        assert!(roles.contains(role), "{role:?} should be disabled");
    }

    let invalid = engine.handle_with_settings(
        &mut slot,
        &mut settings,
        callback_with(7, 60, 7, true, &format!("validateroles|{group}")),
        NOW,
    );
    assert!(!settings.role_set().has_valid_flag());
    assert!(invalid.iter().any(|effect| matches!(
        effect,
        Effect::AnswerCallback {
            text: Some(text),
            alert: true,
            ..
        } if text.contains("role configuration is invalid")
    )));
}

fn edit_text(effect: &Effect) -> Option<&str> {
    match effect {
        Effect::EditMessage { text, .. } => Some(text),
        _ => None,
    }
}

#[test]
fn config_language_menu_selects_variants_and_snapshots_language() {
    let engine = engine();
    let mut settings = GroupSettings::default();
    let mut slot = None;
    let group = -100;

    let submenu = engine.handle_with_settings(
        &mut slot,
        &mut settings,
        callback_with(7, 70, 7, true, &format!("groupsettings|{group}")),
        NOW,
    );
    assert!(
        button_data(&submenu[1]).contains(&format!("lang|{group}")),
        "{:?}",
        submenu
    );

    let prompt = engine.handle_with_settings(
        &mut slot,
        &mut settings,
        callback_with(7, 70, 7, true, &format!("lang|{group}")),
        NOW,
    );
    assert_eq!(
        prompt.get(1).and_then(edit_text),
        Some("What Language?\nCurrent: English")
    );
    let buttons = button_data(&prompt[1]);
    assert_eq!(buttons.len(), builtin_base_names().len());
    assert!(buttons.contains(&format!("setlang|{group}|base|0")));

    let base_index = builtin_base_names()
        .iter()
        .position(|base| *base == "Français")
        .expect("French base");
    let variant_prompt = engine.handle_with_settings(
        &mut slot,
        &mut settings,
        callback_with(
            7,
            70,
            7,
            true,
            &format!("setlang|{group}|base|{base_index}"),
        ),
        NOW,
    );
    assert_eq!(
        variant_prompt.get(1).and_then(edit_text),
        Some("What Variant?\nCurrent: Normal")
    );
    let variant_buttons = button_data(&variant_prompt[1]);
    assert_eq!(variant_buttons.len(), builtin_variants("Français").len());
    let amnesia_index = builtin_language_index("FrenchAmnesia").expect("FrenchAmnesia");
    assert!(variant_buttons.contains(&format!("setlang|{group}|file|{amnesia_index}")));

    let denied = engine.handle_with_settings(
        &mut slot,
        &mut settings,
        callback_with(
            7,
            70,
            8,
            false,
            &format!("setlang|{group}|file|{amnesia_index}"),
        ),
        NOW,
    );
    assert!(matches!(
        denied.as_slice(),
        [Effect::AnswerCallback { alert: true, .. }]
    ));
    assert_eq!(settings.language, "English");

    settings.set_flag(GroupConfig::RANDOM_LANG_VARIANT, true);
    let selected = engine.handle_with_settings(
        &mut slot,
        &mut settings,
        callback_with(
            7,
            70,
            7,
            true,
            &format!("setlang|{group}|file|{amnesia_index}"),
        ),
        NOW,
    );
    assert_eq!(settings.language, "FrenchAmnesia");
    assert!(!settings.group().contains(GroupConfig::RANDOM_LANG_VARIANT));
    assert!(selected.iter().any(|effect| matches!(
        effect,
        Effect::AnswerCallback { text: Some(text), .. }
            if text == "Language set to Français: Amnesia Mode"
    )));
    assert_eq!(
        selected.get(1).and_then(edit_text),
        Some("What would you like to do?")
    );
    assert!(button_data(&selected[1]).contains(&"done".to_owned()));

    // A base with a single variant applies immediately.
    let thai_index = builtin_base_names()
        .iter()
        .position(|base| *base == "Thai")
        .expect("Thai base");
    assert_eq!(builtin_variants("Thai").len(), 1);
    let thai = engine.handle_with_settings(
        &mut slot,
        &mut settings,
        callback_with(
            7,
            70,
            7,
            true,
            &format!("setlang|{group}|base|{thai_index}"),
        ),
        NOW,
    );
    assert_eq!(settings.language, "Thai");
    assert!(thai.iter().any(|effect| matches!(
        effect,
        Effect::AnswerCallback { text: Some(text), .. }
            if text == "Language set to Thai: Normal"
    )));

    engine.handle_with_settings(
        &mut slot,
        &mut settings,
        callback_with(
            7,
            70,
            7,
            true,
            &format!("setlang|{group}|file|{amnesia_index}"),
        ),
        NOW,
    );
    let start = engine.handle_with_settings(
        &mut slot,
        &mut settings,
        message(group, 7, "Admin", "/startgame", true),
        NOW,
    );
    assert!(!start.is_empty());
    let game = slot.as_ref().expect("game");
    assert_eq!(game.config.language, "FrenchAmnesia");
    assert_eq!(
        builtin_language(&settings.language).unwrap().file_name,
        "FrenchAmnesia"
    );
}

#[test]
fn show_roles_end_controls_end_summary() {
    let engine = engine();
    for (setting, expect_dead_name, expect_dead_role) in [
        (ShowRolesEnd::None, true, false),
        (ShowRolesEnd::Living, false, false),
        (ShowRolesEnd::All, true, true),
    ] {
        let mut game = custom_game(&[Role::Wolf, Role::Villager]);
        game.config.show_roles_end = setting;
        game.player_mut(301).unwrap().is_dead = true;
        let mut effects = Vec::new();
        let ended =
            crate::win::check_for_game_end(&engine, &mut game, false, NOW + 5, &mut effects);
        assert!(ended);
        let summary = texts(&effects).last().cloned().expect("summary");
        assert_eq!(
            summary.contains("P1"),
            expect_dead_name,
            "{setting:?}: {summary}"
        );
        assert_eq!(
            summary.contains("Villager"),
            expect_dead_role,
            "{setting:?}: {summary}"
        );
        assert!(summary.contains("P0"), "{setting:?}: {summary}");
    }
}

#[test]
fn show_ids_appends_id_to_lobby_join_announcement() {
    for enabled in [false, true] {
        let engine = engine();
        let mut settings = GroupSettings::default();
        settings.set_flag(GroupConfig::SHOW_IDS, enabled);
        let mut slot = None;
        let effects = engine.handle_with_settings(
            &mut slot,
            &mut settings,
            message(-100, 7, "Admin", "/startgame", true),
            NOW,
        );
        assert!(!effects.is_empty());
        let game_id = slot.as_ref().unwrap().id.clone();
        let join = engine.handle_with_settings(
            &mut slot,
            &mut settings,
            callback_with(-100, 1, 301, false, &format!("join|{game_id}")),
            NOW + 1,
        );
        let group_message = join
            .iter()
            .filter_map(|effect| match effect {
                Effect::SendMessage { chat_id, text, .. } if *chat_id == -100 => Some(text),
                _ => None,
            })
            .find(|text| text.contains("has joined the game"))
            .expect("join announcement");
        assert_eq!(
            group_message.contains("<code>301</code>"),
            enabled,
            "{group_message}"
        );
    }
}

#[test]
fn announcements_mention_players_with_escaped_names() {
    let engine = engine();
    let mut slot = None;
    engine.handle(
        &mut slot,
        message(-100, 100, "Admin", "/startgame", true),
        NOW,
    );
    let game_id = slot.as_ref().unwrap().id.clone();
    let join = |user_id: i64, name: &str| {
        Event::Callback(CallbackEvent {
            chat_id: -100,
            message_id: 1,
            user_id,
            user_name: name.to_owned(),
            username: Some(format!("user{user_id}")),
            callback_id: format!("cb-{user_id}"),
            data: join_callback_data(&game_id),
            is_admin: false,
        })
    };

    let effects = engine.handle(&mut slot, join(301, "A&B <C>"), NOW + 1);
    let group_message = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::SendMessage { chat_id, text, .. } if *chat_id == -100 => Some(text.clone()),
            _ => None,
        })
        .expect("join announcement");
    assert!(
        group_message.contains("<a href=\"tg://user?id=301\">A&amp;B &lt;C&gt;</a>"),
        "{group_message}"
    );

    let effects = engine.handle(&mut slot, join(302, "A&B <C>"), NOW + 2);
    let private_message = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::SendMessage { chat_id, text, .. } if *chat_id == 302 => Some(text.clone()),
            _ => None,
        })
        .expect("name exists reply");
    assert!(
        private_message.contains("<a href=\"tg://user?id=301\">A&amp;B &lt;C&gt;</a>"),
        "{private_message}"
    );
}

#[test]
fn player_and_role_lists_use_mentions_and_bold_dead_players() {
    let engine = engine();
    let mut game = custom_game(&[Role::Mason, Role::Mason, Role::Wolf, Role::Villager]);
    game.player_mut(300).unwrap().name = "A&B".to_owned();
    game.player_mut(301).unwrap().name = "Dead <Mason>".to_owned();

    let info = crate::lobby::role_info_for_player(&engine, &mut game, 300);
    assert!(
        info.contains("<a href=\"tg://user?id=300\">A&amp;B</a>"),
        "{info}"
    );
    assert!(
        info.contains("<a href=\"tg://user?id=301\">Dead &lt;Mason&gt;</a>"),
        "{info}"
    );

    game.player_mut(301).unwrap().is_dead = true;
    let info = crate::lobby::role_info_for_player(&engine, &mut game, 300);
    assert!(!info.contains("Dead"), "{info}");

    let mut effects = Vec::new();
    crate::lobby::send_player_list(&engine, &mut game, &mut effects);
    let list = texts(&effects).pop().expect("player list");
    assert!(
        list.contains("<a href=\"tg://user?id=300\">A&amp;B</a>"),
        "{list}"
    );
    assert!(list.contains("<b>Dead &lt;Mason&gt;</b>"), "{list}");
}

#[test]
fn end_summary_uses_mentions_while_action_buttons_stay_plain() {
    let engine = engine();
    let mut game = custom_game(&[Role::Wolf, Role::Villager]);
    game.config.show_roles_end = ShowRolesEnd::All;
    game.player_mut(301).unwrap().is_dead = true;
    let mut effects = Vec::new();
    assert!(crate::win::check_for_game_end(
        &engine,
        &mut game,
        false,
        NOW + 5,
        &mut effects
    ));
    let summary = texts(&effects).last().cloned().expect("summary");
    assert!(
        summary.contains("<a href=\"tg://user?id=300\">P0</a>"),
        "{summary}"
    );
    assert!(
        summary.contains("<a href=\"tg://user?id=301\">P1</a>"),
        "{summary}"
    );

    let mut game = custom_game(&[Role::Wolf, Role::Villager, Role::Villager]);
    game.player_mut(302).unwrap().name = "A&B".to_owned();
    let mut effects = Vec::new();
    phases::start_night(&engine, &mut game, NOW, &mut effects);
    let mut labels = Vec::new();
    for effect in &effects {
        if let Effect::SendMessage {
            markup: Some(markup),
            ..
        } = effect
        {
            for row in &markup.inline_keyboard {
                for button in row {
                    labels.push(button.text.clone());
                }
            }
        }
    }
    assert!(labels.iter().any(|label| label == "A&B"), "{labels:?}");
    assert!(
        !labels.iter().any(|label| label.contains("tg://")),
        "{labels:?}"
    );

    let mut slot = Some(game);
    let data = vote_callback_data(10, "test-game", QuestionType::Kill, VoteChoice::Player(302));
    let effects = engine.handle(&mut slot, callback(300, 300, "P0", &data), NOW + 1);
    assert!(effects.iter().any(|effect| matches!(
        effect,
        Effect::EditMessage {
            chat_id: 300,
            text,
            markup: None,
            ..
        } if text == "Choice accepted. - A&B"
    )));
}

#[test]
fn barkeep_visits_increment_across_nights_and_survive_serialization() {
    let engine = engine();
    let mut game = custom_game(&[Role::Barkeep, Role::Villager, Role::Villager, Role::Wolf]);

    let mut effects = Vec::new();
    crate::night::resolve_night(&engine, &mut game, NOW, &mut effects);
    for goer in [301, 302] {
        assert_eq!(game.player(goer).unwrap().bar_visits, 1);
        assert!(
            texts(&effects)
                .iter()
                .any(|text| text.contains("been to the bar 1 time")),
            "{goer}: {:?}",
            texts(&effects)
        );
    }
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::SendMessage { chat_id: 300, text, .. }
                if text.contains("Number of customers tonight: 2")
        )),
        "{:?}",
        texts(&effects)
    );

    // The worker persists the game as JSON between Durable Object alarms.
    let json = serde_json::to_string(&game).unwrap();
    let mut game: Game = serde_json::from_str(&json).unwrap();
    assert_eq!(game.player(301).unwrap().bar_visits, 1);
    assert_eq!(game.player(302).unwrap().bar_visits, 1);

    // Night two.
    let mut effects = Vec::new();
    phases::start_night(&engine, &mut game, NOW + 1, &mut effects);
    crate::night::resolve_night(&engine, &mut game, NOW + 2, &mut effects);
    assert_eq!(game.player(301).unwrap().bar_visits, 2);
    assert_eq!(game.player(302).unwrap().bar_visits, 2);
    assert!(
        texts(&effects)
            .iter()
            .any(|text| text.contains("been to the bar 2 time"))
    );

    // Night three turns the regulars into Drunks.
    let mut effects = Vec::new();
    phases::start_night(&engine, &mut game, NOW + 3, &mut effects);
    crate::night::resolve_night(&engine, &mut game, NOW + 4, &mut effects);
    assert_eq!(game.player(301).unwrap().role, Role::Drunk);
    assert_eq!(game.player(302).unwrap().role, Role::Drunk);
    assert_eq!(game.player(301).unwrap().bar_visits, 3);
    assert_eq!(game.player(302).unwrap().bar_visits, 3);
}

use crate::config::{MediaAttachment, MediaKind, MediaSituation};

#[test]
fn media_commands_capture_gif_and_sticker_per_group() {
    let engine = engine();
    let mut settings = GroupSettings::default();
    let mut slot = None;
    let group = -100;
    let gif = MediaAttachment {
        file_id: "gif-start".to_owned(),
        kind: MediaKind::Animation,
    };
    let sticker = MediaAttachment {
        file_id: "sticker-chaos".to_owned(),
        kind: MediaKind::Sticker,
    };

    let set = engine.handle_with_settings(
        &mut slot,
        &mut settings,
        media_message(group, 7, "Admin", "/setgif start", true, gif.clone()),
        NOW,
    );
    assert_eq!(settings.media.get(MediaSituation::StartGame), Some(&gif));
    assert_eq!(texts(&set), vec!["Game Start media set to GIF."]);

    let denied = engine.handle_with_settings(
        &mut slot,
        &mut settings,
        media_message(group, 8, "Player", "/setgif chaos", false, sticker.clone()),
        NOW + 1,
    );
    assert_eq!(
        texts(&denied),
        vec!["Only a group admin can run this command."]
    );
    assert_eq!(settings.media.get(MediaSituation::StartChaos), None);

    let missing = engine.handle_with_settings(
        &mut slot,
        &mut settings,
        message(group, 7, "Admin", "/setgif burn", true),
        NOW + 2,
    );
    assert!(texts(&missing)[0].contains("/setgif"));

    let bad_situation = engine.handle_with_settings(
        &mut slot,
        &mut settings,
        media_message(group, 7, "Admin", "/setgif unknown", true, gif.clone()),
        NOW + 3,
    );
    assert!(texts(&bad_situation)[0].contains("Situations:"));

    let sticker_set = engine.handle_with_settings(
        &mut slot,
        &mut settings,
        media_message(group, 7, "Admin", "/setgif chaos", true, sticker.clone()),
        NOW + 4,
    );
    assert_eq!(
        settings.media.get(MediaSituation::StartChaos),
        Some(&sticker)
    );
    assert_eq!(
        texts(&sticker_set),
        vec!["Chaos Game Start media set to Sticker."]
    );

    let list = engine.handle_with_settings(
        &mut slot,
        &mut settings,
        message(group, 7, "Admin", "/gifs", true),
        NOW + 5,
    );
    let list_text = &texts(&list)[0];
    assert!(list_text.contains("Game Start: GIF"), "{list_text}");
    assert!(
        list_text.contains("Chaos Game Start: Sticker"),
        "{list_text}"
    );

    let private = engine.handle_with_settings(
        &mut slot,
        &mut settings,
        Event::Message(MessageEvent {
            chat_id: 7,
            chat_title: "Admin".to_owned(),
            user_id: 7,
            user_name: "Admin".to_owned(),
            username: Some("admin".to_owned()),
            is_group: false,
            is_admin: false,
            text: "/setgif start".to_owned(),
            media: Some(gif.clone()),
        }),
        NOW + 6,
    );
    assert_eq!(
        texts(&private),
        vec!["You must start a game from within a group chat!"]
    );

    let removed = engine.handle_with_settings(
        &mut slot,
        &mut settings,
        message(group, 7, "Admin", "/cleargif start", true),
        NOW + 7,
    );
    assert_eq!(texts(&removed), vec!["Removed media for Game Start."]);
    assert_eq!(settings.media.get(MediaSituation::StartGame), None);

    let not_set = engine.handle_with_settings(
        &mut slot,
        &mut settings,
        message(group, 7, "Admin", "/cleargif start", true),
        NOW + 8,
    );
    assert_eq!(
        texts(&not_set),
        vec!["No media was configured for Game Start."]
    );

    // Re-add and start a game: media is snapshotted into GameConfig and
    // emitted before the join announcement.
    engine.handle_with_settings(
        &mut slot,
        &mut settings,
        media_message(group, 7, "Admin", "/setgif start", true, gif.clone()),
        NOW + 9,
    );
    let start = engine.handle_with_settings(
        &mut slot,
        &mut settings,
        message(group, 7, "Admin", "/startgame", true),
        NOW + 10,
    );
    let game = slot.as_ref().expect("game");
    assert_eq!(game.config.media.get(MediaSituation::StartGame), Some(&gif));
    assert_eq!(
        game.config.media.get(MediaSituation::StartChaos),
        Some(&sticker)
    );
    let media_index = start
        .iter()
        .position(|effect| {
            matches!(
                effect,
                Effect::SendMedia { chat_id, media }
                    if *chat_id == group && media == &gif
            )
        })
        .expect("start media effect");
    let join_index = start
        .iter()
        .position(|effect| {
            matches!(
                effect,
                Effect::SendMessage {
                    markup: Some(_),
                    ..
                }
            )
        })
        .expect("join message");
    assert!(media_index < join_index);
}

#[test]
fn media_config_menu_and_callbacks_manage_media() {
    let engine = engine();
    let mut settings = GroupSettings::default();
    let mut slot = None;
    let group = -100;
    let gif = MediaAttachment {
        file_id: "gif-start".to_owned(),
        kind: MediaKind::Animation,
    };
    settings.media.set(MediaSituation::StartGame, gif.clone());

    let submenu = engine.handle_with_settings(
        &mut slot,
        &mut settings,
        callback_with(7, 50, 7, true, &format!("Media|{group}")),
        NOW,
    );
    assert_eq!(
        submenu.get(1).and_then(edit_text),
        Some(
            "Choose a situation to configure. Send a GIF or sticker to the group with caption /setgif &lt;situation&gt;, or reply to one with /setgif &lt;situation&gt;."
        )
    );
    let buttons = button_data(&submenu[1]);
    assert!(buttons.contains(&format!("mediainfo|{group}|start")));
    assert!(buttons.contains(&format!("Media|{group}|back")));

    let info = engine.handle_with_settings(
        &mut slot,
        &mut settings,
        callback_with(7, 50, 7, true, &format!("mediainfo|{group}|start")),
        NOW + 1,
    );
    let info_text = info.get(1).and_then(edit_text).expect("info text");
    assert!(info_text.contains("Situation: Game Start"), "{info_text}");
    assert!(info_text.contains("Current: GIF"), "{info_text}");
    assert!(info_text.contains("/setgif start"), "{info_text}");
    assert!(button_data(&info[1]).contains(&format!("cleargif|{group}|start")));

    let denied = engine.handle_with_settings(
        &mut slot,
        &mut settings,
        callback_with(7, 50, 8, false, &format!("cleargif|{group}|start")),
        NOW + 2,
    );
    assert!(matches!(
        denied.as_slice(),
        [Effect::AnswerCallback { alert: true, .. }]
    ));
    assert!(settings.media.get(MediaSituation::StartGame).is_some());

    let cleared = engine.handle_with_settings(
        &mut slot,
        &mut settings,
        callback_with(7, 50, 7, true, &format!("cleargif|{group}|start")),
        NOW + 3,
    );
    assert!(settings.media.get(MediaSituation::StartGame).is_none());
    assert_eq!(
        cleared.get(1).and_then(edit_text),
        Some(
            "Choose a situation to configure. Send a GIF or sticker to the group with caption /setgif &lt;situation&gt;, or reply to one with /setgif &lt;situation&gt;."
        )
    );
    assert!(cleared.iter().any(|effect| matches!(
        effect,
        Effect::AnswerCallback { text: Some(text), .. }
            if text == "Removed media for Game Start."
    )));
}

#[test]
fn media_plays_for_kill_and_win_situations() {
    let engine = engine();

    let sticker = MediaAttachment {
        file_id: "sticker-wolves".to_owned(),
        kind: MediaKind::Sticker,
    };
    let mut game = custom_game(&[Role::Wolf, Role::Villager]);
    game.config
        .media
        .set(MediaSituation::WolvesEat, sticker.clone());
    game.player_mut(300).unwrap().choice = 301;
    let mut effects = Vec::new();
    crate::night::resolve_night(&engine, &mut game, NOW + 1, &mut effects);
    assert!(effects.iter().any(|effect| matches!(
        effect,
        Effect::SendMedia { chat_id: 301, media }
            if media == &sticker
    )));
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::SendMessage { chat_id: 301, text, .. }
                if text.contains("wolves eated you")
        )),
        "{:?}",
        texts(&effects)
    );

    let win_gif = MediaAttachment {
        file_id: "gif-wolves-win".to_owned(),
        kind: MediaKind::Animation,
    };
    let mut game = custom_game(&[Role::Wolf, Role::Villager]);
    game.config
        .media
        .set(MediaSituation::WinWolves, win_gif.clone());
    let mut effects = Vec::new();
    assert!(crate::win::check_for_game_end(
        &engine,
        &mut game,
        false,
        NOW + 5,
        &mut effects
    ));
    assert!(effects.iter().any(|effect| matches!(
        effect,
        Effect::SendMedia { chat_id: 10, media } if media == &win_gif
    )));

    let burn_gif = MediaAttachment {
        file_id: "gif-burn".to_owned(),
        kind: MediaKind::Animation,
    };
    let mut game = custom_game(&[Role::Arsonist, Role::Villager]);
    game.config
        .media
        .set(MediaSituation::Burn, burn_gif.clone());
    game.player_mut(300).unwrap().choice = -2;
    game.player_mut(301).unwrap().doused = true;
    let mut effects = Vec::new();
    crate::night::resolve_night(&engine, &mut game, NOW + 6, &mut effects);
    assert!(effects.iter().any(|effect| matches!(
        effect,
        Effect::SendMedia { chat_id: 301, media } if media == &burn_gif
    )));
}

#[test]
fn media_settings_roundtrip_through_json() {
    let mut settings = GroupSettings::default();
    let gif = MediaAttachment {
        file_id: "gif-start".to_owned(),
        kind: MediaKind::Animation,
    };
    let sticker = MediaAttachment {
        file_id: "sticker-win".to_owned(),
        kind: MediaKind::Sticker,
    };
    settings.media.set(MediaSituation::StartGame, gif.clone());
    settings
        .media
        .set(MediaSituation::WinWolves, sticker.clone());
    let encoded = serde_json::to_string(&settings).unwrap();
    let restored: GroupSettings = serde_json::from_str(&encoded).unwrap();
    assert_eq!(restored.media.get(MediaSituation::StartGame), Some(&gif));
    assert_eq!(
        restored.media.get(MediaSituation::WinWolves),
        Some(&sticker)
    );
    let game_config = restored.to_game_config();
    assert_eq!(game_config.media.get(MediaSituation::StartGame), Some(&gif));
    let config_json = serde_json::to_string(&game_config).unwrap();
    let restored_config: GameConfig = serde_json::from_str(&config_json).unwrap();
    assert_eq!(
        restored_config.media.get(MediaSituation::WinWolves),
        Some(&sticker)
    );
    // Old persisted JSON without the media field still deserializes.
    let mut legacy = serde_json::to_value(GameConfig::defaults()).unwrap();
    legacy.as_object_mut().unwrap().remove("media");
    let legacy: GameConfig = serde_json::from_value(legacy).unwrap();
    assert!(legacy.media.is_empty());
}
