use balance::{
    BalanceError, RandomSource, balance, get_role_list, get_strength, is_date_anywhere, try_balance,
};
use chrono::{DateTime, TimeZone, Utc};
use domain::{Role, RoleSet};
use std::collections::VecDeque;

const WOLVES: [Role; 5] = [
    Role::Wolf,
    Role::AlphaWolf,
    Role::WolfCub,
    Role::Lycan,
    Role::SnowWolf,
];

const NON_VG: [Role; 11] = [
    Role::Cultist,
    Role::SerialKiller,
    Role::Tanner,
    Role::Wolf,
    Role::AlphaWolf,
    Role::Sorcerer,
    Role::WolfCub,
    Role::Lycan,
    Role::Thief,
    Role::SnowWolf,
    Role::Arsonist,
];

const REVEALED_VG: [Role; 6] = [
    Role::Blacksmith,
    Role::Mayor,
    Role::Pacifist,
    Role::Gunner,
    Role::Sandman,
    Role::Troublemaker,
];

fn utc(year: i32, month: u32, day: u32, hour: u32, minute: u32, second: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(year, month, day, hour, minute, second)
        .unwrap()
}

fn winter() -> DateTime<Utc> {
    utc(2026, 12, 26, 12, 0, 0)
}

/// Small deterministic PRNG for tests.
struct TestRng {
    state: u64,
}

