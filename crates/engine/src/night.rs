use crate::combat::{TransformMethod, VisitResult};
use crate::config::MediaSituation;
use crate::effect::{Effect, VoteChoice};
use crate::engine::Engine;
use crate::menu::{role_description, send_menu};
use crate::phases;
use crate::state::{Game, Player, is_pack_role, is_wolf_role};
use crate::win;
use domain::{KillMethod, QuestionType, Role};

const ALPHA_BITE_CHANCE: u32 = 20;
const HUNTER_KILL_WOLF_BASE: u32 = 30;
const HUNTER_KILL_CULT_CHANCE: u32 = 50;
const HUNTER_CONVERSION_CHANCE: u32 = 50;
const SEER_CONVERSION_CHANCE: u32 = 40;
const GA_CONVERSION_CHANCE: u32 = 60;
const DETECTIVE_CONVERSION_CHANCE: u32 = 70;
const CURSED_CONVERSION_CHANCE: u32 = 60;
const HARLOT_CONVERSION_CHANCE: u32 = 70;
const BLACKSMITH_CONVERSION_CHANCE: u32 = 75;
const ORACLE_CONVERSION_CHANCE: u32 = 50;
const SANDMAN_CONVERSION_CHANCE: u32 = 60;
const WISE_ELDER_CONVERSION_CHANCE: u32 = 30;
const PACIFIST_CONVERSION_CHANCE: u32 = 80;
const THIEF_STEAL_CHANCE: u32 = 50;
const CHEMIST_SUCCESS_CHANCE: u32 = 50;
const GRAVE_DIGGER_CONVERSION_CHANCE: u32 = 30;
const AUGUR_CONVERSION_CHANCE: u32 = 40;

fn alive_players(game: &Game) -> Vec<Player> {
    game.players
        .iter()
        .filter(|player| !player.is_dead)
        .cloned()
        .collect()
}

fn options_from_players(
    engine: &Engine,
    game: &mut Game,
    players: &[Player],
) -> Vec<(String, VoteChoice)> {
    let _ = engine;
    let mut options: Vec<(String, VoteChoice)> = players
        .iter()
        .map(|player| (player.name.clone(), VoteChoice::Player(player.id)))
        .collect();
    if game.config.shuffle_player_list && options.len() > 1 {
        game.rng.shuffle(&mut options);
    }
    options
}

pub(crate) fn send_night_actions(engine: &Engine, game: &mut Game, effects: &mut Vec<Effect>) {
    for player in &mut game.players {
        if !player.is_dead {
            player.current_question = None;
            player.choice = 0;
            player.choice2 = 0;
        }
    }

    let ids: Vec<i64> = game
        .players
        .iter()
        .filter(|player| !player.is_dead)
        .map(|player| player.id)
        .collect();
    let skip = engine.say(game, "Skip", &[]);

    for id in ids {
        let Some(player) = game.player(id).cloned() else {
            continue;
        };
        let others = alive_players(game)
            .into_iter()
            .filter(|other| other.id != id)
            .collect::<Vec<_>>();

        let mut qtype = QuestionType::Lynch;
        let mut msg = String::new();
        let mut targets: Vec<Player> = Vec::new();
        let mut add_skip = true;
        let mut add_spark = false;
        let mut send_any_menu = true;

        match player.role {
            Role::SerialKiller => {
                targets = others;
                msg = engine.say(game, "AskKill", &[]);
                qtype = QuestionType::SerialKill;
            }
            Role::Harlot => {
                targets = others;
                msg = engine.say(game, "AskVisit", &[]);
                qtype = QuestionType::Visit;
            }
            Role::Fool | Role::Seer | Role::Sorcerer | Role::Oracle => {
                targets = others;
                msg = engine.say(game, "AskSee", &[]);
                qtype = QuestionType::See;
            }
            Role::GuardianAngel => {
                targets = others;
                msg = engine.say(game, "AskGuard", &[]);
                qtype = QuestionType::Guard;
            }
            Role::Wolf | Role::AlphaWolf | Role::WolfCub | Role::Lycan => {
                if !game.silver_spread {
                    targets = others
                        .into_iter()
                        .filter(|other| !is_pack_role(other.role) && other.role != Role::SnowWolf)
                        .collect();
                    msg = engine.say(game, "AskEat", &[]);
                    let others_wolves: Vec<String> = game
                        .players
                        .iter()
                        .filter(|other| {
                            other.id != id
                                && !other.is_dead
                                && is_pack_role(other.role)
                                && !other.drunk
                        })
                        .map(|other| other.mention())
                        .collect();
                    if !others_wolves.is_empty() {
                        let separator = format!(" {} ", engine.say(game, "And", &[]).trim());
                        let joined = others_wolves.join(&separator);
                        let discuss = engine.say(game, "DiscussWith", &[&joined]);
                        msg.push_str(&discuss);
                    }
                    qtype = QuestionType::Kill;
                } else {
                    send_any_menu = false;
                }
            }
            Role::Cultist => {
                targets = others
                    .into_iter()
                    .filter(|other| other.role != Role::Cultist)
                    .collect();
                msg = engine.say(game, "AskConvert", &[]);
                let other_cults: Vec<String> = game
                    .players
                    .iter()
                    .filter(|other| other.id != id && !other.is_dead && other.role == Role::Cultist)
                    .map(|other| other.mention())
                    .collect();
                if !other_cults.is_empty() {
                    let and = engine.say(game, "And", &[]);
                    let joined = other_cults.join(&and);
                    let discuss = engine.say(game, "DiscussWith", &[&joined]);
                    msg.push_str(&discuss);
                }
                qtype = QuestionType::Convert;
            }
            Role::CultistHunter => {
                targets = others;
                msg = engine.say(game, "AskHunt", &[]);
                qtype = QuestionType::Hunt;
            }
            Role::WildChild => {
                if game.day == 1 {
                    targets = others;
                    msg = engine.say(game, "AskRoleModel", &[]);
                    qtype = QuestionType::RoleModel;
                    add_skip = false;
                } else {
                    if let Some(me) = game.player_mut(id) {
                        me.choice = -1;
                    }
                    send_any_menu = false;
                }
            }
            Role::Doppelganger => {
                if game.day == 1 {
                    targets = others;
                    msg = engine.say(game, "AskDoppelganger", &[]);
                    qtype = QuestionType::RoleModel;
                    add_skip = false;
                } else {
                    if let Some(me) = game.player_mut(id) {
                        me.choice = -1;
                    }
                    send_any_menu = false;
                }
            }
            Role::Cupid => {
                if game.day == 1 {
                    targets = alive_players(game);
                    msg = engine.say(game, "AskCupid1", &[]);
                    qtype = QuestionType::Lover1;
                    add_skip = false;
                } else {
                    if let Some(me) = game.player_mut(id) {
                        me.choice = -1;
                    }
                    send_any_menu = false;
                }
            }
            Role::Thief => {
                let thief_full = game
                    .config
                    .group()
                    .contains(domain::GroupConfig::THIEF_FULL);
                if (!thief_full && game.day == 1) || thief_full {
                    targets = others;
                    msg = engine.say(game, "AskThief", &[]);
                    qtype = QuestionType::Thief;
                    add_skip = thief_full;
                } else {
                    if let Some(me) = game.player_mut(id) {
                        me.choice = -1;
                    }
                    send_any_menu = false;
                }
            }
            Role::Chemist => {
                if player.has_used_ability {
                    targets = others;
                    msg = engine.say(game, "AskChemist", &[]);
                    qtype = QuestionType::Chemistry;
                } else {
                    if let Some(me) = game.player_mut(id) {
                        me.has_used_ability = true;
                        me.choice = -1;
                    }
                    let text = engine.say(game, "ChemistBrewing", &[]);
                    effects.push(Effect::send(id, text));
                    send_any_menu = false;
                }
            }
            Role::SnowWolf => {
                if !game.silver_spread {
                    targets = others
                        .into_iter()
                        .filter(|other| !is_pack_role(other.role) && !other.frozen)
                        .collect();
                    msg = engine.say(game, "AskFreeze", &[]);
                    qtype = QuestionType::Freeze;
                } else {
                    send_any_menu = false;
                }
            }
            Role::Arsonist => {
                targets = others.into_iter().filter(|other| !other.doused).collect();
                let already: Vec<String> = game
                    .players
                    .iter()
                    .filter(|other| !other.is_dead && other.doused)
                    .map(|other| other.mention())
                    .collect();
                if already.is_empty() {
                    msg = engine.say(game, "AskArsonistNoDoused", &[]);
                } else {
                    let list = engine.say(game, "AlreadyDousedList", &[&already.join(", ")]);
                    msg = format!("{}\n{}", engine.say(game, "AskArsonist", &[]), list);
                    add_spark = true;
                }
                qtype = QuestionType::Douse;
            }
            Role::GraveDigger => {
                let dug: Vec<i64> = game
                    .players
                    .iter()
                    .filter(|other| {
                        other.is_dead
                            && !other.fled
                            && !other.died_by_flee_or_idle
                            && !game.dug_players.contains(&other.id)
                    })
                    .map(|other| other.id)
                    .collect();
                if let Some(me) = game.player_mut(id) {
                    me.dug_graves_last_night = dug.len() as u32;
                    me.choice = -1;
                }
                if dug.is_empty() {
                    let text = engine.say(game, "DigNoGraves", &[]);
                    effects.push(Effect::send(id, text));
                } else {
                    let names: Vec<String> = dug
                        .iter()
                        .map(|dead_id| game.player_mention(*dead_id))
                        .collect();
                    let joined = names.join(&engine.say(game, "And", &[]));
                    let text = engine.say(game, "DigGraves", &[&joined]);
                    effects.push(Effect::send(id, text));
                    game.dug_players.extend(dug);
                }
                send_any_menu = false;
            }
            _ => {
                send_any_menu = false;
            }
        }

        if player.drunk {
            if let Some(me) = game.player_mut(id) {
                me.choice = -1;
            }
            continue;
        }
        if !send_any_menu || msg.is_empty() || targets.is_empty() {
            if msg.is_empty()
                && let Some(me) = game.player_mut(id)
            {
                me.choice = -1;
            }
            continue;
        }

        let mut options = options_from_players(engine, game, &targets);
        if add_spark {
            let spark = engine.say(game, "Spark", &[]);
            options.push((spark, VoteChoice::Spark));
        }
        effects.extend(send_menu(game, id, qtype, msg, options, add_skip, &skip));
    }

    game.silver_spread = false;
    for player in &mut game.players {
        player.drunk = false;
        player.frozen = false;
        player.burning = false;
    }
}

