use crate::config::{ConfigCallback, GroupMode, GroupSettings, MediaSituation, ShowRolesEnd};
use crate::effect::Effect;
use crate::engine::{CallbackEvent, Engine};
use crate::menu;
use domain::{ConfigGroup, GroupConfig, Role, SettingQuestion};
use lang::{LanguageDescriptor, builtin_base_names, builtin_language, builtin_variants};
use std::str::FromStr;

impl Engine {
    pub(crate) fn config_text(&self, key: &str, args: &[&str]) -> String {
        let mut rng = crate::rng::GameRng::new(0);
        menu::t(&self.locale, &mut rng, key, args)
    }

    pub(crate) fn handle_config_callback(
        &self,
        settings: &mut GroupSettings,
        event: &CallbackEvent,
        callback: ConfigCallback,
        now: i64,
    ) -> Vec<Effect> {
        match callback {
            ConfigCallback::Dummy => self.config_answer_only(event, None, false),
            ConfigCallback::Done { .. } => {
                let mut effects = self.config_answer_only(event, None, false);
                let text = self.config_text("ThankYou", &[]);
                effects.push(Effect::edit(event.chat_id, event.message_id, text, None));
                effects
            }
            ConfigCallback::Group {
                chat_id,
                group,
                back,
            } => {
                if !event.is_admin {
                    return self.config_admin_only(event);
                }
                let mut effects = self.config_answer_only(event, None, false);
                if back {
                    let text = self.config_text("WhatToDo", &[]);
                    let markup = menu::config_main_markup(&self.locale, chat_id);
                    effects.push(Effect::edit(
                        event.chat_id,
                        event.message_id,
                        text,
                        Some(markup),
                    ));
                } else if group == ConfigGroup::RoleConfig {
                    let text = self.config_text("RoleConfigInfo", &[]);
                    let markup = menu::role_config_markup(&self.locale, chat_id, settings);
                    effects.push(Effect::edit(
                        event.chat_id,
                        event.message_id,
                        text,
                        Some(markup),
                    ));
                } else if group == ConfigGroup::Media {
                    let text = self.config_text("MediaSettingsInfo", &[]);
                    let markup =
                        menu::config_submenu_markup(&self.locale, chat_id, group, settings);
                    effects.push(Effect::edit(
                        event.chat_id,
                        event.message_id,
                        text,
                        Some(markup),
                    ));
                } else {
                    let text = self.config_text("WhatToDo", &[]);
                    let markup =
                        menu::config_submenu_markup(&self.locale, chat_id, group, settings);
                    effects.push(Effect::edit(
                        event.chat_id,
                        event.message_id,
                        text,
                        Some(markup),
                    ));
                }
                effects
            }
            ConfigCallback::LanguageBase {
                chat_id,
                base_index,
            } => {
                if !event.is_admin {
                    return self.config_admin_only(event);
                }
                self.handle_language_base(settings, event, chat_id, base_index)
            }
            ConfigCallback::LanguageFile {
                chat_id,
                language_index,
            } => {
                if !event.is_admin {
                    return self.config_admin_only(event);
                }
                let Some(descriptor) = lang::builtin_language_by_index(language_index) else {
                    return self.config_answer_only(event, None, false);
                };
                self.apply_language_selection(settings, event, chat_id, descriptor)
            }
            ConfigCallback::Action {
                chat_id,
                command,
                choice,
            } => {
                if !event.is_admin {
                    return self.config_admin_only(event);
                }
                let choice = choice.as_deref().unwrap_or("");
                if choice.eq_ignore_ascii_case("cancel") {
                    let Some(group) = config_group_for_command(&command) else {
                        return self.config_answer_only(event, None, false);
                    };
                    return self.config_show_submenu(event, chat_id, group, settings, None);
                }
                self.handle_config_action(settings, event, chat_id, &command, choice, now)
            }
        }
    }

    fn config_answer_only(
        &self,
        event: &CallbackEvent,
        text: Option<String>,
        alert: bool,
    ) -> Vec<Effect> {
        let mut effects = Vec::new();
        self.answer(&mut effects, &event.callback_id, text, alert);
        effects
    }

    fn config_admin_only(&self, event: &CallbackEvent) -> Vec<Effect> {
        let text = self.config_text("GroupAdminOnly", &[]);
        self.config_answer_only(event, Some(text), true)
    }

