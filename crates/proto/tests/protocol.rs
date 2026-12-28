use chrono::{DateTime, NaiveDate, Utc};
use domain::{GameMode, GameState, GameTime};
use proto::*;
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashSet};
use std::str::FromStr;

macro_rules! check_jtype_message {
    ($ty:ty, $name:literal) => {{
        let default = <$ty>::default();
        assert_eq!(<$ty>::J_TYPE, $name);
        let mut value = serde_json::to_value(&default).unwrap();
        assert_eq!(
            value.get("JType").and_then(Value::as_str),
            Some($name),
            "wrong JType for {}",
            stringify!($ty)
        );

        let round_trip: $ty = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(round_trip, default);

        let missing: $ty = serde_json::from_str("{}").unwrap();
        assert_eq!(missing, default);

        value
            .as_object_mut()
            .unwrap()
            .insert("UnknownExtraField".to_owned(), json!({"ignored": [1, 2, 3]}));
        let with_extra: $ty = serde_json::from_value(value).unwrap();
        assert_eq!(with_extra, default);
    }};
}

#[test]
fn every_jtype_message_has_the_expected_discriminator_and_round_trips() {
    check_jtype_message!(NodeInfo, "NodeInfo");
    check_jtype_message!(ClientRegistrationInfo, "ClientRegistrationInfo");
    check_jtype_message!(PlayerJoinInfo, "PlayerJoinInfo");
    check_jtype_message!(GameStartInfo, "GameStartInfo");
    check_jtype_message!(GameEndInfo, "GameEndInfo");
    check_jtype_message!(ForceStartInfo, "ForceStartInfo");
    check_jtype_message!(ReplyInfo, "ReplyInfo");
    check_jtype_message!(PlayerListRequestInfo, "PlayerListRequestInfo");
    check_jtype_message!(PlayerFleeInfo, "PlayerFleeInfo");
    check_jtype_message!(UpdateNodeInfo, "UpdateNodeInfo");
    check_jtype_message!(LoadLangInfo, "LoadLangInfo");
    check_jtype_message!(PlayerSmiteInfo, "PlayerSmiteInfo");
    check_jtype_message!(CallbackInfo, "CallbackInfo");
    check_jtype_message!(SkipVoteInfo, "SkipVoteInfo");
    check_jtype_message!(GameKillInfo, "GameKillInfo");
    check_jtype_message!(ExtendTimeInfo, "ExtendTimeInfo");
    check_jtype_message!(JoinButtonRequestInfo, "JoinButtonRequestInfo");
    check_jtype_message!(ReloadLangInfo, "ReloadLangInfo");
    check_jtype_message!(GetStatusInfo, "GetStatusInfo");
    check_jtype_message!(StatusResponseInfo, "StatusResponseInfo");
    check_jtype_message!(GetNodeInfo, "GetNodeInfo");
    check_jtype_message!(NodeResponseInfo, "NodeResponseInfo");
    check_jtype_message!(GetGameInfo, "GetGameInfo");
    check_jtype_message!(StopNodeRequest, "StopNodeRequest");
}

