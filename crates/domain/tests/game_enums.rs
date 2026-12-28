use domain::{GameState, GameTime};
use std::str::FromStr;

#[test]
fn game_state_ordinals_names_and_defaults_match_csharp() {
    let expected = [("Joining", 0), ("Running", 1), ("Dead", 2)];
    assert_eq!(GameState::default(), GameState::Joining);
    for (name, value) in expected {
        let state = GameState::from_u8(value).unwrap();
        assert_eq!(state.as_u8(), value);
        assert_eq!(state.as_str(), name);
        assert_eq!(state.to_string(), name);
        assert_eq!(GameState::from_str(name), Ok(state));
    }
    assert!(GameState::from_u8(3).is_none());
    assert!(GameState::from_str("joining").is_err());
    assert!(GameState::from_u8(0).is_some());
    assert!(GameState::from_u8(1).is_some());
    assert!(GameState::from_u8(2).is_some());
}

#[test]
fn game_time_ordinals_names_and_defaults_match_csharp() {
    let expected = [("Day", 0), ("Lynch", 1), ("Night", 2)];
    assert_eq!(GameTime::default(), GameTime::Day);
    for (name, value) in expected {
        let time = GameTime::from_u8(value).unwrap();
        assert_eq!(time.as_u8(), value);
        assert_eq!(time.as_str(), name);
        assert_eq!(time.to_string(), name);
        assert_eq!(GameTime::from_str(name), Ok(time));
    }
    assert!(GameTime::from_u8(3).is_none());
    assert!(GameTime::from_str("day").is_err());
}

#[test]
fn game_enums_serialize_as_handled_by_newtonsoft_defaults() {
    for state in [GameState::Joining, GameState::Running, GameState::Dead] {
        let json = serde_json::to_string(&state).unwrap();
        assert_eq!(json, state.as_u8().to_string());
        assert_eq!(serde_json::from_str::<GameState>(&json).unwrap(), state);
    }
    assert!(serde_json::from_str::<GameState>("3").is_err());
    assert!(serde_json::from_str::<GameState>("\"Running\"").is_err());

    for time in [GameTime::Day, GameTime::Lynch, GameTime::Night] {
        let json = serde_json::to_string(&time).unwrap();
        assert_eq!(json, time.as_u8().to_string());
        assert_eq!(serde_json::from_str::<GameTime>(&json).unwrap(), time);
    }
    assert!(serde_json::from_str::<GameTime>("3").is_err());
    assert!(serde_json::from_str::<GameTime>("\"Night\"").is_err());
}