    fn config_show_submenu(
        &self,
        event: &CallbackEvent,
        chat_id: i64,
        group: ConfigGroup,
        settings: &GroupSettings,
        answer: Option<String>,
    ) -> Vec<Effect> {
        let mut effects = self.config_answer_only(event, answer, false);
        let text = if group == ConfigGroup::Media {
            self.config_text("MediaSettingsInfo", &[])
        } else {
            self.config_text("WhatToDo", &[])
        };
        let markup = menu::config_submenu_markup(&self.locale, chat_id, group, settings);
        effects.push(Effect::edit(
            event.chat_id,
            event.message_id,
            text,
            Some(markup),
        ));
        effects
    }

    fn config_show_prompt(
        &self,
        event: &CallbackEvent,
        text: String,
        buttons: Vec<(String, String)>,
    ) -> Vec<Effect> {
        self.config_show_prompt_grid(event, text, buttons, 1)
    }

    fn config_show_prompt_grid(
        &self,
        event: &CallbackEvent,
        text: String,
        buttons: Vec<(String, String)>,
        columns: usize,
    ) -> Vec<Effect> {
        let mut effects = self.config_answer_only(event, None, false);
        let markup = menu::config_options_grid_markup(buttons, columns);
        effects.push(Effect::edit(
            event.chat_id,
            event.message_id,
            text,
            Some(markup),
        ));
        effects
    }

    fn config_show_main(
        &self,
        event: &CallbackEvent,
        chat_id: i64,
        answer: Option<String>,
    ) -> Vec<Effect> {
        let mut effects = self.config_answer_only(event, answer, false);
        let text = self.config_text("WhatToDo", &[]);
        let markup = menu::config_main_markup(&self.locale, chat_id);
        effects.push(Effect::edit(
            event.chat_id,
            event.message_id,
            text,
            Some(markup),
        ));
        effects
    }

    fn handle_language_base(
        &self,
        settings: &mut GroupSettings,
        event: &CallbackEvent,
        chat_id: i64,
        base_index: usize,
    ) -> Vec<Effect> {
        let Some(base) = builtin_base_names().get(base_index).copied() else {
            return self.config_answer_only(event, None, false);
        };
        let variants = builtin_variants(base);
        if variants.is_empty() {
            return self.config_answer_only(event, None, false);
        }
        if variants.len() == 1 {
            return self.apply_language_selection(settings, event, chat_id, variants[0]);
        }
        let current_variant = if settings.group().contains(GroupConfig::RANDOM_LANG_VARIANT) {
            "Random".to_owned()
        } else {
            builtin_language(&settings.language)
                .map(LanguageDescriptor::variant_name)
                .unwrap_or_default()
                .to_owned()
        };
        let text = self.config_text("WhatVariant", &[&current_variant]);
        let buttons = variants
            .into_iter()
            .filter_map(|descriptor| {
                let index = lang::builtin_language_index(descriptor.file_name)?;
                Some((
                    descriptor.variant_name().to_owned(),
                    format!("setlang|{chat_id}|file|{index}"),
                ))
            })
            .collect();
        self.config_show_prompt_grid(event, text, buttons, 2)
    }

    fn apply_language_selection(
        &self,
        settings: &mut GroupSettings,
        event: &CallbackEvent,
        chat_id: i64,
        descriptor: &LanguageDescriptor,
    ) -> Vec<Effect> {
        settings.language = descriptor.file_name.to_owned();
        settings.set_flag(GroupConfig::RANDOM_LANG_VARIANT, false);
        let label = descriptor.display_label();
        let answer = self.config_text("LangSet", &[&label]);
        self.config_show_main(event, chat_id, Some(answer))
    }

    fn language_prompt(
        &self,
        event: &CallbackEvent,
        chat_id: i64,
        settings: &GroupSettings,
    ) -> Vec<Effect> {
        let current_base = builtin_language(&settings.language)
            .map(LanguageDescriptor::base_name)
            .unwrap_or(settings.language.as_str());
        let text = self.config_text("WhatLang", &[current_base]);
        let buttons = builtin_base_names()
            .iter()
            .enumerate()
            .map(|(index, base)| {
                (
                    (*base).to_owned(),
                    format!("setlang|{chat_id}|base|{index}"),
                )
            })
            .collect();
        self.config_show_prompt_grid(event, text, buttons, 2)
    }