#[test]
fn golden_json_matches_csharp_property_names_and_order() {
    let registration = ClientRegistrationInfo {
        client_id: "node-1".to_owned(),
        secret: "s3cret".to_owned(),
        ..Default::default()
    };
    assert_eq!(
        serde_json::to_string(&registration).unwrap(),
        r#"{"JType":"ClientRegistrationInfo","ClientId":"node-1","Secret":"s3cret"}"#
    );

    let node = NodeInfo {
        client_id: "node-1".to_owned(),
        current_games: 1,
        total_games: 2,
        current_players: 3,
        total_players: 4,
        thread_count: 5,
        duplicate_games_removed: 6,
        uptime: TimeSpan::from_seconds(5),
        games: Vec::new(),
        version: "1.2.3".to_owned(),
        shutting_down: true,
        messages_sent: 7,
        ..Default::default()
    };
    assert_eq!(
        serde_json::to_string(&node).unwrap(),
        r#"{"JType":"NodeInfo","ClientId":"node-1","CurrentGames":1,"TotalGames":2,"CurrentPlayers":3,"TotalPlayers":4,"ThreadCount":5,"DuplicateGamesRemoved":6,"Uptime":"00:00:05","Games":[],"Version":"1.2.3","ShuttingDown":true,"MessagesSent":7}"#
    );

    let game_start = GameStartInfo {
        game_mode: GameMode::Chaos,
        user: Value::Null,
        chat: json!({"id": -100}),
        ..Default::default()
    };
    assert_eq!(
        serde_json::to_string(&game_start).unwrap(),
        r#"{"JType":"GameStartInfo","GameMode":1,"User":null,"Chat":{"id":-100}}"#
    );

    let game_end = GameEndInfo {
        group_id: -1_001_234_567_890,
        player_count: 12,
        client_id: "node-1".to_owned(),
        ..Default::default()
    };
    assert_eq!(
        serde_json::to_string(&game_end).unwrap(),
        r#"{"JType":"GameEndInfo","GroupId":-1001234567890,"PlayerCount":12,"ClientId":"node-1"}"#
    );

    let extend = ExtendTimeInfo {
        group_id: 10,
        user: 20,
        admin: true,
        seconds: 30,
        ..Default::default()
    };
    assert_eq!(
        serde_json::to_string(&extend).unwrap(),
        r#"{"JType":"ExtendTimeInfo","GroupId":10,"User":20,"Admin":true,"Seconds":30}"#
    );

    assert_eq!(
        serde_json::to_string(&UpdateNodeInfo::default()).unwrap(),
        r#"{"JType":"UpdateNodeInfo","Kill":false}"#
    );

    let max_time = DateTime::parse_from_rfc3339("2024-01-02T03:04:05.123Z")
        .unwrap()
        .with_timezone(&Utc);
    let status = StatusResponseInfo {
        bot_name: "bot".to_owned(),
        num_games: 3,
        num_players: 9,
        uptime: TimeSpan::from_seconds(3_723),
        nodes: Vec::new(),
        messages_proc_per_second: 100,
        messages_per_second_in: 200,
        messages_per_second_out: 300,
        status: "Running".to_owned(),
        max_games: 4,
        max_games_time: DotNetDateTime::from_utc(max_time),
        ..Default::default()
    };
    assert_eq!(
        serde_json::to_string(&status).unwrap(),
        r#"{"JType":"StatusResponseInfo","BotName":"bot","NumGames":3,"NumPlayers":9,"Uptime":"01:02:03","Nodes":[],"MessagesProcPerSecond":100,"MessagesPerSecondIn":200,"MessagesPerSecondOut":300,"Status":"Running","MaxGames":4,"MaxGamesTime":"2024-01-02T03:04:05.123Z"}"#
    );
}

