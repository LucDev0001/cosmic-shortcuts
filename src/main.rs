mod i18n;
mod shortcuts;

use cosmic::app::{Core, Task};
use cosmic::iced::{Alignment, Length};
use cosmic::widget::{self, button, container, icon, settings, text};
use cosmic::{Application, Element, theme};
use cosmic_settings_config::shortcuts::{Action, Binding};
use shortcuts::{Category, ShortcutEntry, ShortcutStore};
use std::str::FromStr;

fn main() -> cosmic::iced::Result {
    i18n::init();
    let settings = cosmic::app::Settings::default()
        .size(cosmic::iced::Size::new(1040.0, 760.0));
    cosmic::app::run::<AppModel>(settings, ())
}

#[derive(Clone, Debug)]
enum Message {
    Search(String),
    SelectCategory(Option<Category>),
    AddShortcut,
    EditCustom(usize),
    DeleteCustom(usize),
    CancelForm,
    FormBinding(String),
    FormCommand(String),
    FormDescription(String),
    SaveForm,
    ResetDefaults,
    ConfirmReset(bool),
    Reload,
    OpenSystemSettings,
    ToggleMenu,
    OpenAbout,
    OpenRepository,
    CloseAbout,
}

#[derive(Clone, Debug)]
struct CustomForm {
    index: Option<usize>,
    binding: String,
    command: String,
    description: String,
    error: Option<String>,
}

struct AppModel {
    core: Core,
    store: ShortcutStore,
    search: String,
    selected: Option<Category>,
    form: Option<CustomForm>,
    confirm_reset: bool,
    menu_open: bool,
    show_about: bool,
}

impl Application for AppModel {
    type Executor = cosmic::executor::Default;
    type Flags = ();
    type Message = Message;
    const APP_ID: &'static str = "io.github.luc.cosmic-shortcuts";

    fn core(&self) -> &Core { &self.core }
    fn core_mut(&mut self) -> &mut Core { &mut self.core }

    fn init(core: Core, _flags: Self::Flags) -> (Self, Task<Self::Message>) {
        let mut app = Self {
            core,
            store: ShortcutStore::load(),
            search: String::new(),
            selected: None,
            form: None,
            confirm_reset: false,
            menu_open: false,
            show_about: false,
        };
        app.core.window.header_title = fl!("app-title");
        (app, Task::none())
    }