    fn config_toggle_buttons(
        &self,
        pos_label: &str,
        neg_label: &str,
        command: &str,
        chat_id: i64,
    ) -> Vec<(String, String)> {
        vec![
            (
                self.config_text(pos_label, &[]),
                format!("set{command}|{chat_id}|true"),
            ),
            (
                self.config_text(neg_label, &[]),
                format!("set{command}|{chat_id}|false"),
            ),
            (
                self.config_text("Cancel", &[]),
                format!("set{command}|{chat_id}|cancel"),
            ),
        ]
    }

    #[allow(clippy::too_many_arguments)]
    fn handle_config_action(
        &self,
        settings: &mut GroupSettings,
        event: &CallbackEvent,
        chat_id: i64,
        command: &str,
        choice: &str,
        now: i64,
    ) -> Vec<Effect> {
        match command {
            "lang" => self.language_prompt(event, chat_id, settings),
            "maxplayer" => {
                let current = settings.max_players.to_string();
                let text = self.config_text("MaxPlayersQ", &[&current]);
                let mut buttons: Vec<(String, String)> = [5, 10, 15, 20, 25, 30, 35]
                    .into_iter()
                    .map(|value| (value.to_string(), format!("setmaxplayer|{chat_id}|{value}")))
                    .collect();
                buttons.push((
                    self.config_text("Cancel", &[]),
                    format!("setmaxplayer|{chat_id}|cancel"),
                ));
                self.config_show_prompt(event, text, buttons)
            }
            "setmaxplayer" => {
                let Ok(value) = choice.parse::<usize>() else {
                    return self.config_answer_only(event, None, false);
                };
                let old_max = settings.max_players;
                settings.max_players = value;
                if value > old_max {
                    settings.role_flags = settings.role_set().without_valid_flag().to_db();
                }
                let answer = self.config_text("MaxPlayersA", &[choice]);
                self.config_show_submenu(
                    event,
                    chat_id,
                    ConfigGroup::GroupSettings,
                    settings,
                    Some(answer),
                )
            }
            "mode" => {
                let current = settings.group_mode.as_str();
                let text = self.config_text("GameModeQ", &[current]);
                let mut buttons = vec![
                    (
                        self.config_text("NormalOnly", &[]),
                        format!("setmode|{chat_id}|Normal"),
                    ),
                    (
                        self.config_text("ChaosOnly", &[]),
                        format!("setmode|{chat_id}|Chaos"),
                    ),
                    (
                        self.config_text("PlayerChoice", &[]),
                        format!("setmode|{chat_id}|Player"),
                    ),
                ];
                buttons.push((
                    self.config_text("Cancel", &[]),
                    format!("setmode|{chat_id}|cancel"),
                ));
                self.config_show_prompt(event, text, buttons)
            }
            "setmode" => {
                let Ok(mode) = GroupMode::from_str(choice) else {
                    return self.config_answer_only(event, None, false);
                };
                settings.group_mode = mode;
                let answer = self.config_text("GameModeA", &[choice]);
                self.config_show_submenu(
                    event,
                    chat_id,
                    ConfigGroup::GroupSettings,
                    settings,
                    Some(answer),
                )
            }
            "endroles" => {
                let current = settings.show_roles_end.as_str();
                let text = self.config_text("ShowRolesEndQ", &[current]);
                let mut buttons = vec![
                    (
                        self.config_text("ShowNone", &[]),
                        format!("setendroles|{chat_id}|None"),
                    ),
                    (
                        self.config_text("ShowLiving", &[]),
                        format!("setendroles|{chat_id}|Living"),
                    ),
                    (
                        self.config_text("ShowAll", &[]),
                        format!("setendroles|{chat_id}|All"),
                    ),
                ];
                buttons.push((
                    self.config_text("Cancel", &[]),
                    format!("setendroles|{chat_id}|cancel"),
                ));
                self.config_show_prompt(event, text, buttons)
            }
            "setendroles" => {
                let Ok(show) = ShowRolesEnd::from_str(choice) else {
                    return self.config_answer_only(event, None, false);
                };
                settings.show_roles_end = show;
                let answer = self.config_text("ShowRolesEndA", &[choice]);
                self.config_show_submenu(
                    event,
                    chat_id,
                    ConfigGroup::Mechanics,
                    settings,
                    Some(answer),
                )
            }
            "mediainfo" => {
                let Some(situation) = MediaSituation::from_key(choice) else {
                    return self.config_answer_only(event, None, false);
                };
                let mut rng = crate::rng::GameRng::new(0);
                let label = menu::media_situation_label(&self.locale, &mut rng, situation);
                let status = match settings.media.get(situation) {
                    Some(media) => menu::media_kind_label(&self.locale, &mut rng, media.kind),
                    None => self.config_text("MediaNotSet", &[]),
                };
                let text = self.config_text("MediaInfo", &[&label, &status, situation.key()]);
                let mut buttons = Vec::new();
                if settings.media.get(situation).is_some() {
                    buttons.push((
                        self.config_text("MediaRemove", &[]),
                        format!("cleargif|{chat_id}|{}", situation.key()),
                    ));
                }
                buttons.push((self.config_text("Back", &[]), format!("Media|{chat_id}")));
                self.config_show_prompt_grid(event, text, buttons, 1)
            }
            "cleargif" => {
                let Some(situation) = MediaSituation::from_key(choice) else {
                    return self.config_answer_only(event, None, false);
                };
                let mut rng = crate::rng::GameRng::new(0);
                let label = menu::media_situation_label(&self.locale, &mut rng, situation);
                let removed = settings.media.remove(situation).is_some();
                let key = if removed {
                    "MediaClearedA"
                } else {
                    "MediaNotSetA"
                };
                let answer = self.config_text(key, &[&label]);
                self.config_show_submenu(event, chat_id, ConfigGroup::Media, settings, Some(answer))
            }
            "daytimer" => {
                let current = (settings.day_seconds + 60).to_string();
                let text = self.config_text("SetDayTimeQ", &["120", &current]);
                let buttons = timer_buttons(
                    self,
                    &["90", "120", "150", "180"],
                    &["30", "60", "90", "120"],
                    "setday",
                    chat_id,
                );
                self.config_show_prompt(event, text, buttons)
            }
            "setday" => {
                let Ok(value) = choice.parse::<i64>() else {
                    return self.config_answer_only(event, None, false);
                };
                settings.day_seconds = value;
                let answer = self.config_text("SetDayTimeA", &[&(value + 60).to_string()]);
                self.config_show_submenu(
                    event,
                    chat_id,
                    ConfigGroup::Timers,
                    settings,
                    Some(answer),
                )
            }
            "nighttimer" => {
                let current = settings.night_seconds.to_string();
                let text = self.config_text("SetNightTimeQ", &["90", &current]);
                let buttons = timer_buttons(
                    self,
                    &["30", "60", "90", "120"],
                    &["30", "60", "90", "120"],
                    "setnight",
                    chat_id,
                );
                self.config_show_prompt(event, text, buttons)
            }
            "setnight" => {
                let Ok(value) = choice.parse::<i64>() else {
                    return self.config_answer_only(event, None, false);
                };
                settings.night_seconds = value;
                let answer = self.config_text("SetNightTimeA", &[choice]);
                self.config_show_submenu(
                    event,
                    chat_id,
                    ConfigGroup::Timers,
                    settings,
                    Some(answer),
                )
            }
            "lynchtimer" => {
                let current = settings.lynch_seconds.to_string();
                let text = self.config_text("SetLynchTimeQ", &["90", &current]);
                let buttons = timer_buttons(
                    self,
                    &["30", "60", "90", "120"],
                    &["30", "60", "90", "120"],
                    "setlynch",
                    chat_id,
                );
                self.config_show_prompt(event, text, buttons)
            }
            "setlynch" => {
                let Ok(value) = choice.parse::<i64>() else {
                    return self.config_answer_only(event, None, false);
                };
                settings.lynch_seconds = value;
                let answer = self.config_text("SetLynchTimeA", &[choice]);
                self.config_show_submenu(
                    event,
                    chat_id,
                    ConfigGroup::Timers,
                    settings,
                    Some(answer),
                )
            }
            "maxextend" => {
                let current = settings.max_extend_seconds.to_string();
                let text = self.config_text("MaxExtendQ", &["60", &current]);
                let buttons = timer_buttons(
                    self,
                    &["60", "120", "180", "240", "300"],
                    &["60", "120", "180", "240", "300"],
                    "setmaxextend",
                    chat_id,
                );
                self.config_show_prompt(event, text, buttons)
            }
            "setmaxextend" => {
                let Ok(value) = choice.parse::<i64>() else {
                    return self.config_answer_only(event, None, false);
                };
                settings.max_extend_seconds = value;
                let answer = self.config_text("MaxExtendA", &[choice]);
                self.config_show_submenu(
                    event,
                    chat_id,
                    ConfigGroup::Timers,
                    settings,
                    Some(answer),
                )
            }
            "togglerole" => {
                match choice {
                    "enableall" => settings.enable_all_roles(),
                    "disableall" => settings.disable_all_roles(),
                    value => {
                        let Ok(bits) = value.parse::<u64>() else {
                            return self.config_answer_only(event, None, false);
                        };
                        let Some(role) = Role::ALL.into_iter().find(|role| role.bit() == bits)
                        else {
                            return self.config_answer_only(event, None, false);
                        };
                        settings.toggle_role(role);
                    }
                }
                let text = self.config_text("RoleConfigInfo", &[]);
                let markup = menu::role_config_markup(&self.locale, chat_id, settings);
                let mut effects = self.config_answer_only(event, None, false);
                effects.push(Effect::edit(
                    event.chat_id,
                    event.message_id,
                    text,
                    Some(markup),
                ));
                effects
            }
            "validateroles" => {
                let valid = settings.validate_roles(now);
                let key = if valid {
                    "RoleConfigValid"
                } else {
                    "RoleConfigInvalid"
                };
                let answer = self.config_text(key, &[]);
                let mut effects = self.config_answer_only(event, Some(answer), true);
                let text = self.config_text("RoleConfigInfo", &[]);
                let markup = menu::role_config_markup(&self.locale, chat_id, settings);
                effects.push(Effect::edit(
                    event.chat_id,
                    event.message_id,
                    text,
                    Some(markup),
                ));
                effects
            }
            _ => self.handle_config_flag_action(settings, event, chat_id, command, choice),
        }
    }