pub(crate) fn resolve_night(engine: &Engine, game: &mut Game, now: i64, effects: &mut Vec<Effect>) {
    if game.state != domain::GameState::Running || game.time != domain::GameTime::Night {
        return;
    }
    game.awaiting_hunter = false;
    for player in &mut game.players {
        player.current_question = None;
    }

    let mut ga_choice = alive_players(game)
        .into_iter()
        .find(|p| p.role == Role::GuardianAngel && p.choice != 0 && p.choice != -1)
        .map(|p| (p.id, p.choice));

    if resolve_snow_wolf(engine, game, ga_choice, effects) {
        // Freezing the Guardian Angel disables their protection for tonight.
        ga_choice = None;
    }
    resolve_arsonist(engine, game, ga_choice, effects);
    let wolves_acted = resolve_wolves(engine, game, ga_choice, effects);
    resolve_serial_killer(engine, game, ga_choice, effects);
    resolve_cult_hunter(engine, game, effects);
    resolve_cult(engine, game, wolves_acted, effects);
    resolve_chemist(engine, game, effects);
    resolve_barkeep(engine, game, effects);
    resolve_harlot(engine, game, effects);
    resolve_seers(engine, game, effects);
    resolve_augur(engine, game, effects);
    resolve_guardian_angel(engine, game, ga_choice, effects);
    engine.check_role_changes(game, false, effects);
    resolve_chef(engine, game, wolves_acted, effects);
    resolve_thief(engine, game, effects);

    // Night death notifications.
    let dead_last_night: Vec<Player> = game
        .players
        .iter()
        .filter(|player| player.died_last_night)
        .cloned()
        .collect();
    if !dead_last_night.is_empty() {
        let burn_victims: Vec<Player> = dead_last_night
            .iter()
            .filter(|p| p.killed_by_role == Some(Role::Arsonist) && !p.died_by_visiting_victim)
            .cloned()
            .collect();
        if !burn_victims.is_empty() && game.config.show_roles_death() {
            let lines: Vec<String> = burn_victims
                .iter()
                .map(|p| {
                    let desc = role_description(&engine.locale, &mut game.rng, p.role);
                    format!("{} {} {desc}", p.mention(), engine.say(game, "Was", &[]))
                })
                .collect();
            let text = engine.say(game, "Burning", &[&lines.join("\n")]);
            effects.push(Effect::send(game.chat_id, text));
        }
        for dead in &dead_last_night {
            if dead.killed_by_role == Some(Role::Arsonist) && !dead.died_by_visiting_victim {
                continue;
            }
            let text = night_death_message(engine, game, dead);
            if !text.is_empty() {
                effects.push(Effect::send(game.chat_id, text));
            }
        }
    } else {
        let text = engine.say(game, "NoAttack", &[]);
        effects.push(Effect::send(game.chat_id, text));
    }

    // Delayed Hunter shots from night deaths.
    let night_hunters: Vec<i64> = game
        .hunter_shots
        .iter()
        .copied()
        .filter(|id| {
            game.player(*id)
                .is_some_and(|p| p.current_question.is_none() && p.died_last_night)
        })
        .collect();
    for hunter_id in night_hunters {
        engine.send_hunter_shot_menu(game, hunter_id, KillMethod::Eat, effects);
    }
    if phases_has_pending_hunters(game) {
        game.awaiting_hunter = true;
        crate::engine::set_phase_timer(game, now + 30, effects);
        return;
    }
    finish_night(engine, game, now, effects);
}

fn phases_has_pending_hunters(game: &Game) -> bool {
    game.hunter_shots.iter().any(|id| {
        game.player(*id)
            .is_some_and(|p| p.current_question == Some(QuestionType::HunterKill))
    })
}

pub(crate) fn continue_after_night_hunters(
    engine: &Engine,
    game: &mut Game,
    now: i64,
    effects: &mut Vec<Effect>,
) {
    finish_night(engine, game, now, effects);
}

fn finish_night(engine: &Engine, game: &mut Game, now: i64, effects: &mut Vec<Effect>) {
    if game.state != domain::GameState::Running {
        return;
    }
    engine.check_role_changes(game, false, effects);
    if win::check_for_game_end(engine, game, false, now, effects) {
        return;
    }
    for player in &mut game.players {
        player.died_last_night = false;
        player.killed_last_night = 0;
        player.was_saved_last_night = false;
        player.choice = 0;
        player.choice2 = 0;
        player.votes = 0;
        player.voted_by.clear();
        player.visiting_same_night_count = 0;
        player.being_visited_same_night_count = 0;
        player.action_tracked = false;
    }
    phases::start_day(engine, game, now, effects);
}

fn resolve_snow_wolf(
    engine: &Engine,
    game: &mut Game,
    ga_choice: Option<(i64, i64)>,
    effects: &mut Vec<Effect>,
) -> bool {
    let Some(snow) = alive_players(game)
        .into_iter()
        .find(|p| p.role == Role::SnowWolf)
    else {
        return false;
    };
    if snow.choice == 0 || snow.choice == -1 {
        return false;
    }
    let target_id = snow.choice;
    let Some(target) = game.player(target_id).cloned() else {
        return false;
    };
    if target.is_dead {
        return false;
    }
    if let VisitResult::Success = engine.visit_player(game, snow.id, target_id, effects) {
        let ga_saved = ga_choice.map(|(_, choice)| choice) == Some(target_id);
        if target.role == Role::SerialKiller {
            if let Some(t) = game.player_mut(target_id) {
                t.frozen = true;
            }
            let text = engine.say(game, "SKFrozen", &[]);
            effects.push(Effect::send(target_id, text));
            let text = engine.say(game, "SuccessfulFreeze", &[&target.mention()]);
            effects.push(Effect::send(snow.id, text));
        } else if ga_saved {
            if let Some(t) = game.player_mut(target_id) {
                t.was_saved_last_night = true;
            }
            let text = engine.say(game, "GuardBlockedSnowWolf", &[&target.mention()]);
            effects.push(Effect::send(snow.id, text));
        } else if target.role == Role::Hunter {
            if game.rng.chance(50) {
                if let Some(t) = game.player_mut(target_id) {
                    t.frozen = true;
                }
                let text = engine.say(game, "DefaultFrozen", &[]);
                effects.push(Effect::send(target_id, text));
                let text = engine.say(game, "SuccessfulFreeze", &[&target.mention()]);
                effects.push(Effect::send(snow.id, text));
            } else {
                engine.kill_player(
                    game,
                    snow.id,
                    Some(KillMethod::HunterShot),
                    &[target_id],
                    true,
                    false,
                    true,
                    Some(Role::Hunter),
                    false,
                    &[],
                    effects,
                );
            }
        } else {
            if let Some(t) = game.player_mut(target_id) {
                t.frozen = true;
            }
            let dug = game
                .player(target_id)
                .map(|p| p.dug_graves_last_night)
                .unwrap_or(0);
            let key = match target.role {
                Role::Harlot => "HarlotFrozen",
                Role::Chemist => "ChemistFrozen",
                Role::Cultist => "CultistFrozen",
                Role::CultistHunter => "CHFrozen",
                Role::Fool | Role::Seer | Role::Sorcerer | Role::Oracle | Role::Augur => {
                    "SeeingFrozen"
                }
                Role::GuardianAngel => "GAFrozen",
                Role::Thief => "ThiefFrozen",
                Role::GraveDigger if dug > 0 => "GraveDiggerFrozen",
                Role::Chef => "ChefFrozen",
                Role::Barkeep => "BarkeepFrozen",
                Role::Arsonist => "ArsonistNotFrozen",
                _ => "DefaultFrozen",
            };
            let text = engine.say(game, key, &[]);
            effects.push(Effect::send(target_id, text));
            let text = engine.say(game, "SuccessfulFreeze", &[&target.mention()]);
            effects.push(Effect::send(snow.id, text));
            if target.role == Role::GraveDigger
                && dug > 0
                && let Some(t) = game.player_mut(target_id)
            {
                t.dug_graves_last_night = 0;
            }
            if target.role == Role::GuardianAngel {
                return true;
            }
        }
    }
    false
}

