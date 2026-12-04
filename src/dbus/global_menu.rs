pub mod context;
pub use context::*;

use crate::core::PreviewData;
use crate::core::config::AppConfig;
use crate::core::types::KglanceState;
use crate::ui::theme::color::AppTheme;
use dbus_global_menu::{GlobalMenu, MenuHandle, MenuItem, ToggleState};
use tokio::sync::mpsc;

pub const ID_FILE_ROOT: i32 = 100;
pub const ID_FILE_OPEN: i32 = 101;
pub const ID_FILE_REVEAL_FOLDER: i32 = 102;
pub const ID_FILE_OPEN_DOLPHIN: i32 = ID_FILE_REVEAL_FOLDER;
pub const ID_FILE_CLOSE: i32 = 104;

pub const ID_EDIT_ROOT: i32 = 200;
pub const ID_EDIT_COPY: i32 = 201;
pub const ID_EDIT_SELECT_ALL: i32 = 202;
pub const ID_EDIT_FIND: i32 = 203;

pub const ID_VIEW_ROOT: i32 = 300;
pub const ID_VIEW_WORD_WRAP: i32 = 301;
pub const ID_VIEW_SMOOTH_SCROLL: i32 = 303;
pub const ID_VIEW_SELECTION_MENU: i32 = 304;
pub const ID_VIEW_REMEMBER_SIZE: i32 = 305;
pub const ID_VIEW_PREFERENCES: i32 = 310;
pub const ID_VIEW_THEME_SUBMENU: i32 = 320;

pub const ID_THEME_BASE: i32 = 330;
pub const THEME_ITEMS: &[(&str, &str)] = &[
    ("Auto (Follow System)", crate::core::config::AUTO_THEME),
    ("Dark", "dark"),
    ("Light", "light"),
    ("Catppuccin Mocha", "catppuccin-mocha"),
    ("Catppuccin Latte", "catppuccin-latte"),
    ("Tokyo Night", "tokyo-night"),
    ("Tokyo Night Day", "tokyo-night-day"),
    ("Gruvbox Dark", "gruvbox-dark"),
    ("Gruvbox Light", "gruvbox-light"),
    ("Nord", "nord"),
    ("Nord Light", "nord-light"),
    ("Dracula", "dracula"),
    ("Proper Dark", "proper-dark"),
    ("Solarized Light", "solarized-light"),
];

/// Snapshotted View menu toggles and theme selection derived from `KglanceState` or `AppConfig`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewMenuOptions {
    pub word_wrap: bool,
    pub smooth_scroll_enabled: bool,
    pub selection_menu_enabled: bool,
    pub remember_window_size: bool,
    pub is_auto_theme: bool,
    pub active_theme: AppTheme,
}

impl ViewMenuOptions {
    pub fn from_state(state: &KglanceState) -> Self {
        Self {
            word_wrap: state.config.ui.word_wrap,
            smooth_scroll_enabled: state.config.scroll.smooth_scroll_enabled,
            selection_menu_enabled: state.config.selection_menu.enabled,
            remember_window_size: state.config.ui.remember_window_size,
            is_auto_theme: state.is_auto_theme(),
            active_theme: state.app_theme,
        }
    }

    pub fn from_config(config: &AppConfig, active_theme: AppTheme) -> Self {
        let is_auto_theme = config
            .ui
            .theme
            .as_deref()
            .is_some_and(crate::core::config::is_auto_theme);
        Self {
            word_wrap: config.ui.word_wrap,
            smooth_scroll_enabled: config.scroll.smooth_scroll_enabled,
            selection_menu_enabled: config.selection_menu.enabled,
            remember_window_size: config.ui.remember_window_size,
            is_auto_theme,
            active_theme,
        }
    }

    /// Menu key of the selected theme: `"auto"` when following the system.
    pub fn selected_theme_key(&self) -> &'static str {
        if self.is_auto_theme {
            crate::core::config::AUTO_THEME
        } else {
            self.active_theme.name()
        }
    }
}

/// Discriminant of `PreviewData` variants that have distinct context menu layouts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewMenuKind {
    Image,
    Pdf,
    Epub,
    Json,
    Markdown,
    Text,
    Typst,
    Spreadsheet,
    Audio,
    Media,
    Other,
}

