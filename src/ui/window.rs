use iced::{
    Alignment, Element, Length,
    widget::{Space, Stack, button, column, container, row, text},
};

use crate::app::Message;
use crate::core::KglanceState;
use crate::ui::theme::AppTheme;
use crate::ui::theme::tokens::{spacing, typography};
use crate::ui::theme::{default_button, default_button_danger, default_dialog, default_root};

mod footer;
mod title_bar;
mod toast;

use footer::footer;
use title_bar::title_bar;

pub fn view_window<'a>(
    state: &'a KglanceState,
    preview_body: Element<'a, Message>,
) -> Element<'a, Message> {
    view_window_with_options(state, preview_body, false)
}

pub fn view_window_with_options<'a>(
    state: &'a KglanceState,
    preview_body: Element<'a, Message>,
    hide_footer: bool,
) -> Element<'a, Message> {
    let mut stack = Stack::new().push(window_layout(state, preview_body, hide_footer));

    if let Some(lightbox) = lightbox_layer(state) {
        stack = stack.push(lightbox);
    }

    if let Some(selection_layer) =
        crate::ui::components::selection_menu::render_selection_menu_layer(state)
    {
        stack = stack.push(selection_layer);
    }

    if state.show_trash_confirm_dialog {
        stack = stack.push(trash_confirm_dialog(state));
    }

    if !state.toasts.is_empty() {
        stack = stack.push(toast_layer(state));
    }

    stack.into()
}

fn window_layout<'a>(
    state: &'a KglanceState,
    preview_body: Element<'a, Message>,
    hide_footer: bool,
) -> Element<'a, Message> {
    let main_body = main_body(state, preview_body);
    let effective_hide_footer = hide_footer || state.config.ui.custom_title_bar;
    let content = content_with_file_tree(state, main_body, effective_hide_footer);
    let body = container(content).width(Length::Fill).height(Length::Fill);

    let layout: Element<'a, Message> = if state.config.ui.custom_title_bar {
        let title_bar_mode = if hide_footer {
            title_bar::TitleBarMode::Compact
        } else {
            title_bar::TitleBarMode::Full
        };
        column![title_bar(state, title_bar_mode), body]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    } else if effective_hide_footer {
        column![body]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    } else {
        column![body, footer(state)]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    };

    container(layout)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(default_root)
        .into()
}

fn main_body<'a>(
    state: &'a KglanceState,
    preview_body: Element<'a, Message>,
) -> Element<'a, Message> {
    match &state.view_mode {
        crate::core::ViewMode::Grid(thumbnails) => crate::ui::views::view_grid(
            thumbnails,
            state.current_index,
            state.grid_scale,
            state.grid_scroll_y,
            state.grid_viewport_height,
            state.grid_search_visible,
            &state.grid_search_query,
        ),
        crate::core::ViewMode::Detail => preview_body,
    }
}

fn content_with_file_tree<'a>(
    state: &'a KglanceState,
    main_body: Element<'a, Message>,
    hide_footer: bool,
) -> Element<'a, Message> {
    if !state.file_tree.visible || hide_footer {
        return main_body;
    }

    let tree_sidebar = crate::features::file_tree::view_file_tree(
        &state.file_tree,
        std::path::Path::new(&state.file_name),
        state.app_theme,
        state.config.ui.font_family.as_deref(),
    );
    let drag = kglance_ui::sidebar::drag_handle(
        state.file_tree.sidebar_resizing,
        state.app_theme,
        Message::SidebarDragStarted,
    );

    row![tree_sidebar, drag, main_body]
        .spacing(0)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn lightbox_layer<'a>(state: &'a KglanceState) -> Option<Element<'a, Message>> {
    let font_family = state.config.ui.font_family.as_deref();

    if let Some(lightbox) = &state.lightbox {
        Some(crate::features::lightbox::view::render_lightbox(
            lightbox,
            font_family,
        ))
    } else if state.epub.lightbox.is_some() {
        Some(crate::features::epub::view::lightbox::render_lightbox(
            &state.epub,
            font_family,
        ))
    } else {
        None
    }
}

fn modal_backdrop<'a>(content: Element<'a, Message>) -> Element<'a, Message> {
    iced::widget::opaque(
        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(Alignment::Center)
            .style(|theme: &iced::Theme| {
                let overlay = AppTheme::from(theme).palette().overlay;
                container::Style {
                    background: Some(overlay.backdrop_modal.into()),
                    ..Default::default()
                }
            }),
    )
}