fn resolve_arsonist(
    engine: &Engine,
    game: &mut Game,
    ga_choice: Option<(i64, i64)>,
    effects: &mut Vec<Effect>,
) {
    let Some(arsonist) = alive_players(game)
        .into_iter()
        .find(|p| p.role == Role::Arsonist)
    else {
        return;
    };
    if arsonist.choice == -2 {
        let burning_ids: Vec<i64> = game
            .players
            .iter()
            .filter(|p| !p.is_dead && p.doused && p.role != Role::Arsonist)
            .map(|p| p.id)
            .collect();
        let protected: Vec<i64> = burning_ids
            .iter()
            .copied()
            .filter(|id| ga_choice.map(|(_, g)| g) == Some(*id))
            .collect();
        let simultaneous: Vec<i64> = burning_ids
            .iter()
            .copied()
            .filter(|id| !protected.contains(id))
            .collect();
        for burn_id in burning_ids {
            if ga_choice.map(|(_, g)| g) == Some(burn_id) {
                if let Some(burn) = game.player_mut(burn_id) {
                    burn.was_saved_last_night = true;
                }
                continue;
            }
            engine.kill_player(
                game,
                burn_id,
                Some(KillMethod::Burn),
                &[arsonist.id],
                true,
                false,
                false,
                Some(Role::Arsonist),
                false,
                &simultaneous,
                effects,
            );
            if let Some(burn) = game.player_mut(burn_id) {
                burn.doused = false;
                burn.burning = true;
            }
            let text = engine.say(game, "Burn", &[]);
            engine.send_with_situation(game, effects, burn_id, MediaSituation::Burn, text);
        }
    } else if arsonist.choice > 0 {
        let target_id = arsonist.choice;
        if game.player(target_id).is_some_and(|p| !p.is_dead)
            && engine.visit_player(game, arsonist.id, target_id, effects) == VisitResult::Success
        {
            let target_name = game.player_mention(target_id);
            if let Some(target) = game.player_mut(target_id) {
                target.doused = true;
            }
            let text = engine.say(game, "Doused", &[&target_name]);
            effects.push(Effect::send(arsonist.id, text));
        }
    }
}

fn resolve_wolves(
    engine: &Engine,
    game: &mut Game,
    ga_choice: Option<(i64, i64)>,
    effects: &mut Vec<Effect>,
) -> bool {
    let vote_wolves: Vec<Player> = game
        .players
        .iter()
        .filter(|p| !p.is_dead && !p.drunk && is_pack_role(p.role))
        .cloned()
        .collect();
    if vote_wolves.is_empty() {
        game.wolf_cub_killed = false;
        return false;
    }
    let acted = vote_wolves.iter().any(|w| w.choice != 0 && w.choice != -1);
    let had_second_kill = game.wolf_cub_killed;

    let count_choices = |field: u8, exclude: i64| -> i64 {
        let mut counts: Vec<(i64, u32)> = Vec::new();
        for wolf in &vote_wolves {
            let choice = if field == 1 {
                wolf.choice
            } else {
                wolf.choice2
            };
            if choice <= 0 || choice == exclude {
                continue;
            }
            if let Some(entry) = counts.iter_mut().find(|(id, _)| *id == choice) {
                entry.1 += 1;
            } else {
                counts.push((choice, 1));
            }
        }
        counts
            .into_iter()
            .max_by_key(|(_, count)| *count)
            .map(|(id, _)| id)
            .unwrap_or(0)
    };

    let first_choice = count_choices(1, 0);
    if first_choice > 0 {
        resolve_wolf_target(engine, game, first_choice, 0, ga_choice, effects);
    }
    if had_second_kill && acted {
        let second_choice = count_choices(2, first_choice);
        if second_choice > 0 {
            resolve_wolf_target(
                engine,
                game,
                second_choice,
                first_choice,
                ga_choice,
                effects,
            );
        }
    }

    // Grave Digger may be spotted by the pack.
    if let Some(gd) = alive_players(game)
        .into_iter()
        .find(|p| p.role == Role::GraveDigger && p.dug_graves_last_night > 0)
    {
        let spot_chance = ((20.0
            + (30.0 - 30.0 * 0.5_f64.powi(gd.dug_graves_last_night as i32 - 1)))
            / 2.0) as u32;
        if game.rng.chance(spot_chance) {
            let pack_ids: Vec<i64> = alive_players(game)
                .into_iter()
                .filter(|p| is_pack_role(p.role))
                .map(|p| p.id)
                .collect();
            engine.kill_player(
                game,
                gd.id,
                Some(KillMethod::Spotted),
                &pack_ids,
                true,
                false,
                true,
                Some(Role::Wolf),
                true,
                &[],
                effects,
            );
            let text = engine.say(game, "WolvesSpotted", &[&gd.mention()]);
            for wolf_id in pack_ids {
                effects.push(Effect::send(wolf_id, text.clone()));
            }
            let text = engine.say(game, "WolvesSpottedYou", &[]);
            engine.send_with_situation(game, effects, gd.id, MediaSituation::WolvesSpotted, text);
        }
    }

    game.wolf_cub_killed = false;
    acted
}

