use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Binding {
    pub cmd: bool,
    pub shift: bool,
    pub key: char,
}

impl Binding {
    pub const fn primary(key: char) -> Self {
        Binding {
            cmd: true,
            shift: false,
            key,
        }
    }

    pub const fn primary_shift(key: char) -> Self {
        Binding {
            cmd: true,
            shift: true,
            key,
        }
    }

    pub fn format(self) -> String {
        let mut text = String::new();
        if self.cmd {
            text.push_str("cmd");
        }
        if self.shift {
            if !text.is_empty() {
                text.push('+');
            }
            text.push_str("shift");
        }
        if !text.is_empty() {
            text.push('+');
        }
        text.push(self.key);
        text
    }

    pub fn parse(serialized: &str) -> Option<Binding> {
        let tokens: Vec<&str> = serialized.split('+').collect();
        let (last, head) = tokens.split_last()?;
        let mut key_chars = last.chars();
        let key = key_chars.next()?;
        if key_chars.next().is_some() {
            return None;
        }
        let mut binding = Binding {
            cmd: false,
            shift: false,
            key: key.to_ascii_lowercase(),
        };
        for token in head.iter() {
            match *token {
                "cmd" => binding.cmd = true,
                "shift" => binding.shift = true,
                _ => return None,
            }
        }
        Some(binding)
    }

    pub fn from_event(event: &rune::KeyEvent) -> Option<Binding> {
        if !event.mods.cmd {
            return None;
        }
        let key = match &event.key {
            rune::Key::Command(letter) => letter.to_ascii_lowercase(),
            rune::Key::Text(text) if text.chars().count() == 1 => {
                text.chars().next().map(|c| c.to_ascii_lowercase())?
            }
            _ => return None,
        };
        Some(Binding {
            cmd: true,
            shift: event.mods.shift,
            key,
        })
    }

    pub fn display(self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.cmd {
            parts.push("Ctrl".to_string());
        }
        if self.shift {
            parts.push("Shift".to_string());
        }
        let key = match self.key {
            ',' => " ,".trim().to_string(),
            letter => letter.to_uppercase().collect(),
        };
        parts.push(key);
        parts.join("+")
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CommandSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub default: Binding,
}

pub const COMMANDS: &[CommandSpec] = &[
    CommandSpec {
        id: "new-session",
        label: "New session",
        default: Binding::primary('n'),
    },
    CommandSpec {
        id: "toggle-sidebar",
        label: "Toggle sidebar",
        default: Binding::primary('b'),
    },
    CommandSpec {
        id: "open-settings",
        label: "Settings",
        default: Binding::primary(','),
    },
    CommandSpec {
        id: "toggle-inspector",
        label: "Toggle inspector",
        default: Binding::primary('i'),
    },
    CommandSpec {
        id: "toggle-inspector-alt",
        label: "Toggle inspector (alternate)",
        default: Binding::primary_shift('i'),
    },
    CommandSpec {
        id: "toggle-element-picker",
        label: "Toggle element picker",
        default: Binding::primary('e'),
    },
    CommandSpec {
        id: "focus-search",
        label: "Search sessions",
        default: Binding::primary('f'),
    },
    CommandSpec {
        id: "save-file",
        label: "Save file in editor",
        default: Binding::primary('s'),
    },
    CommandSpec {
        id: "chat-tab",
        label: "Chat tab",
        default: Binding::primary_shift('c'),
    },
    CommandSpec {
        id: "activity-tab",
        label: "Activity tab",
        default: Binding::primary_shift('t'),
    },
    CommandSpec {
        id: "activity-tab-alt",
        label: "Activity tab (alternate)",
        default: Binding::primary_shift('s'),
    },
    CommandSpec {
        id: "extensions-plugin-settings",
        label: "Extensions plugin settings",
        default: Binding::primary_shift('f'),
    },
    CommandSpec {
        id: "settings-account",
        label: "Settings account page",
        default: Binding::primary_shift('a'),
    },
    CommandSpec {
        id: "fork-session",
        label: "Fork session",
        default: Binding::primary_shift('k'),
    },
    CommandSpec {
        id: "extensions-skills",
        label: "Extensions Skills tab",
        default: Binding::primary_shift('l'),
    },
    CommandSpec {
        id: "extensions-installed",
        label: "Extensions installed tab",
        default: Binding::primary_shift('u'),
    },
    CommandSpec {
        id: "terminal-tab",
        label: "Terminal inspector tab",
        default: Binding::primary_shift('x'),
    },
    CommandSpec {
        id: "dock-undo",
        label: "Undo dock layout change",
        default: Binding::primary('z'),
    },
    CommandSpec {
        id: "dock-redo",
        label: "Redo dock layout change",
        default: Binding::primary_shift('z'),
    },
];

pub const FIXED_BINDINGS: &[(&str, Binding)] = &[
    ("Attach file (fixed)", Binding::primary('k')),
    ("Quit (fixed)", Binding::primary('q')),
];

pub const FIXED_VIEW_KEYS: &[char] = &['1', '2', '3', '4', '5', '6'];

pub fn spec(id: &str) -> Option<&'static CommandSpec> {
    COMMANDS.iter().find(|spec| spec.id == id)
}