impl PreviewMenuKind {
    pub fn from_content(content: Option<&PreviewData>) -> Option<Self> {
        content.map(|c| match c {
            PreviewData::Image { .. } => Self::Image,
            PreviewData::Pdf { .. } => Self::Pdf,
            PreviewData::Epub { .. } => Self::Epub,
            PreviewData::Json { .. } => Self::Json,
            PreviewData::Markdown { .. } => Self::Markdown,
            PreviewData::Text { .. } => Self::Text,
            PreviewData::Typst { .. } => Self::Typst,
            PreviewData::Spreadsheet { .. } => Self::Spreadsheet,
            PreviewData::Audio { .. } => Self::Audio,
            PreviewData::Media { .. } => Self::Media,
            _ => Self::Other,
        })
    }
}

/// Complete, stack-allocated snapshot of all Global Menu state for diffing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlobalMenuSyncSnapshot {
    pub view: ViewMenuOptions,
    pub context: ContextMenuOptions,
    pub content_kind: Option<PreviewMenuKind>,
    pub has_selection: bool,
}

impl GlobalMenuSyncSnapshot {
    pub fn from_parts(
        state: &KglanceState,
        content: Option<&PreviewData>,
        has_selection: bool,
    ) -> Self {
        Self {
            view: ViewMenuOptions::from_state(state),
            context: ContextMenuOptions::from_state(state),
            content_kind: PreviewMenuKind::from_content(content),
            has_selection,
        }
    }
}

pub const ID_CONTEXT_ROOT: i32 = 400;

pub fn build_root_menu(config: &AppConfig, active_theme: &AppTheme) -> MenuItem {
    let mut root = MenuItem::new(0, "Root");

    // 1. File Menu
    let mut file_menu = MenuItem::new(ID_FILE_ROOT, "File");
    let open_item = MenuItem::new(ID_FILE_OPEN, "Open in Default App")
        .with_action("file.open")
        .with_shortcut_str("Return");
    let dolphin_item = MenuItem::new(ID_FILE_REVEAL_FOLDER, "Open Containing Folder")
        .with_action("file.reveal_folder");
    let close_item = MenuItem::new(ID_FILE_CLOSE, "Close Preview")
        .with_action("file.close")
        .with_shortcut_str("Escape");

    file_menu.children = vec![open_item, dolphin_item, close_item];

    // 2. Edit Menu
    let mut edit_menu = MenuItem::new(ID_EDIT_ROOT, "Edit");
    let copy_item = MenuItem::new(ID_EDIT_COPY, "Copy Path")
        .with_action("edit.copy")
        .with_shortcut_str("Ctrl+C");
    let select_all_item = MenuItem::new(ID_EDIT_SELECT_ALL, "Select All")
        .with_action("edit.select_all")
        .with_shortcut_str("Ctrl+A");
    let find_item = MenuItem::new(ID_EDIT_FIND, "Find...")
        .with_action("edit.find")
        .with_shortcut_str("Ctrl+F");
    edit_menu.children = vec![
        copy_item,
        select_all_item,
        MenuItem::separator(290),
        find_item,
    ];

    // 3. View Menu
    let view_opts = ViewMenuOptions::from_config(config, *active_theme);
    let mut view_menu = MenuItem::new(ID_VIEW_ROOT, "View");
    let wrap_state = ToggleState::from(view_opts.word_wrap);
    let toggle_wrap = MenuItem::new(ID_VIEW_WORD_WRAP, "Word Wrap")
        .with_checkbox(wrap_state)
        .with_action("toggle.word_wrap")
        .with_shortcut_str("Ctrl+W");

    let scroll_state = ToggleState::from(view_opts.smooth_scroll_enabled);
    let toggle_scroll = MenuItem::new(ID_VIEW_SMOOTH_SCROLL, "Smooth Scroll")
        .with_checkbox(scroll_state)
        .with_action("toggle.smooth_scroll");

    let selection_menu_state = ToggleState::from(view_opts.selection_menu_enabled);
    let toggle_selection_menu = MenuItem::new(ID_VIEW_SELECTION_MENU, "Selection Context Menu")
        .with_checkbox(selection_menu_state)
        .with_action("toggle.selection_menu");

    let remember_size_state = ToggleState::from(view_opts.remember_window_size);
    let toggle_remember_size = MenuItem::new(ID_VIEW_REMEMBER_SIZE, "Remember Window Size")
        .with_checkbox(remember_size_state)
        .with_action("toggle.remember_size");

    let preferences = MenuItem::new(ID_VIEW_PREFERENCES, "Preferences...")
        .with_action("settings.open")
        .with_shortcut_str("Ctrl+comma");

    // Themes Submenu
    let mut theme_submenu = MenuItem::new(ID_VIEW_THEME_SUBMENU, "Theme");
    let current_theme_key = view_opts.selected_theme_key();
    let mut theme_children = Vec::new();
    for (idx, (label, theme_key)) in THEME_ITEMS.iter().enumerate() {
        let is_active = current_theme_key == *theme_key;
        let toggle = ToggleState::from(is_active);
        let item = MenuItem::new(ID_THEME_BASE + idx as i32, *label)
            .with_radio(toggle)
            .with_action(format!("theme.set.{theme_key}"));
        theme_children.push(item);
    }
    theme_submenu.children = theme_children;

    view_menu.children = vec![
        theme_submenu,
        MenuItem::separator(390),
        toggle_wrap,
        toggle_scroll,
        toggle_selection_menu,
        toggle_remember_size,
        MenuItem::separator(391),
        preferences,
    ];

    // 4. Dynamic Context Menu
    let mut context_menu = MenuItem::new(ID_CONTEXT_ROOT, "Actions");
    context_menu.children = vec![
        MenuItem::new(499, "No specific actions")
            .with_action("none")
            .enabled(false),
    ];

    root.children = vec![file_menu, edit_menu, view_menu, context_menu];
    root
}