fn resolve_wolf_target(
    engine: &Engine,
    game: &mut Game,
    target_id: i64,
    second_choice: i64,
    ga_choice: Option<(i64, i64)>,
    effects: &mut Vec<Effect>,
) {
    let Some(target) = game.player(target_id).cloned() else {
        return;
    };
    let vote_wolves: Vec<Player> = game
        .players
        .iter()
        .filter(|p| !p.is_dead && !p.drunk && is_pack_role(p.role))
        .cloned()
        .collect();
    if vote_wolves.is_empty() {
        return;
    }
    let visitor = vote_wolves[game.rng.next_usize(vote_wolves.len())].clone();
    let bitten =
        vote_wolves.iter().any(|w| w.role == Role::AlphaWolf) && game.rng.chance(ALPHA_BITE_CHANCE);
    let alpha_name = vote_wolves
        .iter()
        .find(|w| w.role == Role::AlphaWolf)
        .map(|p| p.mention())
        .unwrap_or_default();

    let result = engine.visit_player(game, visitor.id, target_id, effects);
    match result {
        VisitResult::Success => {
            if ga_choice.map(|(_, g)| g) == Some(target_id) {
                let text = engine.say(game, "GuardBlockedWolf", &[&target.mention()]);
                for wolf in &vote_wolves {
                    effects.push(Effect::send(wolf.id, text.clone()));
                }
                if let Some(t) = game.player_mut(target_id) {
                    t.was_saved_last_night = true;
                }
                return;
            }
            match target.role {
                Role::Cursed => {
                    engine.transform(
                        game,
                        target_id,
                        Role::Wolf,
                        TransformMethod::BiteCursed,
                        None,
                        None,
                        None,
                        None,
                        effects,
                    );
                }
                Role::Drunk => {
                    if bitten {
                        engine.bite_player(game, target_id, &alpha_name, effects);
                    } else {
                        engine.kill_player(
                            game,
                            target_id,
                            Some(KillMethod::Eat),
                            &vote_wolves.iter().map(|w| w.id).collect::<Vec<_>>(),
                            true,
                            false,
                            false,
                            Some(Role::Wolf),
                            false,
                            &[],
                            effects,
                        );
                        let text = engine.say(game, "WolvesEatYou", &[]);
                        engine.send_with_situation(
                            game,
                            effects,
                            target_id,
                            MediaSituation::WolvesEat,
                            text,
                        );
                        let second_name = if second_choice > 0 {
                            target_mention(game, second_choice)
                        } else {
                            None
                        };
                        for wolf in &vote_wolves {
                            let msg = if let Some(second_name) = &second_name {
                                engine.say(
                                    game,
                                    "WolvesEatDrunkBlockSecondKill",
                                    &[&target.mention(), second_name],
                                )
                            } else {
                                engine.say(game, "WolvesEatDrunk", &[&target.mention()])
                            };
                            effects.push(Effect::send(wolf.id, msg));
                            if let Some(w) = game.player_mut(wolf.id) {
                                w.drunk = true;
                            }
                        }
                    }
                }
                Role::Hunter => {
                    let chance = HUNTER_KILL_WOLF_BASE
                        .saturating_add((vote_wolves.len().saturating_sub(1) as u32) * 20);
                    if game.rng.chance(chance) {
                        let shot_wolf = vote_wolves[game.rng.next_usize(vote_wolves.len())].clone();
                        if vote_wolves.len() > 1 {
                            engine.kill_player(
                                game,
                                target_id,
                                Some(KillMethod::Eat),
                                &vote_wolves.iter().map(|w| w.id).collect::<Vec<_>>(),
                                true,
                                false,
                                false,
                                Some(Role::Wolf),
                                false,
                                &[],
                                effects,
                            );
                        }
                        engine.kill_player(
                            game,
                            shot_wolf.id,
                            Some(KillMethod::HunterShot),
                            &[target_id],
                            true,
                            false,
                            true,
                            Some(Role::Hunter),
                            false,
                            &[],
                            effects,
                        );
                    } else if bitten {
                        engine.bite_player(game, target_id, &alpha_name, effects);
                    } else {
                        engine.kill_player(
                            game,
                            target_id,
                            Some(KillMethod::Eat),
                            &vote_wolves.iter().map(|w| w.id).collect::<Vec<_>>(),
                            true,
                            false,
                            false,
                            Some(Role::Wolf),
                            false,
                            &[],
                            effects,
                        );
                        let text = engine.say(game, "WolvesEatYou", &[]);
                        engine.send_with_situation(
                            game,
                            effects,
                            target_id,
                            MediaSituation::WolvesEat,
                            text,
                        );
                    }
                }
                Role::SerialKiller => {
                    if bitten {
                        engine.bite_player(game, target_id, &alpha_name, effects);
                    } else {
                        engine.kill_player(
                            game,
                            target_id,
                            Some(KillMethod::Eat),
                            &vote_wolves.iter().map(|w| w.id).collect::<Vec<_>>(),
                            true,
                            false,
                            false,
                            Some(Role::Wolf),
                            false,
                            &[],
                            effects,
                        );
                        let text = engine.say(game, "WolvesEatYou", &[]);
                        engine.send_with_situation(
                            game,
                            effects,
                            target_id,
                            MediaSituation::WolvesEat,
                            text,
                        );
                    }
                }
                Role::WiseElder => {
                    if bitten {
                        engine.bite_player(game, target_id, &alpha_name, effects);
                    } else if target.has_used_ability {
                        engine.kill_player(
                            game,
                            target_id,
                            Some(KillMethod::Eat),
                            &vote_wolves.iter().map(|w| w.id).collect::<Vec<_>>(),
                            true,
                            false,
                            false,
                            Some(Role::Wolf),
                            false,
                            &[],
                            effects,
                        );
                        let text = engine.say(game, "WolvesEatYou", &[]);
                        engine.send_with_situation(
                            game,
                            effects,
                            target_id,
                            MediaSituation::WolvesEat,
                            text,
                        );
                    } else {
                        if let Some(elder) = game.player_mut(target_id) {
                            elder.has_used_ability = true;
                        }
                        let msg =
                            engine.say(game, "WolvesTriedToEatWiseElder", &[&target.mention()]);
                        for wolf in &vote_wolves {
                            effects.push(Effect::send(wolf.id, msg.clone()));
                        }
                        let msg = engine.say(game, "WolvesAteWiseElderPM", &[]);
                        effects.push(Effect::send(target_id, msg));
                    }
                }
                Role::Traitor => {
                    if bitten {
                        engine.bite_player(game, target_id, &alpha_name, effects);
                    } else {
                        engine.kill_player(
                            game,
                            target_id,
                            Some(KillMethod::Eat),
                            &vote_wolves.iter().map(|w| w.id).collect::<Vec<_>>(),
                            true,
                            false,
                            false,
                            Some(Role::Wolf),
                            false,
                            &[],
                            effects,
                        );
                        let text = engine.say(game, "WolvesEatYou", &[]);
                        engine.send_with_situation(
                            game,
                            effects,
                            target_id,
                            MediaSituation::WolvesEat,
                            text,
                        );
                    }
                }
                _ => {
                    if bitten {
                        engine.bite_player(game, target_id, &alpha_name, effects);
                    } else {
                        engine.kill_player(
                            game,
                            target_id,
                            Some(KillMethod::Eat),
                            &vote_wolves.iter().map(|w| w.id).collect::<Vec<_>>(),
                            true,
                            false,
                            false,
                            Some(Role::Wolf),
                            false,
                            &[],
                            effects,
                        );
                        let text = engine.say(game, "WolvesEatYou", &[]);
                        engine.send_with_situation(
                            game,
                            effects,
                            target_id,
                            MediaSituation::WolvesEat,
                            text,
                        );
                    }
                }
            }
        }
        VisitResult::Fail => match target.role {
            Role::Harlot => {
                let msg = engine.say(game, "HarlotNotHome", &[&target.mention()]);
                for wolf in &vote_wolves {
                    effects.push(Effect::send(wolf.id, msg.clone()));
                }
            }
            Role::GraveDigger => {
                let msg = engine.say(game, "GraveDiggerNotHome", &[&target.mention()]);
                for wolf in &vote_wolves {
                    effects.push(Effect::send(wolf.id, msg.clone()));
                }
            }
            _ => {}
        },
        VisitResult::VisitorDied => {
            if target.burning {
                let msg = engine.say(
                    game,
                    "WolvesVisitBurn",
                    &[&target.mention(), &visitor.mention()],
                );
                for wolf in &vote_wolves {
                    effects.push(Effect::send(wolf.id, msg.clone()));
                }
            } else if target.role == Role::GraveDigger {
                let msg = engine.say(
                    game,
                    "WolfFellWolves",
                    &[&target.mention(), &visitor.mention()],
                );
                for wolf in &vote_wolves {
                    effects.push(Effect::send(wolf.id, msg.clone()));
                }
            }
        }
        VisitResult::AlreadyDead | VisitResult::TargetNull => {}
    }
}

fn target_mention(game: &Game, id: i64) -> Option<String> {
    game.player(id).map(|p| p.mention())
}

fn resolve_serial_killer(
    engine: &Engine,
    game: &mut Game,
    ga_choice: Option<(i64, i64)>,
    effects: &mut Vec<Effect>,
) {
    let Some(sk) = alive_players(game)
        .into_iter()
        .find(|p| p.role == Role::SerialKiller)
    else {
        return;
    };
    if sk.frozen || sk.choice == 0 || sk.choice == -1 {
        return;
    }
    let mut target_id = sk.choice;
    if game.player(target_id).is_none_or(|p| p.is_dead) {
        return;
    }
    let mut old_skilled_name: Option<String> = None;
    let mut result = engine.visit_player(game, sk.id, target_id, effects);
    if result == VisitResult::Success
        && sk.stumbled_grave > 0
        && sk.stumbled_grave + 1 == game.day
        && game.rng.chance(50)
    {
        let candidates: Vec<i64> = game
            .players
            .iter()
            .filter(|p| p.role != Role::SerialKiller && !p.is_dead)
            .map(|p| p.id)
            .collect();
        if !candidates.is_empty() {
            old_skilled_name = Some(game.player_mention(target_id));
            target_id = candidates[game.rng.next_usize(candidates.len())];
            result = engine.visit_player(game, sk.id, target_id, effects);
        }
    }
    if result == VisitResult::Success {
        let Some(target) = game.player(target_id).cloned() else {
            return;
        };
        if let Some(old_name) = &old_skilled_name {
            let msg = engine.say(game, "KillerRandomKill", &[old_name, &target.mention()]);
            effects.push(Effect::send(sk.id, msg));
        }
        if ga_choice.map(|(_, g)| g) == Some(target_id) && target.role != Role::Harlot {
            let key = if old_skilled_name.is_some() {
                "GuardBlockedRandomKiller"
            } else {
                "GuardBlockedKiller"
            };
            let msg = engine.say(game, key, &[&target.mention()]);
            effects.push(Effect::send(sk.id, msg));
            if let Some(t) = game.player_mut(target_id) {
                t.was_saved_last_night = true;
            }
        } else {
            engine.kill_player(
                game,
                target_id,
                Some(KillMethod::SerialKilled),
                &[sk.id],
                true,
                false,
                false,
                Some(Role::SerialKiller),
                true,
                &[],
                effects,
            );
            let msg = engine.say(game, "SerialKillerKilledYou", &[]);
            engine.send_with_situation(
                game,
                effects,
                target_id,
                MediaSituation::SerialKillerKill,
                msg,
            );
        }
    }

    if let Some(gd) = alive_players(game)
        .into_iter()
        .find(|p| p.role == Role::GraveDigger && p.dug_graves_last_night > 0)
    {
        let spot_chance = ((20.0
            + (30.0 - 30.0 * 0.5_f64.powi(gd.dug_graves_last_night as i32 - 1)))
            / 2.0) as u32;
        if game.rng.chance(spot_chance) {
            engine.kill_player(
                game,
                gd.id,
                Some(KillMethod::Spotted),
                &[sk.id],
                true,
                false,
                true,
                Some(Role::SerialKiller),
                true,
                &[],
                effects,
            );
            let msg = engine.say(game, "SerialKillerSpotted", &[&gd.mention()]);
            effects.push(Effect::send(sk.id, msg));
            let msg = engine.say(game, "SerialKillerSpottedYou", &[]);
            engine.send_with_situation(
                game,
                effects,
                gd.id,
                MediaSituation::SerialKillerSpotted,
                msg,
            );
        }
    }
}

fn resolve_cult_hunter(engine: &Engine, game: &mut Game, effects: &mut Vec<Effect>) {
    let Some(hunter) = alive_players(game)
        .into_iter()
        .find(|p| p.role == Role::CultistHunter)
    else {
        return;
    };
    if hunter.frozen || hunter.choice == 0 || hunter.choice == -1 {
        return;
    }
    let target_id = hunter.choice;
    let Some(target) = game.player(target_id).cloned() else {
        return;
    };
    match engine.visit_player(game, hunter.id, target_id, effects) {
        VisitResult::Success => {
            if target.role == Role::Cultist {
                let msg = engine.say(game, "HunterFindCultist", &[&target.mention()]);
                effects.push(Effect::send(hunter.id, msg));
                let msg = engine.say(game, "CHHuntedYou", &[]);
                effects.push(Effect::send(target_id, msg));
                engine.kill_player(
                    game,
                    target_id,
                    Some(KillMethod::Hunt),
                    &[hunter.id],
                    true,
                    false,
                    false,
                    Some(Role::CultistHunter),
                    true,
                    &[],
                    effects,
                );
            } else {
                let msg = engine.say(game, "HunterFailedToFind", &[&target.mention()]);
                effects.push(Effect::send(hunter.id, msg));
            }
        }
        VisitResult::Fail => {
            let msg = engine.say(game, "HunterFailedToFind", &[&target.mention()]);
            effects.push(Effect::send(hunter.id, msg));
        }
        VisitResult::AlreadyDead => {
            let msg = engine.say(game, "HunterVisitDead", &[&target.mention()]);
            effects.push(Effect::send(hunter.id, msg));
        }
        _ => {}
    }
}