    fn handle_config_flag_action(
        &self,
        settings: &mut GroupSettings,
        event: &CallbackEvent,
        chat_id: i64,
        command: &str,
        choice: &str,
    ) -> Vec<Effect> {
        if let Some(short_name) = command.strip_prefix("set")
            && let Some(spec) = GroupConfig::by_short_name(short_name).filter(|spec| spec.editable)
        {
            let current = choice == "true";
            settings.set_flag(spec.flag, current);
            let question = spec
                .question
                .map(|question| question.setting_question)
                .unwrap_or(SettingQuestion::AllowDisallow);
            let (pos, neg) = menu::question_labels(question);
            let label = if current { pos } else { neg };
            let label_text = self.config_text(label, &[]);
            let answer = self.config_text(&format!("{}A", spec.enum_name), &[&label_text]);
            let group = spec.config_group.unwrap_or(ConfigGroup::GroupSettings);
            return self.config_show_submenu(event, chat_id, group, settings, Some(answer));
        }

        if let Some(spec) = GroupConfig::by_short_name(command).filter(|spec| spec.editable) {
            let Some(question_spec) = spec.question else {
                return self.config_answer_only(event, None, false);
            };
            let (pos, neg) = menu::question_labels(question_spec.setting_question);
            let current = settings.group().contains(spec.flag);
            let label = if current { pos } else { neg };
            let label_text = self.config_text(label, &[]);
            let text = self.config_text(&format!("{}Q", spec.enum_name), &[&label_text]);
            let buttons = self.config_toggle_buttons(pos, neg, question_spec.short_name, chat_id);
            return self.config_show_prompt(event, text, buttons);
        }

        self.config_answer_only(event, None, false)
    }
}

fn config_group_for_command(command: &str) -> Option<ConfigGroup> {
    let base = command.strip_prefix("set").unwrap_or(command);
    ConfigGroup::from_option_name(base)
}

fn timer_buttons(
    engine: &Engine,
    labels: &[&str],
    values: &[&str],
    command: &str,
    chat_id: i64,
) -> Vec<(String, String)> {
    let mut buttons: Vec<(String, String)> = labels
        .iter()
        .zip(values.iter())
        .map(|(label, value)| ((*label).to_owned(), format!("{command}|{chat_id}|{value}")))
        .collect();
    buttons.push((
        engine.config_text("Cancel", &[]),
        format!("{command}|{chat_id}|cancel"),
    ));
    buttons
}