pub fn effective_binding(overrides: &BTreeMap<String, String>, id: &str) -> Option<Binding> {
    match overrides.get(id) {
        Some(serialized) => Binding::parse(serialized),
        None => spec(id).map(|spec| spec.default),
    }
}

pub fn binding_conflict(
    overrides: &BTreeMap<String, String>,
    id: &str,
    candidate: Binding,
) -> Option<String> {
    for (label, fixed) in FIXED_BINDINGS {
        if *fixed == candidate {
            return Some(label.to_string());
        }
    }
    if candidate.cmd && FIXED_VIEW_KEYS.contains(&candidate.key) {
        return Some("View shortcut Ctrl+digit (fixed)".to_string());
    }
    for other in COMMANDS {
        if other.id != id && effective_binding(overrides, other.id) == Some(candidate) {
            return Some(other.label.to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(key: rune::Key, cmd: bool, shift: bool) -> rune::KeyEvent {
        rune::KeyEvent {
            key,
            mods: rune::Mods {
                cmd,
                shift,
                ..Default::default()
            },
        }
    }

    #[test]
    fn binding_serialization_round_trips() {
        for binding in [
            Binding::primary('n'),
            Binding::primary_shift('t'),
            Binding::primary(','),
        ] {
            assert_eq!(Binding::parse(&binding.format()), Some(binding));
        }
        assert_eq!(Binding::primary_shift('t').format(), "cmd+shift+t");
        assert_eq!(Binding::primary('n').format(), "cmd+n");
        assert_eq!(Binding::parse(""), None);
        assert_eq!(Binding::parse("cmd+"), None);
        assert_eq!(Binding::parse("cmd+nt"), None);
        assert_eq!(Binding::parse("alt+n"), None);
        assert_eq!(Binding::parse("shift+n").map(|b| b.shift), Some(true));
    }

    #[test]
    fn binding_from_event_reads_command_and_text_forms() {
        assert_eq!(
            Binding::from_event(&event(rune::Key::Command('t'), true, true)),
            Some(Binding::primary_shift('t'))
        );
        assert_eq!(
            Binding::from_event(&event(rune::Key::Text("T".to_string()), true, true)),
            Some(Binding::primary_shift('t'))
        );
        assert_eq!(
            Binding::from_event(&event(rune::Key::Text("1".to_string()), true, false)),
            Some(Binding::primary('1'))
        );
        assert_eq!(
            Binding::from_event(&event(rune::Key::Command('n'), false, false)),
            None
        );
        assert_eq!(
            Binding::from_event(&event(rune::Key::Enter, true, false)),
            None
        );
    }

    #[test]
    fn catalog_defaults_are_unique_and_unconflicted() {
        let mut seen: Vec<Binding> = Vec::new();
        for spec in COMMANDS {
            assert!(
                !seen.contains(&spec.default),
                "duplicate default {}",
                spec.id
            );
            seen.push(spec.default);
        }
        let empty = BTreeMap::new();
        for spec in COMMANDS {
            assert_eq!(
                binding_conflict(&empty, spec.id, spec.default),
                None,
                "{}",
                spec.id
            );
        }
    }

    #[test]
    fn conflicts_cover_fixed_keys_and_other_commands() {
        let empty = BTreeMap::new();
        assert!(binding_conflict(&empty, "new-session", Binding::primary('k')).is_some());
        assert!(binding_conflict(&empty, "new-session", Binding::primary('q')).is_some());
        assert!(binding_conflict(&empty, "new-session", Binding::primary('3')).is_some());
        assert_eq!(
            binding_conflict(&empty, "new-session", Binding::primary('b')),
            Some("Toggle sidebar".to_string())
        );
        assert_eq!(
            binding_conflict(&empty, "toggle-sidebar", Binding::primary('b')),
            None
        );
        let mut overrides = BTreeMap::from([("toggle-sidebar".to_string(), String::new())]);
        assert_eq!(
            binding_conflict(&overrides, "new-session", Binding::primary('b')),
            None
        );
        overrides.insert("new-session".to_string(), "cmd+shift+n".to_string());
        assert_eq!(
            effective_binding(&overrides, "new-session"),
            Some(Binding::primary_shift('n'))
        );
        assert_eq!(effective_binding(&overrides, "toggle-sidebar"), None);
        assert_eq!(
            effective_binding(&overrides, "fork-session"),
            Some(Binding::primary_shift('k'))
        );
    }

    #[test]
    fn display_names_bindings_for_settings_rows() {
        assert_eq!(Binding::primary_shift('t').display(), "Ctrl+Shift+T");
        assert_eq!(Binding::primary('n').display(), "Ctrl+N");
        assert_eq!(Binding::primary(',').display(), "Ctrl+,");
    }
}
