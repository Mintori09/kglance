use iced::widget::{Space, button, column, container, pick_list, row, slider, text, toggler};
use iced::{Alignment, Element, Font, Theme};

use super::build_setting_row;
use crate::app::messages::{Message, SettingsMsg};
use crate::core::config::{ConfigManager, UiConfig, UiStyle};
use crate::ui::theme::color::{AppTheme, BaseColors};
use crate::ui::theme::default_row_button;
use crate::ui::theme::tokens::{spacing, typography};
use crate::ui::theme::{default_card, default_pick_list, default_slider, default_toggler};

const THEMES_PER_ROW: usize = 4;

const MIN_FONT_SIZE: f32 = 8.0;
const MAX_FONT_SIZE: f32 = 32.0;
const FONT_SIZE_STEP: f32 = 0.5;

const MIN_READER_WIDTH: f32 = 400.0;
const MAX_READER_WIDTH: f32 = 1600.0;
const READER_WIDTH_STEP: f32 = 20.0;
const DEFAULT_MAX_READER_WIDTH: f32 = 820.0;

const SLIDER_WIDTH: f32 = 170.0;
const PICKER_WIDTH: f32 = 240.0;

pub fn appearance_tab<'a>(
    theme: &Theme,
    config: &UiConfig,
    available_fonts: &'a [String],
    main_font: Font,
) -> Element<'a, Message> {
    let base_colors = BaseColors::palette(theme);

    // --- CARD 1: THEMES ---
    let theme_card = build_theme_card(theme, config, main_font);

    // --- CARD 2: TYPOGRAPHY ---
    let font_size = config.font_size;
    let size_control = row![
        slider(MIN_FONT_SIZE..=MAX_FONT_SIZE, font_size, |size| {
            Message::Settings(SettingsMsg::FontSizeChanged(size))
        })
        .step(FONT_SIZE_STEP)
        .width(SLIDER_WIDTH)
        .style({
            let theme = theme.clone();
            move |_, status| default_slider(&theme, status)
        }),
        text(format!("{font_size:.1} px"))
            .size(typography::CAPTION)
            .font(main_font)
            .width(58.0)
            .align_x(iced::alignment::Horizontal::Right)
            .style(move |_| iced::widget::text::Style {
                color: Some(base_colors.text)
            }),
    ]
    .align_y(Alignment::Center)
    .spacing(spacing::S);

    let size_row = build_setting_row(
        "Base font size",
        "Default reading text scale for Markdown, EPUB and source code",
        size_control,
        main_font,
        base_colors.text,
        base_colors.text_dim,
    );

    let sample_preview = container(
        text("The quick brown fox jumps over the lazy dog — 0123456789")
            .size(font_size.clamp(10.0, 24.0))
            .font(main_font)
            .style(move |_| iced::widget::text::Style {
                color: Some(base_colors.text_dim),
            }),
    )
    .padding([spacing::XS, spacing::M])
    .width(iced::Length::Fill)
    .style(default_card);

    let main_font_picker = pick_list(available_fonts, config.font_family.clone(), |font| {
        Message::Settings(SettingsMsg::FontFamilySelected(font))
    })
    .placeholder("Default system font")
    .font(main_font)
    .width(PICKER_WIDTH)
    .style({
        let theme = theme.clone();
        move |_, status| default_pick_list(&theme, status)
    });

    let main_font_row = build_setting_row(
        "Main font family",
        "System proportional typeface for headings and interface reading",
        main_font_picker,
        main_font,
        base_colors.text,
        base_colors.text_dim,
    );

    let mono_picker = pick_list(available_fonts, config.font_family_mono.clone(), |font| {
        Message::Settings(SettingsMsg::FontFamilyMonoSelected(font))
    })
    .placeholder("Default monospace font")
    .font(main_font)
    .width(PICKER_WIDTH)
    .style({
        let theme = theme.clone();
        move |_, status| default_pick_list(&theme, status)
    });

    let mono_row = build_setting_row(
        "Monospace font family",
        "Fixed-pitch font for syntax highlighting and plain text viewers",
        mono_picker,
        main_font,
        base_colors.text,
        base_colors.text_dim,
    );

    let epub_picker = pick_list(available_fonts, config.epub_font_family.clone(), |font| {
        Message::Settings(SettingsMsg::EpubFontFamilySelected(font))
    })
    .placeholder("Default reader font")
    .font(main_font)
    .width(PICKER_WIDTH)
    .style({
        let theme = theme.clone();
        move |_, status| default_pick_list(&theme, status)
    });

    let epub_font_row = build_setting_row(
        "EPUB reader font",
        "Book typography font for digitized publications and articles",
        epub_picker,
        main_font,
        base_colors.text,
        base_colors.text_dim,
    );

    let override_book_font_cb = toggler(config.epub_override_book_font)
        .on_toggle(|val| Message::Settings(SettingsMsg::EpubOverrideBookFontToggled(val)))
        .style({
            let theme = theme.clone();
            move |_, status| default_toggler(&theme, status)
        });

    let override_book_font_row = build_setting_row(
        "Override book fonts",
        "Always apply your configured reader font instead of fonts specified in EPUB files",
        override_book_font_cb,
        main_font,
        base_colors.text,
        base_colors.text_dim,
    );

    let default_reader_width = match config.style {
        UiStyle::Classic => DEFAULT_MAX_READER_WIDTH,
        UiStyle::Modern => crate::ui::theme::modern::READER_MAX_WIDTH,
    };
    let reader_width = config.max_text_width.unwrap_or(default_reader_width);
    let width_control = row![
        slider(MIN_READER_WIDTH..=MAX_READER_WIDTH, reader_width, |val| {
            Message::Settings(SettingsMsg::MaxTextWidthChanged(Some(val)))
        })
        .step(READER_WIDTH_STEP)
        .width(SLIDER_WIDTH)
        .style({
            let theme = theme.clone();
            move |_, status| default_slider(&theme, status)
        }),
        text(format!("{reader_width:.0} px"))
            .size(typography::CAPTION)
            .font(main_font)
            .width(58.0)
            .align_x(iced::alignment::Horizontal::Right)
            .style(move |_| iced::widget::text::Style {
                color: Some(base_colors.text)
            }),
    ]
    .align_y(Alignment::Center)
    .spacing(spacing::S);

    let width_row = build_setting_row(
        "Max text reader width",
        "Column width boundary for comfortable long-form document reading",
        width_control,
        main_font,
        base_colors.text,
        base_colors.text_dim,
    );

    let typo_card = container(
        column![
            text("Typography & reading comfort")
                .size(typography::CAPTION)
                .font(main_font)
                .style(move |_| iced::widget::text::Style {
                    color: Some(base_colors.text_dim)
                }),
            size_row,
            sample_preview,
            main_font_row,
            mono_row,
            epub_font_row,
            override_book_font_row,
            width_row,
        ]
        .spacing(spacing::M),
    )
    .padding(spacing::M)
    .style(default_card);

    column![theme_card, typo_card].spacing(spacing::M).into()
}

