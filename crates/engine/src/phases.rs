use crate::combat::TransformMethod;
use crate::effect::{Effect, VoteChoice};
use crate::engine::{CallbackEvent, Engine, set_phase_timer};
use crate::lobby::{self, send_player_list};
use crate::menu::{player_choice_options, role_description, send_menu};
use crate::night;
use crate::state::{Game, is_pack_role, is_wolf_role};
use crate::win;
use domain::{GameState, GameTime, GroupConfig, KillMethod, QuestionType, Role, Team};
use lang::to_bold;

const DETECTIVE_CAUGHT_CHANCE: u32 = 40;
const DETECTIVE_SNOOP_BAD_ROLES: [Role; 8] = [
    Role::Wolf,
    Role::AlphaWolf,
    Role::WolfCub,
    Role::Lycan,
    Role::Cultist,
    Role::SerialKiller,
    Role::SnowWolf,
    Role::Arsonist,
];

fn bold(value: impl ToString) -> String {
    to_bold(&value.to_string())
}

fn alive_targets(
    engine: &Engine,
    game: &mut Game,
    exclude: i64,
    shuffle: bool,
) -> Vec<(String, VoteChoice)> {
    let mut options = player_choice_options(game, exclude);
    if shuffle && options.len() > 1 {
        game.rng.shuffle(&mut options);
    }
    let _ = engine;
    options
}

pub(crate) fn handle_timer(engine: &Engine, game: &mut Game, now: i64) -> Vec<Effect> {
    let mut effects = Vec::new();
    if game.state == GameState::Joining {
        return lobby::start_game(engine, game, now);
    }
    if game.state != GameState::Running {
        return effects;
    }
    if game.awaiting_hunter {
        timeout_pending_hunters(engine, game, now, &mut effects);
        continue_after_hunters(engine, game, now, &mut effects);
        return effects;
    }
    match game.time {
        GameTime::Night => night::resolve_night(engine, game, now, &mut effects),
        GameTime::Day => resolve_day(engine, game, now, &mut effects),
        GameTime::Lynch => resolve_lynch(engine, game, now, &mut effects),
    }
    effects
}

pub(crate) fn start_night(engine: &Engine, game: &mut Game, now: i64, effects: &mut Vec<Effect>) {
    if game.state != GameState::Running {
        return;
    }
    game.time = GameTime::Night;
    game.deadline = None;
    game.awaiting_hunter = false;

    if win::check_for_game_end(engine, game, true, now, effects) {
        return;
    }

    for player in &mut game.players {
        player.choice = 0;
        player.choice2 = 0;
        player.current_question = None;
        player.votes = 0;
        player.voted_by.clear();
        player.died_last_night = false;
        player.killed_last_night = 0;
        player.visiting_same_night_count = 0;
        player.being_visited_same_night_count = 0;
    }
    engine.apply_bitten_turns(game, effects);
    engine.check_role_changes(game, false, effects);
    if win::check_for_game_end(engine, game, false, now, effects) {
        return;
    }

    if game.sandman_sleep {
        game.sandman_sleep = false;
        game.silver_spread = false;
        game.wolf_cub_killed = false;
        for player in &mut game.players {
            player.drunk = false;
        }
        let text = engine.say(game, "SandmanNight", &[]);
        effects.push(Effect::send(game.chat_id, text));
        start_day(engine, game, now, effects);
        return;
    }

    let mut night_time = game.config.night_seconds.max(0);
    if game.day == 1 {
        let special_first_night = game.players.iter().any(|player| {
            !player.is_dead
                && matches!(
                    player.role,
                    Role::Cupid | Role::Doppelganger | Role::WildChild
                )
        });
        let thief_needs_time = !game.config.group().contains(GroupConfig::THIEF_FULL)
            && game
                .players
                .iter()
                .any(|player| !player.is_dead && player.role == Role::Thief);
        if special_first_night || thief_needs_time {
            night_time = night_time.max(120);
        }
    }

    let time_text = engine.say(game, "NightTime", &[&bold(night_time)]);
    effects.push(Effect::send(game.chat_id, time_text));
    send_player_list(engine, game, effects);
    night::send_night_actions(engine, game, effects);
    set_phase_timer(game, now + night_time, effects);
}

pub(crate) fn start_day(engine: &Engine, game: &mut Game, now: i64, effects: &mut Vec<Effect>) {
    if game.state != GameState::Running {
        return;
    }
    game.time = GameTime::Day;
    game.deadline = None;
    game.awaiting_hunter = false;

    for player in &mut game.players {
        player.current_question = None;
    }

    let time_to_add = (((game.alive_count() as i64) / 5 - 1) * 30).max(60);
    let day_time = game.config.day_seconds.max(0) + time_to_add;
    let time_text = engine.say(game, "DayTime", &[&bold(day_time)]);
    effects.push(Effect::send(game.chat_id, time_text));
    let day_text = engine.say(game, "Day", &[&bold(game.day)]);
    effects.push(Effect::send(game.chat_id, day_text));
    send_player_list(engine, game, effects);

    send_day_actions(engine, game, effects);
    set_phase_timer(game, now + day_time, effects);
}

