use domain::{GameMode, KillMethod, QuestionAsked, QuestionType, Role, RoleSet, Team};
use std::str::FromStr;

const EXPECTED_ROLES: &[(&str, u64)] = &[
    ("Villager", 2),
    ("Drunk", 4),
    ("Harlot", 8),
    ("Seer", 16),
    ("Traitor", 32),
    ("GuardianAngel", 64),
    ("Detective", 128),
    ("Wolf", 256),
    ("Cursed", 512),
    ("Gunner", 1024),
    ("Tanner", 2048),
    ("Fool", 4096),
    ("WildChild", 8192),
    ("Beholder", 16384),
    ("ApprenticeSeer", 32768),
    ("Cultist", 65536),
    ("CultistHunter", 131072),
    ("Mason", 262144),
    ("Doppelgänger", 524288),
    ("Cupid", 1048576),
    ("Hunter", 2097152),
    ("SerialKiller", 4194304),
    ("Sorcerer", 8388608),
    ("AlphaWolf", 16777216),
    ("WolfCub", 33554432),
    ("Blacksmith", 67108864),
    ("ClumsyGuy", 134217728),
    ("Mayor", 268435456),
    ("Prince", 536870912),
    ("Lycan", 1073741824),
    ("Pacifist", 2147483648),
    ("WiseElder", 4294967296),
    ("Oracle", 8589934592),
    ("Sandman", 17179869184),
    ("WolfMan", 34359738368),
    ("Thief", 68719476736),
    ("Troublemaker", 137438953472),
    ("Chemist", 274877906944),
    ("SnowWolf", 549755813888),
    ("GraveDigger", 1099511627776),
    ("Augur", 2199023255552),
    ("Arsonist", 4398046511104),
    ("Spumpkin", 8796093022208),
    ("Chef", 17592186044416),
    ("Barkeep", 35184372088832),
];

#[test]
fn role_values_and_names_match_csharp() {
    assert_eq!(Role::ALL.len(), 45);
    assert_eq!(EXPECTED_ROLES.len(), 45);
    for (role, (name, value)) in Role::ALL.iter().zip(EXPECTED_ROLES) {
        assert_eq!(role.as_str(), *name);
        assert_eq!(role.bit(), *value, "wrong bit for {name}");
        assert_eq!(role.to_string(), *name);
        assert_eq!(Role::from_str(name), Ok(*role));
    }
}

#[test]
fn role_parse_is_case_sensitive_and_rejects_special_flags() {
    assert!(Role::from_str("villager").is_err());
    assert!(Role::from_str("None").is_err());
    assert!(Role::from_str("VALID").is_err());
    assert!(Role::from_str("Doppelganger").is_err());
    assert_eq!(Role::from_str("Doppelgänger"), Ok(Role::Doppelganger));
}

#[test]
fn role_order_is_ascending_by_bit() {
    let mut previous = 0;
    for role in Role::ALL {
        assert!(role.bit() > previous);
        previous = role.bit();
    }
}

#[test]
fn only_villager_wolf_and_spumpkin_cannot_be_disabled() {
    let non_disableable: Vec<&str> = Role::ALL
        .iter()
        .filter(|role| !role.info().can_be_disabled)
        .map(|role| role.as_str())
        .collect();
    assert_eq!(non_disableable, vec!["Villager", "Wolf", "Spumpkin"]);
    for role in Role::ALL {
        assert!(!role.info().emoji.is_empty());
    }
}

#[test]
fn role_set_bits_roundtrip_and_iterate_in_order() {
    let mut set = RoleSet::EMPTY;
    assert!(set.is_empty_roles());
    assert_eq!(set.bits(), 0);
    assert_eq!(set.to_db(), 0);
    assert_eq!(RoleSet::from_db(0), set);

    set.insert(Role::Wolf);
    set.insert(Role::Villager);
    set.insert(Role::Seer);
    assert_eq!(
        set.iter().collect::<Vec<_>>(),
        vec![Role::Villager, Role::Seer, Role::Wolf]
    );
    assert_eq!(set.len(), 3);
    assert!(set.contains(Role::Wolf));
    assert!(!set.contains(Role::Drunk));

    set.toggle(Role::Wolf);
    assert!(!set.contains(Role::Wolf));
    set.toggle(Role::Wolf);
    assert!(set.contains(Role::Wolf));
    set.remove(Role::Seer);
    assert_eq!(
        set.iter().collect::<Vec<_>>(),
        vec![Role::Villager, Role::Wolf]
    );

    let db = set.to_db();
    assert_eq!(RoleSet::from_db(db), set);
    assert_eq!(RoleSet::from_bits(set.bits()), set);
}

#[test]
fn valid_flag_is_not_returned_as_a_role() {
    let set = RoleSet::VALID | RoleSet::from(Role::Wolf);
    assert!(set.has_valid_flag());
    assert_eq!(set.iter().collect::<Vec<_>>(), vec![Role::Wolf]);
    assert_eq!(set.len(), 1);
    assert_eq!(set.without_valid_flag(), RoleSet::from(Role::Wolf));
    assert_eq!(RoleSet::from(Role::Wolf).with_valid_flag(), set);
    assert!(RoleSet::VALID.is_empty_roles());
}