pub fn init_global_menu(
    action_tx: mpsc::UnboundedSender<String>,
    config: &AppConfig,
    active_theme: &AppTheme,
) -> Result<(GlobalMenu, MenuHandle), Box<dyn std::error::Error + Send + Sync>> {
    let root = build_root_menu(config, active_theme);
    let service = GlobalMenu::builder("org.mintori.Kglance.AppMenu")
        .object_path("/MenuBar")
        .menu(root)
        .action_sender(action_tx)
        .start()?;

    let handle = service.handle();
    Ok((service, handle))
}

pub fn sync_menu_states(handle: &MenuHandle, options: &ViewMenuOptions) {
    let wrap_state = ToggleState::from(options.word_wrap);
    handle.set_toggle_state(ID_VIEW_WORD_WRAP, wrap_state);
    handle.set_toggle_state(context::ID_TEXT_WORD_WRAP, wrap_state);

    handle.set_toggle_state(
        ID_VIEW_SMOOTH_SCROLL,
        ToggleState::from(options.smooth_scroll_enabled),
    );
    handle.set_toggle_state(
        ID_VIEW_SELECTION_MENU,
        ToggleState::from(options.selection_menu_enabled),
    );
    handle.set_toggle_state(
        ID_VIEW_REMEMBER_SIZE,
        ToggleState::from(options.remember_window_size),
    );

    let current_theme_key = options.selected_theme_key();
    for (idx, (_, theme_key)) in THEME_ITEMS.iter().enumerate() {
        let toggle = ToggleState::from(current_theme_key == *theme_key);
        handle.set_toggle_state(ID_THEME_BASE + idx as i32, toggle);
    }
}

pub fn sync_copy_menu_label(handle: &MenuHandle, has_selection: bool) {
    let label = if has_selection {
        "Copy Selection"
    } else {
        "Copy Path"
    };
    handle.set_label(ID_EDIT_COPY, label);
}

pub fn update_context_menu(
    handle: &MenuHandle,
    content: Option<&PreviewData>,
    options: &ContextMenuOptions,
) {
    let (label, actions) = build_context_menu_items(content, options);
    handle.set_submenu(ID_CONTEXT_ROOT, label, actions);
}