fn send_day_actions(engine: &Engine, game: &mut Game, effects: &mut Vec<Effect>) {
    for player in &mut game.players {
        player.current_question = None;
        player.choice = 0;
    }
    let ids: Vec<i64> = game
        .players
        .iter()
        .filter(|player| !player.is_dead)
        .map(|player| player.id)
        .collect();
    let shuffle = game.config.shuffle_player_list;

    for id in ids {
        let Some(player) = game.player(id).cloned() else {
            continue;
        };
        let skip = engine.say(game, "Skip", &[]);
        match player.role {
            Role::Detective => {
                let options = alive_targets(engine, game, id, shuffle);
                if options.is_empty() {
                    continue;
                }
                let text = engine.say(game, "AskDetect", &[]);
                effects.extend(send_menu(
                    game,
                    id,
                    QuestionType::Detect,
                    text,
                    options,
                    true,
                    &skip,
                ));
            }
            Role::Mayor if game.day == 1 => {
                let text = engine.say(game, "AskMayor", &[]);
                let reveal = engine.say(game, "Reveal", &[]);
                effects.extend(send_menu(
                    game,
                    id,
                    QuestionType::Mayor,
                    text,
                    vec![(reveal, VoteChoice::Reveal)],
                    false,
                    &skip,
                ));
            }
            Role::Pacifist if game.day == 1 => {
                let text = engine.say(game, "AskPacifist", &[]);
                let peace = engine.say(game, "Peace", &[]);
                effects.extend(send_menu(
                    game,
                    id,
                    QuestionType::Pacifist,
                    text,
                    vec![(peace, VoteChoice::Peace)],
                    false,
                    &skip,
                ));
            }
            Role::Sandman if !player.has_used_ability => {
                let text = engine.say(game, "AskSandman", &[]);
                let yes = engine.say(game, "Yes", &[]);
                let no = engine.say(game, "No", &[]);
                effects.extend(send_menu(
                    game,
                    id,
                    QuestionType::Sandman,
                    text,
                    vec![(yes.clone(), VoteChoice::Yes), (no, VoteChoice::No)],
                    false,
                    &skip,
                ));
            }
            Role::Blacksmith if !player.has_used_ability => {
                let text = engine.say(game, "SpreadDust", &[]);
                let yes = engine.say(game, "Yes", &[]);
                let no = engine.say(game, "No", &[]);
                effects.extend(send_menu(
                    game,
                    id,
                    QuestionType::SpreadSilver,
                    text,
                    vec![(yes, VoteChoice::Yes), (no, VoteChoice::No)],
                    false,
                    &skip,
                ));
            }
            Role::Gunner if player.bullet > 0 => {
                let options = alive_targets(engine, game, id, shuffle);
                if options.is_empty() {
                    continue;
                }
                let text = engine.say(game, "AskShoot", &[&player.bullet.to_string()]);
                effects.extend(send_menu(
                    game,
                    id,
                    QuestionType::Shoot,
                    text,
                    options,
                    true,
                    &skip,
                ));
            }
            Role::Spumpkin => {
                let options = alive_targets(engine, game, id, shuffle);
                if options.is_empty() {
                    continue;
                }
                let text = engine.say(game, "AskDetonate", &[]);
                effects.extend(send_menu(
                    game,
                    id,
                    QuestionType::Shoot,
                    text,
                    options,
                    true,
                    &skip,
                ));
            }
            Role::Troublemaker if !player.has_used_ability => {
                let text = engine.say(game, "AskTroublemaker", &[]);
                let yes = engine.say(game, "Yes", &[]);
                let no = engine.say(game, "No", &[]);
                effects.extend(send_menu(
                    game,
                    id,
                    QuestionType::Trouble,
                    text,
                    vec![(yes, VoteChoice::Yes), (no, VoteChoice::No)],
                    false,
                    &skip,
                ));
            }
            Role::Chef => {
                let options = alive_targets(engine, game, id, shuffle);
                if options.is_empty() {
                    continue;
                }
                let text = engine.say(game, "AskChef", &[]);
                effects.extend(send_menu(
                    game,
                    id,
                    QuestionType::ScatterRice,
                    text,
                    options,
                    true,
                    &skip,
                ));
            }
            _ => {}
        }
    }
}

