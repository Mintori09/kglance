use iced::widget::{button, column, container, row, slider, text, toggler};
use iced::{Alignment, Element, Font, Theme};
use std::process::Command;
use std::sync::OnceLock;

use crate::app::messages::{Message, NavigationMsg, SettingsMsg};
use crate::core::SettingTab;
use crate::core::config::{CacheConfig, ScrollConfigOptions, UiConfig};
use crate::ui::theme::color::BaseColors;
use crate::ui::theme::font::get_main_font;
use crate::ui::theme::tokens::{spacing, typography};
use crate::ui::theme::{
    default_button, default_card, default_inset, default_row_button, default_slider,
    default_toggler,
};

pub mod appearance;
pub mod cache_scroll;
pub mod previews;
pub mod window;

#[allow(clippy::too_many_arguments)]
pub(super) fn slider_row<'a, F>(
    title: &'static str,
    description: &'static str,
    range: std::ops::RangeInclusive<f32>,
    value: f32,
    step: f32,
    badge: String,
    on_change: F,
    main_font: Font,
    text_color: iced::Color,
    dim_color: iced::Color,
) -> Element<'a, Message>
where
    F: Fn(f32) -> Message + 'a,
{
    let control = row![
        slider(range, value, on_change)
            .step(step)
            .width(170.0)
            .style(default_slider),
        text(badge)
            .size(typography::CAPTION)
            .font(main_font)
            .width(58.0)
            .align_x(iced::alignment::Horizontal::Right)
            .style(move |_| iced::widget::text::Style {
                color: Some(text_color)
            }),
    ]
    .align_y(Alignment::Center)
    .spacing(spacing::S);

    build_setting_row(
        title,
        description,
        control,
        main_font,
        text_color,
        dim_color,
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn toggler_row<'a, F>(
    title: &'static str,
    description: &'static str,
    is_checked: bool,
    on_toggle: F,
    main_font: Font,
    text_color: iced::Color,
    dim_color: iced::Color,
) -> Element<'a, Message>
where
    F: Fn(bool) -> Message + 'a,
{
    let control = toggler(is_checked)
        .on_toggle(on_toggle)
        .style(default_toggler);
    build_setting_row(
        title,
        description,
        control,
        main_font,
        text_color,
        dim_color,
    )
}

pub(super) fn build_setting_row<'a>(
    title: &'static str,
    desc: &'static str,
    control: impl Into<Element<'a, Message>>,
    main_font: Font,
    text_color: iced::Color,
    dim_color: iced::Color,
) -> Element<'a, Message> {
    row![
        column![
            text(title)
                .size(typography::BODY_MD)
                .font(main_font)
                .style(move |_| iced::widget::text::Style {
                    color: Some(text_color)
                }),
            text(desc)
                .size(typography::CAPTION)
                .font(main_font)
                .style(move |_| iced::widget::text::Style {
                    color: Some(dim_color)
                }),
        ]
        .spacing(spacing::XXS)
        .width(iced::Length::Fill),
        container(control)
            .width(250.0)
            .align_x(iced::alignment::Horizontal::Right),
    ]
    .align_y(Alignment::Center)
    .spacing(spacing::M)
    .into()
}

const TITLE_FONT_SIZE: f32 = typography::TITLE;

pub struct SettingsPageContext<'a, 'b> {
    pub theme: &'b Theme,
    pub config: &'b UiConfig,
    pub cache_config: &'b CacheConfig,
    pub scroll_config: &'b ScrollConfigOptions,
    pub selection_menu_config: &'a crate::core::selection_action::SelectionMenuConfig,
    pub action_editor: Option<&'a crate::core::selection_action::CustomActionEditorState>,
    pub trash_config: &'a crate::core::config::TrashConfig,
    pub keybinding_config: &'a crate::core::config::KeybindingConfig,
    pub active_tab: SettingTab,
    pub font_combos: &'a FontComboStates,
}