impl TestRng {
    fn new(seed: u64) -> Self {
        Self { state: seed.max(1) }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

impl RandomSource for TestRng {
    fn next_u8(&mut self) -> u8 {
        self.next_u64() as u8
    }

    fn next_usize(&mut self, upper: usize) -> usize {
        assert!(upper > 0);
        (self.next_u64() as usize) % upper
    }
}

struct PicksRng {
    picks: VecDeque<usize>,
}

impl RandomSource for PicksRng {
    fn next_u8(&mut self) -> u8 {
        0
    }

    fn next_usize(&mut self, upper: usize) -> usize {
        assert!(upper > 0);
        self.picks.pop_front().unwrap_or(0) % upper
    }
}

fn count_role(roles: &[Role], role: Role) -> usize {
    roles.iter().filter(|r| **r == role).count()
}

#[test]
fn strength_table_matches_csharp() {
    let expected = [
        (Role::Villager, 1),
        (Role::Drunk, 3),
        (Role::Harlot, 6),
        (Role::Seer, 7),
        (Role::Traitor, 0),
        (Role::GuardianAngel, 7),
        (Role::Detective, 6),
        (Role::Wolf, 10),
        (Role::Cursed, 1),
        (Role::Gunner, 6),
        (Role::Tanner, 0),
        (Role::Fool, 3),
        (Role::WildChild, 1),
        (Role::Beholder, 1),
        (Role::ApprenticeSeer, 6),
        (Role::Cultist, 10),
        (Role::CultistHunter, 1),
        (Role::Mason, 1),
        (Role::Doppelganger, 2),
        (Role::Cupid, 2),
        (Role::Hunter, 6),
        (Role::SerialKiller, 15),
        (Role::Sorcerer, 2),
        (Role::AlphaWolf, 12),
        (Role::WolfCub, 10),
        (Role::Blacksmith, 5),
        (Role::ClumsyGuy, -1),
        (Role::Mayor, 4),
        (Role::Prince, 3),
        (Role::Lycan, 10),
        (Role::Pacifist, 3),
        (Role::WiseElder, 3),
        (Role::Oracle, 4),
        (Role::Sandman, 3),
        (Role::WolfMan, 1),
        (Role::Thief, 0),
        (Role::Troublemaker, 5),
        (Role::Chemist, 0),
        (Role::SnowWolf, 15),
        (Role::GraveDigger, 5),
        (Role::Augur, 5),
        (Role::Arsonist, 8),
        (Role::Spumpkin, 2),
        (Role::Chef, 3),
        (Role::Barkeep, 1),
    ];
    assert_eq!(expected.len(), Role::ALL.len());
    for (role, strength) in expected {
        assert_eq!(
            get_strength(role, &[]),
            strength,
            "wrong base strength for {role}"
        );
    }
}

#[test]
fn contextual_strength_matches_csharp() {
    assert_eq!(
        get_strength(Role::Seer, &[Role::Lycan, Role::Lycan, Role::WolfMan]),
        7 - 2 - 2
    );
    assert_eq!(get_strength(Role::GuardianAngel, &[Role::Arsonist]), 8);
    assert_eq!(get_strength(Role::GuardianAngel, &[Role::Wolf]), 7);

    assert_eq!(get_strength(Role::Cursed, &[Role::Wolf]), 1);
    assert_eq!(get_strength(Role::Cursed, &[Role::Wolf, Role::SnowWolf]), 0);
    assert_eq!(
        get_strength(
            Role::Cursed,
            &[Role::Wolf, Role::AlphaWolf, Role::WolfCub, Role::Lycan]
        ),
        1 - 4 / 2
    );

    assert_eq!(
        get_strength(
            Role::Tanner,
            &[
                Role::Villager,
                Role::Wolf,
                Role::Seer,
                Role::Fool,
                Role::Hunter
            ]
        ),
        5 / 2
    );

    assert_eq!(get_strength(Role::Beholder, &[]), 1);
    assert_eq!(get_strength(Role::Beholder, &[Role::Seer]), 5);
    assert_eq!(get_strength(Role::Beholder, &[Role::Fool]), 2);
    assert_eq!(get_strength(Role::Beholder, &[Role::Seer, Role::Fool]), 6);

    // nonConvertibleRoles excludes Wolf and Seer, but not Villager/Fool/Cultist.
    assert_eq!(
        get_strength(
            Role::Cultist,
            &[Role::Villager, Role::Wolf, Role::Seer, Role::Fool]
        ),
        10 + 2
    );
    assert_eq!(get_strength(Role::Cultist, &Role::ALL), 10 + (45 - 14));

    assert_eq!(get_strength(Role::CultistHunter, &[]), 1);
    assert_eq!(get_strength(Role::CultistHunter, &[Role::Cultist]), 7);
    assert_eq!(
        get_strength(Role::CultistHunter, &[Role::Cultist, Role::Cultist]),
        7
    );

    assert_eq!(get_strength(Role::Mason, &[Role::Mason]), 1);
    assert_eq!(get_strength(Role::Mason, &[Role::Mason, Role::Mason]), 5);
    assert_eq!(
        get_strength(Role::Mason, &[Role::Mason, Role::Mason, Role::Mason]),
        6
    );

    assert_eq!(get_strength(Role::WolfCub, &[Role::Villager]), 10);
    for partner in [
        Role::AlphaWolf,
        Role::Wolf,
        Role::Lycan,
        Role::SnowWolf,
        Role::WildChild,
        Role::Doppelganger,
        Role::Cursed,
        Role::Traitor,
    ] {
        assert_eq!(
            get_strength(Role::WolfCub, &[partner]),
            12,
            "WolfCub should count {partner} as another wolf"
        );
    }

    assert_eq!(
        get_strength(
            Role::Barkeep,
            &[Role::Villager, Role::Villager, Role::Wolf, Role::Villager]
        ),
        4
    );
}

#[test]
fn get_role_list_structure_for_small_game() {
    let mut rng = TestRng::new(42);
    let roles = get_role_list(5, &[], &mut rng, winter()).unwrap();

    assert_eq!(roles.len(), 41);
    assert_eq!(
        roles.iter().filter(|r| WOLVES.contains(r)).count(),
        1,
        "player/5 clamped to one wolf"
    );
    assert_eq!(count_role(&roles, Role::Mason), 1 + 2);
    assert_eq!(count_role(&roles, Role::Villager), 1 + 1);
    assert_eq!(count_role(&roles, Role::Spumpkin), 0);
    assert_eq!(count_role(&roles, Role::Cultist), 0);
    assert_eq!(count_role(&roles, Role::CultistHunter), 0);
    assert_eq!(count_role(&roles, Role::Seer), 1);
    for role in Role::ALL {
        if matches!(
            role,
            Role::Wolf
                | Role::Lycan
                | Role::WolfCub
                | Role::AlphaWolf
                | Role::SnowWolf
                | Role::Spumpkin
                | Role::Cultist
                | Role::CultistHunter
                | Role::Mason
                | Role::Villager
        ) {
            continue;
        }
        assert_eq!(count_role(&roles, role), 1, "missing {role}");
    }
}

#[test]
fn get_role_list_large_game_adds_cultists() {
    let mut rng = TestRng::new(7);
    let roles = get_role_list(11, &[], &mut rng, winter()).unwrap();

    assert_eq!(roles.len(), 47);
    assert_eq!(roles.iter().filter(|r| WOLVES.contains(r)).count(), 2);
    assert_eq!(count_role(&roles, Role::Mason), 3);
    assert_eq!(count_role(&roles, Role::Villager), 1 + 2);
    assert_eq!(count_role(&roles, Role::CultistHunter), 1);
    // One from RoleConfigHelper.GetRoles plus two added in the CH branch.
    assert_eq!(count_role(&roles, Role::Cultist), 3);
}

#[test]
fn get_role_list_halloween_spumpkin_window() {
    let now = utc(2026, 10, 31, 12, 0, 0);
    let mut rng = TestRng::new(1);
    let roles = get_role_list(5, &[], &mut rng, now).unwrap();
    assert_eq!(count_role(&roles, Role::Spumpkin), 1);
    assert_eq!(roles.len(), 42);

    // Spumpkin is not on the cards outside the Oct 28-31 window.
    let mut rng = TestRng::new(1);
    let roles = get_role_list(5, &[], &mut rng, utc(2026, 10, 27, 0, 0, 0)).unwrap();
    assert_eq!(count_role(&roles, Role::Spumpkin), 0);
}

#[test]
fn get_role_list_filters_disabled_roles() {
    let mut rng = TestRng::new(3);
    let disabled = [Role::AlphaWolf, Role::Seer, Role::Mason];
    let roles = get_role_list(5, &disabled, &mut rng, winter()).unwrap();
    for role in disabled {
        assert!(!roles.contains(&role), "{role} should be disabled");
    }
    assert!(roles.iter().any(|r| WOLVES.contains(r)));
    // Seer plus the original and two extra Masons are removed. AlphaWolf is a
    // wolf-pool role and was never in the non-wolf role list.
    assert_eq!(roles.len(), 41 - 1 - 3);
}

#[test]
fn get_role_list_lone_snow_wolf_becomes_wolf() {
    // possiblewolves = [Wolf, SnowWolf]; pick SnowWolf then Wolf.
    let disabled = [Role::AlphaWolf, Role::WolfCub, Role::Lycan];
    let mut rng = PicksRng {
        picks: VecDeque::from([1, 0]),
    };
    let roles = get_role_list(5, &disabled, &mut rng, winter()).unwrap();
    assert_eq!(roles[0], Role::Wolf);
    assert!(!roles.contains(&Role::SnowWolf));
    assert_eq!(count_role(&roles, Role::Wolf), 1);
}

#[test]
fn get_role_list_wolf_error_modes_match_csharp() {
    let mut rng = TestRng::new(1);
    let all_wolves_disabled = WOLVES;
    assert_eq!(
        get_role_list(5, &all_wolves_disabled, &mut rng, winter()),
        Err(BalanceError::NoPossibleWolves)
    );

    // Only a non-Wolf wolf type: the C# loop selects the next wolf after
    // every iteration, even the last, and fails on the emptied list.
    let disabled = [Role::Wolf, Role::WolfCub, Role::Lycan, Role::SnowWolf];
    let mut rng = TestRng::new(1);
    assert_eq!(
        get_role_list(5, &disabled, &mut rng, winter()),
        Err(BalanceError::NoPossibleWolves)
    );
}

#[test]
fn is_date_anywhere_checks_three_timezones() {
    let now = utc(2026, 10, 28, 0, 30, 0);
    assert!(is_date_anywhere(28, 10, None, now));
    // now - 11h is Oct 27 13:30.
    assert!(is_date_anywhere(27, 10, None, now));
    // now + 14h is Oct 28 14:30.
    assert!(!is_date_anywhere(29, 10, None, now));

    let late = utc(2026, 10, 28, 23, 30, 0);
    assert!(is_date_anywhere(28, 10, None, late));
    assert!(is_date_anywhere(29, 10, None, late));
    assert!(!is_date_anywhere(27, 10, None, late));

    // now - 11h crosses into the previous day.
    let morning = utc(2026, 10, 28, 6, 0, 0);
    assert!(is_date_anywhere(27, 10, Some(2026), morning));
    assert!(!is_date_anywhere(27, 10, Some(2025), morning));

    // Year boundary handled by real date arithmetic.
    let new_year = utc(2027, 1, 1, 5, 0, 0);
    assert!(is_date_anywhere(31, 12, Some(2026), new_year));
    assert!(is_date_anywhere(1, 1, Some(2027), new_year));
    assert!(is_date_anywhere(1, 1, None, utc(2027, 1, 1, 5, 0, 0)));
    assert!(!is_date_anywhere(2, 1, None, utc(2027, 1, 1, 5, 0, 0)));
}

#[test]
fn balance_honors_valid_flag_and_validation_mode_quirk() {
    let now = winter();
    let flags = RoleSet::from_roles([Role::Wolf]);

    // No VALID flag and not validation mode: disabled bits are ignored.
    let mut rng = TestRng::new(11);
    let result = balance(flags, 8, true, true, false, &mut rng, now).unwrap();
    assert_eq!(result.roles.len(), 8);
    assert!(result.possible_roles.contains(&Role::Wolf));

    // VALID flag: disabled bits are honored.
    let valid_flags = flags.with_valid_flag();
    let mut rng = TestRng::new(11);
    let result = balance(valid_flags, 8, true, true, false, &mut rng, now).unwrap();
    assert_eq!(result.roles.len(), 8);
    assert!(!result.possible_roles.contains(&Role::Wolf));

    // validation_mode overrides a missing VALID flag.
    let mut rng = TestRng::new(11);
    let result = balance(flags, 8, true, true, true, &mut rng, now).unwrap();
    assert_eq!(result.roles.len(), 8);
    assert!(!result.possible_roles.contains(&Role::Wolf));
}

#[test]
fn balance_non_chaos_enforces_csharp_constraints() {
    let now = winter();
    let mut rng = TestRng::new(123);
    let result = balance(RoleSet::EMPTY, 12, false, true, false, &mut rng, now).unwrap();
    let roles = result.roles;
    assert_eq!(roles.len(), 12);
    assert!(!roles.contains(&Role::Spumpkin), "not October");
    assert!(roles.iter().any(|r| WOLVES.contains(r)));

    let non_vg_count = roles.iter().filter(|r| NON_VG.contains(r)).count();
    assert!(non_vg_count < roles.len() - non_vg_count);
    assert!(roles.iter().any(|r| !NON_VG.contains(r)));
    assert!(roles.iter().any(|r| {
        NON_VG.contains(r) && !matches!(r, Role::Sorcerer | Role::Tanner | Role::Thief)
    }));

    let village_strength: i32 = roles
        .iter()
        .filter(|r| !NON_VG.contains(r))
        .map(|r| get_strength(*r, &roles))
        .sum();
    let enemy_strength: i32 = roles
        .iter()
        .filter(|r| NON_VG.contains(r))
        .map(|r| get_strength(*r, &roles))
        .sum();
    assert!((village_strength - enemy_strength).abs() <= (12 / 4) + 1);

    let revealed = roles.iter().filter(|r| REVEALED_VG.contains(r)).count();
    assert!(revealed * 3 <= roles.len());

    let only_wolf_baddies = !roles
        .iter()
        .any(|r| matches!(r, Role::Arsonist | Role::SerialKiller | Role::Cultist));
    let kill_stopping = roles
        .iter()
        .filter(|r| {
            matches!(r, Role::Troublemaker | Role::Sandman)
                || (only_wolf_baddies && **r == Role::Blacksmith)
        })
        .count();
    assert!(kill_stopping * 4 <= roles.len());
}

fn only_allowed_flags(allowed: &[Role]) -> RoleSet {
    let mut flags = RoleSet::VALID;
    for role in Role::ALL {
        if !allowed.contains(&role) {
            flags.insert(role);
        }
    }
    flags
}

#[test]
fn balance_serial_killer_and_arsonist_require_burning_overkill() {
    let now = winter();
    let flags = only_allowed_flags(&[
        Role::Wolf,
        Role::SerialKiller,
        Role::Arsonist,
        Role::Villager,
    ]);

    // With every selected role pool containing both SK and Arsonist, chaos
    // mode rejects all assignments unless BurningOverkill is enabled.
    let mut rng = TestRng::new(5);
    assert_eq!(
        balance(flags, 10, true, false, false, &mut rng, now),
        Err(BalanceError::MaxAttempts { player_count: 10 })
    );

    let mut rng = TestRng::new(5);
    let result = balance(flags, 10, true, true, false, &mut rng, now).unwrap();
    assert_eq!(result.roles.len(), 10);
    assert!(result.roles.contains(&Role::SerialKiller));
    assert!(result.roles.contains(&Role::Arsonist));
}

#[test]
fn try_balance_checks_each_player_count() {
    let now = winter();
    let mut rng = TestRng::new(2026);
    assert!(try_balance(RoleSet::EMPTY, 35, &mut rng, now));

    // Only Wolf + forced Villagers can never satisfy the non-chaos strength
    // balance check for 5 players.
    let flags = only_allowed_flags(&[Role::Wolf]);
    let mut rng = TestRng::new(1);
    assert!(!try_balance(flags, 35, &mut rng, now));
}

#[test]
fn balance_keeps_enough_villagers_for_barkeep() {
    let now = winter();
    let mut saw_barkeep = false;
    for player_count in [5usize, 8, 10, 15, 20] {
        let expected = ((player_count + 2) / 4).max(2);
        for seed in 1..=100 {
            let mut rng = TestRng::new(seed);
            let result = balance(
                RoleSet::EMPTY,
                player_count,
                false,
                true,
                false,
                &mut rng,
                now,
            )
            .unwrap_or_else(|error| panic!("{player_count} players seed {seed}: {error}"));
            if result.roles.contains(&Role::Barkeep) {
                saw_barkeep = true;
                let villagers = count_role(&result.roles, Role::Villager);
                assert!(
                    villagers >= expected,
                    "{player_count} players seed {seed}: expected at least {expected} villagers, got {villagers}: {:?}",
                    result.roles
                );
            }
        }
    }
    assert!(saw_barkeep, "test should encounter Barkeep games");
}