fn resolve_day(engine: &Engine, game: &mut Game, now: i64, effects: &mut Vec<Effect>) {
    if game.state != GameState::Running || game.time != GameTime::Day {
        return;
    }
    for player in &mut game.players {
        player.current_question = None;
    }

    // Chef's rice tracks the chosen player for the coming night.
    let chef_choice = game
        .players
        .iter()
        .find(|p| !p.is_dead && p.role == Role::Chef && p.choice != 0 && p.choice != -1)
        .map(|p| p.choice);
    if let Some(target_id) = chef_choice {
        let alive = game.player(target_id).is_some_and(|p| !p.is_dead);
        if alive && let Some(target) = game.player_mut(target_id) {
            target.action_tracked = true;
        }
    }

    // Gunner.
    if let Some(gunner_id) = game
        .players
        .iter()
        .find(|p| !p.is_dead && p.role == Role::Gunner && p.choice != 0 && p.choice != -1)
        .map(|p| p.id)
    {
        let target_id = game.player(gunner_id).map(|p| p.choice).unwrap_or(0);
        if let Some(target) = game.player(target_id).cloned()
            && !target.is_dead
        {
            if let Some(gunner) = game.player_mut(gunner_id) {
                gunner.bullet = gunner.bullet.saturating_sub(1);
                gunner.has_used_ability = true;
            }
            let gunner_name = game.player_mention(gunner_id);
            let target_name = target.mention();
            let show_roles = game.config.show_roles_death();
            let suffix = if show_roles {
                let desc = role_description(&engine.locale, &mut game.rng, target.role);
                format!("{target_name} {} {desc}", engine.say(game, "Was", &[]))
            } else {
                String::new()
            };
            let key = if target.role == Role::Harlot {
                "HarlotShot"
            } else {
                "DefaultShot"
            };
            let text = engine.say(game, key, &[&gunner_name, &target_name, &suffix]);
            effects.push(Effect::send(game.chat_id, text));
            if target.role == Role::WiseElder {
                let elder_msg =
                    engine.say(game, "GunnerShotWiseElder", &[&gunner_name, &target_name]);
                effects.push(Effect::send(game.chat_id, elder_msg));
                engine.transform(
                    game,
                    gunner_id,
                    Role::Villager,
                    TransformMethod::KillElder,
                    None,
                    Some(0),
                    None,
                    None,
                    effects,
                );
            }
            engine.kill_player(
                game,
                target_id,
                Some(KillMethod::Shoot),
                &[gunner_id],
                false,
                false,
                false,
                Some(target.role),
                true,
                &[],
                effects,
            );
        }
    }

    // Spumpkin detonation.
    if let Some(spumpkin_id) = game
        .players
        .iter()
        .find(|p| !p.is_dead && p.role == Role::Spumpkin && p.choice != 0 && p.choice != -1)
        .map(|p| p.id)
    {
        let target_id = game.player(spumpkin_id).map(|p| p.choice).unwrap_or(0);
        let target = game.player(target_id).filter(|p| !p.is_dead).cloned();
        if let Some(target) = target {
            let spumpkin_name = game.player_mention(spumpkin_id);
            let target_name = target.mention();
            if game.rng.chance(40) {
                let show_roles = game.config.show_roles_death();
                let suffix = if show_roles {
                    let desc = role_description(&engine.locale, &mut game.rng, target.role);
                    format!("{target_name} {} {desc}", engine.say(game, "Was", &[]))
                } else {
                    String::new()
                };
                let text = engine.say(game, "Detonation", &[&spumpkin_name, &target_name, &suffix]);
                effects.push(Effect::send(game.chat_id, text));
                if target.role == Role::WiseElder {
                    let msg =
                        engine.say(game, "DetonatedWiseElder", &[&spumpkin_name, &target_name]);
                    effects.push(Effect::send(game.chat_id, msg));
                    engine.transform(
                        game,
                        spumpkin_id,
                        Role::Villager,
                        TransformMethod::KillElder,
                        None,
                        Some(0),
                        None,
                        None,
                        effects,
                    );
                }
                engine.kill_player(
                    game,
                    spumpkin_id,
                    None,
                    &[],
                    false,
                    false,
                    false,
                    Some(Role::Spumpkin),
                    false,
                    &[],
                    effects,
                );
                engine.kill_player(
                    game,
                    target_id,
                    Some(KillMethod::Shoot),
                    &[spumpkin_id],
                    false,
                    false,
                    false,
                    Some(Role::Spumpkin),
                    true,
                    &[],
                    effects,
                );
            } else {
                let text = engine.say(game, "SpumpkinFailDetonate", &[&target_name]);
                effects.push(Effect::send(spumpkin_id, text));
            }
        }
    }

    // Detective.
    if let Some(detective_id) = game
        .players
        .iter()
        .find(|p| !p.is_dead && p.role == Role::Detective && p.choice != 0 && p.choice != -1)
        .map(|p| p.id)
    {
        let detective_name = game.player_mention(detective_id);
        if game.rng.chance(DETECTIVE_CAUGHT_CHANCE) {
            let wolf_ids: Vec<i64> = game
                .players
                .iter()
                .filter(|p| !p.is_dead && is_wolf_role(p.role))
                .map(|p| p.id)
                .collect();
            let caught = engine.say(game, "DetectiveCaught", &[&detective_name]);
            for wolf_id in wolf_ids {
                effects.push(Effect::send(wolf_id, caught.clone()));
            }
        }
        let target_id = game.player(detective_id).map(|p| p.choice).unwrap_or(0);
        if let Some(target) = game.player(target_id).filter(|p| !p.is_dead).cloned() {
            let desc = role_description(&engine.locale, &mut game.rng, target.role);
            let text = engine.say(game, "DetectiveSnoop", &[&target.mention(), &desc]);
            effects.push(Effect::send(detective_id, text));
            let bad = DETECTIVE_SNOOP_BAD_ROLES.contains(&target.role);
            if !bad {
                if let Some(detective) = game.player_mut(detective_id) {
                    detective.correct_snooped.clear();
                }
            } else if let Some(detective) = game.player_mut(detective_id) {
                if detective.correct_snooped.contains(&target_id) {
                    detective.correct_snooped.clear();
                }
                detective.correct_snooped.push(target_id);
                if detective.correct_snooped.len() >= 4 {
                    detective.correct_snooped.clear();
                }
            }
        }
    }

    engine.check_role_changes(game, false, effects);

    if pause_if_hunters_pending(engine, game, now, effects) {
        return;
    }
    continue_after_day(engine, game, now, effects);
}

fn continue_after_day(engine: &Engine, game: &mut Game, now: i64, effects: &mut Vec<Effect>) {
    if game.state != GameState::Running {
        return;
    }
    engine.check_role_changes(game, false, effects);
    if win::check_for_game_end(engine, game, false, now, effects) {
        return;
    }
    enter_lynch(engine, game, now, effects);
}