pub fn settings_page<'a>(ctx: SettingsPageContext<'a, '_>) -> Element<'a, Message> {
    let base_colors = BaseColors::palette(ctx.theme);
    let main_font = get_main_font(ctx.config.font_family.as_deref());

    // Header: Title + Close (✕)
    let header_row = row![
        text("Application settings")
            .size(TITLE_FONT_SIZE)
            .font(main_font)
            .style(move |_| iced::widget::text::Style {
                color: Some(base_colors.text)
            }),
        iced::widget::Space::new().width(iced::Length::Fill),
        button(text("✕").size(typography::BODY_MD).font(main_font))
            .on_press(NavigationMsg::ToggleSettingsClicked.into())
            .style(default_button)
            .padding([spacing::XS, spacing::S])
    ]
    .align_y(Alignment::Center);

    // Segmented Tabs: [ Appearance ] [ Window ] [ Previews ] [ Cache & Scroll ]
    let tab_button = |label: &'static str, tab: SettingTab| {
        let is_selected = ctx.active_tab == tab;
        button(
            text(label)
                .size(typography::BODY)
                .font(main_font)
                .align_x(iced::alignment::Horizontal::Center),
        )
        .on_press(Message::Settings(SettingsMsg::TabChanged(tab)))
        .style(move |t, status| default_row_button(t, status, is_selected))
        .padding([spacing::S, spacing::M])
        .width(iced::Length::Fill)
    };

    let segmented_tabs = container(
        row![
            tab_button("Appearance", SettingTab::Appearance),
            tab_button("Window", SettingTab::Window),
            tab_button("Previews", SettingTab::Previews),
            tab_button("Cache & scroll", SettingTab::CacheScroll),
        ]
        .spacing(spacing::XXS)
        .padding(spacing::XXS)
        .width(iced::Length::Fill),
    )
    .style(default_inset);

    // Active Tab Content
    let tab_content: Element<'a, Message> = match ctx.active_tab {
        SettingTab::Appearance => {
            appearance::appearance_tab(ctx.theme, ctx.config, ctx.font_combos, main_font)
        }
        SettingTab::Window => window::window_tab(ctx.theme, ctx.config, main_font),
        SettingTab::Previews => previews::previews_tab(
            ctx.theme,
            ctx.config,
            ctx.selection_menu_config,
            ctx.action_editor,
            ctx.trash_config,
            ctx.keybinding_config,
            main_font,
        ),
        SettingTab::CacheScroll => cache_scroll::cache_scroll_tab(
            ctx.theme,
            ctx.cache_config,
            ctx.scroll_config,
            main_font,
        ),
    };

    let scrollable_content = iced::widget::scrollable(tab_content).height(iced::Length::Fill);

    // Footer: Reset to Defaults
    let footer_row = row![
        button(
            text("Reset to defaults")
                .size(typography::CAPTION)
                .font(main_font)
        )
        .on_press(Message::Settings(SettingsMsg::ResetToDefaults))
        .style(default_button)
        .padding([spacing::S, spacing::M]),
        iced::widget::Space::new().width(iced::Length::Fill),
    ]
    .align_y(Alignment::Center);

    let modal_layout =
        column![header_row, segmented_tabs, scrollable_content, footer_row,].spacing(spacing::M);

    container(modal_layout)
        .padding(spacing::L)
        .style(default_card)
        .into()
}

static SYSTEM_FONTS_CACHE: OnceLock<Vec<String>> = OnceLock::new();

#[derive(Debug, Clone)]
pub struct FontComboStates {
    pub main: iced::widget::combo_box::State<String>,
    pub mono: iced::widget::combo_box::State<String>,
    pub epub: iced::widget::combo_box::State<String>,
}

impl Default for FontComboStates {
    fn default() -> Self {
        Self {
            main: iced::widget::combo_box::State::new(Vec::new()),
            mono: iced::widget::combo_box::State::new(Vec::new()),
            epub: iced::widget::combo_box::State::new(Vec::new()),
        }
    }
}

impl FontComboStates {
    pub fn is_empty(&self) -> bool {
        self.main.options().is_empty()
    }

    pub fn populate(&mut self, fonts: &[String]) {
        let list = fonts.to_vec();
        self.main = iced::widget::combo_box::State::new(list.clone());
        self.mono = iced::widget::combo_box::State::new(list.clone());
        self.epub = iced::widget::combo_box::State::new(list);
    }

    pub fn reset(&mut self) {
        let list = self.main.options().to_vec();
        self.populate(&list);
    }
}

pub fn get_system_fonts() -> &'static [String] {
    SYSTEM_FONTS_CACHE.get().map(Vec::as_slice).unwrap_or(&[])
}

pub fn parse_font_families(stdout: &str) -> Vec<String> {
    let mut fonts: Vec<String> = stdout
        .lines()
        .flat_map(|line| line.split(','))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    fonts.sort();
    fonts.dedup();
    fonts
}

pub fn load_system_fonts() {
    let _ = SYSTEM_FONTS_CACHE.get_or_init(|| {
        let output = Command::new("fc-list").args([":", "family"]).output();

        match output {
            Ok(out) if out.status.success() => {
                let stdout = String::from_utf8_lossy(&out.stdout);
                let fonts = parse_font_families(&stdout);
                if fonts.is_empty() {
                    vec!["Sans-Serif".to_string()]
                } else {
                    fonts
                }
            }
            _ => vec!["Sans-Serif".to_string()],
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_font_families_splits_trims_sorts_and_dedups() {
        let raw = "Noto Sans, Noto Sans Condensed\n  Inter  \nNoto Sans\n\nJetBrains Mono,JetBrains Mono NL\n";
        let parsed = parse_font_families(raw);
        assert_eq!(
            parsed,
            vec![
                "Inter".to_string(),
                "JetBrains Mono".to_string(),
                "JetBrains Mono NL".to_string(),
                "Noto Sans".to_string(),
                "Noto Sans Condensed".to_string(),
            ]
        );
    }

    #[test]
    fn test_load_system_fonts_populates_cache() {
        load_system_fonts();
        assert!(!get_system_fonts().is_empty());
    }

    #[test]
    fn test_font_combo_states_populate() {
        let mut states = FontComboStates::default();
        assert!(states.is_empty());

        let fonts = vec!["Inter".to_string(), "JetBrains Mono".to_string()];
        states.populate(&fonts);

        assert!(!states.is_empty());
        assert_eq!(states.main.options(), fonts.as_slice());
        assert_eq!(states.mono.options(), fonts.as_slice());
        assert_eq!(states.epub.options(), fonts.as_slice());
    }
}