fn build_theme_card<'a>(theme: &Theme, config: &UiConfig, main_font: Font) -> Element<'a, Message> {
    let base_colors = BaseColors::palette(theme);
    let active_theme = AppTheme::from(theme);
    let is_auto = config
        .theme
        .as_deref()
        .is_some_and(crate::core::config::is_auto_theme);
    let auto_light = ConfigManager::resolve_theme(&config.theme_light);
    let auto_dark = ConfigManager::resolve_theme(&config.theme_dark);
    let selected = config
        .theme
        .as_deref()
        .map_or(active_theme, ConfigManager::resolve_theme);
    // Leaving auto keeps whichever theme is showing right now.
    let showing = if active_theme.is_dark() {
        auto_dark
    } else {
        auto_light
    };

    let caption = |label: &'static str| {
        text(label)
            .size(typography::CAPTION)
            .font(main_font)
            .style(move |_| iced::widget::text::Style {
                color: Some(base_colors.text_dim),
            })
    };

    let auto_toggle = toggler(is_auto)
        .on_toggle(move |enabled| {
            let setting = if enabled {
                crate::core::config::AUTO_THEME.to_string()
            } else {
                showing.name().to_string()
            };
            Message::Settings(SettingsMsg::ThemeChanged(setting))
        })
        .style({
            let theme = theme.clone();
            move |_, status| default_toggler(&theme, status)
        });
    let auto_row = build_setting_row(
        "Follow system theme",
        "Switch between your chosen light and dark theme with the desktop",
        auto_toggle,
        main_font,
        base_colors.text,
        base_colors.text_dim,
    );

    let swatch_dot = |c: iced::Color| {
        container(iced::widget::Space::new().width(11).height(11)).style(move |_| {
            container::Style {
                background: Some(c.into()),
                border: iced::Border {
                    color: iced::Color::from_rgba(1.0, 1.0, 1.0, 0.18),
                    width: 1.0,
                    radius: 5.5.into(),
                },
                ..Default::default()
            }
        })
    };

    let theme_button = |app_theme: AppTheme| {
        let palette = app_theme.palette();
        let is_active = if is_auto {
            app_theme == auto_light || app_theme == auto_dark
        } else {
            app_theme == selected
        };
        let msg = match (is_auto, app_theme.is_dark()) {
            (true, true) => SettingsMsg::AutoDarkThemeChanged(app_theme),
            (true, false) => SettingsMsg::AutoLightThemeChanged(app_theme),
            (false, _) => SettingsMsg::ThemeChanged(app_theme.name().to_string()),
        };

        let swatches = row![
            swatch_dot(palette.base.bg),
            swatch_dot(palette.base.surface),
            swatch_dot(palette.roles.accent),
            swatch_dot(palette.base.text),
        ]
        .spacing(3);

        button(
            column![
                swatches,
                text(app_theme.display_name())
                    .size(typography::CAPTION)
                    .font(main_font)
            ]
            .align_x(Alignment::Center)
            .width(iced::Length::Fill)
            .spacing(spacing::XS),
        )
        .on_press(Message::Settings(msg))
        .style({
            let theme_clone = theme.clone();
            move |_, status| default_row_button(&theme_clone, status, is_active)
        })
        .padding([spacing::S, spacing::S])
        .width(iced::Length::Fill)
    };

    let theme_grid = |dark: bool| {
        let themes: Vec<AppTheme> = AppTheme::ALL
            .into_iter()
            .filter(|t| t.is_dark() == dark)
            .collect();
        let rows = themes.chunks(THEMES_PER_ROW).map(|chunk| {
            // Pad short rows with empty cells so every row keeps the same columns.
            let filler_count = THEMES_PER_ROW - chunk.len();
            let buttons = chunk.iter().map(|&t| theme_button(t).into());
            let fillers = (0..filler_count).map(|_| Space::new().width(iced::Length::Fill).into());
            row(buttons.chain(fillers)).spacing(spacing::S).into()
        });
        column(rows).spacing(spacing::S)
    };

    let style_picker = pick_list(UiStyle::ALL, Some(config.style), |style| {
        Message::Settings(SettingsMsg::UiStyleChanged(style))
    })
    .font(main_font)
    .width(PICKER_WIDTH)
    .style({
        let theme = theme.clone();
        move |_, status| default_pick_list(&theme, status)
    });

    let style_row = build_setting_row(
        "Interface style",
        "Classic keeps the current layout; Modern uses the redesigned reader",
        style_picker,
        main_font,
        base_colors.text,
        base_colors.text_dim,
    );

    let (dark_label, light_label) = if is_auto {
        ("Dark mode theme", "Light mode theme")
    } else {
        ("Dark themes", "Light themes")
    };

    container(
        column![
            caption("Visual theme"),
            auto_row,
            caption(dark_label),
            theme_grid(true),
            caption(light_label),
            theme_grid(false),
            style_row,
        ]
        .spacing(spacing::M),
    )
    .padding(spacing::M)
    .style(default_card)
    .into()
}