pub(crate) fn enter_lynch(engine: &Engine, game: &mut Game, now: i64, effects: &mut Vec<Effect>) {
    if game.state != GameState::Running {
        return;
    }
    game.time = GameTime::Lynch;
    game.deadline = None;
    game.awaiting_hunter = false;
    if win::check_for_game_end(engine, game, false, now, effects) {
        return;
    }

    if game.pacifist_skip {
        game.pacifist_skip = false;
        let text = engine.say(game, "PacifistNoLynchNow", &[]);
        effects.push(Effect::send(game.chat_id, text));
        next_night(engine, game, now, effects);
        return;
    }

    if game.lynch_round == 0 {
        game.lynch_round = 1;
    }
    start_lynch_round(engine, game, now, effects);
}

fn start_lynch_round(engine: &Engine, game: &mut Game, now: i64, effects: &mut Vec<Effect>) {
    if game.lynch_round == 2 {
        let text = engine.say(game, "TroubleDoubleLynchNow", &[]);
        effects.push(Effect::send(game.chat_id, text));
    }
    let lynch_time = game.config.lynch_seconds.max(0);
    let time_text = engine.say(game, "LynchTime", &[&bold(lynch_time)]);
    effects.push(Effect::send(game.chat_id, time_text));
    send_player_list(engine, game, effects);
    send_lynch_menus(engine, game, effects);
    set_phase_timer(game, now + lynch_time, effects);
}

fn send_lynch_menus(engine: &Engine, game: &mut Game, effects: &mut Vec<Effect>) {
    for player in &mut game.players {
        player.current_question = None;
        player.voted_by.clear();
        player.votes = 0;
        player.choice = 0;
    }
    let mut ids: Vec<i64> = game
        .players
        .iter()
        .filter(|player| !player.is_dead)
        .map(|player| player.id)
        .collect();
    ids.sort_by(|a, b| {
        let left = game.player(*a).map(|p| p.name.clone()).unwrap_or_default();
        let right = game.player(*b).map(|p| p.name.clone()).unwrap_or_default();
        left.cmp(&right)
    });
    let shuffle = game.config.shuffle_player_list;
    let text_key = engine.say(game, "AskLynch", &[]);
    let skip = engine.say(game, "Skip", &[]);
    for id in ids {
        let mut options = player_choice_options(game, id);
        if shuffle && options.len() > 1 {
            game.rng.shuffle(&mut options);
        }
        effects.extend(send_menu(
            game,
            id,
            QuestionType::Lynch,
            text_key.clone(),
            options,
            false,
            &skip,
        ));
    }
}

fn resolve_lynch(engine: &Engine, game: &mut Game, now: i64, effects: &mut Vec<Effect>) {
    if game.state != GameState::Running || game.time != GameTime::Lynch {
        return;
    }
    for player in &mut game.players {
        player.current_question = None;
    }

    let alive_ids: Vec<i64> = game
        .players
        .iter()
        .filter(|player| !player.is_dead)
        .map(|player| player.id)
        .collect();

    // Tally votes and handle non-voters.
    for voter_id in &alive_ids {
        let vote = game.player(*voter_id).map(|p| p.choice).unwrap_or(0);
        if vote != 0 && vote != -1 {
            let Some(target_index) = game.players.iter().position(|p| p.id == vote) else {
                continue;
            };
            if game.players[target_index].is_dead {
                continue;
            }
            let weight = if game
                .player(*voter_id)
                .is_some_and(|p| p.role == Role::Mayor && p.has_used_ability)
            {
                2
            } else {
                1
            };
            game.players[target_index].votes += weight;
            game.players[target_index]
                .voted_by
                .push((*voter_id, weight));
            if let Some(voter) = game.player_mut(*voter_id) {
                voter.non_vote = 0;
            }
        } else if game.time == GameTime::Lynch && game.lynch_round < 2 {
            let should_idle = if let Some(voter) = game.player_mut(*voter_id) {
                voter.non_vote += 1;
                voter.non_vote >= 2
            } else {
                false
            };
            if should_idle {
                let name = game.player_mention(*voter_id);
                let role = game
                    .player(*voter_id)
                    .map(|p| p.role)
                    .unwrap_or(Role::Villager);
                let show_roles = game.config.show_roles_death();
                let suffix = if show_roles {
                    format!(
                        "{name} {} {}",
                        engine.say(game, "Was", &[]),
                        role_description(&engine.locale, &mut game.rng, role)
                    )
                } else {
                    String::new()
                };
                let text = engine.say(game, "IdleKill", &[&name, &suffix]);
                effects.push(Effect::send(game.chat_id, text));
                engine.kill_player(
                    game,
                    *voter_id,
                    Some(KillMethod::Idle),
                    &[*voter_id],
                    false,
                    false,
                    false,
                    None,
                    false,
                    &[],
                    effects,
                );
                engine.check_role_changes(game, false, effects);
            }
        }
    }

    let max_votes = game
        .players
        .iter()
        .map(|player| player.votes)
        .max()
        .unwrap_or(0);
    let mut choices: Vec<i64> = game
        .players
        .iter()
        .filter(|player| player.votes == max_votes && max_votes > 0)
        .map(|player| player.id)
        .collect();

    if max_votes == 0 {
        let text = engine.say(game, "NoLynchVotes", &[]);
        effects.push(Effect::send(game.chat_id, text));
    } else if choices.len() > 1 {
        let text = engine.say(game, "LynchTie", &[]);
        effects.push(Effect::send(game.chat_id, text));
    } else if let Some(lynched_id) = choices.pop() {
        let lynched = match game.player(lynched_id).cloned() {
            Some(player) if !player.is_dead => player,
            _ => {
                return after_lynch_round(engine, game, now, effects);
            }
        };
        if lynched.role == Role::Prince && !lynched.has_used_ability {
            let text = engine.say(game, "PrinceLynched", &[&lynched.mention()]);
            effects.push(Effect::send(game.chat_id, text));
            if let Some(player) = game.player_mut(lynched_id) {
                player.has_used_ability = true;
            }
        } else {
            let show_roles = game.config.show_roles_death();
            let suffix = if show_roles {
                let desc = role_description(&engine.locale, &mut game.rng, lynched.role);
                format!(
                    "{} {} {desc}",
                    lynched.mention(),
                    engine.say(game, "Was", &[])
                )
            } else {
                String::new()
            };
            let lynched_name = lynched.mention();
            let text = engine.say(game, "LynchKill", &[&lynched_name, &suffix]);
            effects.push(Effect::send(game.chat_id, text));
            let voters: Vec<i64> = lynched.voted_by.iter().map(|(voter, _)| *voter).collect();
            engine.kill_player(
                game,
                lynched_id,
                Some(KillMethod::Lynch),
                &voters,
                false,
                false,
                false,
                Some(lynched.role),
                true,
                &[],
                effects,
            );
            if lynched.role == Role::Tanner {
                if let Some(player) = game.player_mut(lynched_id) {
                    player.died_last_night = true;
                }
                win::end_game(engine, game, Team::Tanner, now, effects);
                return;
            }
            if pause_if_hunters_pending(engine, game, now, effects) {
                return;
            }
            engine.check_role_changes(game, true, effects);
        }
    }
    after_lynch_round(engine, game, now, effects);
}