fn resolve_cult(engine: &Engine, game: &mut Game, wolves_acted: bool, effects: &mut Vec<Effect>) {
    let vote_cult: Vec<Player> = game
        .players
        .iter()
        .filter(|p| p.role == Role::Cultist && !p.is_dead && !p.frozen)
        .cloned()
        .collect();
    if vote_cult.is_empty() {
        return;
    }
    let mut counts: Vec<(i64, u32)> = Vec::new();
    for cultist in &vote_cult {
        if cultist.choice == 0 || cultist.choice == -1 {
            continue;
        }
        if let Some(entry) = counts.iter_mut().find(|(id, _)| *id == cultist.choice) {
            entry.1 += 1;
        } else {
            counts.push((cultist.choice, 1));
        }
    }
    let choice = counts
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .map(|(id, _)| id)
        .unwrap_or(0);
    if choice <= 0 || choice == -1 {
        return;
    }
    let Some(target) = game.player(choice).cloned() else {
        return;
    };
    let newbie = vote_cult
        .iter()
        .max_by_key(|p| p.day_cult)
        .cloned()
        .unwrap_or_else(|| vote_cult[0].clone());
    let newbie_name = newbie.mention();
    let target_name = target.mention();
    let cult_ids: Vec<i64> = vote_cult.iter().map(|p| p.id).collect();
    let notify_cult =
        |effects: &mut Vec<Effect>, engine: &Engine, game: &mut Game, key: &str, args: &[&str]| {
            let msg = engine.say(game, key, args);
            for id in &cult_ids {
                effects.push(Effect::send(*id, msg.clone()));
            }
        };
    let result = engine.visit_player(game, newbie.id, choice, effects);
    match result {
        VisitResult::Success => match target.role {
            Role::Hunter => {
                if game.rng.chance(HUNTER_CONVERSION_CHANCE) {
                    engine.convert_to_cult(game, choice, newbie.id, 100, effects);
                } else if game.rng.chance(HUNTER_KILL_CULT_CHANCE) {
                    engine.kill_player(
                        game,
                        newbie.id,
                        Some(KillMethod::HunterCult),
                        &[choice],
                        true,
                        false,
                        true,
                        Some(Role::Hunter),
                        true,
                        &[],
                        effects,
                    );
                    notify_cult(
                        effects,
                        engine,
                        game,
                        "CultConvertHunter",
                        &[&newbie_name, &target_name],
                    );
                } else {
                    notify_cult(
                        effects,
                        engine,
                        game,
                        "CultUnableToConvert",
                        &[&newbie_name, &target_name],
                    );
                    let msg = engine.say(game, "CultAttempt", &[]);
                    effects.push(Effect::send(choice, msg));
                }
            }
            Role::CultistHunter => {
                engine.kill_player(
                    game,
                    newbie.id,
                    Some(KillMethod::Hunt),
                    &[choice],
                    true,
                    false,
                    true,
                    Some(Role::CultistHunter),
                    true,
                    &[],
                    effects,
                );
                notify_cult(
                    effects,
                    engine,
                    game,
                    "CultConvertCultHunter",
                    &[&newbie_name, &target_name],
                );
                let count = game
                    .players
                    .iter()
                    .filter(|p| p.role == Role::Cultist && !p.is_dead)
                    .count();
                let msg = engine.say(
                    game,
                    "CultHunterKilledCultVisit",
                    &[&newbie_name, &count.to_string()],
                );
                effects.push(Effect::send(choice, msg));
            }
            Role::Wolf | Role::AlphaWolf | Role::WolfCub | Role::Lycan => {
                if wolves_acted {
                    notify_cult(
                        effects,
                        engine,
                        game,
                        "CultVisitEmpty",
                        &[&newbie_name, &target_name],
                    );
                } else {
                    engine.kill_player(
                        game,
                        newbie.id,
                        Some(KillMethod::VisitWolf),
                        &[choice],
                        true,
                        false,
                        true,
                        Some(Role::Wolf),
                        true,
                        &[],
                        effects,
                    );
                    notify_cult(
                        effects,
                        engine,
                        game,
                        "CultConvertWolf",
                        &[&newbie_name, &target_name],
                    );
                    let msg = engine.say(game, "CultAttempt", &[]);
                    effects.push(Effect::send(choice, msg));
                }
            }
            Role::SnowWolf => {
                if target.choice != 0 && target.choice != -1 {
                    notify_cult(
                        effects,
                        engine,
                        game,
                        "CultVisitEmpty",
                        &[&newbie_name, &target_name],
                    );
                } else {
                    engine.kill_player(
                        game,
                        newbie.id,
                        Some(KillMethod::VisitWolf),
                        &[choice],
                        true,
                        false,
                        true,
                        Some(Role::Wolf),
                        true,
                        &[],
                        effects,
                    );
                    notify_cult(
                        effects,
                        engine,
                        game,
                        "CultConvertWolf",
                        &[&newbie_name, &target_name],
                    );
                    let msg = engine.say(game, "CultAttempt", &[]);
                    effects.push(Effect::send(choice, msg));
                }
            }
            Role::GuardianAngel => {
                engine.convert_to_cult(game, choice, newbie.id, GA_CONVERSION_CHANCE, effects);
            }
            Role::Harlot => {
                engine.convert_to_cult(game, choice, newbie.id, HARLOT_CONVERSION_CHANCE, effects);
            }
            Role::Arsonist => {
                if target.choice == -1 || target.frozen {
                    engine.convert_to_cult(game, choice, newbie.id, 100, effects);
                } else {
                    notify_cult(
                        effects,
                        engine,
                        game,
                        "CultVisitEmpty",
                        &[&newbie_name, &target_name],
                    );
                }
            }
            Role::Seer => {
                engine.convert_to_cult(game, choice, newbie.id, SEER_CONVERSION_CHANCE, effects);
            }
            Role::Sorcerer => {
                engine.convert_to_cult(game, choice, newbie.id, 40, effects);
            }
            Role::Blacksmith => {
                engine.convert_to_cult(
                    game,
                    choice,
                    newbie.id,
                    BLACKSMITH_CONVERSION_CHANCE,
                    effects,
                );
            }
            Role::Detective => {
                engine.convert_to_cult(
                    game,
                    choice,
                    newbie.id,
                    DETECTIVE_CONVERSION_CHANCE,
                    effects,
                );
            }
            Role::Cursed => {
                engine.convert_to_cult(game, choice, newbie.id, CURSED_CONVERSION_CHANCE, effects);
            }
            Role::Doppelganger | Role::Thief | Role::Spumpkin => {
                engine.convert_to_cult(game, choice, newbie.id, 0, effects);
            }
            Role::Oracle => {
                engine.convert_to_cult(game, choice, newbie.id, ORACLE_CONVERSION_CHANCE, effects);
            }
            Role::Sandman => {
                engine.convert_to_cult(game, choice, newbie.id, SANDMAN_CONVERSION_CHANCE, effects);
            }
            Role::WiseElder => {
                engine.convert_to_cult(
                    game,
                    choice,
                    newbie.id,
                    WISE_ELDER_CONVERSION_CHANCE,
                    effects,
                );
            }
            Role::Pacifist => {
                engine.convert_to_cult(
                    game,
                    choice,
                    newbie.id,
                    PACIFIST_CONVERSION_CHANCE,
                    effects,
                );
            }
            Role::GraveDigger => {
                engine.convert_to_cult(
                    game,
                    choice,
                    newbie.id,
                    GRAVE_DIGGER_CONVERSION_CHANCE,
                    effects,
                );
            }
            Role::Augur => {
                engine.convert_to_cult(game, choice, newbie.id, AUGUR_CONVERSION_CHANCE, effects);
            }
            _ => {
                engine.convert_to_cult(game, choice, newbie.id, 100, effects);
            }
        },
        VisitResult::AlreadyDead => {
            if !target.burning {
                notify_cult(
                    effects,
                    engine,
                    game,
                    "CultTargetDead",
                    &[&target.mention()],
                );
            }
        }
        VisitResult::VisitorDied => match target.role {
            Role::SerialKiller => notify_cult(
                effects,
                engine,
                game,
                "CultConvertSerialKiller",
                &[&newbie_name, &target_name],
            ),
            Role::GraveDigger => notify_cult(
                effects,
                engine,
                game,
                "CultConvertGraveDigger",
                &[&newbie_name, &target_name],
            ),
            _ => {}
        },
        VisitResult::Fail => notify_cult(
            effects,
            engine,
            game,
            "CultVisitEmpty",
            &[&newbie_name, &target_name],
        ),
        VisitResult::TargetNull => {}
    }
}

