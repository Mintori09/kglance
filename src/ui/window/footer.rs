//! Status bar shown under the preview.

use iced::{
    Alignment, Element, Font, Length,
    widget::{Space, Text, button, column, container, row, text, tooltip},
};

use crate::app::Message;
use crate::core::KglanceState;
use crate::ui::theme::default_tooltip;
use crate::ui::theme::modern::{ModernPalette, chrome, palette_for};
use crate::ui::theme::tokens::{spacing, typography};
use std::fmt::Write;
use std::path::Path;

fn left_metadata_text(state: &KglanceState) -> String {
    let separator = " · ";
    let mut out = String::with_capacity(96);
    let push_sep = |buf: &mut String| {
        if !buf.is_empty() {
            buf.push_str(separator);
        }
    };

    if let Some(name) = Path::new(&state.file_name)
        .parent()
        .and_then(|p| p.file_name())
        .filter(|name| !name.is_empty())
    {
        out.push_str(&name.to_string_lossy());
    }

    if !state.file_type_text.is_empty() {
        push_sep(&mut out);
        out.push_str(&state.file_type_text);
    }

    if !state.file_modified_text.is_empty() {
        push_sep(&mut out);
        out.push_str(&state.file_modified_text);
    }

    let is_markdown = file_has_extension(state, "md") || file_has_extension(state, "markdown");
    let is_txt = file_has_extension(state, "txt");

    if is_markdown && state.markdown.word_count > 0 {
        push_sep(&mut out);
        let mins = state.markdown.reading_time_mins.max(1);
        let _ = write!(out, "{} words · {mins} min read", state.markdown.word_count);
    } else if is_txt && state.text.word_count > 0 {
        push_sep(&mut out);
        let mins = state.text.reading_time_mins.max(1);
        let _ = write!(out, "{} words · {mins} min read", state.text.word_count);
    } else if !state.text.document.as_str().is_empty() {
        push_sep(&mut out);
        let _ = write!(out, "{} lines", state.text.document.total_lines());
    } else if let Some(sheet) = state.spreadsheet.sheets.get(state.spreadsheet.active_sheet) {
        let rows = sheet.rows.len();
        let cols = sheet.columns.len();
        if rows > 0 || cols > 0 {
            push_sep(&mut out);
            let _ = write!(out, "{rows} rows × {cols} cols");
        }
        if let Some(stats) = state.spreadsheet.selection_stats()
            && let Some(summary) = stats.format_summary()
        {
            push_sep(&mut out);
            out.push_str(&summary);
        }
    }

    out
}

fn metadata_style(theme: &iced::Theme) -> iced::widget::text::Style {
    let p = crate::ui::theme::color::BaseColors::palette(theme);
    iced::widget::text::Style {
        color: Some(p.text_dim),
    }
}

fn modern_tokens(state: &KglanceState) -> &'static ModernPalette {
    palette_for(state.app_theme)
}

/// Metadata text: Penpot `text.status` (11.5px, 500, muted).
fn status_text<'a>(
    content: impl text::IntoFragment<'a>,
    font: Font,
    modern: &'static ModernPalette,
) -> Text<'a> {
    text(content)
        .size(chrome::STATUS_TEXT_SIZE)
        .font(Font {
            weight: iced::font::Weight::Medium,
            ..font
        })
        .color(modern.text_muted)
}

pub(super) fn footer<'a>(state: &'a KglanceState) -> Element<'a, Message> {
    let left = left_metadata_text(state);
    let right = &state.file_size_text;

    if left.is_empty() && right.is_empty() {
        return container(text("")).padding(0).into();
    }

    let main_font = crate::ui::theme::font::get_main_font(state.config.ui.font_family.as_deref());
    let file_tree_btn = file_tree_toggle_button(state, main_font);
    let counter = playlist_position_button(state, main_font);
    let page_counter = page_indicator(state, main_font);
    let epub_counter = epub_progress_indicator(state, main_font);
    let toc_btn = toc_toggle_button(state, main_font);
    let typst = typst_toggle_button(state, main_font);
    let info = image_info_button(state, main_font);
    let drag_handle = drag_file_handle(state, main_font);

    let modern = modern_tokens(state);

    let left_row = row![
        file_tree_btn,
        counter,
        page_counter,
        epub_counter,
        toc_btn,
        container(status_text(left, main_font, modern).wrapping(text::Wrapping::None)).clip(true),
    ]
    .spacing(spacing::S)
    .align_y(Alignment::Center);

    let right_row = row![
        status_text(right, main_font, modern),
        typst,
        info,
        drag_handle,
        setting_button(main_font, modern),
    ]
    .spacing(spacing::S)
    .align_y(Alignment::Center);

    let bar = row![
        container(left_row).width(Length::Fill),
        Space::new().width(spacing::M),
        right_row
    ]
    .align_y(Alignment::Center);

    let divider = container(Space::new())
        .width(Length::Fill)
        .height(1)
        .style(move |_: &iced::Theme| chrome::divider_style(modern));
    let body = container(bar)
        .width(Length::Fill)
        .height(chrome::STATUSBAR_HEIGHT - 1.0)
        .padding([0.0, chrome::STATUSBAR_PADDING_X])
        .align_y(Alignment::Center)
        .style(move |_: &iced::Theme| chrome::status_bar_style(modern));
    column![divider, body].into()
}