fn after_lynch_round(engine: &Engine, game: &mut Game, now: i64, effects: &mut Vec<Effect>) {
    if game.state != GameState::Running {
        return;
    }
    if win::check_for_game_end(engine, game, true, now, effects) {
        return;
    }
    if game.double_lynch && game.lynch_round < 2 {
        game.lynch_round = 2;
        start_lynch_round(engine, game, now, effects);
    } else {
        game.double_lynch = false;
        game.lynch_round = 0;
        game.pending_double_lynch = false;
        next_night(engine, game, now, effects);
    }
}

fn next_night(engine: &Engine, game: &mut Game, now: i64, effects: &mut Vec<Effect>) {
    if game.state != GameState::Running {
        return;
    }
    game.day = game.day.saturating_add(1);
    start_night(engine, game, now, effects);
}

fn pending_hunters(game: &Game) -> Vec<i64> {
    game.hunter_shots
        .iter()
        .copied()
        .filter(|id| {
            game.player(*id)
                .is_some_and(|player| player.current_question == Some(QuestionType::HunterKill))
        })
        .collect()
}

fn pause_if_hunters_pending(
    engine: &Engine,
    game: &mut Game,
    now: i64,
    effects: &mut Vec<Effect>,
) -> bool {
    let _ = engine;
    if pending_hunters(game).is_empty() {
        return false;
    }
    game.awaiting_hunter = true;
    set_phase_timer(game, now + 30, effects);
    true
}

pub(crate) fn timeout_pending_hunters(
    engine: &Engine,
    game: &mut Game,
    _now: i64,
    effects: &mut Vec<Effect>,
) {
    let hunters = pending_hunters(game);
    for hunter_id in hunters {
        let name = game.player_mention(hunter_id);
        let key = if game.time == GameTime::Lynch {
            "HunterNoChoiceLynched"
        } else {
            "HunterNoChoiceShot"
        };
        let text = engine.say(game, key, &[&name]);
        effects.push(Effect::send(game.chat_id, text));
        if let Some(player) = game.player_mut(hunter_id) {
            player.current_question = None;
        }
        game.hunter_shots.retain(|id| *id != hunter_id);
    }
}

pub(crate) fn continue_after_hunters(
    engine: &Engine,
    game: &mut Game,
    now: i64,
    effects: &mut Vec<Effect>,
) {
    game.awaiting_hunter = false;
    match game.time {
        GameTime::Night => night::continue_after_night_hunters(engine, game, now, effects),
        GameTime::Day => continue_after_day(engine, game, now, effects),
        GameTime::Lynch => {
            engine.check_role_changes(game, true, effects);
            if win::check_for_game_end(engine, game, true, now, effects) {
                return;
            }
            if game.time == GameTime::Lynch {
                after_lynch_round(engine, game, now, effects);
            } else if game.state == GameState::Running {
                // A role change/Hunter shot may have ended the day or lynch
                // phase; let the normal transition run.
                continue_after_day(engine, game, now, effects);
            }
        }
    }
}