fn resolve_chemist(engine: &Engine, game: &mut Game, effects: &mut Vec<Effect>) {
    let Some(chemist) = alive_players(game)
        .into_iter()
        .find(|p| p.role == Role::Chemist)
    else {
        return;
    };
    if chemist.frozen || chemist.choice == 0 || chemist.choice == -1 {
        return;
    }
    let target_id = chemist.choice;
    let Some(target) = game.player(target_id).cloned() else {
        return;
    };
    match engine.visit_player(game, chemist.id, target_id, effects) {
        VisitResult::Success => {
            if let Some(me) = game.player_mut(chemist.id) {
                me.has_used_ability = false;
            }
            if game.rng.chance(CHEMIST_SUCCESS_CHANCE) {
                engine.kill_player(
                    game,
                    target_id,
                    Some(KillMethod::Chemistry),
                    &[chemist.id],
                    true,
                    false,
                    false,
                    Some(Role::Chemist),
                    true,
                    &[],
                    effects,
                );
                let msg = engine.say(game, "ChemistVisitYouSuccess", &[]);
                effects.push(Effect::send(target_id, msg));
                let msg = engine.say(game, "ChemistSuccess", &[&target.mention()]);
                effects.push(Effect::send(chemist.id, msg));
            } else {
                engine.kill_player(
                    game,
                    chemist.id,
                    Some(KillMethod::Chemistry),
                    &[chemist.id],
                    true,
                    false,
                    false,
                    Some(Role::Chemist),
                    false,
                    &[],
                    effects,
                );
                let msg = engine.say(game, "ChemistVisitYouFail", &[&chemist.mention()]);
                effects.push(Effect::send(target_id, msg));
                let msg = engine.say(game, "ChemistFail", &[&target.mention()]);
                effects.push(Effect::send(chemist.id, msg));
            }
        }
        VisitResult::AlreadyDead => {
            let msg = engine.say(game, "ChemistTargetDead", &[&target.mention()]);
            effects.push(Effect::send(chemist.id, msg));
        }
        VisitResult::Fail => {
            let msg = engine.say(game, "ChemistTargetEmpty", &[&target.mention()]);
            effects.push(Effect::send(chemist.id, msg));
        }
        VisitResult::VisitorDied => match target.role {
            Role::SerialKiller => {
                let msg = engine.say(game, "ChemistVisitYouSK", &[&chemist.mention()]);
                effects.push(Effect::send(target_id, msg));
                let msg = engine.say(game, "ChemistSK", &[&target.mention()]);
                effects.push(Effect::send(chemist.id, msg));
            }
            Role::GraveDigger => {
                let msg = engine.say(game, "ChemistFellDigger", &[&chemist.mention()]);
                effects.push(Effect::send(target_id, msg));
                let msg = engine.say(game, "ChemistFell", &[&target.mention()]);
                effects.push(Effect::send(chemist.id, msg));
            }
            _ => {}
        },
        VisitResult::TargetNull => {}
    }
}

fn resolve_barkeep(engine: &Engine, game: &mut Game, effects: &mut Vec<Effect>) {
    let Some(barkeep) = game
        .players
        .iter()
        .find(|p| p.role == Role::Barkeep && (!p.is_dead || p.burning))
        .cloned()
    else {
        return;
    };
    if barkeep.frozen {
        return;
    }
    let go_to_bar_chance = (1000.0 / (game.players.len() as f64 + 5.0)) as u32;
    let bar_goers: Vec<i64> = game
        .players
        .iter()
        .filter(|p| !p.is_dead && p.role == Role::Villager && game.rng.chance(go_to_bar_chance))
        .map(|p| p.id)
        .collect();
    if bar_goers.is_empty() {
        let msg = engine.say(game, "BarOpenEmpty", &[]);
        effects.push(Effect::send(barkeep.id, msg));
        return;
    }
    let mut new_drunks: Vec<String> = Vec::new();
    for goer_id in &bar_goers {
        match engine.visit_player(game, *goer_id, barkeep.id, effects) {
            VisitResult::Success => {
                let visits = if let Some(goer) = game.player_mut(*goer_id) {
                    goer.bar_visits += 1;
                    goer.bar_visits
                } else {
                    0
                };
                if visits >= 3 {
                    engine.transform(
                        game,
                        *goer_id,
                        Role::Drunk,
                        TransformMethod::VisitBarTooOften,
                        None,
                        None,
                        None,
                        None,
                        effects,
                    );
                    let msg = engine.say(game, "VillagerVisitBarTurns", &[&barkeep.mention()]);
                    effects.push(Effect::send(*goer_id, msg));
                    new_drunks.push(game.player_mention(*goer_id));
                } else {
                    let msg = engine.say(game, "VillagerVisitBar", &[&visits.to_string()]);
                    effects.push(Effect::send(*goer_id, msg));
                }
            }
            VisitResult::VisitorDied => {
                let died_by_fire = game.player(*goer_id).is_some_and(|p| {
                    p.died_by_visiting_victim && p.killed_by_role == Some(Role::Arsonist)
                });
                if died_by_fire {
                    let msg = engine.say(game, "VillagerVisitBurningBar", &[]);
                    engine.send_with_situation(
                        game,
                        effects,
                        *goer_id,
                        MediaSituation::BurningBar,
                        msg,
                    );
                }
            }
            _ => {}
        }
    }
    let count = bar_goers.len().to_string();
    let mut msg = engine.say(game, "BarOpenFull", &[&count]);
    if !new_drunks.is_empty() {
        let list = new_drunks.join(", ");
        msg.push('\n');
        msg.push_str(&engine.say(game, "BarNewDrunks", &[&list]));
    }
    if game.player(barkeep.id).is_some_and(|p| !p.is_dead) {
        effects.push(Effect::send(barkeep.id, msg));
    }
}

fn resolve_harlot(engine: &Engine, game: &mut Game, effects: &mut Vec<Effect>) {
    let Some(harlot) = alive_players(game)
        .into_iter()
        .find(|p| p.role == Role::Harlot)
    else {
        return;
    };
    if harlot.frozen || harlot.choice == 0 || harlot.choice == -1 {
        return;
    }
    let target_id = harlot.choice;
    let Some(target) = game.player(target_id).cloned() else {
        return;
    };
    match engine.visit_player(game, harlot.id, target_id, effects) {
        VisitResult::Success => {
            let key = if target.role == Role::Cultist && game.rng.chance(50) {
                "HarlotDiscoverCult"
            } else {
                "HarlotVisitNonWolf"
            };
            let msg = engine.say(game, key, &[&target.mention()]);
            effects.push(Effect::send(harlot.id, msg));
            if game.player(target_id).is_some_and(|p| !p.is_dead) {
                let msg = engine.say(game, "HarlotVisitYou", &[]);
                effects.push(Effect::send(target_id, msg));
            }
        }
        VisitResult::VisitorDied => {
            if !target.burning {
                let key = match target.role {
                    Role::Wolf | Role::AlphaWolf | Role::WolfCub | Role::Lycan | Role::SnowWolf => {
                        Some("HarlotFuckWolf")
                    }
                    Role::SerialKiller => Some("HarlotFuckKiller"),
                    Role::GraveDigger => Some("HarlotFell"),
                    _ => None,
                };
                if let Some(key) = key {
                    let msg = engine.say(game, key, &[&target.mention()]);
                    effects.push(Effect::send(harlot.id, msg));
                }
            }
        }
        VisitResult::AlreadyDead => {
            let target_now = game
                .player(target_id)
                .cloned()
                .unwrap_or_else(|| target.clone());
            let killed_by_bad = target_now
                .killed_by_role
                .is_some_and(|role| is_wolf_role(role) || role == Role::SerialKiller);
            if target_now.died_last_night
                && killed_by_bad
                && !target_now.died_by_visiting_killer
                && !target_now.died_by_visiting_victim
            {
                let killed_by = target_now.killed_by_role;
                engine.kill_player(
                    game,
                    harlot.id,
                    Some(KillMethod::VisitVictim),
                    &[target_id],
                    true,
                    true,
                    false,
                    killed_by,
                    true,
                    &[],
                    effects,
                );
                if let Some(me) = game.player_mut(harlot.id) {
                    me.role_model = Some(target_id);
                }
            } else {
                let msg = engine.say(game, "HarlotVisitNotHome", &[&target.mention()]);
                effects.push(Effect::send(harlot.id, msg));
            }
        }
        VisitResult::Fail => {
            let key = if target.role == Role::GraveDigger {
                "HarlotVisitDigger"
            } else {
                "HarlotVisitNotHome"
            };
            let msg = engine.say(game, key, &[&target.mention()]);
            effects.push(Effect::send(harlot.id, msg));
        }
        VisitResult::TargetNull => {}
    }
}

