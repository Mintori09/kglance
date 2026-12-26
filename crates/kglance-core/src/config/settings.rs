use crate::log_error;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

pub const DEFAULT_CACHE_MAX_MEMORY_MB: usize = 512;
pub const DEFAULT_CACHE_MAX_DISK_MB: usize = 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EpubReadingMode {
    #[default]
    SingleChapter,
    Continuous,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComicReadingMode {
    SinglePage,
    #[default]
    Continuous,
}

impl ComicReadingMode {
    pub fn is_continuous(self) -> bool {
        matches!(self, Self::Continuous)
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::SinglePage => Self::Continuous,
            Self::Continuous => Self::SinglePage,
        }
    }
}

impl std::fmt::Display for ComicReadingMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SinglePage => write!(f, "Single page"),
            Self::Continuous => write!(f, "Continuous"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RubyDisplayMode {
    #[default]
    Stacked,
    Tooltip,
    Parentheses,
    Hidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkdownLineBreakMode {
    #[default]
    Newline,
    Space,
}

impl std::fmt::Display for MarkdownLineBreakMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Newline => write!(f, "Newline"),
            Self::Space => write!(f, "Space"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MermaidRenderer {
    #[default]
    Mmdr,
    MermaidCli,
    Pele,
}

impl std::fmt::Display for MermaidRenderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MermaidRenderer::Mmdr => write!(f, "mmdr (Internal)"),
            MermaidRenderer::MermaidCli => write!(f, "mermaid-cli (mmdc)"),
            MermaidRenderer::Pele => write!(f, "pele (Obsidian)"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct UiConfig {
    pub theme: Option<String>,
    /// Theme used by `"auto"` while the system is in light mode.
    #[serde(default = "default_theme_light")]
    pub theme_light: String,
    /// Theme used by `"auto"` while the system is in dark mode.
    #[serde(default = "default_theme_dark")]
    pub theme_dark: String,
    pub font_size: f32,
    pub font_family: Option<String>,
    pub font_family_mono: Option<String>,
    pub epub_font_family: Option<String>,
    #[serde(default)]
    pub epub_override_book_font: bool,
    #[serde(default)]
    pub epub_reading_mode: EpubReadingMode,
    #[serde(default)]
    pub comic_reading_mode: ComicReadingMode,
    #[serde(default)]
    pub ruby_display_mode: RubyDisplayMode,
    #[serde(default)]
    pub markdown_line_break_mode: MarkdownLineBreakMode,
    pub max_text_width: Option<f32>,
    pub default_width: u32,
    pub default_height: u32,
    #[serde(default = "default_min_width")]
    pub min_width: u32,
    #[serde(default = "default_min_height")]
    pub min_height: u32,
    #[serde(default)]
    pub mermaid_renderer: MermaidRenderer,
    #[serde(default, skip_serializing)]
    pub prefer_mermaid_cli: Option<bool>,
    #[serde(default)]
    pub word_wrap: bool,
    #[serde(default = "default_json_tree_view")]
    pub json_tree_view: bool,
    #[serde(default)]
    pub remember_window_size: bool,
    #[serde(default)]
    pub custom_title_bar: bool,
}

fn default_theme_light() -> String {
    "light".to_string()
}

fn default_theme_dark() -> String {
    "dark".to_string()
}

fn default_json_tree_view() -> bool {
    true
}

fn default_min_width() -> u32 {
    800
}

fn default_min_height() -> u32 {
    600
}

use kglance_theme::AppTheme;

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            theme: Some("dark".into()),
            theme_light: default_theme_light(),
            theme_dark: default_theme_dark(),
            font_size: 14.0,
            font_family: None,
            font_family_mono: None,
            epub_font_family: None,
            epub_override_book_font: false,
            epub_reading_mode: EpubReadingMode::default(),
            comic_reading_mode: ComicReadingMode::default(),
            ruby_display_mode: RubyDisplayMode::default(),
            markdown_line_break_mode: MarkdownLineBreakMode::default(),
            max_text_width: Some(820.0),
            default_width: 1024,
            default_height: 768,
            min_width: default_min_width(),
            min_height: default_min_height(),
            mermaid_renderer: MermaidRenderer::default(),
            prefer_mermaid_cli: None,
            word_wrap: false,
            json_tree_view: default_json_tree_view(),
            remember_window_size: false,
            custom_title_bar: false,
        }
    }
}

fn default_cache_max_memory_mb() -> usize {
    DEFAULT_CACHE_MAX_MEMORY_MB
}

fn default_cache_max_disk_mb() -> usize {
    DEFAULT_CACHE_MAX_DISK_MB
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CacheConfig {
    #[serde(default = "default_cache_max_memory_mb")]
    pub max_memory_mb: usize,
    #[serde(default = "default_cache_max_disk_mb")]
    pub max_disk_cache_mb: usize,
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            max_memory_mb: DEFAULT_CACHE_MAX_MEMORY_MB,
            max_disk_cache_mb: DEFAULT_CACHE_MAX_DISK_MB,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ScrollConfigOptions {
    #[serde(default = "default_smooth_scroll_enabled")]
    pub smooth_scroll_enabled: bool,
    #[serde(default = "default_scroll_friction")]
    pub friction: f32,
    #[serde(default = "default_scroll_spring_stiffness")]
    pub spring_stiffness: f32,
}

fn default_smooth_scroll_enabled() -> bool {
    true
}

fn default_scroll_friction() -> f32 {
    crate::scroll::KINETIC_FRICTION_COEFFICIENT
}

fn default_scroll_spring_stiffness() -> f32 {
    180.0
}

impl Default for ScrollConfigOptions {
    fn default() -> Self {
        Self {
            smooth_scroll_enabled: default_smooth_scroll_enabled(),
            friction: default_scroll_friction(),
            spring_stiffness: default_scroll_spring_stiffness(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TrashConfig {
    #[serde(default = "default_trash_enabled")]
    pub enabled: bool,
    #[serde(default = "default_confirm_on_delete")]
    pub confirm_on_delete: bool,
    #[serde(default = "default_undo_timeout_seconds")]
    pub undo_timeout_seconds: u64,
}

fn default_trash_enabled() -> bool {
    true
}

fn default_confirm_on_delete() -> bool {
    true
}

fn default_undo_timeout_seconds() -> u64 {
    8
}

impl Default for TrashConfig {
    fn default() -> Self {
        Self {
            enabled: default_trash_enabled(),
            confirm_on_delete: default_confirm_on_delete(),
            undo_timeout_seconds: default_undo_timeout_seconds(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct KeybindingConfig {
    #[serde(default = "default_trash_file_shortcut")]
    pub trash_file: String,
    #[serde(default = "default_undo_trash_shortcut")]
    pub undo_trash: String,
}

fn default_trash_file_shortcut() -> String {
    "Delete".into()
}

fn default_undo_trash_shortcut() -> String {
    "Ctrl+Z".into()
}

impl Default for KeybindingConfig {
    fn default() -> Self {
        Self {
            trash_file: default_trash_file_shortcut(),
            undo_trash: default_undo_trash_shortcut(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct AppConfig {
    #[serde(default)]
    pub ui: UiConfig,
    #[serde(default)]
    pub cache: CacheConfig,
    #[serde(default)]
    pub scroll: ScrollConfigOptions,
    #[serde(default)]
    pub selection_menu: SelectionMenuConfig,
    #[serde(default)]
    pub trash: TrashConfig,
    #[serde(default)]
    pub keybindings: KeybindingConfig,
}

pub struct ConfigManager;

/// Theme setting value that follows the system light/dark preference.
pub const AUTO_THEME: &str = "auto";

pub fn is_auto_theme(setting: &str) -> bool {
    setting.trim().eq_ignore_ascii_case(AUTO_THEME)
}

impl ConfigManager {
    pub fn get_config_dir() -> PathBuf {
        if let Ok(dir) = std::env::var("KGLANCE_CONFIG_DIR")
            && !dir.trim().is_empty()
        {
            return PathBuf::from(dir);
        }

        if let Some(mut config_dir) = dirs::config_dir() {
            config_dir.push("kglance");
            return config_dir;
        }

        dirs::home_dir()
            .map(|h| h.join(".config").join("kglance"))
            .unwrap_or_else(|| PathBuf::from(".kglance"))
    }

    pub fn get_config_path() -> PathBuf {
        Self::get_config_dir().join("config.json")
    }

    pub fn load_from_path(path: &std::path::Path) -> AppConfig {
        Self::load_from_path_checked(path).0
    }

    /// Loads `AppConfig` from `path`, returning `(config, load_failed)`.
    /// `load_failed` is `true` when an existing file could not be read or parsed.
    pub fn load_from_path_checked(path: &std::path::Path) -> (AppConfig, bool) {
        if !path.exists() {
            let config = AppConfig::default();
            let _ = Self::save_to_path(path, &config);
            return (config, false);
        }

        let raw = match fs::read_to_string(path) {
            Ok(content) => content,
            Err(err) => {
                log_error!(
                    "[kglance] Failed to read config file {}: {err}",
                    path.display()
                );
                return (AppConfig::default(), true);
            }
        };

        let sanitized = strip_json_comments(&raw);

        match serde_json::from_str::<AppConfig>(&sanitized) {
            Ok(mut config) => {
                // Check for migration from prefer_mermaid_cli or legacy schema
                let mut needs_save = false;
                if let Ok(value) = serde_json::from_str::<serde_json::Value>(&sanitized)
                    && let Some(ui_obj) = value.get("ui")
                {
                    let has_prefer_cli = ui_obj.get("prefer_mermaid_cli").is_some();
                    let has_mermaid_renderer = ui_obj.get("mermaid_renderer").is_some();

                    if has_prefer_cli {
                        needs_save = true;
                        if !has_mermaid_renderer && let Some(pref) = config.ui.prefer_mermaid_cli {
                            if pref {
                                config.ui.mermaid_renderer = MermaidRenderer::MermaidCli;
                            } else {
                                config.ui.mermaid_renderer = MermaidRenderer::Mmdr;
                            }
                        }
                    }
                }
                config.ui.prefer_mermaid_cli = None;

                if needs_save {
                    let _ = Self::save_to_path(path, &config);
                }

                (config, false)
            }
            Err(err) => {
                log_error!(
                    "[kglance] Failed to parse config JSON at {}: {err}",
                    path.display()
                );
                (AppConfig::default(), true)
            }
        }
    }

    pub fn load_or_create() -> AppConfig {
        Self::load_from_path(&Self::get_config_path())
    }

    pub fn save_to_path(path: &std::path::Path, config: &AppConfig) -> Result<(), String> {
        static SAVE_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

        let parent = path.parent().unwrap_or_else(|| std::path::Path::new("."));
        if !parent.exists() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(config).map_err(|e| e.to_string())?;

        let pid = std::process::id();
        let counter = SAVE_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let file_stem = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("config.json");
        let tmp_path = parent.join(format!(".{file_stem}.tmp.{pid}.{counter}"));

        fs::write(&tmp_path, json).map_err(|e| e.to_string())?;
        fs::rename(&tmp_path, path).map_err(|e| {
            let _ = fs::remove_file(&tmp_path);
            e.to_string()
        })?;
        Ok(())
    }

    pub fn save(config: &AppConfig) -> Result<(), String> {
        Self::save_to_path(&Self::get_config_path(), config)
    }

    pub fn get_theme_setting(config: &AppConfig) -> String {
        match config.ui.theme.as_deref() {
            Some(t) if is_auto_theme(t) => AUTO_THEME.to_string(),
            Some(t) => t.to_string(),
            None => "dark".to_string(),
        }
    }

    pub fn resolve_theme(setting_str: &str) -> AppTheme {
        setting_str.parse().unwrap_or(AppTheme::Dark)
    }

    /// Resolves a theme setting to a concrete theme. `"auto"` picks the
    /// light or dark choice based on `system_dark`.
    pub fn resolve_active_theme(
        setting: &str,
        light: AppTheme,
        dark: AppTheme,
        system_dark: bool,
    ) -> AppTheme {
        if !is_auto_theme(setting) {
            Self::resolve_theme(setting)
        } else if system_dark {
            dark
        } else {
            light
        }
    }
}

pub fn strip_json_comments(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut in_string = false;
    let mut escape = false;
    let mut chars = input.chars().peekable();

    while let Some(ch) = chars.next() {
        if in_string {
            output.push(ch);
            if escape {
                escape = false;
            } else if ch == '\\' {
                escape = true;
            } else if ch == '"' {
                in_string = false;
            }
        } else if ch == '"' {
            in_string = true;
            output.push(ch);
        } else if ch == '/' && chars.peek() == Some(&'/') {
            chars.next();
            for next_ch in chars.by_ref() {
                if next_ch == '\n' {
                    output.push('\n');
                    break;
                }
            }
        } else if ch == '/' && chars.peek() == Some(&'*') {
            chars.next();
            while let Some(next_ch) = chars.next() {
                if next_ch == '*' && chars.peek() == Some(&'/') {
                    chars.next();
                    break;
                }
                if next_ch == '\n' {
                    output.push('\n');
                }
            }
        } else {
            output.push(ch);
        }
    }

    output
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomAction {
    pub name: String,
    pub command: String,
    #[serde(default = "default_action_enabled")]
    pub enabled: bool,
    #[serde(default)]
    pub popup: bool,
    #[serde(default)]
    pub toast: bool,
    #[serde(default)]
    pub stream: bool,
}

fn default_action_enabled() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CustomActionEditorState {
    pub editing_index: Option<usize>,
    pub name: String,
    pub command: String,
    pub popup: bool,
    pub toast: bool,
    pub stream: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SelectionMenuConfig {
    #[serde(default = "default_selection_menu_enabled")]
    pub enabled: bool,
    #[serde(default)]
    pub custom_actions: Vec<CustomAction>,
}

fn default_selection_menu_enabled() -> bool {
    true
}

impl Default for SelectionMenuConfig {
    fn default() -> Self {
        Self {
            enabled: default_selection_menu_enabled(),
            custom_actions: Vec::new(),
        }
    }
}