pub(crate) fn handle_vote(
    engine: &Engine,
    game: &mut Game,
    event: &CallbackEvent,
    qtype: QuestionType,
    choice: VoteChoice,
    now: i64,
) -> Vec<Effect> {
    let mut effects = Vec::new();
    if game.state != GameState::Running {
        engine.answer(&mut effects, &event.callback_id, None, false);
        return effects;
    }

    let Some(player) = game.player(event.user_id).cloned() else {
        engine.answer(&mut effects, &event.callback_id, None, false);
        return effects;
    };

    // Reveal / peace can be clicked whenever the relevant menu is open.
    if qtype == QuestionType::Mayor && player.role == Role::Mayor {
        if choice == VoteChoice::Reveal && !player.has_used_ability {
            if let Some(me) = game.player_mut(event.user_id) {
                me.has_used_ability = true;
                me.current_question = None;
            }
            let text = engine.say(game, "MayorReveal", &[&player.mention()]);
            effects.push(Effect::send(game.chat_id, text));
            let accepted = engine.say(game, "ChoiceAccepted", &[]);
            engine.accept_choice(&mut effects, event, accepted);
        } else {
            engine.answer(&mut effects, &event.callback_id, None, false);
        }
        return effects;
    }
    if qtype == QuestionType::Pacifist && player.role == Role::Pacifist {
        if choice == VoteChoice::Peace && !player.has_used_ability {
            if let Some(me) = game.player_mut(event.user_id) {
                me.has_used_ability = true;
                me.current_question = None;
            }
            game.pacifist_skip = true;
            game.double_lynch = false;
            let text = engine.say(game, "PacifistNoLynch", &[&player.mention()]);
            effects.push(Effect::send(game.chat_id, text));
            let accepted = engine.say(game, "ChoiceAccepted", &[]);
            engine.accept_choice(&mut effects, event, accepted);
        } else {
            engine.answer(&mut effects, &event.callback_id, None, false);
        }
        return effects;
    }

    let dead_hunter_shot = player.is_dead
        && player.current_question == Some(QuestionType::HunterKill)
        && game.hunter_shots.contains(&event.user_id);
    if player.is_dead && !dead_hunter_shot {
        engine.answer(&mut effects, &event.callback_id, None, false);
        return effects;
    }
    if player.current_question != Some(qtype) {
        engine.answer(&mut effects, &event.callback_id, None, false);
        return effects;
    }

    if qtype == QuestionType::HunterKill {
        handle_hunter_shot(engine, game, event, choice, now, &mut effects);
        return effects;
    }

    // Blacksmith, Sandman and Troublemaker confirmations.
    if matches!(
        qtype,
        QuestionType::SpreadSilver | QuestionType::Sandman | QuestionType::Trouble
    ) {
        let yes = choice != VoteChoice::No && choice != VoteChoice::Skip;
        let accepted = engine.say(game, "ChoiceAccepted", &[]);
        match qtype {
            QuestionType::SpreadSilver if player.role == Role::Blacksmith => {
                if yes && !player.has_used_ability {
                    if let Some(me) = game.player_mut(event.user_id) {
                        me.has_used_ability = true;
                        me.current_question = None;
                    }
                    game.silver_spread = true;
                    let text = engine.say(game, "BlacksmithSpreadSilver", &[&player.mention()]);
                    effects.push(Effect::send(game.chat_id, text));
                } else if let Some(me) = game.player_mut(event.user_id) {
                    me.current_question = None;
                }
            }
            QuestionType::Sandman if player.role == Role::Sandman => {
                if yes && !player.has_used_ability {
                    if let Some(me) = game.player_mut(event.user_id) {
                        me.has_used_ability = true;
                        me.current_question = None;
                    }
                    game.sandman_sleep = true;
                    let text = engine.say(game, "SandmanSleepAll", &[&player.mention()]);
                    effects.push(Effect::send(game.chat_id, text));
                } else if let Some(me) = game.player_mut(event.user_id) {
                    me.current_question = None;
                }
            }
            QuestionType::Trouble if player.role == Role::Troublemaker => {
                if yes && !player.has_used_ability {
                    if let Some(me) = game.player_mut(event.user_id) {
                        me.has_used_ability = true;
                        me.current_question = None;
                    }
                    game.double_lynch = true;
                    game.pacifist_skip = false;
                    let text = engine.say(game, "TroublemakerDoubleLynch", &[&player.mention()]);
                    effects.push(Effect::send(game.chat_id, text));
                } else if let Some(me) = game.player_mut(event.user_id) {
                    me.current_question = None;
                }
            }
            _ => {
                engine.answer(&mut effects, &event.callback_id, None, false);
                return effects;
            }
        }
        engine.accept_choice(&mut effects, event, accepted);
        return effects;
    }

    // Skip.
    if choice == VoteChoice::Skip {
        if let Some(me) = game.player_mut(event.user_id) {
            if qtype == QuestionType::Kill2 {
                me.choice2 = -1;
            } else {
                me.choice = -1;
            }
            me.current_question = None;
        }
        let accepted = engine.say(game, "ChoiceAccepted", &[]);
        let skip = engine.say(game, "Skip", &[]);
        engine.accept_choice(&mut effects, event, format!("{accepted} - {skip}"));
        maybe_auto_advance(engine, game, now, &mut effects);
        return effects;
    }

    // Arsonist spark.
    if qtype == QuestionType::Douse && choice == VoteChoice::Spark {
        if player.role == Role::Arsonist {
            if let Some(me) = game.player_mut(event.user_id) {
                me.choice = -2;
                me.current_question = None;
            }
            let accepted = engine.say(game, "ChoiceAccepted", &[]);
            let spark = engine.say(game, "Spark", &[]);
            engine.accept_choice(&mut effects, event, format!("{accepted} - {spark}"));
            maybe_auto_advance(engine, game, now, &mut effects);
        } else {
            engine.answer(&mut effects, &event.callback_id, None, false);
        }
        return effects;
    }

    // Every remaining question needs a player target.
    let target_id = match choice {
        VoteChoice::Player(id) => id,
        _ => {
            let text = engine.say(game, "NoPlayerName", &[]);
            effects.push(Effect::send(event.user_id, text));
            engine.answer(&mut effects, &event.callback_id, None, false);
            return effects;
        }
    };
    let Some(target) = game.player(target_id).cloned() else {
        let text = engine.say(game, "NoPlayerName", &[]);
        effects.push(Effect::send(event.user_id, text));
        engine.answer(&mut effects, &event.callback_id, None, false);
        return effects;
    };

    let mut clear_current = true;
    if qtype == QuestionType::Kill2 {
        if let Some(me) = game.player_mut(event.user_id) {
            me.choice2 = target_id;
        }
    } else if let Some(me) = game.player_mut(event.user_id) {
        me.choice = target_id;
    }

    if qtype == QuestionType::Lynch && player.role == Role::ClumsyGuy && game.rng.chance(50) {
        let candidates: Vec<i64> = game
            .players
            .iter()
            .filter(|p| !p.is_dead && p.id != event.user_id)
            .map(|p| p.id)
            .collect();
        if !candidates.is_empty() {
            let pick = candidates[game.rng.next_usize(candidates.len())];
            if let Some(me) = game.player_mut(event.user_id) {
                me.choice = pick;
            }
        }
    }

    if qtype == QuestionType::Kill2 && is_wolf_role(player.role) {
        let others: Vec<i64> = game
            .players
            .iter()
            .filter(|p| p.id != event.user_id && !p.is_dead && is_pack_role(p.role))
            .map(|p| p.id)
            .collect();
        for wolf_id in others {
            let msg = engine.say(
                game,
                "WolfVotedKill",
                &[&player.mention(), &target.mention()],
            );
            effects.push(Effect::send(wolf_id, msg));
        }
    } else if qtype == QuestionType::Kill && is_pack_role(player.role) {
        let others: Vec<i64> = game
            .players
            .iter()
            .filter(|p| p.id != event.user_id && !p.is_dead && is_pack_role(p.role))
            .map(|p| p.id)
            .collect();
        for wolf_id in others {
            let msg = engine.say(
                game,
                "WolfVotedKill",
                &[&player.mention(), &target.mention()],
            );
            effects.push(Effect::send(wolf_id, msg));
        }
        if game.wolf_cub_killed {
            let options: Vec<(String, VoteChoice)> = game
                .players
                .iter()
                .filter(|p| {
                    !p.is_dead
                        && p.role != Role::SnowWolf
                        && !is_pack_role(p.role)
                        && p.id != target_id
                })
                .map(|p| (p.name.clone(), VoteChoice::Player(p.id)))
                .collect();
            if !options.is_empty() {
                let text = engine.say(game, "AskEat", &[]);
                let skip = engine.say(game, "Skip", &[]);
                effects.extend(send_menu(
                    game,
                    event.user_id,
                    QuestionType::Kill2,
                    text,
                    options,
                    true,
                    &skip,
                ));
                clear_current = false;
            }
        }
    }

    if qtype == QuestionType::RoleModel
        && matches!(player.role, Role::WildChild | Role::Doppelganger)
        && let Some(me) = game.player_mut(event.user_id)
    {
        me.role_model = Some(target_id);
        me.choice = -1;
    }

        if qtype == QuestionType::Lover1 && player.role == Role::Cupid {
        // Reject invalid or stale selections.
        if target_id == event.user_id || target.is_dead {
            if let Some(me) = game.player_mut(event.user_id) {
                me.choice = 0;
            }
            engine.answer(&mut effects, &event.callback_id, None, false);
            return effects;
        }

        if let Some(me) = game.player_mut(event.user_id) {
            me.first_lover = Some(target_id);
            me.choice = 0;
        }

        // The first lover is provisional until the second one is selected.
        let options: Vec<(String, VoteChoice)> = game
            .players
            .iter()
            .filter(|p| {
                !p.is_dead
                    && p.id != target_id
                    && p.id != event.user_id
            })
            .map(|p| (p.name.clone(), VoteChoice::Player(p.id)))
            .collect();

        let text = engine.say(game, "AskCupid2", &[]);
        let skip = engine.say(game, "Skip", &[]);

        let second_choice_menu = send_menu(
            game,
            event.user_id,
            QuestionType::Lover2,
            text,
            options,
            false,
            &skip,
        );

        let accepted = engine.say(game, "ChoiceAccepted", &[]);
        engine.accept_choice(
            &mut effects,
            event,
            format!("{accepted} - {}", target.name),
        );

        effects.extend(second_choice_menu);
        return effects;
    }

    if qtype == QuestionType::Lover2 && player.role == Role::Cupid {
        let Some(first_id) = player.first_lover else {
            engine.answer(&mut effects, &event.callback_id, None, false);
            return effects;
        };

        // The first selected player must still be alive.
        let Some(first) = game
            .player(first_id)
            .filter(|p| !p.is_dead)
            .cloned()
        else {
            if let Some(me) = game.player_mut(event.user_id) {
                me.choice = -1;
                me.first_lover = None;
                me.current_question = None;
            }

            engine.answer(&mut effects, &event.callback_id, None, false);
            maybe_auto_advance(engine, game, now, &mut effects);
            return effects;
        };

        // Both lovers must be distinct, alive players other than Cupid.
        if target_id == first_id
            || target_id == event.user_id
            || target.is_dead
        {
            if let Some(me) = game.player_mut(event.user_id) {
                me.choice = 0;
            }

            engine.answer(&mut effects, &event.callback_id, None, false);
            return effects;
        }

        // Establish the relationship in both directions.
        if let Some(first_mut) = game.player_mut(first_id) {
            first_mut.in_love = true;
            first_mut.lover_id = Some(target_id);
        }

        if let Some(second_mut) = game.player_mut(target_id) {
            second_mut.in_love = true;
            second_mut.lover_id = Some(first_id);
        }

        // Notify each lover privately, mentioning the other person's name.
        let first_message =
            engine.say(game, "CupidChosen", &[&target.name]);
        effects.push(Effect::send(first_id, first_message));

        let second_message =
            engine.say(game, "CupidChosen", &[&first.name]);
        effects.push(Effect::send(target_id, second_message));

        if let Some(me) = game.player_mut(event.user_id) {
            me.choice = -1;
        }
    }

    if qtype == QuestionType::Convert && player.role == Role::Cultist {
        let others: Vec<i64> = game
            .players
            .iter()
            .filter(|p| !p.is_dead && p.role == Role::Cultist && p.id != event.user_id)
            .map(|p| p.id)
            .collect();
        for cultist_id in others {
            let msg = engine.say(
                game,
                "CultistVotedConvert",
                &[&player.mention(), &target.mention()],
            );
            effects.push(Effect::send(cultist_id, msg));
        }
    }

    if qtype == QuestionType::Lynch {
        let secret = game
            .config
            .group()
            .contains(GroupConfig::ENABLE_SECRET_LYNCH);
        if secret {
            let voted = game
                .players
                .iter()
                .filter(|p| !p.is_dead && p.choice != 0)
                .count();
            let total = game.alive_count();
            let msg = engine.say(
                game,
                "PlayerVoteCounts",
                &[&voted.to_string(), &total.to_string()],
            );
            effects.push(Effect::send(game.chat_id, msg));
        } else {
            let msg = engine.say(
                game,
                "PlayerVotedLynch",
                &[&player.mention(), &target.mention()],
            );
            effects.push(Effect::send(game.chat_id, msg));
        }
    }

    if clear_current && let Some(me) = game.player_mut(event.user_id) {
        me.current_question = None;
    }
    let accepted = engine.say(game, "ChoiceAccepted", &[]);
    engine.accept_choice(&mut effects, event, format!("{accepted} - {}", target.name));

    maybe_auto_advance(engine, game, now, &mut effects);
    effects
}