fn footer_toggle_button<'a>(
    content: Element<'a, Message>,
    is_active: bool,
    on_press: Message,
    modern: &'static ModernPalette,
) -> Element<'a, Message> {
    button(content)
        .on_press(on_press)
        .padding([spacing::XXS, spacing::S])
        .style(move |_, status| chrome::chip_button_style(modern, status, is_active))
        .into()
}

fn file_tree_toggle_button<'a>(state: &KglanceState, font: iced::Font) -> Element<'a, Message> {
    let modern = modern_tokens(state);
    let content: Element<'a, Message> = if let Some(svg_handle) =
        crate::ui::theme::icon_theme::get_icon_handle("view-sidetree")
            .or_else(|| crate::ui::theme::icon_theme::get_icon_handle("view-list-tree"))
            .or_else(|| crate::ui::theme::icon_theme::get_icon_handle("folder"))
    {
        let icon = iced::widget::svg(svg_handle)
            .width(typography::ICON_MD + 1.0)
            .height(typography::ICON_MD + 1.0)
            .style(move |_, _| iced::widget::svg::Style {
                color: Some(modern.text_primary),
            });
        icon.into()
    } else {
        text("Files").size(typography::CAPTION).font(font).into()
    };
    tooltip(
        footer_toggle_button(
            content,
            state.file_tree.visible,
            crate::app::messages::FileTreeMsg::Toggle.into(),
            modern,
        ),
        text("Toggle file tree")
            .size(typography::CAPTION)
            .font(font),
        tooltip::Position::Top,
    )
    .style(default_tooltip)
    .into()
}

fn toc_toggle_button<'a>(state: &KglanceState, font: iced::Font) -> Option<Element<'a, Message>> {
    let is_markdown = file_has_extension(state, "md")
        || file_has_extension(state, "markdown")
        || file_has_extension(state, "ipynb");
    if is_markdown && !state.markdown.toc.is_empty() {
        Some(footer_toggle_button(
            text("Outline").size(typography::CAPTION).font(font).into(),
            state.markdown.toc_visible,
            crate::app::messages::MarkdownMsg::TocToggled.into(),
            modern_tokens(state),
        ))
    } else if (file_has_extension(state, "epub") || state.file_type_text.contains("EPUB"))
        && !state.epub.markdown_state.toc.is_empty()
    {
        Some(footer_toggle_button(
            text("Chapters").size(typography::CAPTION).font(font).into(),
            state.epub.sidebar_visible,
            crate::app::messages::EpubMsg::SidebarToggled.into(),
            modern_tokens(state),
        ))
    } else if (file_has_extension(state, "pdf") || state.file_type_text.contains("PDF"))
        && !state.pdf.outline.is_empty()
    {
        let is_active =
            state.pdf.sidebar_visible && state.pdf.sidebar_mode == crate::core::PdfSidebarMode::Toc;
        Some(footer_toggle_button(
            text("Outline").size(typography::CAPTION).font(font).into(),
            is_active,
            crate::app::messages::PdfMsg::SidebarToggled.into(),
            modern_tokens(state),
        ))
    } else if !state.text.symbols.is_empty() {
        Some(footer_toggle_button(
            text("Outline").size(typography::CAPTION).font(font).into(),
            state.text.outline_visible,
            crate::app::messages::TextMsg::ToggleOutline.into(),
            modern_tokens(state),
        ))
    } else {
        None
    }
}

fn playlist_position_button<'a>(
    state: &KglanceState,
    font: iced::Font,
) -> Option<Element<'a, Message>> {
    (state.playlist.len() > 1).then(|| {
        let btn = button(
            text(format!(
                "[ {} / {} ]",
                state.current_index + 1,
                state.playlist.len()
            ))
            .size(typography::CAPTION)
            .font(font),
        )
        .on_press(crate::app::messages::NavigationMsg::ToggleViewMode.into())
        .padding([2, 6]);
        let modern = modern_tokens(state);
        btn.style(move |_, status| chrome::chip_button_style(modern, status, false))
            .into()
    })
}

fn file_has_extension(state: &KglanceState, extension: &str) -> bool {
    std::path::Path::new(&state.file_name)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
}

fn page_indicator<'a>(state: &KglanceState, font: iced::Font) -> Option<Element<'a, Message>> {
    let is_cbz = file_has_extension(state, "cbz") || state.file_type_text.starts_with("Comic Book");
    if is_cbz && state.comic.total_pages > 0 {
        let page = state.comic.current_page.saturating_add(1);
        let total = state.comic.total_pages;
        return Some(
            status_text(format!("[ {page} / {total} ]"), font, modern_tokens(state)).into(),
        );
    }

    let is_paged = file_has_extension(state, "pdf")
        || state.file_type_text.contains("PDF")
        || file_has_extension(state, "typ")
        || state.file_type_text.contains("Typst");

    if !is_paged || state.pdf.page_count == 0 {
        return None;
    }

    let page = state
        .pdf
        .visible_page
        .load(std::sync::atomic::Ordering::Relaxed)
        + 1;
    let total = state.pdf.page_count;

    Some(status_text(format!("[ {page} / {total} ]"), font, modern_tokens(state)).into())
}

