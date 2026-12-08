use iced::{
    Alignment, Element, Length, Padding,
    widget::{Space, Stack, button, column, container, row, text},
};

use crate::app::Message;
use crate::core::KglanceState;
use crate::ui::theme::AppTheme;
use crate::ui::theme::color::primitive::OVERLAY_SHADOW;
use crate::ui::theme::tokens::{elevation, spacing, typography};
use crate::ui::theme::{default_button, default_button_danger, default_dialog, default_root};

mod footer;
use footer::footer;

fn toasts<'a>(state: &'a KglanceState) -> Element<'a, Message> {
    if state.toasts.is_empty() {
        return Element::from(container(text("")).padding(0));
    }

    let main_font = crate::ui::theme::font::get_main_font(state.config.ui.font_family.as_deref());

    let items: Vec<Element<'a, Message>> = state
        .toasts
        .iter()
        .map(|t| {
            let msg_text = text(&t.message).size(typography::BODY_MD).font(main_font);
            let mut row_items: Vec<Element<'a, Message>> = vec![msg_text.into()];

            if let Some(action) = &t.action {
                let action_copy = action.clone();
                let kbd_badge = container(text("Ctrl+Z").size(11).font(main_font))
                    .padding([1, 5])
                    .style(|theme: &iced::Theme| {
                        let accent = theme.palette().primary;
                        iced::widget::container::Style {
                            background: Some(accent.scale_alpha(0.15).into()),
                            text_color: Some(accent),
                            border: iced::Border {
                                radius: 4.0.into(),
                                width: 1.0,
                                color: accent.scale_alpha(0.3),
                            },
                            ..Default::default()
                        }
                    });

                let action_btn = button(
                    row![
                        text("Undo").size(typography::BODY_LG).font(main_font),
                        kbd_badge,
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::Trash(
                    crate::app::messages::TrashMsg::ToastActionClicked(action_copy),
                ))
                .style(|theme: &iced::Theme, status| {
                    let accent = theme.palette().primary;
                    let bg = match status {
                        iced::widget::button::Status::Hovered
                        | iced::widget::button::Status::Pressed => accent.scale_alpha(0.15),
                        _ => iced::Color::TRANSPARENT,
                    };
                    iced::widget::button::Style {
                        background: Some(bg.into()),
                        text_color: accent,
                        border: iced::Border {
                            radius: 6.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }
                })
                .padding([4, 8]);

                row_items.push(action_btn.into());
            }

            let close_btn = button(text("×").size(15).font(main_font))
                .on_press(crate::app::messages::SystemMsg::ToastDismissed(t.id).into())
                .style(|theme: &iced::Theme, status| {
                    let p = AppTheme::from(theme).palette().base;
                    let (bg, fg) = match status {
                        iced::widget::button::Status::Hovered
                        | iced::widget::button::Status::Pressed => {
                            (p.text.scale_alpha(0.08), p.text)
                        }
                        _ => (iced::Color::TRANSPARENT, p.text.scale_alpha(0.65)),
                    };
                    iced::widget::button::Style {
                        background: Some(bg.into()),
                        text_color: fg,
                        border: iced::Border {
                            radius: 6.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }
                })
                .padding([1, 4]);
            row_items.push(close_btn.into());

            let top_row = container(
                row(row_items)
                    .spacing(spacing::XS)
                    .align_y(Alignment::Center),
            )
            .padding(Padding {
                top: 4.0,
                right: 6.0,
                bottom: 3.0,
                left: 10.0,
            });

            let total_secs = t.duration.as_secs_f32();
            let remaining = if total_secs > 0.0 {
                (1.0 - t.created_at.elapsed().as_secs_f32() / total_secs).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let fill_portion = (remaining * 1000.0).round() as u16;
            let empty_portion = 1000u16.saturating_sub(fill_portion);

            let progress_bar: Element<'a, Message> = if fill_portion == 0 {
                Space::new().width(Length::Fill).height(2.5).into()
            } else if empty_portion == 0 {
                container(Space::new().width(Length::Fill).height(2.5))
                    .style(|theme: &iced::Theme| {
                        let accent = theme.palette().primary;
                        iced::widget::container::Style {
                            background: Some(accent.into()),
                            border: iced::Border {
                                radius: 2.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        }
                    })
                    .into()
            } else {
                row![
                    container(Space::new().width(Length::Fill).height(2.5))
                        .width(Length::FillPortion(fill_portion))
                        .style(|theme: &iced::Theme| {
                            let accent = theme.palette().primary;
                            iced::widget::container::Style {
                                background: Some(accent.into()),
                                border: iced::Border {
                                    radius: 2.0.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            }
                        }),
                    Space::new()
                        .width(Length::FillPortion(empty_portion))
                        .height(2.5),
                ]
                .width(Length::Fill)
                .into()
            };

            let progress_wrap = container(progress_bar).padding(Padding {
                top: 0.0,
                right: 10.0,
                bottom: 3.0,
                left: 10.0,
            });

            container(column![top_row, progress_wrap].width(Length::Shrink))
                .style(|theme: &iced::Theme| {
                    use iced::widget::container;
                    let p = AppTheme::from(theme).palette().base;
                    container::Style {
                        background: Some(p.surface_raised.into()),
                        text_color: Some(p.text),
                        border: iced::Border {
                            radius: 10.0.into(),
                            width: 1.0,
                            color: p.border,
                        },
                        shadow: elevation::floating_pill(OVERLAY_SHADOW),
                        ..Default::default()
                    }
                })
                .into()
        })
        .collect();

    column(items)
        .spacing(spacing::S)
        .padding(Padding {
            top: 0.0,
            right: 0.0,
            bottom: 40.0,
            left: 0.0,
        })
        .width(Length::Shrink)
        .into()
}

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
    let show_settings_modal = matches!(state.view_mode, crate::core::ViewMode::Settings);

    let main_body: Element<'a, Message> = match &state.view_mode {
        crate::core::ViewMode::Grid(thumbnails) => crate::ui::views::view_grid(
            thumbnails,
            state.current_index,
            state.grid_scale,
            state.grid_scroll_y,
            state.grid_viewport_height,
            state.grid_search_visible,
            &state.grid_search_query,
        ),
        _ => preview_body,
    };

    let content_with_tree = if state.file_tree.visible && !hide_footer {
        let tree_sidebar = crate::features::file_tree::view_file_tree(
            &state.file_tree,
            std::path::Path::new(&state.file_name),
            state.app_theme,
            state.config.ui.font_family.as_deref(),
        );
        let drag = crate::ui::components::sidebar::drag_handle(
            state.file_tree.sidebar_resizing,
            state.app_theme,
            Message::SidebarDragStarted,
        );
        row![tree_sidebar, drag, main_body]
            .spacing(0)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    } else {
        main_body
    };

    let layout = if hide_footer {
        column![
            container(content_with_tree)
                .width(Length::Fill)
                .height(Length::Fill),
        ]
        .width(Length::Fill)
        .height(Length::Fill)
    } else {
        column![
            container(content_with_tree)
                .width(Length::Fill)
                .height(Length::Fill),
            footer(state)
        ]
        .width(Length::Fill)
        .height(Length::Fill)
    };

    let base = container(layout)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(default_root);

    let mut stack = Stack::new().push(base);

    let font_family = state.config.ui.font_family.as_deref();
    if let Some(lightbox) = &state.lightbox {
        stack = stack.push(crate::features::lightbox::view::render_lightbox(
            lightbox,
            font_family,
        ));
    } else if state.epub.lightbox.is_some() {
        stack = stack.push(crate::features::epub::view::lightbox::render_lightbox(
            &state.epub,
            font_family,
        ));
    }

    if let Some(selection_layer) =
        crate::ui::components::selection_menu::render_selection_menu_layer(state)
    {
        stack = stack.push(selection_layer);
    }

    if show_settings_modal {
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

        let modal_box = container(settings_content).width(700.0).max_height(540.0);

        let backdrop = iced::widget::opaque(
            container(modal_box)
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
        );

        stack = stack.push(backdrop);
    }

    if state.show_trash_confirm_dialog {
        let main_font =
            crate::ui::theme::font::get_main_font(state.config.ui.font_family.as_deref());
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

        let dialog_backdrop = iced::widget::opaque(
            container(dialog_box)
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
        );

        stack = stack.push(dialog_backdrop);
    }

    if !state.toasts.is_empty() {
        let toast_layer = container(toasts(state))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_y(Alignment::End)
            .align_x(iced::alignment::Horizontal::Center);
        stack = stack.push(toast_layer);
    }

    stack.into()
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
    fn test_toasts_rendering_when_empty_and_non_empty() {
        use crate::core::types::{ToastAction, ToastInfo};
        let mut state = KglanceState::default();
        {
            let _empty = toasts(&state);
        }

        state.toasts.push(ToastInfo {
            id: 1,
            message: "Copied!".to_string(),
            action: None,
            created_at: std::time::Instant::now(),
            duration: std::time::Duration::from_secs(2),
        });
        state.toasts.push(ToastInfo {
            id: 2,
            message: "Moved file to trash".to_string(),
            action: Some(ToastAction::UndoTrash),
            created_at: std::time::Instant::now(),
            duration: std::time::Duration::from_secs(8),
        });
        let _non_empty = toasts(&state);
    }
}