fn handle_hunter_shot(
    engine: &Engine,
    game: &mut Game,
    event: &CallbackEvent,
    choice: VoteChoice,
    now: i64,
    effects: &mut Vec<Effect>,
) {
    let hunter_name = game.player_mention(event.user_id);
    let lynched = game.time == GameTime::Lynch;
    if let Some(hunter) = game.player_mut(event.user_id) {
        hunter.current_question = None;
    }
    game.hunter_shots.retain(|id| *id != event.user_id);

    if choice == VoteChoice::Skip {
        let key = if lynched {
            "HunterSkipChoiceLynched"
        } else {
            "HunterSkipChoiceShot"
        };
        let text = engine.say(game, key, &[&hunter_name]);
        effects.push(Effect::send(game.chat_id, text));
        let accepted = engine.say(game, "ChoiceAccepted", &[]);
        let skip = engine.say(game, "Skip", &[]);
        engine.accept_choice(effects, event, format!("{accepted} - {skip}"));
    } else if let VoteChoice::Player(target_id) = choice {
        let target = game.player(target_id).filter(|p| !p.is_dead).cloned();
        if let Some(target) = target {
            let show_roles = game.config.show_roles_death();
            let suffix = if show_roles {
                let desc = role_description(&engine.locale, &mut game.rng, target.role);
                format!(
                    "{} {} {desc}",
                    target.mention(),
                    engine.say(game, "Was", &[])
                )
            } else {
                String::new()
            };
            let target_name = target.mention();
            let key = if lynched {
                "HunterKilledFinalLynched"
            } else {
                "HunterKilledFinalShot"
            };
            let text = engine.say(game, key, &[&hunter_name, &target_name, &suffix]);
            effects.push(Effect::send(game.chat_id, text));
            if target.role == Role::WiseElder {
                let msg = engine.say(game, "HunterKilledWiseElder", &[&hunter_name, &target_name]);
                effects.push(Effect::send(game.chat_id, msg));
                engine.transform(
                    game,
                    event.user_id,
                    Role::Villager,
                    TransformMethod::KillElder,
                    None,
                    Some(0),
                    None,
                    None,
                    effects,
                );
            }
            engine.kill_player(
                game,
                target_id,
                Some(KillMethod::HunterShot),
                &[event.user_id],
                false,
                false,
                false,
                Some(Role::Hunter),
                true,
                &[],
                effects,
            );
            let accepted = engine.say(game, "ChoiceAccepted", &[]);
            engine.accept_choice(effects, event, format!("{accepted} - {}", target.name));
        } else {
            engine.answer(effects, &event.callback_id, None, false);
        }
    } else {
        engine.answer(effects, &event.callback_id, None, false);
    }

    if pending_hunters(game).is_empty() {
        engine.check_role_changes(game, false, effects);
        continue_after_hunters(engine, game, now, effects);
    }
}

fn maybe_auto_advance(engine: &Engine, game: &mut Game, now: i64, effects: &mut Vec<Effect>) {
    if game.state != GameState::Running || game.awaiting_hunter {
        return;
    }
    match game.time {
        GameTime::Night => {
            let all_done = game
                .players
                .iter()
                .filter(|player| !player.is_dead && !player.drunk)
                .all(|player| player.current_question.is_none());
            if all_done {
                night::resolve_night(engine, game, now, effects);
            }
        }
        GameTime::Lynch => {
            let all_voted = game
                .players
                .iter()
                .filter(|player| !player.is_dead)
                .all(|player| player.choice != 0);
            if all_voted {
                resolve_lynch(engine, game, now, effects);
            }
        }
        GameTime::Day => {}
    }
}
