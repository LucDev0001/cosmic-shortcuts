use cosmic_config::{Config, ConfigGet, ConfigSet};
use cosmic_settings_config::shortcuts::{self, Action, Binding, Shortcuts};
use cosmic_settings_config::shortcuts::action::{Direction, FocusDirection, Orientation, ResizeDirection, System as SystemAction};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Category {
    Navigation,
    MoveWindows,
    ManageWindows,
    Tiling,
    System,
    Accessibility,
    Custom,
}

impl Category {
    pub fn all() -> &'static [Category] {
        &[
            Category::Navigation,
            Category::MoveWindows,
            Category::ManageWindows,
            Category::Tiling,
            Category::System,
            Category::Accessibility,
            Category::Custom,
        ]
    }

    pub fn label(&self) -> String {
        match self {
            Category::Navigation => crate::fl!("category-navigation"),
            Category::MoveWindows => crate::fl!("category-move"),
            Category::ManageWindows => crate::fl!("category-windows"),
            Category::Tiling => crate::fl!("category-tiling"),
            Category::System => crate::fl!("category-system"),
            Category::Accessibility => crate::fl!("category-accessibility"),
            Category::Custom => crate::fl!("category-custom"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ShortcutEntry {
    pub action: Action,
    pub bindings: Vec<Binding>,
    pub description: String,
    pub category: Category,
    pub is_custom: bool,
    pub is_modified: bool,
}

pub struct ShortcutStore {
    config: Option<Config>,
    pub defaults: Shortcuts,
    pub custom: Shortcuts,
}

impl ShortcutStore {
    pub fn load() -> Self {
        let config = shortcuts::context().ok();
        let defaults = config
            .as_ref()
            .and_then(|c| c.get::<Shortcuts>("defaults").ok())
            .unwrap_or_default();
        let custom = config
            .as_ref()
            .and_then(|c| c.get::<Shortcuts>("custom").ok())
            .unwrap_or_default();
        Self { config, defaults, custom }
    }

    pub fn reload(&mut self) {
        if let Some(config) = self.config.as_ref() {
            self.defaults = config.get::<Shortcuts>("defaults").unwrap_or_default();
            self.custom = config.get::<Shortcuts>("custom").unwrap_or_default();
        }
    }

    pub fn effective(&self) -> Shortcuts {
        let mut merged = self.defaults.clone();
        // apply custom overrides/additions
        for (binding, action) in &self.custom.0 {
            // remove any existing binding that maps to same action? no - custom is authoritative per binding
            // but also handle Disable: remove default binding
            merged.0.remove(binding);
            if *action != Action::Disable {
                merged.0.insert(binding.clone(), action.clone());
            }
        }
        // also remove defaults that were explicitly disabled in custom
        // (already handled by not inserting Disable)
        // but we must also ensure disabled default bindings don't remain via other keys
        // The custom map may contain (default_binding -> Disable) which we removed above; good.
        merged
    }

    pub fn save_custom(&self) -> Result<(), cosmic_config::Error> {
        let Some(config) = self.config.as_ref() else {
            return Err(cosmic_config::Error::NoConfigDirectory);
        };
        config.set("custom", &self.custom)
    }

    pub fn add_or_replace(&mut self, old: Option<&Binding>, binding: Binding, action: Action) -> Result<(), cosmic_config::Error> {
        // Remove old binding override first (when editing)
        if let Some(old) = old {
            if old != &binding {
                if self.defaults.0.get(old).is_some() {
                    // default binding was being overridden/removed: mark disabled
                    self.custom.0.insert(old.clone(), Action::Disable);
                } else {
                    self.custom.0.remove(old);
                }
            } else {
                // same key, will be replaced below
                self.custom.0.remove(old);
            }
        }

        // Apply new binding
        if let Some(default_action) = self.defaults.0.get(&binding) {
            if *default_action != action {
                // overriding a default binding with a different action
                self.custom.0.insert(binding, action);
            } else {
                // matches default: no custom override needed
                self.custom.0.remove(&binding);
            }
        } else {
            self.custom.0.insert(binding, action);
        }
        self.save_custom()
    }

    pub fn delete_binding(&mut self, binding: &Binding, action: &Action) -> Result<(), cosmic_config::Error> {
        let is_default = self.defaults.0.get(binding) == Some(action);
        if is_default {
            self.custom.0.insert(binding.clone(), Action::Disable);
        } else {
            self.custom.0.remove(binding);
        }
        self.save_custom()
    }

    pub fn reset_defaults(&mut self) -> Result<(), cosmic_config::Error> {
        self.custom = Shortcuts::default();
        self.save_custom()
    }

    pub fn grouped_entries(&self) -> BTreeMap<Category, Vec<ShortcutEntry>> {
        let effective = self.effective();
        let mut by_action: BTreeMap<String, ShortcutEntry> = BTreeMap::new();

        // Build entries from effective shortcuts
        for (binding, action) in &effective.0 {
            if *action == Action::Disable { continue; }
            let category = categorize(action);
            let desc = localize_action(action);
            let key = action_key(action, &desc);
            let is_default = self.defaults.0.get(binding) == Some(action);
            let is_custom_binding = self.custom.0.get(binding) == Some(action);
            let entry = by_action.entry(key.clone()).or_insert_with(|| ShortcutEntry {
                action: action.clone(),
                bindings: Vec::new(),
                description: desc,
                category,
                is_custom: matches!(category, Category::Custom) || is_custom_binding,
                is_modified: false,
            });
            if !entry.bindings.iter().any(|b| b == binding) {
                entry.bindings.push(binding.clone());
            }
            if !is_default { entry.is_modified = true; entry.is_custom = entry.is_custom || is_custom_binding || matches!(categorize(action), Category::Custom); }
        }

        // mark custom-only actions (Spawn etc) as custom category
        for entry in by_action.values_mut() {
            if matches!(entry.action, Action::Spawn(_)) {
                entry.category = Category::Custom;
                entry.is_custom = true;
            }
            // keep category from action if not spawn
            entry.bindings.sort_by(|a,b| a.to_string().cmp(&b.to_string()));
        }

        let mut grouped: BTreeMap<Category, Vec<ShortcutEntry>> = BTreeMap::new();
        for entry in by_action.into_values() {
            grouped.entry(entry.category).or_default().push(entry);
        }
        for items in grouped.values_mut() {
            items.sort_by(|a,b| a.description.to_lowercase().cmp(&b.description.to_lowercase()));
        }
        grouped
    }

    pub fn custom_entries(&self) -> Vec<(Binding, Action)> {
        let mut items: Vec<(Binding, Action)> = self.custom.0.iter()
            .filter(|(_, a)| **a != Action::Disable)
            .map(|(b,a)| (b.clone(), a.clone()))
            .collect();
        items.sort_by(|a,b| a.0.to_string().cmp(&b.0.to_string()));
        items
    }
}

fn action_key(action: &Action, desc: &str) -> String {
    // group by action identity; Spawn actions differ by command so include command
    match action {
        Action::Spawn(cmd) => format!("spawn:{cmd}:{desc}"),
        other => format!("{other:?}"),
    }
}

pub fn categorize(action: &Action) -> Category {
    use Action::*;
    #[allow(deprecated)]
    match action {
        Close | Maximize | Fullscreen | Minimize | Resizing(_) | Move(_) | ToggleSticky => Category::ManageWindows,
        Focus(_) | Workspace(_) | LastWorkspace | PreviousWorkspace | NextWorkspace
        | SwitchOutput(_) | PreviousOutput | NextOutput => Category::Navigation,
        MoveToWorkspace(_) | MoveToLastWorkspace | MoveToPreviousWorkspace | MoveToNextWorkspace
        | MoveToOutput(_) | MoveToNextOutput | MoveToPreviousOutput
        | SendToWorkspace(_) | SendToLastWorkspace | SendToPreviousWorkspace | SendToNextWorkspace
        | SendToOutput(_) | SendToNextOutput | SendToPreviousOutput => Category::MoveWindows,
        ToggleTiling | ToggleStacking | ToggleOrientation | ToggleWindowFloating | SwapWindow
        | Orientation(_) | MigrateWorkspaceToOutput(_) | MigrateWorkspaceToNextOutput
        | MigrateWorkspaceToPreviousOutput => Category::Tiling,
        System(sys) => { #[allow(deprecated)] match sys {
            SystemAction::ScreenReader => Category::Accessibility,
            _ => Category::System,
        } },
        Terminate | Debug | Disable => Category::System,
        Spawn(_) => Category::Custom,
        _ => Category::System,
    }
}

pub fn localize_action(action: &Action) -> String {
    #[allow(deprecated)]
    match action {
        Action::Close => "Close window".into(),
        Action::Maximize => "Maximize window".into(),
        Action::Fullscreen => "Fullscreen window".into(),
        Action::Minimize => "Minimize window".into(),
        Action::Move(dir) => format!("Move window {}", dir_name(dir)),
        Action::Focus(FocusDirection::Down) => "Focus down".into(),
        Action::Focus(FocusDirection::Up) => "Focus up".into(),
        Action::Focus(FocusDirection::Left) => "Focus left".into(),
        Action::Focus(FocusDirection::Right) => "Focus right".into(),
        Action::Focus(FocusDirection::In) => "Focus in".into(),
        Action::Focus(FocusDirection::Out) => "Focus out".into(),
        Action::Workspace(n) => format!("Switch to workspace {n}"),
        Action::LastWorkspace => "Switch to last workspace".into(),
        Action::PreviousWorkspace => "Previous workspace".into(),
        Action::NextWorkspace => "Next workspace".into(),
        Action::MoveToWorkspace(n) => format!("Move window to workspace {n}"),
        Action::MoveToLastWorkspace => "Move window to last workspace".into(),
        Action::MoveToPreviousWorkspace => "Move window to previous workspace".into(),
        Action::MoveToNextWorkspace => "Move window to next workspace".into(),
        Action::MoveToOutput(dir) => format!("Move window to output {}", dir_name(dir)),
        Action::SwitchOutput(dir) => format!("Switch output {}", dir_name(dir)),
        Action::Resizing(ResizeDirection::Inwards) => "Resize window inward".into(),
        Action::Resizing(ResizeDirection::Outwards) => "Resize window outward".into(),
        Action::SwapWindow => "Swap window".into(),
        Action::ToggleOrientation => "Toggle window orientation".into(),
        Action::Orientation(Orientation::Horizontal) => "Horizontal orientation".into(),
        Action::Orientation(Orientation::Vertical) => "Vertical orientation".into(),
        Action::ToggleStacking => "Toggle window stacking".into(),
        Action::ToggleTiling => "Toggle window tiling".into(),
        Action::ToggleWindowFloating => "Toggle window floating".into(),
        Action::ToggleSticky => "Toggle window sticky".into(),
        Action::System(sys) => localize_system(sys),
        Action::Spawn(cmd) => format!("Run: {cmd}"),
        Action::Terminate => "Terminate compositor".into(),
        Action::Debug => "Debug".into(),
        Action::Disable => "Disabled".into(),
        Action::ZoomIn => "Zoom in".into(),
        Action::ZoomOut => "Zoom out".into(),
        Action::MigrateWorkspaceToOutput(dir) => format!("Move workspace to output {}", dir_name(dir)),
        Action::MigrateWorkspaceToNextOutput => "Move workspace to next output".into(),
        Action::MigrateWorkspaceToPreviousOutput => "Move workspace to previous output".into(),
        Action::SendToWorkspace(n) => format!("Send to workspace {n}"),
        Action::SendToLastWorkspace => "Send to last workspace".into(),
        Action::SendToNextWorkspace => "Send to next workspace".into(),
        Action::SendToPreviousWorkspace => "Send to previous workspace".into(),
        Action::SendToOutput(dir) => format!("Send to output {}", dir_name(dir)),
        Action::SendToNextOutput => "Send to next output".into(),
        Action::SendToPreviousOutput => "Send to previous output".into(),
        Action::NextOutput => "Next output".into(),
        Action::PreviousOutput => "Previous output".into(),
        _ => format!("{action:?}"),
    }
}

fn dir_name(dir: &Direction) -> &'static str {
    match dir {
        Direction::Left => "left",
        Direction::Right => "right",
        Direction::Up => "up",
        Direction::Down => "down",
    }
}

pub fn localize_system(sys: &SystemAction) -> String {
    match sys {
        SystemAction::AppLibrary => "Open application library".into(),
        SystemAction::Launcher => "Open launcher".into(),
        SystemAction::WorkspaceOverview => "Open workspace overview".into(),
        SystemAction::Terminal => "Open terminal".into(),
        SystemAction::WebBrowser => "Open web browser".into(),
        SystemAction::HomeFolder => "Open home folder".into(),
        SystemAction::Screenshot => "Take screenshot".into(),
        SystemAction::LockScreen => "Lock screen".into(),
        SystemAction::LogOut => "Log out".into(),
        SystemAction::Suspend => "Suspend".into(),
        SystemAction::PowerOff => "Power off".into(),
        SystemAction::VolumeLower => "Volume down".into(),
        SystemAction::VolumeRaise => "Volume up".into(),
        SystemAction::Mute => "Mute audio".into(),
        SystemAction::MuteMic => "Mute microphone".into(),
        SystemAction::PlayPause => "Play / Pause".into(),
        SystemAction::PlayNext => "Next track".into(),
        SystemAction::PlayPrev => "Previous track".into(),
        SystemAction::BrightnessDown => "Brightness down".into(),
        SystemAction::BrightnessUp => "Brightness up".into(),
        SystemAction::KeyboardBrightnessDown => "Keyboard brightness down".into(),
        SystemAction::KeyboardBrightnessUp => "Keyboard brightness up".into(),
        SystemAction::InputSourceSwitch => "Switch input source".into(),
        SystemAction::WindowSwitcher => "Window switcher".into(),
        SystemAction::WindowSwitcherPrevious => "Window switcher (previous)".into(),
        SystemAction::DisplayToggle => "Toggle display".into(),
        SystemAction::TouchpadToggle => "Toggle touchpad".into(),
        SystemAction::ScreenReader => "Toggle screen reader".into(),
        _ => format!("{sys:?}"),
    }
}

pub fn binding_display(binding: &Binding) -> String {
    let s = binding.to_string();
    if s.is_empty() { "—".into() } else { s }
}
