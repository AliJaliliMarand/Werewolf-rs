use domain::{ConfigGroup, GroupConfig, GroupConfigSpec, QuestionSpec, SettingQuestion};

#[test]
fn group_config_values_match_csharp() {
    let expected = [
        (GroupConfig::ALLOW_TANNER, 1),
        (GroupConfig::ALLOW_FOOL, 2),
        (GroupConfig::ALLOW_CULT, 4),
        (GroupConfig::ENABLE_SECRET_LYNCH, 8),
        (GroupConfig::RANDOM_MODE, 16),
        (GroupConfig::ALLOW_EXTEND, 32),
        (GroupConfig::SHOW_ROLES_DEATH, 64),
        (GroupConfig::ALLOW_FLEE, 128),
        (GroupConfig::SHOW_IDS, 256),
        (GroupConfig::ALLOW_NSFW, 512),
        (GroupConfig::ALLOW_THIEF, 1024),
        (GroupConfig::THIEF_FULL, 2048),
        (GroupConfig::SECRET_LYNCH_SHOW_VOTES, 4096),
        (GroupConfig::SECRET_LYNCH_SHOW_VOTERS, 8192),
        (GroupConfig::RANDOM_LANG_VARIANT, 16384),
        (GroupConfig::SHUFFLE_PLAYER_LIST, 32768),
        (GroupConfig::ALLOW_ARSONIST, 65536),
        (GroupConfig::BURNING_OVERKILL, 131072),
        (GroupConfig::UPDATE, 4611686018427387904),
    ];
    assert_eq!(expected.len(), GroupConfig::ALL_FLAGS.len());
    for (flag, value) in expected {
        assert_eq!(flag.bits(), value);
        assert_eq!(flag.to_db(), value as i64);
        assert_eq!(GroupConfig::from_db(value as i64).bits(), value);
        assert!(GroupConfig::from_bits(value).contains(flag));
    }
    assert_eq!(GroupConfig::NONE.bits(), 0);
    assert!(!GroupConfig::NONE.contains(GroupConfig::ALLOW_TANNER));
}

#[test]
fn defaults_match_load_defaults() {
    let defaults = GroupConfig::defaults();
    assert_eq!(defaults.bits(), 4611686018427454663);
    for flag in [
        GroupConfig::UPDATE,
        GroupConfig::ALLOW_TANNER,
        GroupConfig::ALLOW_FOOL,
        GroupConfig::ALLOW_CULT,
        GroupConfig::SHOW_ROLES_DEATH,
        GroupConfig::ALLOW_FLEE,
        GroupConfig::ALLOW_THIEF,
        GroupConfig::ALLOW_ARSONIST,
    ] {
        assert!(defaults.contains(flag), "missing default {flag:?}");
    }
    for flag in [
        GroupConfig::ENABLE_SECRET_LYNCH,
        GroupConfig::RANDOM_MODE,
        GroupConfig::ALLOW_EXTEND,
        GroupConfig::SHOW_IDS,
        GroupConfig::ALLOW_NSFW,
        GroupConfig::THIEF_FULL,
        GroupConfig::SECRET_LYNCH_SHOW_VOTES,
        GroupConfig::SECRET_LYNCH_SHOW_VOTERS,
        GroupConfig::RANDOM_LANG_VARIANT,
        GroupConfig::SHUFFLE_PLAYER_LIST,
        GroupConfig::BURNING_OVERKILL,
    ] {
        assert!(!defaults.contains(flag), "unexpected default {flag:?}");
    }
}

#[test]
fn flag_mutation_matches_csharp_toggle_and_validate_flow() {
    let mut flags = GroupConfig::defaults();
    assert!(flags.contains(GroupConfig::ALLOW_TANNER));

    flags.toggle(GroupConfig::ALLOW_TANNER);
    assert!(!flags.contains(GroupConfig::ALLOW_TANNER));
    flags.toggle(GroupConfig::ALLOW_TANNER);
    assert!(flags.contains(GroupConfig::ALLOW_TANNER));

    // "enable all" in Control: only VALID (role flag) is set; no GroupConfig
    // flags remain. "disable all" clears everything.
    let none = GroupConfig::from_bits(GroupConfig::ALLOW_TANNER.bits());
    flags.remove(GroupConfig::ALLOW_TANNER);
    assert!(!flags.contains(GroupConfig::ALLOW_TANNER));
    assert!(none.contains(GroupConfig::ALLOW_TANNER));
    assert!(!none.contains(GroupConfig::ALLOW_FOOL));
}

