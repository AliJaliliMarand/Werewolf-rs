use crate::effect::Effect;
use crate::engine::Engine;
use crate::menu::{player_choice_options, role_description, role_info_text, send_menu};
use crate::state::{Game, Player, is_pack_role, is_wolf_role, team_of_role};
use domain::{GroupConfig, KillMethod, QuestionType, Role, Team};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VisitResult {
    Success,
    VisitorDied,
    Fail,
    AlreadyDead,
    TargetNull,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransformMethod {
    BiteCursed,
    Traitor,
    ApprenticeSeer,
    AutoConvertToCult,
    ConvertToCult,
    WildChild,
    Doppelganger,
    AlphaBitten,
    ThiefSteal,
    ThiefStolen,
    KillElder,
    VisitBarTooOften,
}

impl Engine {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn send_player_key(
        &self,
        game: &mut Game,
        effects: &mut Vec<Effect>,
        chat_id: i64,
        key: &str,
        args: &[&str],
    ) {
        let text = self.say(game, key, args);
        effects.push(Effect::send(chat_id, text));
    }

    pub(crate) fn role_desc(&self, game: &mut Game, role: Role) -> String {
        role_description(&self.locale, &mut game.rng, role)
    }

    /// Port of `KillPlayer` plus lover propagation and Hunter/role side effects.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn kill_player(
        &self,
        game: &mut Game,
        victim_id: i64,
        kill_method: Option<KillMethod>,
        killer_ids: &[i64],
        is_night: bool,
        died_by_visiting_victim: bool,
        died_by_visiting_killer: bool,
        killed_by_role: Option<Role>,
        hunter_final_shot: bool,
        dying_simultaneously: &[i64],
        effects: &mut Vec<Effect>,
    ) {
        let Some(index) = game.players.iter().position(|p| p.id == victim_id) else {
            return;
        };
        if game.players[index].is_dead {
            return;
        }
        let victim_role = game.players[index].role;
        let lover_id = game.players[index]
            .in_love
            .then_some(game.players[index].lover_id)
            .flatten();
        {
            let victim = &mut game.players[index];
            victim.is_dead = true;
            victim.died_last_night = is_night && kill_method != Some(KillMethod::LoverDied);
            victim.died_by_visiting_victim = died_by_visiting_victim;
            victim.died_by_visiting_killer = died_by_visiting_killer;
            if let Some(role) = killed_by_role {
                victim.killed_by_role = Some(role);
            }
            victim.current_question = None;
        }
        if let Some(method) = kill_method {
            for killer_id in killer_ids {
                if let Some(killer) = game.player_mut(*killer_id) {
                    if *killer_id != victim_id {
                        killer.killed_last_night += 1;
                    }
                    let _ = method;
                }
            }
        }
        if matches!(kill_method, Some(KillMethod::Idle | KillMethod::Flee)) {
            if let Some(victim) = game.player_mut(victim_id) {
                victim.died_by_flee_or_idle = true;
            }
            return;
        }

        // Lovers die together unless they are already dying simultaneously.
        if let Some(lover_id) = lover_id
            && !dying_simultaneously.contains(&lover_id)
            && game.player(lover_id).is_some_and(|lover| !lover.is_dead)
        {
            let victim_name = game.player_mention(victim_id);
            let lover_name = game.player_mention(lover_id);
            let show_role = game.config.show_roles_death();
            let role_suffix = if show_role {
                let desc = self.role_desc(game, victim_role);
                format!("{victim_name} {} {desc}", self.say(game, "Was", &[]))
            } else {
                String::new()
            };
            self.send_key(
                game,
                effects,
                game.chat_id,
                "LoverDied",
                &[&victim_name, &lover_name, &role_suffix],
            );
            self.kill_player(
                game,
                lover_id,
                Some(KillMethod::LoverDied),
                &[victim_id],
                is_night,
                false,
                false,
                None,
                true,
                dying_simultaneously,
                effects,
            );
        }

        match victim_role {
            Role::WolfCub => {
                game.wolf_cub_killed = true;
            }
            Role::Hunter if hunter_final_shot => {
                if let Some(method) = kill_method
                    && !game.hunter_shots.contains(&victim_id)
                {
                    game.hunter_shots.push(victim_id);
                    if !is_night {
                        self.send_hunter_shot_menu(game, victim_id, method, effects);
                    }
                }
            }
            _ => {}
        }
    }

    pub(crate) fn send_hunter_shot_menu(
        &self,
        game: &mut Game,
        hunter_id: i64,
        method: KillMethod,
        effects: &mut Vec<Effect>,
    ) {
        let options = player_choice_options(game, hunter_id);
        let text_key = if method == KillMethod::Lynch {
            "HunterLynchedChoice"
        } else {
            "HunterShotChoice"
        };
        let text = self.say(game, text_key, &[]);
        let skip = self.say(game, "Skip", &[]);
        effects.extend(send_menu(
            game,
            hunter_id,
            QuestionType::HunterKill,
            text,
            options,
            true,
            &skip,
        ));
    }

    /// Port of `VisitPlayer` (without Guardian Angel protection checks).
    pub(crate) fn visit_player(
        &self,
        game: &mut Game,
        visitor_id: i64,
        visited_id: i64,
        effects: &mut Vec<Effect>,
    ) -> VisitResult {
        let Some(vidx) = game.players.iter().position(|p| p.id == visitor_id) else {
            return VisitResult::TargetNull;
        };
        let Some(tidx) = game.players.iter().position(|p| p.id == visited_id) else {
            return VisitResult::TargetNull;
        };
        game.players[vidx].visiting_same_night_count = game.players[vidx]
            .visiting_same_night_count
            .saturating_add(1);
        game.players[tidx].being_visited_same_night_count = game.players[tidx]
            .being_visited_same_night_count
            .saturating_add(1);

        let visitor_role = game.players[vidx].role;
        let visited_role = game.players[tidx].role;
        let thief_full = game.config.group().contains(GroupConfig::THIEF_FULL);
        let visited_burning = game.players[tidx].burning;
        let visited_dead = game.players[tidx].is_dead;
        let visited_saved = game.players[tidx].was_saved_last_night;
        let visited_frozen = game.players[tidx].frozen;
        let visited_choice = game.players[tidx].choice;
        let visitor_team = team_of_role(visitor_role);

        // If someone's dead, they're dead.
        if visited_dead && !visited_burning && (thief_full || visitor_role != Role::Thief) {
            return VisitResult::AlreadyDead;
        }
        // A serial killer never misses their target, except for grave traps.
        if visitor_role == Role::SerialKiller && visited_role != Role::GraveDigger {
            return if visited_dead {
                VisitResult::AlreadyDead
            } else {
                VisitResult::Success
            };
        }
        // Burning houses kill every visitor except the Serial Killer.
        if visited_burning {
            if visitor_role == Role::SerialKiller {
                return VisitResult::AlreadyDead;
            }
            let arsonist_id = game
                .players
                .iter()
                .find(|p| !p.is_dead && p.role == Role::Arsonist)
                .map(|p| p.id);
            self.kill_player(
                game,
                visitor_id,
                Some(KillMethod::VisitBurning),
                &arsonist_id.into_iter().collect::<Vec<_>>(),
                true,
                false,
                true,
                None,
                true,
                &[],
                effects,
            );
            return VisitResult::VisitorDied;
        }
        // Visiting the Serial Killer is usually fatal.
        if visited_role == Role::SerialKiller {
            let visitor_is_wolf = is_wolf_role(visitor_role) && visitor_role != Role::SnowWolf;
            if !visitor_is_wolf
                || visited_choice == 0
                || visited_choice == -1
                || visited_frozen
                || game.rng.chance(80)
            {
                self.kill_player(
                    game,
                    visitor_id,
                    Some(KillMethod::VisitKiller),
                    &[visited_id],
                    true,
                    false,
                    true,
                    None,
                    true,
                    &[],
                    effects,
                );
                return VisitResult::VisitorDied;
            }
            return VisitResult::Success;
        }
        if visitor_role == Role::Thief && !thief_full {
            return VisitResult::Success;
        }
        if visitor_role == Role::SnowWolf {
            return VisitResult::Success;
        }
        if (is_wolf_role(visited_role))
            && (matches!(visitor_role, Role::Harlot | Role::GuardianAngel)
                || (thief_full && visitor_role == Role::Thief))
        {
            match visitor_role {
                Role::Harlot => {
                    self.kill_player(
                        game,
                        visitor_id,
                        Some(KillMethod::VisitWolf),
                        &[visited_id],
                        true,
                        false,
                        true,
                        Some(Role::Wolf),
                        true,
                        &[],
                        effects,
                    );
                    return VisitResult::VisitorDied;
                }
                Role::GuardianAngel => {
                    if visited_saved {
                        return VisitResult::Success;
                    }
                    if game.rng.chance(50) {
                        self.kill_player(
                            game,
                            visitor_id,
                            Some(KillMethod::GuardWolf),
                            &[visited_id],
                            true,
                            false,
                            true,
                            Some(Role::Wolf),
                            true,
                            &[],
                            effects,
                        );
                        return VisitResult::VisitorDied;
                    }
                    return VisitResult::Success;
                }
                Role::Thief => return VisitResult::Fail,
                _ => {}
            }
        }
        // Grave traps.
        if visited_role == Role::GraveDigger {
            let dug = game.players[tidx].dug_graves_last_night;
            if dug < 1 {
                return VisitResult::Success;
            }
            if visitor_role == Role::SerialKiller {
                let day = game.day;
                if let Some(visitor) = game.player_mut(visitor_id) {
                    visitor.stumbled_grave = day;
                }
                let visited_name = game.player_mention(visited_id);
                self.send_player_key(
                    game,
                    effects,
                    visitor_id,
                    "KillerStumbled",
                    &[&visited_name],
                );
                return VisitResult::Success;
            }
            if visitor_role == Role::GuardianAngel && visited_saved {
                return VisitResult::Success;
            }
            let mut fall_chance = (20.0 + (30.0 - 30.0 * 0.5_f64.powi(dug as i32 - 1))) as u32;
            if visitor_team == Team::Village {
                fall_chance /= 2;
            }
            if game.rng.chance(fall_chance) {
                self.kill_player(
                    game,
                    visitor_id,
                    Some(KillMethod::FallGrave),
                    &[visited_id],
                    true,
                    false,
                    true,
                    Some(Role::GraveDigger),
                    false,
                    &[],
                    effects,
                );
                let key = format!("{}FellDigger", visitor_role.as_str());
                let visitor_name = game.player_mention(visitor_id);
                self.send_player_key(game, effects, visited_id, &key, &[&visitor_name]);
                return VisitResult::VisitorDied;
            } else if visitor_role != Role::Arsonist {
                return VisitResult::Fail;
            }
        }
        // Arsonists do not care whether their target is home.
        if visitor_role == Role::Arsonist {
            return VisitResult::Success;
        }
        // Harlot / Guardian Angel not at home.
        if (visited_role == Role::Harlot
            || (visited_role == Role::GuardianAngel && !is_wolf_role(visitor_role)))
            && visited_choice != 0
            && visited_choice != -1
            && !visited_frozen
        {
            if visitor_role == Role::Thief && !thief_full {
                return VisitResult::Success;
            }
            return VisitResult::Fail;
        }
        VisitResult::Success
    }

    pub(crate) fn bite_player(
        &self,
        game: &mut Game,
        target_id: i64,
        alpha_name: &str,
        effects: &mut Vec<Effect>,
    ) {
        let Some(target) = game.player_mut(target_id) else {
            return;
        };
        if target.bitten {
            return;
        }
        target.bitten = true;
        let target_name = target.mention();
        let wolf_ids: Vec<i64> = game
            .players
            .iter()
            .filter(|p| is_wolf_role(p.role))
            .map(|p| p.id)
            .collect();
        for wolf_id in wolf_ids {
            self.send_player_key(
                game,
                effects,
                wolf_id,
                "PlayerBittenWolves",
                &[&target_name, alpha_name],
            );
        }
    }

    pub(crate) fn convert_to_cult(
        &self,
        game: &mut Game,
        target_id: i64,
        actor_id: i64,
        chance: u32,
        effects: &mut Vec<Effect>,
    ) {
        if game.rng.chance(chance) {
            self.transform(
                game,
                target_id,
                Role::Cultist,
                TransformMethod::ConvertToCult,
                None,
                None,
                None,
                Some(actor_id),
                effects,
            );
        } else {
            let actor_name = game.player_mention(actor_id);
            let target_name = game.player_mention(target_id);
            let cult_ids: Vec<i64> = game
                .players
                .iter()
                .filter(|p| !p.is_dead && p.role == Role::Cultist)
                .map(|p| p.id)
                .collect();
            for cultist in cult_ids {
                self.send_player_key(
                    game,
                    effects,
                    cultist,
                    "CultUnableToConvert",
                    &[&actor_name, &target_name],
                );
            }
            self.send_player_key(game, effects, target_id, "CultAttempt", &[]);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn transform(
        &self,
        game: &mut Game,
        player_id: i64,
        to_role: Role,
        method: TransformMethod,
        new_role_model: Option<i64>,
        bullet: Option<u8>,
        has_used_ability: Option<bool>,
        source_id: Option<i64>,
        effects: &mut Vec<Effect>,
    ) {
        let Some(index) = game.players.iter().position(|p| p.id == player_id) else {
            return;
        };
        if game.players[index].is_dead
            && !matches!(
                method,
                TransformMethod::KillElder | TransformMethod::AutoConvertToCult
            )
        {
            return;
        }
        let old_role = game.players[index].role;
        let thief_full = game.config.group().contains(GroupConfig::THIEF_FULL);
        let to_role = if to_role == Role::Thief && !thief_full {
            Role::Villager
        } else {
            to_role
        };

        // Notifications that need the old state.
        let player_name = game.player_mention(player_id);
        let source_name = source_id.map(|id| game.player_mention(id));
        let old_role_model_name = game.players[index]
            .role_model
            .map(|id| game.player_mention(id));
        let mut wolf_names = String::new();
        let mut snow_wolf_name: Option<String> = None;
        if matches!(
            method,
            TransformMethod::BiteCursed | TransformMethod::AlphaBitten | TransformMethod::WildChild
        ) {
            let wolves: Vec<String> = game
                .players
                .iter()
                .filter(|p| {
                    p.id != player_id
                        && !is_team_member(p)
                        && is_wolf_role(p.role)
                        && p.role != Role::SnowWolf
                })
                .map(|p| p.mention())
                .collect();
            wolf_names = wolves.join(", ");
            snow_wolf_name = game
                .players
                .iter()
                .find(|p| p.role == Role::SnowWolf && p.id != player_id)
                .map(|p| p.mention());
        }
        let cult_ids: Vec<i64> = game
            .players
            .iter()
            .filter(|p| p.id != player_id && p.role == Role::Cultist && !p.is_dead)
            .map(|p| p.id)
            .collect();
        let mason_ids: Vec<i64> = game
            .players
            .iter()
            .filter(|p| p.id != player_id && p.role == Role::Mason && !p.is_dead)
            .map(|p| p.id)
            .collect();
        let wolf_ids: Vec<i64> = game
            .players
            .iter()
            .filter(|p| p.id != player_id && !p.is_dead && is_wolf_role(p.role))
            .map(|p| p.id)
            .collect();

        if matches!(method, TransformMethod::ConvertToCult) {
            game.players[index].day_cult = game.day;
        }
        if matches!(
            method,
            TransformMethod::ConvertToCult | TransformMethod::AutoConvertToCult
        ) {
            game.players[index].day_cult = game.day;
        }
        if let Some(role_model) = new_role_model {
            game.players[index].role_model = Some(role_model);
        }
        if let Some(value) = bullet {
            game.players[index].bullet = value;
        }
        if let Some(value) = has_used_ability {
            game.players[index].has_used_ability = value;
        }
        game.players[index].role = to_role;

        match method {
            TransformMethod::BiteCursed => {
                let mut msg = self.say(game, "CursedBitten", &[]);
                if let Some(snow) = &snow_wolf_name {
                    let pack = self.say(game, "WolfPackSnowList", &[&wolf_names, snow]);
                    msg.push(' ');
                    msg.push_str(&pack);
                } else if !wolf_names.is_empty() {
                    let pack = self.say(game, "WolfPackList", &[&wolf_names]);
                    msg.push(' ');
                    msg.push_str(&pack);
                }
                effects.push(Effect::send(player_id, msg));
                for wolf_id in &wolf_ids {
                    self.send_player_key(
                        game,
                        effects,
                        *wolf_id,
                        "CursedBittenToWolves",
                        &[&player_name],
                    );
                }
            }
            TransformMethod::Traitor => {
                self.send_player_key(game, effects, player_id, "TraitorTurnWolf", &[]);
            }
            TransformMethod::ApprenticeSeer => {
                let old_seer_name = game
                    .players
                    .iter()
                    .find(|p| p.role == Role::Seer)
                    .map(|p| p.mention())
                    .unwrap_or_else(|| self.say(game, "Seer", &[]));
                self.send_player_key(
                    game,
                    effects,
                    player_id,
                    "ApprenticeNowSeer",
                    &[&old_seer_name],
                );
                let beholder_ids: Vec<i64> = game
                    .players
                    .iter()
                    .filter(|p| !p.is_dead && p.role == Role::Beholder)
                    .map(|p| p.id)
                    .collect();
                let desc = self.role_desc(game, Role::Seer);
                for beholder_id in beholder_ids {
                    self.send_player_key(
                        game,
                        effects,
                        beholder_id,
                        "BeholderNewSeer",
                        &[&player_name, &desc],
                    );
                }
            }
            TransformMethod::ConvertToCult | TransformMethod::AutoConvertToCult => {
                self.send_player_key(game, effects, player_id, "CultConvertYou", &[]);
                let names: Vec<String> =
                    cult_ids.iter().map(|id| game.player_mention(*id)).collect();
                let team_list = names.join(", ");
                let team_msg = if team_list.is_empty() {
                    self.say(game, "CultTeam", &[])
                } else {
                    self.say(game, "CultTeam", &[&team_list])
                };
                effects.push(Effect::send(player_id, team_msg));
                for cult_id in &cult_ids {
                    let join = self.say(game, "CultJoin", &[&player_name]);
                    let mut all_names: Vec<String> =
                        cult_ids.iter().map(|id| game.player_mention(*id)).collect();
                    all_names.push(player_name.clone());
                    let list = self.say(game, "CultistsList", &[&all_names.join(", ")]);
                    effects.push(Effect::send(*cult_id, format!("{join}\n{list}")));
                }
            }
            TransformMethod::WildChild => {
                for wolf_id in &wolf_ids {
                    self.send_player_key(
                        game,
                        effects,
                        *wolf_id,
                        "WildChildToWolves",
                        &[&player_name],
                    );
                }
                let model_name = old_role_model_name.clone().unwrap_or_default();
                if let Some(snow) = &snow_wolf_name {
                    let msg = self.say(
                        game,
                        "WildChildSnowTransform",
                        &[&model_name, &wolf_names, snow],
                    );
                    effects.push(Effect::send(player_id, msg));
                } else {
                    let msg = self.say(game, "WildChildTransform", &[&model_name, &wolf_names]);
                    effects.push(Effect::send(player_id, msg));
                }
            }
            TransformMethod::Doppelganger => {
                if !matches!(
                    to_role,
                    Role::Mason
                        | Role::Cultist
                        | Role::Wolf
                        | Role::AlphaWolf
                        | Role::WolfCub
                        | Role::Lycan
                        | Role::SnowWolf
                        | Role::WildChild
                ) {
                    let info = role_info_text(&self.locale, &mut game.rng, to_role);
                    effects.push(Effect::send(player_id, info));
                }
                match to_role {
                    Role::Wolf | Role::AlphaWolf | Role::WolfCub | Role::Lycan | Role::SnowWolf => {
                        for wolf_id in &wolf_ids {
                            self.send_player_key(
                                game,
                                effects,
                                *wolf_id,
                                "DGToWolf",
                                &[&player_name],
                            );
                        }
                        let names: Vec<String> = wolf_ids
                            .iter()
                            .filter(|id| game.player(**id).is_some_and(|p| is_pack_role(p.role)))
                            .map(|id| game.player_mention(*id))
                            .collect();
                        let teammates = names.join(", ");
                        let model_name = old_role_model_name.clone().unwrap_or_default();
                        let key = match to_role {
                            Role::AlphaWolf => "DGTransformToAlpha",
                            Role::WolfCub => "DGTransformToWolfCub",
                            Role::Lycan => "DGTransformToLycan",
                            Role::SnowWolf => "DGTransformToSnowWolf",
                            _ => "DGTransformToWolf",
                        };
                        let msg = self.say(game, key, &[&model_name, &teammates]);
                        effects.push(Effect::send(player_id, msg));
                    }
                    Role::Cultist => {
                        for cult_id in &cult_ids {
                            self.send_player_key(
                                game,
                                effects,
                                *cult_id,
                                "DGToCult",
                                &[&player_name],
                            );
                        }
                        let names: Vec<String> =
                            cult_ids.iter().map(|id| game.player_mention(*id)).collect();
                        let model_name = old_role_model_name.clone().unwrap_or_default();
                        let msg =
                            self.say(game, "DGTransformToCult", &[&model_name, &names.join(", ")]);
                        effects.push(Effect::send(player_id, msg));
                    }
                    Role::Mason => {
                        for mason_id in &mason_ids {
                            self.send_player_key(
                                game,
                                effects,
                                *mason_id,
                                "DGToMason",
                                &[&player_name],
                            );
                        }
                        let names: Vec<String> = mason_ids
                            .iter()
                            .map(|id| game.player_mention(*id))
                            .collect();
                        let model_name = old_role_model_name.clone().unwrap_or_default();
                        let msg = self.say(
                            game,
                            "DGTransformToMason",
                            &[&model_name, &names.join(", ")],
                        );
                        effects.push(Effect::send(player_id, msg));
                    }
                    Role::CultistHunter => {}
                    _ => {}
                }
            }
            TransformMethod::AlphaBitten => {
                for cult_id in &cult_ids {
                    self.send_player_key(game, effects, *cult_id, "CultistBitten", &[&player_name]);
                }
                let mut msg = self.say(game, "BittenTurned", &[]);
                if !wolf_names.is_empty() {
                    let list = if let Some(snow) = &snow_wolf_name {
                        self.say(game, "WolfPackSnowList", &[&wolf_names, snow])
                    } else {
                        self.say(game, "WolfPackList", &[&wolf_names])
                    };
                    msg.push(' ');
                    msg.push_str(&list);
                }
                effects.push(Effect::send(player_id, msg));
            }
            TransformMethod::ThiefSteal => {
                let target_name = source_name
                    .clone()
                    .or(old_role_model_name.clone())
                    .unwrap_or_default();
                self.send_player_key(game, effects, player_id, "ThiefStoleRole", &[&target_name]);
                let info = role_info_text(&self.locale, &mut game.rng, to_role);
                effects.push(Effect::send(player_id, info));
                match to_role {
                    Role::Wolf | Role::AlphaWolf | Role::WolfCub | Role::Lycan | Role::SnowWolf => {
                        for wolf_id in &wolf_ids {
                            if game.player(*wolf_id).is_some_and(|p| is_wolf_role(p.role)) {
                                self.send_player_key(
                                    game,
                                    effects,
                                    *wolf_id,
                                    "ThiefToWolf",
                                    &[&target_name, &player_name],
                                );
                            }
                        }
                    }
                    Role::Cultist => {
                        for cult_id in &cult_ids {
                            self.send_player_key(
                                game,
                                effects,
                                *cult_id,
                                "ThiefToCult",
                                &[&target_name, &player_name],
                            );
                        }
                    }
                    Role::Mason => {
                        for mason_id in &mason_ids {
                            self.send_player_key(
                                game,
                                effects,
                                *mason_id,
                                "ThiefToMason",
                                &[&target_name, &player_name],
                            );
                        }
                    }
                    _ => {}
                }
            }
            TransformMethod::ThiefStolen => {
                let key = if thief_full {
                    "ThiefStoleYourRoleThief"
                } else {
                    "ThiefStoleYourRoleVillager"
                };
                self.send_player_key(game, effects, player_id, key, &[]);
            }
            TransformMethod::KillElder | TransformMethod::VisitBarTooOften => {}
        }

        // General transformations after a role change.
        if old_role == Role::ApprenticeSeer || to_role == Role::ApprenticeSeer {
            let no_seer = !game
                .players
                .iter()
                .any(|p| !p.is_dead && p.role == Role::Seer);
            if no_seer && to_role == Role::ApprenticeSeer {
                self.transform(
                    game,
                    player_id,
                    Role::Seer,
                    TransformMethod::ApprenticeSeer,
                    None,
                    None,
                    None,
                    None,
                    effects,
                );
            }
        }
        if to_role == Role::Traitor
            && !game
                .players
                .iter()
                .any(|p| !p.is_dead && is_pack_role(p.role))
        {
            self.transform(
                game,
                player_id,
                Role::Wolf,
                TransformMethod::Traitor,
                None,
                None,
                None,
                None,
                effects,
            );
        }
        let _ = old_role;
    }

    /// Port of `CheckRoleChanges` (Apprentice Seer, Wild Child, Doppelganger).
    pub(crate) fn check_role_changes(
        &self,
        game: &mut Game,
        check_bitten: bool,
        effects: &mut Vec<Effect>,
    ) {
        let has_alive_seer = game
            .players
            .iter()
            .any(|p| !p.is_dead && p.role == Role::Seer);
        if !has_alive_seer
            && let Some(app) = game
                .players
                .iter()
                .find(|p| !p.is_dead && p.role == Role::ApprenticeSeer)
                .map(|p| p.id)
            && (!check_bitten || !game.player(app).is_some_and(|p| p.bitten))
        {
            self.transform(
                game,
                app,
                Role::Seer,
                TransformMethod::ApprenticeSeer,
                None,
                None,
                None,
                None,
                effects,
            );
        }

        // Wild Child transforms when their role model dies.
        let wild = game
            .players
            .iter()
            .find(|p| !p.is_dead && p.role == Role::WildChild)
            .map(|p| (p.id, p.role_model, p.bitten));
        if let Some((wild_id, model, bitten)) = wild
            && (!check_bitten || !bitten)
            && let Some(model_id) = model
            && game.player(model_id).is_some_and(|p| p.is_dead)
        {
            self.transform(
                game,
                wild_id,
                Role::Wolf,
                TransformMethod::WildChild,
                None,
                None,
                None,
                None,
                effects,
            );
        }

        // Doppelganger takes the role of their dead model.
        let doppel = game
            .players
            .iter()
            .find(|p| !p.is_dead && p.role == Role::Doppelganger)
            .map(|p| (p.id, p.role_model, p.bitten));
        if let Some((doppel_id, model, bitten)) = doppel
            && (!check_bitten || !bitten)
            && let Some(model_id) = model
            && game.player(model_id).is_some_and(|p| p.is_dead)
            && let Some(model_player) = game.player(model_id).cloned()
        {
            let new_role = model_player.role;
            let new_model = model_player.role_model;
            let bullet = if matches!(new_role, Role::Gunner | Role::Spumpkin) {
                Some(2)
            } else {
                None
            };
            self.transform(
                game,
                doppel_id,
                new_role,
                TransformMethod::Doppelganger,
                new_model,
                bullet,
                Some(false),
                Some(model_id),
                effects,
            );
        }
    }

    /// Turns players bitten by the Alpha Wolf into wolves at the start of the
    /// next night (C# `NightCycle` reset loop).
    pub(crate) fn apply_bitten_turns(&self, game: &mut Game, effects: &mut Vec<Effect>) {
        let bitten_ids: Vec<i64> = game
            .players
            .iter()
            .filter(|p| !p.is_dead && p.bitten && !is_wolf_role(p.role))
            .map(|p| p.id)
            .collect();
        for bitten_id in bitten_ids {
            if let Some(player) = game.player_mut(bitten_id) {
                player.bitten = false;
            }
            self.transform(
                game,
                bitten_id,
                Role::Wolf,
                TransformMethod::AlphaBitten,
                None,
                None,
                None,
                None,
                effects,
            );
        }
    }

    pub(crate) fn steal_role(
        &self,
        game: &mut Game,
        thief_id: i64,
        target_id: i64,
        effects: &mut Vec<Effect>,
    ) {
        let Some(target) = game.player(target_id).cloned() else {
            return;
        };
        if target.is_dead {
            let candidates: Vec<i64> = game
                .players
                .iter()
                .filter(|p| !p.is_dead && p.id != thief_id)
                .map(|p| p.id)
                .collect();
            if candidates.is_empty() {
                return;
            }
            let choice = candidates[game.rng.next_usize(candidates.len())];
            let name = game.player_mention(choice);
            self.send_player_key(game, effects, thief_id, "ThiefStealChosen", &[&name]);
            return;
        }
        if self.visit_player(game, thief_id, target_id, effects) != VisitResult::Success {
            return;
        }
        let Some(target_now) = game.player(target_id).cloned() else {
            return;
        };
        let thief_full = game.config.group().contains(GroupConfig::THIEF_FULL);
        let stolen_to = if thief_full {
            Role::Thief
        } else {
            Role::Villager
        };
        self.transform(
            game,
            target_id,
            stolen_to,
            TransformMethod::ThiefStolen,
            None,
            None,
            None,
            Some(thief_id),
            effects,
        );
        // Copy the stolen role attributes to the thief.
        if let Some(thief) = game.player_mut(thief_id) {
            thief.role = target_now.role;
            thief.bullet = target_now.bullet;
            thief.has_used_ability = target_now.has_used_ability;
            thief.role_model = target_now.role_model;
        }
        self.transform(
            game,
            thief_id,
            target_now.role,
            TransformMethod::ThiefSteal,
            target_now.role_model,
            Some(target_now.bullet),
            Some(target_now.has_used_ability),
            Some(target_id),
            effects,
        );
    }
}

fn is_team_member(player: &Player) -> bool {
    matches!(team_of_role(player.role), Team::Wolf)
        && is_wolf_role(player.role)
        && player.role != Role::SnowWolf
}