    fn header_start(&self) -> Vec<Element<'_, Self::Message>> {
        vec![
            widget::text_input(fl!("search"), &self.search)
                .on_input(Message::Search)
                .width(Length::Fixed(320.0))
                .into(),
        ]
    }

    fn header_end(&self) -> Vec<Element<'_, Self::Message>> {
        vec![
            widget::button::icon(icon::from_name("view-refresh-symbolic"))
                .tooltip("Reload")
                .on_press(Message::Reload)
                .into(),
            widget::button::icon(icon::from_name("view-more-symbolic"))
                .tooltip(fl!("about"))
                .on_press(Message::ToggleMenu)
                .into(),
        ]
    }

    fn view(&self) -> Element<'_, Self::Message> {
        let spacing = theme::active().cosmic().spacing;

        let mut nav = widget::list_column();
        nav = nav.add(self.category_button(None, fl!("category-all")));
        for cat in Category::all() {
            nav = nav.add(self.category_button(Some(*cat), cat.label()));
        }
        let sidebar = container(nav)
            .padding(10)
            .width(Length::Fixed(250.0))
            .height(Length::Fill)
            .class(cosmic::theme::Container::Card);

        let content = if self.selected == Some(Category::Custom) {
            self.custom_view()
        } else {
            self.list_view()
        };

        let mut main_col = widget::column::with_capacity(4)
            .spacing(spacing.space_m)
            .width(Length::Fill);

        if self.menu_open {
            let menu_card = container(
                widget::column::with_capacity(2)
                    .spacing(4)
                    .push(
                        button::custom(text::body(fl!("about")))
                            .on_press(Message::OpenAbout)
                            .padding([8, 12])
                            .width(Length::Fill)
                            .class(button::ButtonClass::Text),
                    )
                    .push(
                        button::custom(text::body(fl!("repository")))
                            .on_press(Message::OpenRepository)
                            .padding([8, 12])
                            .width(Length::Fill)
                            .class(button::ButtonClass::Text),
                    ),
            )
            .padding(8)
            .width(Length::Fixed(220.0))
            .class(cosmic::theme::Container::Card);

            main_col = main_col.push(
                widget::row::with_capacity(2)
                    .push(widget::horizontal_space())
                    .push(menu_card)
                    .width(Length::Fill),
            );
        }

        if self.show_about {
            let about = container(
                widget::column::with_capacity(6)
                    .spacing(10)
                    .push(text::title3(fl!("app-title")))
                    .push(text::body(
                        "A modern keyboard shortcuts viewer for the COSMIC desktop. Browse defaults, search quickly, and manage custom shortcuts using COSMIC's native config.",
                    ))
                    .push(text::caption("Config: com.system76.CosmicSettings.Shortcuts (custom)"))
                    .push(text::caption("Repository: https://github.com/LucDev0001/cosmic-shortcuts"))
                    .push(
                        widget::row::with_capacity(3)
                            .spacing(spacing.space_s)
                            .push(button::suggested(fl!("repository")).on_press(Message::OpenRepository))
                            .push(button::standard("COSMIC Settings").on_press(Message::OpenSystemSettings))
                            .push(button::standard(fl!("cancel")).on_press(Message::CloseAbout))
                            .align_y(Alignment::Center),
                    ),
            )
            .padding(20)
            .width(Length::Fill)
            .class(cosmic::theme::Container::Card);
            main_col = main_col.push(about);
        }

        main_col = main_col.push(content);

        let page = widget::row::with_capacity(2)
            .spacing(spacing.space_m)
            .padding([spacing.space_m, spacing.space_m])
            .push(sidebar)
            .push(main_col);

        page.into()
    }

    fn update(&mut self, message: Self::Message) -> Task<Self::Message> {
        match message {
            Message::Search(s) => self.search = s,
            Message::SelectCategory(cat) => {
                self.selected = cat;
                self.confirm_reset = false;
                self.menu_open = false;
            }
            Message::Reload => {
                self.store.reload();
                self.menu_open = false;
            }
            Message::AddShortcut => {
                self.menu_open = false;
                self.form = Some(CustomForm {
                    index: None,
                    binding: String::new(),
                    command: String::new(),
                    description: String::new(),
                    error: None,
                });
            }
            Message::EditCustom(idx) => {
                let items = self.store.custom_entries();
                if let Some((binding, action)) = items.get(idx) {
                    let (command, description) = match action {
                        Action::Spawn(cmd) => (cmd.clone(), binding.description.clone().unwrap_or_default()),
                        other => (format!("{other:?}"), binding.description.clone().unwrap_or_default()),
                    };
                    self.form = Some(CustomForm {
                        index: Some(idx),
                        binding: binding.to_string(),
                        command,
                        description,
                        error: None,
                    });
                }
            }
            Message::DeleteCustom(idx) => {
                let items = self.store.custom_entries();
                if let Some((binding, action)) = items.get(idx) {
                    let _ = self.store.delete_binding(binding, action);
                    self.store.reload();
                }
            }
            Message::CancelForm => { self.form = None; }
            Message::FormBinding(v) => if let Some(f) = &mut self.form { f.binding = v; },
            Message::FormCommand(v) => if let Some(f) = &mut self.form { f.command = v; },
            Message::FormDescription(v) => if let Some(f) = &mut self.form { f.description = v; },
            Message::SaveForm => { self.save_form(); }
            Message::ResetDefaults => { self.confirm_reset = true; self.menu_open = false; }
            Message::ConfirmReset(yes) => {
                if yes { let _ = self.store.reset_defaults(); self.store.reload(); }
                self.confirm_reset = false;
            }
            Message::OpenSystemSettings => {
                let _ = std::process::Command::new("cosmic-settings").arg("keyboard").spawn();
            }
            Message::ToggleMenu => { self.menu_open = !self.menu_open; }
            Message::OpenAbout => { self.show_about = true; self.menu_open = false; }
            Message::OpenRepository => {
                let _ = std::process::Command::new("xdg-open")
                    .arg("https://github.com/LucDev0001/cosmic-shortcuts")
                    .spawn();
                self.menu_open = false;
            }
            Message::CloseAbout => { self.show_about = false; }
        }
        Task::none()
    }
}

