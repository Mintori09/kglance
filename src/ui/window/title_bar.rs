//! Single integrated custom title bar shown when `custom_title_bar` is enabled.

use std::path::Path;
use std::sync::LazyLock;

use iced::{
    Alignment, Element, Font, Length,
    widget::{Space, button, column, container, mouse_area, row, svg, text, tooltip},
};

use crate::app::Message;
use crate::app::messages::{ActionMsg, NavigationMsg, WindowTarget};
use crate::core::KglanceState;
use crate::ui::theme::default_tooltip;
use crate::ui::theme::modern::{ModernPalette, chrome, palette_for};
use crate::ui::theme::tokens::{spacing, typography};

const ICON_EXTERNAL_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 16 16" fill="none"><path d="M9.5 2.5h4v4M13.5 2.5L7.5 8.5M12.5 9.2v3a1.3 1.3 0 0 1-1.3 1.3H3.8a1.3 1.3 0 0 1-1.3-1.3V4.8a1.3 1.3 0 0 1 1.3-1.3h3" stroke="currentColor" stroke-width="1.15" stroke-linecap="round" stroke-linejoin="round"/></svg>"#;
const ICON_SETTINGS_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 16 16" fill="none"><circle cx="8" cy="8" r="2.2" stroke="currentColor" stroke-width="1.15"/><path d="M8 2.2v1.3M8 12.5v1.3M2.2 8h1.3M12.5 8h1.3M3.9 3.9l.95.95M11.15 11.15l.95.95M12.1 3.9l-.95.95M4.85 11.15l-.95.95" stroke="currentColor" stroke-width="1.15" stroke-linecap="round"/></svg>"#;
const ICON_MINIMIZE_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10" viewBox="0 0 12 12" fill="none"><path d="M2 6h8" stroke="currentColor" stroke-width="1.1" stroke-linecap="round"/></svg>"#;
const ICON_MAXIMIZE_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10" viewBox="0 0 12 12" fill="none"><rect x="2.2" y="2.2" width="7.6" height="7.6" rx="1.1" stroke="currentColor" stroke-width="1.1"/></svg>"#;
const ICON_CLOSE_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10" viewBox="0 0 12 12" fill="none"><path d="M2.6 2.6l6.8 6.8M9.4 2.6l-6.8 6.8" stroke="currentColor" stroke-width="1.1" stroke-linecap="round"/></svg>"#;

static HANDLE_EXTERNAL: LazyLock<svg::Handle> =
    LazyLock::new(|| svg::Handle::from_memory(ICON_EXTERNAL_SVG));
static HANDLE_SETTINGS: LazyLock<svg::Handle> =
    LazyLock::new(|| svg::Handle::from_memory(ICON_SETTINGS_SVG));
static HANDLE_MINIMIZE: LazyLock<svg::Handle> =
    LazyLock::new(|| svg::Handle::from_memory(ICON_MINIMIZE_SVG));
static HANDLE_MAXIMIZE: LazyLock<svg::Handle> =
    LazyLock::new(|| svg::Handle::from_memory(ICON_MAXIMIZE_SVG));
static HANDLE_CLOSE: LazyLock<svg::Handle> =
    LazyLock::new(|| svg::Handle::from_memory(ICON_CLOSE_SVG));

pub(super) enum TitleBarMode {
    Full,
    Compact,
}

#[derive(Clone, Copy)]
enum TitleBarButtonKind {
    Action,
    WindowControl,
    Close,
}