#[test]
fn disabled_role_semantics_match_balance() {
    // Mirror GameBalancing.cs: disabledRoles is only populated when VALID is
    // set or validation mode is requested.
    let configured = RoleSet::from_roles([Role::Seer, Role::Wolf]);
    assert!(configured.disabled_roles_for_balance(false).is_empty());
    assert_eq!(
        configured.disabled_roles_for_balance(true),
        vec![Role::Seer, Role::Wolf]
    );

    let valid_configured = configured.with_valid_flag();
    assert_eq!(
        valid_configured.disabled_roles_for_balance(false),
        vec![Role::Seer, Role::Wolf]
    );
    assert!(RoleSet::VALID.disabled_roles_for_balance(false).is_empty());
}

#[test]
fn role_serializes_by_name() {
    assert_eq!(
        serde_json::to_string(&Role::Villager).unwrap(),
        "\"Villager\""
    );
    assert_eq!(
        serde_json::to_string(&Role::Doppelganger).unwrap(),
        "\"Doppelgänger\""
    );
    let role: Role = serde_json::from_str("\"SnowWolf\"").unwrap();
    assert_eq!(role, Role::SnowWolf);
    assert!(serde_json::from_str::<Role>("\"Wolf\" ").is_ok());
    assert!(serde_json::from_str::<Role>("\"wolf\"").is_err());
    assert!(serde_json::from_str::<Role>("256").is_err());
}

#[test]
fn team_values_match_node_not_stale_control() {
    let expected = [
        "Village",
        "Cult",
        "Wolf",
        "Tanner",
        "Neutral",
        "SerialKiller",
        "Lovers",
        "Arsonist",
        "SKHunter",
        "NoOne",
        "Thief",
    ];
    assert_eq!(Team::ALL.len(), expected.len());
    for (team, name) in Team::ALL.iter().zip(expected) {
        assert_eq!(team.as_str(), name);
        assert_eq!(team.to_string(), name);
        assert_eq!(Team::from_str(name), Ok(*team));
        assert_eq!(serde_json::to_string(team).unwrap(), format!("\"{name}\""));
        assert_eq!(
            serde_json::from_str::<Team>(&format!("\"{name}\"")).unwrap(),
            *team
        );
    }
    assert!(Team::from_str("thief").is_err());
}

#[test]
fn kill_methods_keep_ordinals_and_names() {
    let expected = [
        "None",
        "Lynch",
        "Eat",
        "Shoot",
        "VisitWolf",
        "VisitVictim",
        "GuardWolf",
        "Detected",
        "Flee",
        "Hunt",
        "HunterShot",
        "LoverDied",
        "SerialKilled",
        "HunterCult",
        "GuardKiller",
        "VisitKiller",
        "Idle",
        "Suicide",
        "StealKiller",
        "Chemistry",
        "FallGrave",
        "Spotted",
        "Burn",
        "VisitBurning",
    ];
    assert_eq!(KillMethod::ALL.len(), expected.len());
    for (id, (method, name)) in KillMethod::ALL.iter().zip(expected).enumerate() {
        assert_eq!(method.id(), id as i32);
        assert_eq!(method.as_str(), name);
        assert_eq!(method.to_string(), name);
        assert_eq!(KillMethod::from_id(id as i32), Some(*method));
        assert_eq!(KillMethod::from_str(name), Ok(*method));
    }
    assert_eq!(KillMethod::from_id(-1), None);
    assert_eq!(KillMethod::from_id(24), None);
}

#[test]
fn question_types_keep_ordinals_used_in_callbacks() {
    let expected = [
        "Lynch",
        "Kill",
        "Visit",
        "See",
        "Shoot",
        "Guard",
        "Detect",
        "Convert",
        "RoleModel",
        "Hunt",
        "HunterKill",
        "SerialKill",
        "Lover1",
        "Lover2",
        "Mayor",
        "SpreadSilver",
        "Kill2",
        "Sandman",
        "Pacifist",
        "Thief",
        "Trouble",
        "Chemistry",
        "Freeze",
        "Douse",
        "ScatterRice",
    ];
    assert_eq!(QuestionType::ALL.len(), expected.len());
    for (id, (qtype, name)) in QuestionType::ALL.iter().zip(expected).enumerate() {
        assert_eq!(qtype.id(), id as i32);
        assert_eq!(qtype.as_str(), name);
        assert_eq!(qtype.to_string(), name);
        assert_eq!(QuestionType::from_id(id as i32), Some(*qtype));
        assert_eq!(QuestionType::from_str(name), Ok(*qtype));
    }
    let asked = QuestionAsked::new(QuestionType::Lynch, vec!["1".into(), "-1".into()], 42);
    assert_eq!(asked.q_type.id(), 0);
    assert_eq!(asked.valid_answers.len(), 2);
    assert_eq!(asked.message_id, 42);
}

#[test]
fn game_mode_serializes_as_number() {
    assert_eq!(GameMode::Normal.as_u8(), 0);
    assert_eq!(GameMode::Chaos.as_u8(), 1);
    assert_eq!(serde_json::to_string(&GameMode::Normal).unwrap(), "0");
    assert_eq!(serde_json::to_string(&GameMode::Chaos).unwrap(), "1");
    assert_eq!(
        serde_json::from_str::<GameMode>("0").unwrap(),
        GameMode::Normal
    );
    assert_eq!(
        serde_json::from_str::<GameMode>("1").unwrap(),
        GameMode::Chaos
    );
    assert!(serde_json::from_str::<GameMode>("2").is_err());
    assert!(serde_json::from_str::<GameMode>("\"Normal\"").is_err());
}