pub fn view_settings_window<'a>(state: &'a KglanceState) -> Element<'a, Message> {
    let ui_config = crate::core::config::UiConfig {
        theme: state.config.ui.theme.clone(),
        theme_light: state.theme_light.name().to_string(),
        theme_dark: state.theme_dark.name().to_string(),
        font_size: state.font_size,
        font_family: state.config.ui.font_family.clone(),
        font_family_mono: state.config.ui.font_family_mono.clone(),
        epub_font_family: state.config.ui.epub_font_family.clone(),
        epub_override_book_font: state.config.ui.epub_override_book_font,
        epub_reading_mode: state.config.ui.epub_reading_mode,
        comic_reading_mode: state.config.ui.comic_reading_mode,
        ruby_display_mode: state.config.ui.ruby_display_mode,
        markdown_line_break_mode: state.config.ui.markdown_line_break_mode,
        max_text_width: state.config.ui.max_text_width,
        default_width: state.window_default_size.width as u32,
        default_height: state.window_default_size.height as u32,
        min_width: state.window_min_size.width as u32,
        min_height: state.window_min_size.height as u32,
        mermaid_renderer: state.config.ui.mermaid_renderer,
        prefer_mermaid_cli: None,
        word_wrap: state.config.ui.word_wrap,
        json_tree_view: state.config.ui.json_tree_view,
        remember_window_size: state.config.ui.remember_window_size,
        custom_title_bar: state.config.ui.custom_title_bar,
    };

    let theme = iced::Theme::from(state.app_theme);

    let settings_content = crate::ui::views::setting_page::settings_page(
        crate::ui::views::setting_page::SettingsPageContext {
            theme: &theme,
            config: &ui_config,
            cache_config: &state.config.cache,
            scroll_config: &state.config.scroll,
            selection_menu_config: &state.config.selection_menu,
            action_editor: state.action_editor.as_ref(),
            trash_config: &state.config.trash,
            keybinding_config: &state.config.keybindings,
            active_tab: state.settings_tab,
            font_combos: &state.font_combos,
        },
    );

    if state.config.ui.custom_title_bar {
        let modern = crate::ui::theme::modern::palette_for(state.app_theme);
        container(
            column![title_bar::settings_title_bar(state), settings_content]
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |theme: &iced::Theme| {
            let mut style = default_root(theme);
            style.border = iced::Border {
                color: modern.border_hairline,
                width: 1.0,
                radius: 0.0.into(),
            };
            style
        })
        .into()
    } else {
        settings_content
    }
}

fn trash_confirm_dialog<'a>(state: &'a KglanceState) -> Element<'a, Message> {
    let main_font = crate::ui::theme::font::get_main_font(state.config.ui.font_family.as_deref());
    let file_name = std::path::Path::new(&state.file_name)
        .file_name()
        .map(|f| f.to_string_lossy())
        .unwrap_or(std::borrow::Cow::Borrowed(&state.file_name));

    let title = text("Move to Trash?")
        .size(typography::TITLE)
        .font(main_font);
    let desc = text(format!(
        "Are you sure you want to move \"{file_name}\" to the Trash?"
    ))
    .size(typography::BODY_MD)
    .font(main_font);

    let cancel_btn = button(
        text("Cancel (Esc)")
            .size(typography::BODY_MD)
            .font(main_font),
    )
    .on_press(Message::Trash(
        crate::app::messages::TrashMsg::CancelTrashDialog,
    ))
    .style(default_button)
    .padding([spacing::S, spacing::M]);

    let confirm_btn = button(
        text("Move to Trash (Enter)")
            .size(typography::BODY_MD)
            .font(main_font),
    )
    .on_press(Message::Trash(
        crate::app::messages::TrashMsg::ConfirmTrashCurrent,
    ))
    .style(default_button_danger)
    .padding([spacing::S, spacing::M]);

    let button_row =
        row![Space::new().width(Length::Fill), cancel_btn, confirm_btn].spacing(spacing::S);

    let dialog_content = column![title, desc, button_row]
        .spacing(spacing::M)
        .padding(spacing::L);

    let dialog_box = container(dialog_content).width(440.0).style(default_dialog);

    modal_backdrop(dialog_box.into())
}

fn toast_layer<'a>(state: &'a KglanceState) -> Element<'a, Message> {
    container(toast::toasts(state))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_y(Alignment::End)
        .align_x(iced::alignment::Horizontal::Center)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_view_window_with_toast_layout() {
        use crate::core::types::{ToastAction, ToastInfo};
        let mut state = KglanceState::default();
        state.toasts.push(ToastInfo {
            id: 1,
            message: "Moved file to trash".to_string(),
            action: Some(ToastAction::UndoTrash),
            created_at: std::time::Instant::now(),
            duration: std::time::Duration::from_secs(8),
        });
        let _element: Element<'_, Message> = view_window(&state, container(text("")).into());
    }

    #[test]
    fn test_view_settings_window_respects_custom_title_bar() {
        let mut state = KglanceState::default();
        state.config.ui.custom_title_bar = false;
        {
            let _native: Element<'_, Message> = view_settings_window(&state);
        }

        state.config.ui.custom_title_bar = true;
        let _custom: Element<'_, Message> = view_settings_window(&state);
    }
}