pub(super) fn title_bar<'a>(state: &'a KglanceState, mode: TitleBarMode) -> Element<'a, Message> {
    let is_compact = matches!(mode, TitleBarMode::Compact);
    let modern = palette_for(state.app_theme);
    let main_font = crate::ui::theme::font::get_main_font(state.config.ui.font_family.as_deref());

    let display_name = if is_compact {
        "Kglance".to_string()
    } else {
        display_title(&state.file_name)
    };
    let title_text = text(display_name)
        .size(chrome::TITLEBAR_TEXT_SIZE)
        .font(Font {
            weight: iced::font::Weight::Medium,
            ..main_font
        })
        .color(modern.text_primary)
        .wrapping(text::Wrapping::None);

    let meta_text = if is_compact {
        String::new()
    } else {
        format_title_meta(state)
    };
    let meta: Element<'a, Message> = if meta_text.is_empty() {
        Space::new().width(0).into()
    } else {
        text(meta_text)
            .size(chrome::STATUS_TEXT_SIZE)
            .font(main_font)
            .color(modern.text_muted)
            .wrapping(text::Wrapping::None)
            .into()
    };

    let drag_region = mouse_area(
        container(
            row![title_text, Space::new().width(Length::Fill), meta]
                .spacing(spacing::S)
                .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_y(Alignment::Center)
        .clip(true),
    )
    .on_press(Message::Action(ActionMsg::WindowDrag(
        WindowTarget::Preview,
    )));

    let open_btn = icon_button(
        &HANDLE_EXTERNAL,
        "Open with default application",
        main_font,
        Message::Action(ActionMsg::OpenClicked),
        modern,
        TitleBarButtonKind::Action,
    );

    let settings_btn = icon_button(
        &HANDLE_SETTINGS,
        "Settings",
        main_font,
        Message::Navigation(NavigationMsg::ToggleSettingsClicked),
        modern,
        TitleBarButtonKind::Action,
    );

    let sep = container(Space::new())
        .width(1)
        .height(14)
        .style(move |_: &iced::Theme| chrome::divider_style(modern));

    let min_btn = icon_button(
        &HANDLE_MINIMIZE,
        "Minimize",
        main_font,
        Message::Action(ActionMsg::WindowMinimize(WindowTarget::Preview)),
        modern,
        TitleBarButtonKind::WindowControl,
    );
    let max_btn = icon_button(
        &HANDLE_MAXIMIZE,
        "Maximize",
        main_font,
        Message::Action(ActionMsg::WindowToggleMaximize(WindowTarget::Preview)),
        modern,
        TitleBarButtonKind::WindowControl,
    );
    let close_btn = icon_button(
        &HANDLE_CLOSE,
        "Close",
        main_font,
        Message::Action(ActionMsg::WindowClose(WindowTarget::Preview)),
        modern,
        TitleBarButtonKind::Close,
    );

    let mut action_btns: Vec<Element<'a, Message>> = Vec::with_capacity(2);
    if !is_compact {
        action_btns.push(open_btn);
    }
    action_btns.push(settings_btn);

    let mut win_btns: Vec<Element<'a, Message>> = Vec::with_capacity(3);
    win_btns.push(min_btn);
    if !is_compact {
        win_btns.push(max_btn);
    }
    win_btns.push(close_btn);

    let bar = row![
        drag_region,
        row(action_btns).spacing(2).align_y(Alignment::Center),
        sep,
        row(win_btns).spacing(2).align_y(Alignment::Center),
    ]
    .spacing(spacing::S)
    .align_y(Alignment::Center)
    .height(chrome::TITLEBAR_HEIGHT - 1.0);

    let body = container(bar)
        .width(Length::Fill)
        .height(chrome::TITLEBAR_HEIGHT - 1.0)
        .padding(
            iced::Padding::new(0.0)
                .left(chrome::TITLEBAR_PADDING_LEFT)
                .right(chrome::TITLEBAR_PADDING_RIGHT),
        )
        .align_y(Alignment::Center)
        .style(move |_: &iced::Theme| chrome::title_bar_style(modern));

    let divider = container(Space::new())
        .width(Length::Fill)
        .height(1)
        .style(move |_: &iced::Theme| chrome::divider_style(modern));

    column![body, divider].into()
}

pub(super) fn settings_title_bar<'a>(state: &'a KglanceState) -> Element<'a, Message> {
    let modern = palette_for(state.app_theme);
    let main_font = crate::ui::theme::font::get_main_font(state.config.ui.font_family.as_deref());

    let title_text = text("Kglance Settings")
        .size(chrome::TITLEBAR_TEXT_SIZE)
        .font(Font {
            weight: iced::font::Weight::Medium,
            ..main_font
        })
        .color(modern.text_primary)
        .wrapping(text::Wrapping::None);

    let drag_region = mouse_area(
        container(row![title_text, Space::new().width(Length::Fill)].align_y(Alignment::Center))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_y(Alignment::Center)
            .clip(true),
    )
    .on_press(Message::Action(ActionMsg::WindowDrag(
        WindowTarget::Settings,
    )));

    let min_btn = icon_button(
        &HANDLE_MINIMIZE,
        "Minimize",
        main_font,
        Message::Action(ActionMsg::WindowMinimize(WindowTarget::Settings)),
        modern,
        TitleBarButtonKind::WindowControl,
    );
    let max_btn = icon_button(
        &HANDLE_MAXIMIZE,
        "Maximize",
        main_font,
        Message::Action(ActionMsg::WindowToggleMaximize(WindowTarget::Settings)),
        modern,
        TitleBarButtonKind::WindowControl,
    );
    let close_btn = icon_button(
        &HANDLE_CLOSE,
        "Close",
        main_font,
        Message::Action(ActionMsg::WindowClose(WindowTarget::Settings)),
        modern,
        TitleBarButtonKind::Close,
    );

    let bar = row![
        drag_region,
        row![min_btn, max_btn, close_btn]
            .spacing(2)
            .align_y(Alignment::Center),
    ]
    .spacing(spacing::S)
    .align_y(Alignment::Center)
    .height(chrome::TITLEBAR_HEIGHT - 1.0);

    let body = container(bar)
        .width(Length::Fill)
        .height(chrome::TITLEBAR_HEIGHT - 1.0)
        .padding(
            iced::Padding::new(0.0)
                .left(chrome::TITLEBAR_PADDING_LEFT)
                .right(chrome::TITLEBAR_PADDING_RIGHT),
        )
        .align_y(Alignment::Center)
        .style(move |_: &iced::Theme| chrome::title_bar_style(modern));

    let divider = container(Space::new())
        .width(Length::Fill)
        .height(1)
        .style(move |_: &iced::Theme| chrome::divider_style(modern));

    column![body, divider].into()
}