impl AppModel {
    fn category_button(&self, cat: Option<Category>, label: String) -> Element<'_, Message> {
        let selected = self.selected == cat;
        let btn = button::custom(
            widget::row::with_capacity(2)
                .spacing(10)
                .align_y(Alignment::Center)
                .push(text::body(label))
        )
            .on_press(Message::SelectCategory(cat))
            .padding([10, 14])
            .width(Length::Fill)
            .class(if selected { button::ButtonClass::Suggested } else { button::ButtonClass::Text });
        btn.into()
    }

    fn keycaps<'a>(binding: &str) -> Element<'a, Message> {
        let parts: Vec<String> = binding
            .split('+')
            .filter(|p| !p.trim().is_empty())
            .map(|p| p.trim().to_string())
            .collect();
        if parts.is_empty() {
            return text::caption("—").into();
        }

        let mut row = widget::row::with_capacity(parts.len() * 2).spacing(6).align_y(Alignment::Center);
        for (i, part) in parts.iter().enumerate() {
            if i > 0 {
                row = row.push(text::caption("+"));
            }
            let key = container(text::body(part.clone()))
                .padding([4, 10])
                .class(cosmic::theme::Container::Card);
            row = row.push(key);
        }
        row.into()
    }

    fn bindings_row<'a>(bindings: &[Binding]) -> Element<'a, Message> {
        if bindings.is_empty() {
            return text::caption("—").into();
        }
        let mut col = widget::column::with_capacity(bindings.len()).spacing(6);
        for b in bindings {
            col = col.push(Self::keycaps(&b.to_string()));
        }
        col.into()
    }

    fn list_view(&self) -> Element<'_, Message> {
        let spacing = theme::active().cosmic().spacing;
        let query = self.search.to_lowercase();
        let grouped = self.store.grouped_entries();

        let mut col = widget::column::with_capacity(16).spacing(spacing.space_m);

        let header = widget::column::with_capacity(2)
            .spacing(4)
            .push(text::title3(fl!("app-title")))
            .push(text::caption("Browse COSMIC shortcuts by category, or search by action and key combo."));
        col = col.push(header);

        let actions = widget::row::with_capacity(3)
            .spacing(spacing.space_s)
            .push(button::suggested(fl!("add-shortcut")).on_press(Message::AddShortcut))
            .push(button::standard(fl!("reset-defaults")).on_press(Message::ResetDefaults))
            .push(button::standard("COSMIC Settings").on_press(Message::OpenSystemSettings))
            .align_y(Alignment::Center);
        col = col.push(actions);

        if self.confirm_reset {
            let warn = widget::row::with_capacity(3)
                .spacing(spacing.space_s)
                .push(text::body(fl!("reset-confirm")))
                .push(button::destructive(fl!("reset-defaults")).on_press(Message::ConfirmReset(true)))
                .push(button::standard(fl!("cancel")).on_press(Message::ConfirmReset(false)))
                .align_y(Alignment::Center);
            col = col.push(container(warn).padding(12).class(cosmic::theme::Container::Card));
        }

        if let Some(form) = &self.form {
            col = col.push(self.form_view(form));
        }

        let mut any = false;
        for cat in Category::all() {
            if *cat == Category::Custom { continue; }
            if let Some(sel) = self.selected { if sel != *cat { continue; } }
            let Some(items) = grouped.get(cat) else { continue; };
            let filtered: Vec<ShortcutEntry> = items.iter().filter(|e| {
                query.is_empty() || e.description.to_lowercase().contains(&query)
                    || e.bindings.iter().any(|b| b.to_string().to_lowercase().contains(&query))
            }).cloned().collect();
            if filtered.is_empty() { continue; }
            any = true;
            col = col.push(text::title4(cat.label()));
            let mut section = settings::section();
            for entry in filtered {
                let mut right = widget::row::with_capacity(2)
                    .spacing(spacing.space_s)
                    .align_y(Alignment::Center)
                    .push(Self::bindings_row(&entry.bindings));
                if entry.is_modified {
                    right = right.push(container(text::caption(fl!("modified-badge"))).padding([2,8]).class(cosmic::theme::Container::Card));
                }
                section = section.add(settings::item(entry.description, right));
            }
            col = col.push(section);
        }

        if self.selected.is_none() {
            if let Some(items) = grouped.get(&Category::Custom) {
                let filtered: Vec<ShortcutEntry> = items.iter().filter(|e| {
                    query.is_empty() || e.description.to_lowercase().contains(&query)
                        || e.bindings.iter().any(|b| b.to_string().to_lowercase().contains(&query))
                }).cloned().collect();
                if !filtered.is_empty() {
                    any = true;
                    col = col.push(text::title4(Category::Custom.label()));
                    let mut section = settings::section();
                    for entry in filtered {
                        section = section.add(settings::item(entry.description, Self::bindings_row(&entry.bindings)));
                    }
                    col = col.push(section);
                }
            }
        }

        if !any {
            col = col.push(container(
                widget::column::with_capacity(2)
                    .spacing(8)
                    .push(text::title3(fl!("no-results")))
                    .push(text::body(fl!("no-results-desc")))
                    .align_x(Alignment::Center)
            ).width(Length::Fill).padding(40).class(cosmic::theme::Container::Card));
        }

        widget::scrollable(col).into()
    }

    fn custom_view(&self) -> Element<'_, Message> {
        let spacing = theme::active().cosmic().spacing;
        let mut col = widget::column::with_capacity(8).spacing(spacing.space_m);

        let header = widget::column::with_capacity(2)
            .spacing(4)
            .push(text::title3(fl!("category-custom")))
            .push(text::caption("Create your own shortcuts. They are saved in COSMIC's native custom shortcuts config."));
        col = col.push(header);

        let actions = widget::row::with_capacity(3)
            .spacing(spacing.space_s)
            .push(button::suggested(fl!("add-shortcut")).on_press(Message::AddShortcut))
            .push(button::standard(fl!("reset-defaults")).on_press(Message::ResetDefaults))
            .push(button::standard("COSMIC Settings").on_press(Message::OpenSystemSettings))
            .align_y(Alignment::Center);
        col = col.push(actions);

        if self.confirm_reset {
            let warn = widget::row::with_capacity(3)
                .spacing(spacing.space_s)
                .push(text::body(fl!("reset-confirm")))
                .push(button::destructive(fl!("reset-defaults")).on_press(Message::ConfirmReset(true)))
                .push(button::standard(fl!("cancel")).on_press(Message::ConfirmReset(false)))
                .align_y(Alignment::Center);
            col = col.push(container(warn).padding(12).class(cosmic::theme::Container::Card));
        }

        if let Some(form) = &self.form {
            col = col.push(self.form_view(form));
        }

        let items = self.store.custom_entries();
        if items.is_empty() {
            col = col.push(container(
                widget::column::with_capacity(2)
                    .spacing(8)
                    .push(text::title3(fl!("custom-empty")))
                    .push(text::body(fl!("custom-empty-desc")))
                    .align_x(Alignment::Center)
            ).width(Length::Fill).padding(40).class(cosmic::theme::Container::Card));
        } else {
            let mut section = settings::section().title(fl!("category-custom"));
            for (idx, (binding, action)) in items.iter().enumerate() {
                let desc = match action {
                    Action::Spawn(cmd) => binding.description.clone().unwrap_or_else(|| format!("Run: {cmd}")),
                    other => shortcuts::localize_action(other),
                };
                let cmd_text = match action {
                    Action::Spawn(cmd) => cmd.clone(),
                    other => format!("{other:?}"),
                };
                let row = widget::row::with_capacity(4)
                    .spacing(spacing.space_s)
                    .align_y(Alignment::Center)
                    .push(Self::keycaps(&binding.to_string()))
                    .push(text::caption(cmd_text))
                    .push(button::standard(fl!("edit-shortcut")).on_press(Message::EditCustom(idx)))
                    .push(button::destructive(fl!("delete")).on_press(Message::DeleteCustom(idx)));
                section = section.add(settings::item(desc, row));
            }
            col = col.push(section);
        }

        widget::scrollable(col).into()
    }

    fn form_view<'a>(&'a self, form: &'a CustomForm) -> Element<'a, Message> {
        let spacing = theme::active().cosmic().spacing;
        let title = if form.index.is_some() { fl!("edit-shortcut") } else { fl!("add-shortcut") };
        let mut col = widget::column::with_capacity(8).spacing(spacing.space_s);
        col = col.push(text::title4(title));
        col = col.push(text::caption("Binding (example: Super+Shift+T). Use the COSMIC shortcut format."));
        col = col.push(widget::text_input("Super+Return", &form.binding).on_input(Message::FormBinding));
        col = col.push(text::caption(fl!("command")));
        col = col.push(widget::text_input(fl!("command-placeholder"), &form.command).on_input(Message::FormCommand));
        col = col.push(text::caption(fl!("description")));
        col = col.push(widget::text_input(fl!("description-placeholder"), &form.description).on_input(Message::FormDescription));
        if let Some(err) = &form.error {
            col = col.push(text::body(format!("Error: {err}")));
        }
        let buttons = widget::row::with_capacity(2)
            .spacing(spacing.space_s)
            .push(button::suggested(fl!("save")).on_press(Message::SaveForm))
            .push(button::standard(fl!("cancel")).on_press(Message::CancelForm));
        col = col.push(buttons);
        container(col).padding(16).class(cosmic::theme::Container::Card).into()
    }

    fn save_form(&mut self) {
        let Some(form) = &mut self.form else { return; };
        let binding_str = form.binding.trim();
        let command = form.command.trim().to_string();
        let description = form.description.trim().to_string();

        if binding_str.is_empty() || command.is_empty() {
            form.error = Some("Binding and command are required.".into());
            return;
        }

        let mut binding = match Binding::from_str(binding_str) {
            Ok(b) => b,
            Err(e) => { form.error = Some(format!("Invalid binding: {e}")); return; }
        };
        if !description.is_empty() {
            binding.description = Some(description);
        }

        let old_binding = if let Some(idx) = form.index {
            let items = self.store.custom_entries();
            items.get(idx).map(|(b, _)| b.clone())
        } else { None };

        let action = Action::Spawn(command);
        match self.store.add_or_replace(old_binding.as_ref(), binding, action) {
            Ok(()) => {
                self.store.reload();
                self.form = None;
            }
            Err(e) => { form.error = Some(format!("Failed to save: {e}")); }
        }
    }
}