fn resolve_seers(engine: &Engine, game: &mut Game, effects: &mut Vec<Effect>) {
    let seers: Vec<Player> = alive_players(game)
        .into_iter()
        .filter(|p| p.role == Role::Seer && !p.frozen)
        .collect();
    for seer in seers {
        if seer.choice == 0 || seer.choice == -1 {
            continue;
        }
        let Some(target) = game.player(seer.choice).cloned() else {
            continue;
        };
        let mut role = target.role;
        match role {
            Role::Traitor => {
                role = if game.rng.chance(50) {
                    Role::Wolf
                } else {
                    Role::Villager
                };
            }
            Role::WolfCub | Role::AlphaWolf | Role::WolfMan => role = Role::Wolf,
            Role::Lycan => role = Role::Villager,
            _ => {}
        }
        let desc = role_description(&engine.locale, &mut game.rng, role);
        let msg = engine.say(game, "SeerSees", &[&target.mention(), &desc]);
        effects.push(Effect::send(seer.id, msg));
    }

    if let Some(sorcerer) = alive_players(game)
        .into_iter()
        .find(|p| p.role == Role::Sorcerer && !p.frozen)
        && sorcerer.choice != 0
        && sorcerer.choice != -1
        && let Some(target) = game.player(sorcerer.choice).cloned()
    {
        let msg = match target.role {
            Role::AlphaWolf | Role::Wolf | Role::WolfCub => {
                let desc = role_description(&engine.locale, &mut game.rng, Role::Wolf);
                engine.say(game, "SeerSees", &[&target.mention(), &desc])
            }
            Role::Seer => {
                let desc = role_description(&engine.locale, &mut game.rng, Role::Seer);
                engine.say(game, "SeerSees", &[&target.mention(), &desc])
            }
            Role::SnowWolf => {
                let desc = role_description(&engine.locale, &mut game.rng, Role::SnowWolf);
                engine.say(game, "SeerSees", &[&target.mention(), &desc])
            }
            _ => engine.say(game, "SorcererOther", &[&target.mention()]),
        };
        effects.push(Effect::send(sorcerer.id, msg));
    }

    if let Some(fool) = alive_players(game)
        .into_iter()
        .find(|p| p.role == Role::Fool && !p.frozen)
        && fool.choice != 0
        && fool.choice != -1
        && let Some(target) = game.player(fool.choice).cloned()
    {
        let mut possible: Vec<Role> = game
            .players
            .iter()
            .filter(|p| !p.is_dead && p.id != fool.id && p.role != Role::Seer)
            .map(|p| p.role)
            .collect();
        if possible.len() > 1 {
            game.rng.shuffle(&mut possible);
            game.rng.shuffle(&mut possible);
        }
        if let Some(mut role) = possible.first().copied() {
            if is_pack_role(role) {
                role = Role::Wolf;
            }
            let desc = role_description(&engine.locale, &mut game.rng, role);
            let msg = engine.say(game, "SeerSees", &[&target.mention(), &desc]);
            effects.push(Effect::send(fool.id, msg));
        }
    }

    if let Some(oracle) = alive_players(game)
        .into_iter()
        .find(|p| p.role == Role::Oracle && !p.frozen)
        && oracle.choice != 0
        && oracle.choice != -1
        && let Some(target) = game.player(oracle.choice).cloned()
    {
        let mut possible: Vec<Role> = game
            .players
            .iter()
            .filter(|p| !p.is_dead && p.id != oracle.id && p.role != target.role)
            .map(|p| p.role)
            .collect();
        if possible.len() > 1 {
            game.rng.shuffle(&mut possible);
            game.rng.shuffle(&mut possible);
        }
        if let Some(role) = possible.first().copied() {
            let desc = role_description(&engine.locale, &mut game.rng, role);
            let msg = engine.say(game, "NegSeerSees", &[&target.mention(), &desc]);
            effects.push(Effect::send(oracle.id, msg));
        }
    }
}

fn resolve_augur(engine: &Engine, game: &mut Game, effects: &mut Vec<Effect>) {
    let Some(augur) = alive_players(game)
        .into_iter()
        .find(|p| p.role == Role::Augur && !p.frozen)
    else {
        return;
    };
    let mut possible = game.possible_roles.clone();
    if possible.len() > 1 {
        game.rng.shuffle(&mut possible);
    }
    let candidate = possible.into_iter().find(|role| {
        !augur.saw_roles.contains(role)
            && !game
                .players
                .iter()
                .any(|p| (!p.is_dead || p.died_last_night) && p.role == *role)
    });
    if let Some(mut role) = candidate {
        let apprentice_alive = game
            .players
            .iter()
            .any(|p| !p.is_dead && p.role == Role::ApprenticeSeer);
        let seer_alive = game
            .players
            .iter()
            .any(|p| !p.is_dead && p.role == Role::Seer);
        if role == Role::Seer && apprentice_alive && !seer_alive {
            role = Role::ApprenticeSeer;
        }
        let desc = role_description(&engine.locale, &mut game.rng, role);
        let msg = engine.say(game, "AugurSees", &[&desc]);
        effects.push(Effect::send(augur.id, msg));
        if let Some(me) = game.player_mut(augur.id) {
            me.saw_roles.push(role);
        }
    } else {
        let msg = engine.say(game, "AugurSeesNothing", &[]);
        effects.push(Effect::send(augur.id, msg));
    }
}

fn resolve_guardian_angel(
    engine: &Engine,
    game: &mut Game,
    ga_choice: Option<(i64, i64)>,
    effects: &mut Vec<Effect>,
) {
    let Some((ga_id, save_id)) = ga_choice else {
        return;
    };
    let Some(ga) = game.player(ga_id).cloned() else {
        return;
    };
    if ga.frozen || (ga.is_dead && !ga.died_last_night) {
        return;
    }
    let Some(save) = game.player(save_id).cloned() else {
        return;
    };
    match engine.visit_player(game, ga_id, save_id, effects) {
        VisitResult::AlreadyDead | VisitResult::Success => {
            let save_now = game.player(save_id).cloned().unwrap_or(save);
            let mut cleaned_doused = false;
            if save_now.was_saved_last_night {
                let arsonist_choice = game
                    .players
                    .iter()
                    .find(|p| p.role == Role::Arsonist)
                    .map(|p| p.choice);
                if save_now.doused && arsonist_choice == Some(-2) {
                    let msg = engine.say(game, "GuardSavedFromFire", &[&save_now.mention()]);
                    effects.push(Effect::send(ga_id, msg));
                    let msg = engine.say(game, "GuardSavedYouFromFire", &[]);
                    effects.push(Effect::send(save_id, msg));
                    if let Some(s) = game.player_mut(save_id) {
                        s.doused = false;
                    }
                } else {
                    let msg = engine.say(game, "GuardSaved", &[&save_now.mention()]);
                    effects.push(Effect::send(ga_id, msg));
                    let msg = engine.say(game, "GuardSavedYou", &[]);
                    effects.push(Effect::send(save_id, msg));
                }
            } else if save_now.doused {
                let msg = engine.say(game, "CleanDoused", &[&save_now.mention()]);
                effects.push(Effect::send(ga_id, msg));
                if let Some(s) = game.player_mut(save_id) {
                    s.doused = false;
                }
                cleaned_doused = true;
            }
            if !save_now.was_saved_last_night && !save_now.died_last_night && !cleaned_doused {
                let msg = engine.say(game, "GuardNoAttack", &[&save_now.mention()]);
                effects.push(Effect::send(ga_id, msg));
            }
        }
        VisitResult::Fail => {
            let msg = engine.say(game, "GuardEmptyHouse", &[&save.mention()]);
            effects.push(Effect::send(ga_id, msg));
        }
        VisitResult::VisitorDied => match save.role {
            Role::Wolf | Role::AlphaWolf | Role::WolfCub | Role::Lycan | Role::SnowWolf => {
                let msg = engine.say(game, "GuardWolf", &[]);
                effects.push(Effect::send(ga_id, msg));
            }
            Role::SerialKiller => {
                let msg = engine.say(game, "GuardKiller", &[]);
                effects.push(Effect::send(ga_id, msg));
            }
            Role::GraveDigger => {
                let msg = engine.say(game, "GAFell", &[&save.mention()]);
                effects.push(Effect::send(ga_id, msg));
            }
            _ => {}
        },
        VisitResult::TargetNull => {}
    }
}

fn resolve_chef(engine: &Engine, game: &mut Game, wolves_acted: bool, effects: &mut Vec<Effect>) {
    let Some(chef) = alive_players(game)
        .into_iter()
        .find(|p| p.role == Role::Chef)
    else {
        return;
    };
    let Some(target) = game
        .players
        .iter()
        .find(|p| p.action_tracked && (!p.is_dead || p.died_last_night))
        .cloned()
    else {
        return;
    };
    let wolf_left_house = is_pack_role(target.role) && wolves_acted;
    let left_house = (target.role == Role::GraveDigger && target.dug_graves_last_night > 0)
        || (target.role == Role::Arsonist && target.choice == -2)
        || wolf_left_house
        || target.visiting_same_night_count > 0;
    let visitors = target.being_visited_same_night_count;
    let msg = if left_house {
        if visitors > 1 {
            engine.say(
                game,
                "ActionTrackNotHomeVisitedByMul",
                &[&target.mention(), &visitors.to_string()],
            )
        } else if visitors == 1 {
            engine.say(game, "ActionTrackNotHomeVisitedByOne", &[&target.mention()])
        } else {
            engine.say(game, "ActionTrackNotHomeNotVisited", &[&target.mention()])
        }
    } else if visitors > 1 {
        engine.say(
            game,
            "ActionTrackHomeVisitedByMul",
            &[&target.mention(), &visitors.to_string()],
        )
    } else if visitors == 1 {
        engine.say(game, "ActionTrackHomeVisitedByOne", &[&target.mention()])
    } else {
        engine.say(game, "ActionTrackHomeNotVisited", &[&target.mention()])
    };
    effects.push(Effect::send(chef.id, msg));
}