fn display_title(file_name: &str) -> String {
    if file_name.is_empty() {
        return "Kglance".to_string();
    }
    Path::new(file_name)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| file_name.to_string())
}

fn file_has_any_extension(state: &KglanceState, extensions: &[&str]) -> bool {
    Path::new(&state.file_name).extension().is_some_and(|ext| {
        extensions
            .iter()
            .any(|candidate| ext.eq_ignore_ascii_case(candidate))
    })
}

fn format_title_meta(state: &KglanceState) -> String {
    let mut parts: Vec<String> = Vec::with_capacity(2);

    let is_paged = file_has_any_extension(state, crate::features::pdf::parser::EXTENSIONS)
        || state.file_type_text.contains("PDF")
        || file_has_any_extension(state, crate::features::typst::parser::EXTENSIONS)
        || state.file_type_text.contains("Typst");
    let is_epub = file_has_any_extension(state, crate::features::epub::parser::EXTENSIONS)
        || state.file_type_text.contains("EPUB");
    let is_markdown = file_has_any_extension(state, crate::features::markdown::parser::EXTENSIONS)
        || state.file_type_text.contains("Markdown");
    let is_spreadsheet = file_has_any_extension(state, &["xlsx", "xls", "ods", "csv", "tsv"])
        || state.file_type_text.contains("Spreadsheet");

    if is_paged && state.pdf.page_count > 0 {
        let current = (state.pdf.current_page + 1).min(state.pdf.page_count);
        parts.push(format!("{current} / {}", state.pdf.page_count));
    } else if is_epub && !state.epub.chapters.is_empty() {
        let total = state.epub.chapters.len();
        let current = (state.epub.active_chapter + 1).min(total);
        parts.push(format!("{current} / {total}"));
    } else if is_markdown && state.markdown.word_count > 0 {
        parts.push(format!("{} words", state.markdown.word_count));
    } else if is_spreadsheet
        && let Some(sheet) = state.spreadsheet.sheets.get(state.spreadsheet.active_sheet)
    {
        let rows = sheet.rows.len();
        let cols = sheet.columns.len();
        if rows > 0 || cols > 0 {
            parts.push(format!("{rows} × {cols}"));
        }
    } else if !state.text.document.as_str().is_empty() {
        parts.push(format!("{} lines", state.text.document.total_lines()));
    }

    if !state.file_size_text.is_empty() {
        parts.push(state.file_size_text.clone());
    }

    parts.join(" · ")
}

fn icon_button<'a>(
    handle: &LazyLock<svg::Handle>,
    tip: &'static str,
    font: Font,
    on_press: Message,
    modern: &'static ModernPalette,
    kind: TitleBarButtonKind,
) -> Element<'a, Message> {
    let (icon_size, is_close) = match kind {
        TitleBarButtonKind::Action => (14.0, false),
        TitleBarButtonKind::WindowControl => (11.0, false),
        TitleBarButtonKind::Close => (11.0, true),
    };
    let icon = svg((*handle).clone())
        .width(Length::Fixed(icon_size))
        .height(Length::Fixed(icon_size))
        .style(move |_, status| {
            let hovered = matches!(status, svg::Status::Hovered);
            let color = if is_close && hovered {
                chrome::CLOSE_HOVER_COLOR
            } else if hovered {
                modern.text_primary
            } else {
                modern.text_muted
            };
            svg::Style { color: Some(color) }
        });

    let btn = button(
        container(icon)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .on_press(on_press)
    .width(28)
    .height(24)
    .padding(0)
    .style(move |_, status| {
        if is_close {
            chrome::close_btn_style(modern, status)
        } else {
            chrome::window_btn_style(modern, status)
        }
    });

    tooltip(
        container(btn).align_y(Alignment::Center),
        text(tip).size(typography::CAPTION).font(font),
        tooltip::Position::Bottom,
    )
    .style(default_tooltip)
    .into()
}