fn epub_progress_indicator<'a>(
    state: &KglanceState,
    font: iced::Font,
) -> Option<Element<'a, Message>> {
    let is_epub = file_has_extension(state, "epub") || state.file_type_text.contains("EPUB");
    if !is_epub || state.epub.chapters.is_empty() {
        return None;
    }

    let active = state.epub.active_chapter + 1;
    let total = state.epub.chapters.len();
    let max_scroll = (state.epub.markdown_state.total_content_height
        - state.epub.markdown_state.viewport_height)
        .max(1.0);
    let pct = ((state.epub.markdown_state.scroll_y / max_scroll) * 100.0).clamp(0.0, 100.0) as u32;

    Some(
        status_text(
            format!("[ {active} / {total} ] • {pct}%"),
            font,
            modern_tokens(state),
        )
        .into(),
    )
}

fn drag_file_handle<'a>(state: &KglanceState, font: iced::Font) -> Option<Element<'a, Message>> {
    if state.file_name.is_empty() || !matches!(state.view_mode, crate::core::ViewMode::Detail) {
        return None;
    }

    let modern = modern_tokens(state);
    let icon_content: Element<'a, Message> = if let Some(svg_handle) =
        crate::ui::theme::icon_theme::get_icon_handle("drag-handle-symbolic")
            .or_else(|| crate::ui::theme::icon_theme::get_icon_handle("edit-move"))
            .or_else(|| crate::ui::theme::icon_theme::get_icon_handle("document-export"))
    {
        iced::widget::svg(svg_handle)
            .width(typography::ICON_MD + 1.0)
            .height(typography::ICON_MD + 1.0)
            .style(move |_, _| iced::widget::svg::Style {
                color: Some(modern.text_muted),
            })
            .into()
    } else {
        text("⠿")
            .size(typography::ICON_MD)
            .font(font)
            .style(metadata_style)
            .into()
    };

    let chip = button(icon_content)
        .on_press(Message::None)
        .padding([spacing::XXS, spacing::S])
        .style(move |_, status| chrome::chip_button_style(modern, status, false));

    let handle = crate::ui::components::drag_out::DragHandle::new(chip)
        .on_drag_out(|| crate::app::messages::ActionMsg::StartDragOut.into());

    Some(
        tooltip(
            handle,
            text("Drag file to another app (Ctrl+Drag anywhere)")
                .size(typography::CAPTION)
                .font(font),
            tooltip::Position::Top,
        )
        .style(default_tooltip)
        .into(),
    )
}

fn setting_button<'a>(font: iced::Font, modern: &'static ModernPalette) -> Element<'a, Message> {
    let btn = iced::widget::button(
        text("⚙")
            .size(typography::ICON_MD)
            .font(font)
            .style(metadata_style),
    )
    .on_press(crate::app::messages::NavigationMsg::ToggleSettingsClicked.into())
    .padding([spacing::XXS, spacing::S])
    .style(move |_, status| chrome::chip_button_style(modern, status, false));
    tooltip(
        btn,
        text("Settings").size(typography::CAPTION).font(font),
        tooltip::Position::Top,
    )
    .style(default_tooltip)
    .into()
}

fn image_info_button<'a>(state: &KglanceState, font: iced::Font) -> Option<Element<'a, Message>> {
    if !state.image.exif_content.is_empty() {
        Some(
            tooltip(
                footer_toggle_button(
                    text("ℹ").size(typography::ICON_MD).font(font).into(),
                    state.image.show_info,
                    crate::app::messages::ImageMsg::ToggleInfo.into(),
                    modern_tokens(state),
                ),
                text("Image info").size(typography::CAPTION).font(font),
                tooltip::Position::Top,
            )
            .style(default_tooltip)
            .into(),
        )
    } else {
        None
    }
}

fn typst_toggle_button<'a>(state: &KglanceState, font: iced::Font) -> Option<Element<'a, Message>> {
    if state.file_name.to_lowercase().ends_with(".typ") {
        let label = if state.typst.show_source {
            "Rendered"
        } else {
            "</> Source"
        };
        let btn = iced::widget::button(
            text(label)
                .size(typography::CAPTION)
                .font(font)
                .style(metadata_style),
        )
        .on_press(crate::app::messages::TypstMsg::ToggleSource.into())
        .padding([2, 8]);
        let modern = modern_tokens(state);
        Some(
            btn.style(move |_, status| chrome::chip_button_style(modern, status, false))
                .into(),
        )
    } else {
        None
    }
}

#[cfg(test)]
#[path = "footer_tests.rs"]
mod tests;