fn resolve_thief(engine: &Engine, game: &mut Game, effects: &mut Vec<Effect>) {
    let Some(thief) = alive_players(game)
        .into_iter()
        .find(|p| p.role == Role::Thief)
    else {
        return;
    };
    let thief_full = game
        .config
        .group()
        .contains(domain::GroupConfig::THIEF_FULL);
    if !thief_full {
        if game.day != 1 {
            return;
        }
        let target_id = if thief.choice != 0 && thief.choice != -1 {
            thief.choice
        } else {
            let candidates: Vec<i64> = game
                .players
                .iter()
                .filter(|p| !p.is_dead && p.id != thief.id)
                .map(|p| p.id)
                .collect();
            if candidates.is_empty() {
                return;
            }
            let pick = candidates[game.rng.next_usize(candidates.len())];
            let name = game.player_mention(pick);
            let msg = engine.say(game, "ThiefStealChosen", &[&name]);
            effects.push(Effect::send(thief.id, msg));
            pick
        };
        if game.player(target_id).is_none_or(|p| p.is_dead) {
            return;
        }
        let result = engine.visit_player(game, thief.id, target_id, effects);
        if result == VisitResult::Success {
            engine.steal_role(game, thief.id, target_id, effects);
        }
        return;
    }
    if thief.frozen {
        return;
    }
    if thief.choice == 0 || thief.choice == -1 {
        return;
    }
    let target_id = thief.choice;
    let Some(target) = game.player(target_id).cloned() else {
        return;
    };
    match engine.visit_player(game, thief.id, target_id, effects) {
        VisitResult::Success => {
            let stealable = game.rng.chance(THIEF_STEAL_CHANCE)
                && !is_pack_role(target.role)
                && target.role != Role::Cultist
                && target.role != Role::SnowWolf;
            if stealable {
                engine.steal_role(game, thief.id, target_id, effects);
            } else {
                let msg = engine.say(game, "ThiefStealFailed", &[&target.mention()]);
                effects.push(Effect::send(thief.id, msg));
            }
        }
        VisitResult::VisitorDied => {
            if !target.burning && target.role == Role::GraveDigger {
                let msg = engine.say(game, "ThiefFell", &[&target.mention()]);
                effects.push(Effect::send(thief.id, msg));
            } else if target.role == Role::SerialKiller {
                let msg = engine.say(game, "StealKiller", &[]);
                effects.push(Effect::send(thief.id, msg));
            }
        }
        VisitResult::Fail => {
            let msg = engine.say(game, "ThiefStealFailed", &[&target.mention()]);
            effects.push(Effect::send(thief.id, msg));
        }
        VisitResult::AlreadyDead => {
            let msg = engine.say(game, "ThiefStealDead", &[&target.mention()]);
            effects.push(Effect::send(thief.id, msg));
        }
        VisitResult::TargetNull => {}
    }
}

fn night_death_message(engine: &Engine, game: &mut Game, dead: &Player) -> String {
    let name = dead.mention();
    if !game.config.show_roles_death() {
        return engine.say(game, "GenericDeathNoReveal", &[&name]);
    }
    let desc = role_description(&engine.locale, &mut game.rng, dead.role);
    let role_line = format!("{name} {} {desc}", engine.say(game, "Was", &[]));
    match dead.killed_by_role {
        Some(Role::Wolf) if !dead.died_by_visiting_killer && !dead.died_by_visiting_victim => {
            let key = match dead.role {
                Role::ApprenticeSeer
                | Role::Detective
                | Role::Drunk
                | Role::Fool
                | Role::Gunner
                | Role::Harlot
                | Role::Mason
                | Role::Seer
                | Role::Sorcerer
                | Role::WildChild => Some(format!("{}Eaten", dead.role.as_str())),
                Role::GuardianAngel => Some("GuardianEaten".to_owned()),
                _ => None,
            };
            if let Some(key) = key {
                engine.say(game, &key, &[&name])
            } else {
                engine.say(game, "DefaultEaten", &[&name, &role_line])
            }
        }
        Some(Role::SerialKiller)
            if !dead.died_by_visiting_killer && !dead.died_by_visiting_victim =>
        {
            let key = match dead.role {
                Role::Blacksmith
                | Role::Cultist
                | Role::Cupid
                | Role::Drunk
                | Role::GuardianAngel
                | Role::Gunner
                | Role::Mayor
                | Role::Prince
                | Role::Seer => Some(format!("{}Killed", dead.role.as_str())),
                _ => None,
            };
            if let Some(key) = key {
                engine.say(game, &key, &[&name])
            } else {
                engine.say(game, "DefaultKilled", &[&name, &role_line])
            }
        }
        Some(Role::Chemist) => {
            if dead.role == Role::Chemist {
                engine.say(game, "ChemistFailPublic", &[&name])
            } else {
                engine.say(game, "ChemistSuccessPublic", &[&name, &role_line])
            }
        }
        Some(Role::GraveDigger) => match dead.role {
            Role::Wolf | Role::AlphaWolf | Role::WolfCub | Role::Lycan => {
                engine.say(game, "WolfFellPublic", &[&name, &role_line])
            }
            Role::Harlot | Role::Cultist | Role::Thief => {
                let key = format!("{}FellPublic", dead.role.as_str());
                engine.say(game, &key, &[&name])
            }
            _ => engine.say(game, "DefaultFellPublic", &[&name, &role_line]),
        },
        Some(Role::Arsonist) if dead.died_by_visiting_victim => match dead.role {
            Role::Wolf | Role::AlphaWolf | Role::WolfCub | Role::Lycan => {
                engine.say(game, "WolfVisitBurn", &[&name, &role_line])
            }
            Role::Villager => engine.say(game, "BarVisitorBurn", &[&name, &role_line]),
            _ => engine.say(game, "DefaultVisitBurn", &[&name, &role_line]),
        },
        _ => match dead.role {
            Role::Wolf | Role::AlphaWolf | Role::WolfCub | Role::Lycan => {
                if dead.killed_by_role == Some(Role::SerialKiller) {
                    engine.say(game, "SerialKillerKilledWolf", &[&name])
                } else {
                    let wolf_count = game
                        .players
                        .iter()
                        .filter(|p| !p.is_dead && is_pack_role(p.role))
                        .count()
                        + 1;
                    let key = if wolf_count > 1 {
                        "HunterShotWolfMulti"
                    } else {
                        "HunterShotWolf"
                    };
                    let first = engine.say(game, key, &[&name]);
                    let second = engine.say(game, "PlayerRoleWas", &[&name, &desc]);
                    format!("{first} {second}")
                }
            }
            Role::CultistHunter => engine.say(game, "SerialKillerKilledCH", &[&name]),
            Role::Cultist => match dead.killed_by_role {
                Some(Role::CultistHunter) => engine.say(game, "HunterKilledCultist", &[&name]),
                Some(Role::Hunter) => {
                    let is_dead = engine.say(game, "IsDead", &[]);
                    let arg = format!("{desc} {is_dead}");
                    engine.say(game, "HunterKilledVisiter", &[&name, &arg])
                }
                Some(Role::Wolf) => engine.say(game, "CultConvertWolfPublic", &[&name]),
                Some(Role::SerialKiller) => engine.say(game, "CultConvertKillerPublic", &[&name]),
                _ => engine.say(game, "GenericDeathNoReveal", &[&name]),
            },
            Role::Harlot => match dead.killed_by_role {
                Some(Role::Wolf) => {
                    if dead.died_by_visiting_killer {
                        engine.say(game, "HarlotFuckedWolfPublic", &[&name])
                    } else if dead.died_by_visiting_victim {
                        let target_name = dead
                            .role_model
                            .map(|id| game.player_mention(id))
                            .unwrap_or_default();
                        engine.say(game, "HarlotFuckedVictimPublic", &[&name, &target_name])
                    } else {
                        engine.say(game, "GenericDeathNoReveal", &[&name])
                    }
                }
                Some(Role::SerialKiller) => {
                    if dead.died_by_visiting_killer {
                        engine.say(game, "HarlotFuckKillerPublic", &[&name])
                    } else if dead.died_by_visiting_victim {
                        let target_name = dead
                            .role_model
                            .map(|id| game.player_mention(id))
                            .unwrap_or_default();
                        engine.say(game, "HarlotFuckedKilledPublic", &[&name, &target_name])
                    } else {
                        engine.say(game, "GenericDeathNoReveal", &[&name])
                    }
                }
                _ => engine.say(game, "GenericDeathNoReveal", &[&name]),
            },
            Role::GuardianAngel => match dead.killed_by_role {
                Some(Role::Wolf) => engine.say(game, "GAGuardedWolf", &[&name]),
                Some(Role::SerialKiller) => engine.say(game, "GAGuardedKiller", &[&name]),
                _ => engine.say(game, "GenericDeathNoReveal", &[&name]),
            },
            Role::Thief if dead.killed_by_role == Some(Role::SerialKiller) => {
                engine.say(game, "ThiefStoleKiller", &[&name])
            }
            Role::Chemist if dead.killed_by_role == Some(Role::SerialKiller) => {
                engine.say(game, "ChemistSKPublic", &[&name])
            }
            Role::SnowWolf => {
                let key = if dead.killed_by_role == Some(Role::SerialKiller) {
                    "SnowFrozeKiller"
                } else {
                    "SnowFrozeHunter"
                };
                engine.say(game, key, &[&name])
            }
            Role::Arsonist => engine.say(game, "ArsonistVisitKiller", &[&name]),
            Role::GraveDigger => {
                let key = if dead.killed_by_role == Some(Role::SerialKiller) {
                    "KillerSpottedDiggerPublic"
                } else {
                    "WolvesSpottedDiggerPublic"
                };
                engine.say(game, key, &[&name])
            }
            _ => engine.say(game, "GenericDeathNoReveal", &[&name]),
        },
    }
}