#[test]
fn specs_preserve_short_names_defaults_and_groups() {
    assert_eq!(GroupConfig::SPECS.len(), 19);
    let tanner = GroupConfig::by_short_name("tanner").unwrap();
    assert_eq!(tanner.flag, GroupConfig::ALLOW_TANNER);
    assert_eq!(tanner.enum_name, "AllowTanner");
    assert!(tanner.editable);
    assert!(tanner.default);
    assert_eq!(tanner.config_group, Some(ConfigGroup::RoleConfig));
    assert_eq!(
        tanner.question,
        Some(QuestionSpec {
            short_name: "tanner",
            setting_question: SettingQuestion::AllowDisallow
        })
    );

    let secret = GroupConfig::by_short_name("secretlynch").unwrap();
    assert_eq!(secret.flag, GroupConfig::ENABLE_SECRET_LYNCH);
    assert_eq!(
        secret.question.unwrap().setting_question,
        SettingQuestion::YesNo
    );
    assert!(!secret.default);

    let random_variant = GroupConfig::spec(GroupConfig::RANDOM_LANG_VARIANT).unwrap();
    assert!(!random_variant.editable);
    assert_eq!(random_variant.config_group, None);

    let update: &GroupConfigSpec = GroupConfig::spec(GroupConfig::UPDATE).unwrap();
    assert_eq!(update.question, None);
    assert_eq!(update.config_group, None);
    assert!(!update.editable);
    assert!(!update.default);

    // C# lookup is case-insensitive.
    assert_eq!(
        GroupConfig::by_short_name("SHOWID").unwrap().flag,
        GroupConfig::SHOW_IDS
    );
    assert_eq!(GroupConfig::by_short_name("missing"), None);
}

#[test]
fn specs_filter_by_set_bits_in_enum_order() {
    let flags =
        GroupConfig::ALLOW_FOOL | GroupConfig::SHOW_ROLES_DEATH | GroupConfig::ALLOW_ARSONIST;
    let names: Vec<&str> = flags.specs().map(|spec| spec.enum_name).collect();
    assert_eq!(names, vec!["AllowFool", "ShowRolesDeath", "AllowArsonist"]);
    assert_eq!(
        GroupConfig::UPDATE
            .specs()
            .map(|s| s.enum_name)
            .collect::<Vec<_>>(),
        vec!["Update"]
    );
}

#[test]
fn config_group_lookup_matches_csharp_rules() {
    assert_eq!(
        ConfigGroup::from_option_name("tanner"),
        Some(ConfigGroup::RoleConfig)
    );
    assert_eq!(
        ConfigGroup::from_option_name("SHOWID"),
        Some(ConfigGroup::GroupSettings)
    );
    assert_eq!(
        ConfigGroup::from_option_name("EndRoles"),
        Some(ConfigGroup::Mechanics)
    );
    assert_eq!(
        ConfigGroup::from_option_name("Lang"),
        Some(ConfigGroup::GroupSettings)
    );
    assert_eq!(
        ConfigGroup::from_option_name("MaxExtend"),
        Some(ConfigGroup::Timers)
    );
    assert_eq!(
        ConfigGroup::from_option_name("night"),
        Some(ConfigGroup::Timers)
    );
    assert_eq!(
        ConfigGroup::from_option_name("lynch"),
        Some(ConfigGroup::Timers)
    );
    assert_eq!(
        ConfigGroup::from_option_name("day"),
        Some(ConfigGroup::Timers)
    );
    assert_eq!(ConfigGroup::from_option_name("not-an-option"), None);
    assert_eq!(
        ConfigGroup::Timers.hardcoded_options(),
        &["MaxExtend", "DayTimer", "LynchTimer", "NightTimer"]
    );
    assert_eq!(
        ConfigGroup::from_str("RoleConfig").unwrap(),
        ConfigGroup::RoleConfig
    );
    assert_eq!(
        SettingQuestion::from_str("ShowHide").unwrap(),
        SettingQuestion::ShowHide
    );
    assert!(SettingQuestion::from_str("showhide").is_err());
}

use std::str::FromStr;