#[test]
fn game_info_and_game_list_json_match_csharp_shapes() {
    let game = GameInfo {
        users: BTreeSet::from([1, 2]),
        group_id: -100,
        guid: "abc".to_owned(),
        language: "English".to_owned(),
        chat_group: "Village".to_owned(),
        state: GameState::Running,
        node_id: "node-1".to_owned(),
        players: Some(vec![json!({"Name": "Ann", "Role": "Seer"})]),
        player_count: 1,
        cycle: GameTime::Night,
    };
    assert_eq!(
        serde_json::to_string(&game).unwrap(),
        r#"{"Users":[1,2],"GroupId":-100,"Guid":"abc","Language":"English","ChatGroup":"Village","State":1,"NodeId":"node-1","Players":[{"Name":"Ann","Role":"Seer"}],"PlayerCount":1,"Cycle":2}"#
    );

    let listed = GameListInfo {
        group_id: -100,
        group_name: "Village".to_owned(),
        num_players: 5,
        players_alive: 3,
        state: GameState::Dead,
    };
    assert_eq!(
        serde_json::to_string(&listed).unwrap(),
        r#"{"GroupId":-100,"GroupName":"Village","NumPlayers":5,"PlayersAlive":3,"State":2}"#
    );

    let from_keep_alive = GameInfo {
        users: BTreeSet::from([42]),
        group_id: 7,
        guid: "guid".to_owned(),
        language: "English".to_owned(),
        chat_group: "A group".to_owned(),
        state: GameState::Joining,
        node_id: "node-1".to_owned(),
        players: None,
        player_count: 0,
        cycle: GameTime::Day,
    };
    let json = serde_json::to_string(&from_keep_alive).unwrap();
    assert!(json.contains(r#""Players":null"#));
    let node_info = NodeInfo {
        games: vec![from_keep_alive],
        ..Default::default()
    };
    let node_json = serde_json::to_value(&node_info).unwrap();
    assert_eq!(node_json["Games"][0]["Players"], Value::Null);
    assert_eq!(node_json["Games"][0]["State"], 0);
    assert_eq!(node_json["Games"][0]["Cycle"], 0);
}

#[test]
fn missing_unknown_and_null_fields_fall_back_to_csharp_defaults() {
    let registration: ClientRegistrationInfo =
        serde_json::from_str(r#"{"ClientId":"n","Secret":null,"Unknown":[1,2,3]}"#).unwrap();
    assert_eq!(registration.j_type, "ClientRegistrationInfo");
    assert_eq!(registration.client_id, "n");
    assert_eq!(registration.secret, "");

    let node: NodeInfo = serde_json::from_str(
        r#"{"ClientId":null,"CurrentGames":null,"Uptime":null,"Games":null,"Version":null,"ShuttingDown":null,"JType":null}"#,
    )
    .unwrap();
    assert_eq!(node.j_type, "");
    assert_eq!(node.client_id, "");
    assert_eq!(node.current_games, 0);
    assert_eq!(node.uptime, TimeSpan::ZERO);
    assert!(node.games.is_empty());
    assert!(!node.shutting_down);

    let start: GameStartInfo =
        serde_json::from_str(r#"{"JType":"GameStartInfo","Chat":{"id":1},"Extra":true}"#).unwrap();
    assert_eq!(start.game_mode, GameMode::Normal);
    assert_eq!(start.user, Value::Null);
    assert_eq!(start.chat, json!({"id": 1}));

    let game: GameInfo = serde_json::from_str(
        r#"{"Users":[2,1,2],"GroupId":-5,"Guid":null,"Language":null,"ChatGroup":null,"State":2,"NodeId":null,"Players":null,"Cycle":1,"Extra":"ignored"}"#,
    )
    .unwrap();
    assert_eq!(game.users.into_iter().collect::<Vec<_>>(), vec![1, 2]);
    assert_eq!(game.guid, "");
    assert_eq!(game.language, "");
    assert_eq!(game.chat_group, "");
    assert_eq!(game.state, GameState::Dead);
    assert_eq!(game.node_id, "");
    assert!(game.players.is_none());
    assert_eq!(game.player_count, 0);
    assert_eq!(game.cycle, GameTime::Lynch);

    let listed: GameListInfo = serde_json::from_str(r#"{"GroupName":null,"State":1}"#).unwrap();
    assert_eq!(listed.group_name, "");
    assert_eq!(listed.state, GameState::Running);

    let node_response: NodeResponseInfo =
        serde_json::from_str(r#"{"Uptime":null,"Games":null,"MessagesSent":null}"#).unwrap();
    assert_eq!(node_response.uptime, TimeSpan::ZERO);
    assert!(node_response.games.is_empty());
    assert_eq!(node_response.messages_sent, 0);
}

#[test]
fn telegram_payloads_are_preserved_without_a_telegram_dependency() {
    let user = json!({
        "id": 42,
        "is_bot": false,
        "first_name": "Ann",
        "username": "ann",
        "language_code": "en",
        "future_field": {"nested": [1, 2, 3]}
    });
    let join = PlayerJoinInfo {
        user: user.clone(),
        game_id: "guid".to_owned(),
        ..Default::default()
    };
    let round_trip: PlayerJoinInfo =
        serde_json::from_str(&serde_json::to_string(&join).unwrap()).unwrap();
    assert_eq!(round_trip.j_type, "PlayerJoinInfo");
    assert_eq!(round_trip.user, user);
    assert_eq!(round_trip.game_id, "guid");

    let callback = CallbackInfo {
        query: json!({"id": "cb-1", "from": user, "data": "vote|1", "message": {"message_id": 9}}),
        game_id: "guid".to_owned(),
        ..Default::default()
    };
    let round_trip: CallbackInfo =
        serde_json::from_str(&serde_json::to_string(&callback).unwrap()).unwrap();
    assert_eq!(round_trip, callback);
}

#[test]
fn jtype_dispatch_helpers_match_dynamic_json_behavior() {
    assert_eq!(
        j_type_from_json(r#"{"JType":"NodeInfo"}"#)
            .unwrap()
            .as_deref(),
        Some("NodeInfo")
    );
    assert_eq!(
        j_type_from_json(r#"{"JType":123}"#).unwrap().as_deref(),
        Some("123")
    );
    assert_eq!(
        j_type_from_json(r#"{"JType":true}"#).unwrap().as_deref(),
        Some("true")
    );
    assert_eq!(j_type_from_json(r#"{}"#).unwrap(), None);
    assert_eq!(j_type_from_json(r#"{"JType":null}"#).unwrap(), None);
    assert_eq!(j_type_from_json("null").unwrap(), None);
    assert_eq!(j_type_from_json("[1,2]").unwrap(), None);
    assert!(j_type_from_json("not json").is_err());

    assert_eq!(MessageKind::ALL.len(), 24);
    let mut seen = HashSet::new();
    for kind in MessageKind::ALL {
        assert!(seen.insert(kind.as_str()));
        assert_eq!(kind.to_string(), kind.as_str());
        assert_eq!(MessageKind::from_str(kind.as_str()), Ok(kind));
        let json = format!(r#"{{"JType":"{}"}}"#, kind.as_str());
        assert_eq!(message_kind_from_json(&json).unwrap(), Some(kind));
    }
    assert_eq!(
        message_kind_from_json(r#"{"JType":"NotAMessage"}"#).unwrap(),
        None
    );
    assert_eq!(message_kind_from_json(r#"{"JType":null}"#).unwrap(), None);
    assert!(message_kind_from_json("not json").is_err());
}

#[test]
fn timespan_matches_dotnet_constant_format_and_round_trips() {
    let cases = [
        (TimeSpan::ZERO, "00:00:00"),
        (TimeSpan::from_seconds(5), "00:00:05"),
        (TimeSpan::from_milliseconds(500), "00:00:00.5000000"),
        (TimeSpan::from_milliseconds(1_234), "00:00:01.2340000"),
        (
            TimeSpan::from_ticks(TimeSpan::TICKS_PER_DAY + 2 * TimeSpan::TICKS_PER_SECOND),
            "1.00:00:02",
        ),
        (
            TimeSpan::from_ticks(
                TimeSpan::TICKS_PER_DAY
                    + 2 * TimeSpan::TICKS_PER_HOUR
                    + 3 * TimeSpan::TICKS_PER_MINUTE
                    + 4 * TimeSpan::TICKS_PER_SECOND
                    + TimeSpan::TICKS_PER_SECOND / 2,
            ),
            "1.02:03:04.5000000",
        ),
        (
            TimeSpan::from_ticks(-TimeSpan::TICKS_PER_SECOND),
            "-00:00:01",
        ),
        (TimeSpan::from_ticks(1), "00:00:00.0000001"),
    ];

    for (span, expected) in cases {
        assert_eq!(span.to_string(), expected);
        assert_eq!(
            serde_json::to_string(&span).unwrap(),
            format!(r#""{expected}""#)
        );
        assert_eq!(TimeSpan::from_str(expected).unwrap(), span);
        let parsed: TimeSpan = serde_json::from_str(&format!(r#""{expected}""#)).unwrap();
        assert_eq!(parsed, span);
    }

    assert_eq!(
        TimeSpan::from_str("00:00:00.5").unwrap(),
        TimeSpan::from_milliseconds(500)
    );
    assert_eq!(
        TimeSpan::from_str("+00:00:05").unwrap(),
        TimeSpan::from_seconds(5)
    );
    for invalid in [
        "",
        "12:60:00",
        "00:00:60",
        "abc",
        "00:00:00.12345678",
        "00:00",
    ] {
        assert!(
            TimeSpan::from_str(invalid).is_err(),
            "{invalid:?} should be rejected"
        );
    }
    assert_eq!(
        serde_json::from_str::<TimeSpan>("null").unwrap(),
        TimeSpan::ZERO
    );
}

#[test]
fn datetime_matches_newtonsoft_kind_aware_formatting() {
    let utc = DateTime::parse_from_rfc3339("2024-01-02T03:04:05.123Z")
        .unwrap()
        .with_timezone(&Utc);
    let dotnet = DotNetDateTime::from_utc(utc);
    assert_eq!(dotnet.kind(), DateTimeKind::Utc);
    assert_eq!(dotnet.to_string(), "2024-01-02T03:04:05.123Z");
    assert_eq!(
        serde_json::to_string(&dotnet).unwrap(),
        r#""2024-01-02T03:04:05.123Z""#
    );
    assert_eq!(
        serde_json::from_str::<DotNetDateTime>(r#""2024-01-02T03:04:05.123Z""#).unwrap(),
        dotnet
    );

    let tick = DateTime::parse_from_rfc3339("2024-01-02T03:04:05.0000001Z")
        .unwrap()
        .with_timezone(&Utc);
    assert_eq!(
        DotNetDateTime::from_utc(tick).to_string(),
        "2024-01-02T03:04:05.0000001Z"
    );

    let no_fraction = DateTime::parse_from_rfc3339("2024-01-02T03:04:05Z")
        .unwrap()
        .with_timezone(&Utc);
    assert_eq!(
        DotNetDateTime::from_utc(no_fraction).to_string(),
        "2024-01-02T03:04:05Z"
    );

    assert_eq!(DotNetDateTime::default().to_string(), "0001-01-01T00:00:00");
    assert_eq!(
        DotNetDateTime::from_str("0001-01-01T00:00:00").unwrap(),
        DotNetDateTime::default()
    );

    let unspecified = DotNetDateTime::from_unspecified(
        NaiveDate::from_ymd_opt(2024, 1, 2)
            .unwrap()
            .and_hms_opt(3, 4, 5)
            .unwrap(),
    );
    assert_eq!(unspecified.kind(), DateTimeKind::Unspecified);
    assert_eq!(unspecified.to_string(), "2024-01-02T03:04:05");
    assert_eq!(
        DotNetDateTime::from_str("2024-01-02T03:04:05").unwrap(),
        unspecified
    );

    let offset = DotNetDateTime::from_str("2024-01-02T03:04:05+05:30").unwrap();
    assert_eq!(offset.kind(), DateTimeKind::Local);
    assert_eq!(offset.to_string(), "2024-01-02T03:04:05+05:30");

    assert_eq!(
        serde_json::from_str::<DotNetDateTime>("null").unwrap(),
        DotNetDateTime::default()
    );
    assert!(DotNetDateTime::from_str("not a date").is_err());
}
