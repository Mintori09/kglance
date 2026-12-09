use iced::widget::{Space, button, column, container, mouse_area, row, scrollable, text};
use iced::{Alignment, Border, Color, Element, Length, Padding, Shadow, Theme};
use std::cell::Cell;

use crate::app::messages::{Message, SelectionMenuMsg};
use crate::core::KglanceState;
use crate::core::selection_action::SelectionMenuState;
use crate::ui::theme::color::BaseColors;
use crate::ui::theme::color::roles;
use crate::ui::theme::font::get_main_font;
use crate::ui::theme::tokens::{radius, spacing, typography};
use crate::ui::theme::{default_card, default_raised};
use crate::ui::types::RenderContext;

fn toolbar_button_style(theme: &Theme, status: button::Status) -> button::Style {
    let p = BaseColors::palette(theme);
    let role = roles::palette(theme);
    let (bg, text_color) = match status {
        button::Status::Hovered => (Some(role.accent_hover.into()), Color::WHITE),
        button::Status::Pressed => (Some(role.accent_pressed.into()), Color::WHITE),
        _ => (None, p.text),
    };
    button::Style {
        background: bg,
        text_color,
        border: Border {
            radius: radius::SM.into(),
            width: 0.0,
            color: Color::TRANSPARENT,
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

fn close_button_style(theme: &Theme, status: button::Status) -> button::Style {
    let p = BaseColors::palette(theme);
    let (bg, text_color) = match status {
        button::Status::Hovered => (
            Some(Color::from_rgba(1.0, 0.2, 0.2, 0.2).into()),
            Color::WHITE,
        ),
        button::Status::Pressed => (
            Some(Color::from_rgba(1.0, 0.2, 0.2, 0.4).into()),
            Color::WHITE,
        ),
        _ => (None, p.text_dim),
    };
    button::Style {
        background: bg,
        text_color,
        border: Border {
            radius: radius::SM.into(),
            width: 0.0,
            color: Color::TRANSPARENT,
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

pub fn render_selection_menu_layer<'a>(state: &'a KglanceState) -> Option<Element<'a, Message>> {
    let pos = state.selection_menu.position()?;
    let main_font = get_main_font(state.config.ui.font_family.as_deref());

    let (content_widget, menu_w, menu_h): (Element<'a, Message>, f32, f32) =
        match &state.selection_menu {
            SelectionMenuState::Hidden => return None,
            SelectionMenuState::Toolbar { selected_text, .. } => {
                let copy_btn: Element<'a, Message> =
                    button(text("Copy").size(typography::CAPTION).font(main_font))
                        .on_press(SelectionMenuMsg::CopyClicked(selected_text.clone()).into())
                        .style(toolbar_button_style)
                        .padding([spacing::XXS, spacing::XS])
                        .into();

                let mut buttons_row = row![copy_btn]
                    .spacing(spacing::XXS)
                    .align_y(Alignment::Center);

                for action in &state.config.selection_menu.custom_actions {
                    if !action.enabled {
                        continue;
                    }
                    let action_btn: Element<'a, Message> =
                        button(text(&action.name).size(typography::CAPTION).font(main_font))
                            .on_press(
                                SelectionMenuMsg::CustomActionClicked {
                                    action: action.clone(),
                                    text: selected_text.clone(),
                                }
                                .into(),
                            )
                            .style(toolbar_button_style)
                            .padding([spacing::XXS, spacing::XS])
                            .into();
                    buttons_row = buttons_row.push(action_btn);
                }

                let toolbar_box = container(buttons_row)
                    .padding([spacing::XXS, spacing::XS])
                    .style(default_raised);

                let win_w = state.current_window_size.width;
                let est_w = crate::core::selection_action::estimate_toolbar_width(
                    &state.config.selection_menu.custom_actions,
                )
                .min((win_w - 24.0).max(220.0));
                (
                    iced::widget::opaque(toolbar_box),
                    est_w,
                    crate::core::selection_action::TOOLBAR_HEIGHT,
                )
            }
            SelectionMenuState::Running { action_name, .. } => {
                let label = text(format!("Running {action_name}..."))
                    .size(typography::CAPTION)
                    .font(main_font);
                let pill = container(row![label].padding([spacing::XXS, spacing::M]))
                    .style(default_raised);
                (
                    iced::widget::opaque(pill),
                    crate::core::selection_action::RUNNING_WIDTH,
                    crate::core::selection_action::RUNNING_HEIGHT,
                )
            }
            SelectionMenuState::Result {
                action_name,
                content,
                blocks,
                is_streaming,
                selected_text,
                selection_range,
                is_dragging,
                ..
            } => {
                let display_title: std::borrow::Cow<'_, str> = if action_name.chars().count() > 20 {
                    let mut s: String = action_name.chars().take(18).collect();
                    s.push_str("...");
                    s.into()
                } else {
                    action_name.as_str().into()
                };
                let title_text = container(
                    text(display_title)
                        .size(typography::BODY_MD)
                        .font(main_font),
                )
                .max_width(210.0);

                let copy_target = selected_text
                    .as_ref()
                    .filter(|s| !s.is_empty())
                    .unwrap_or(content);
                let copy_label = if selected_text.as_ref().is_some_and(|s| !s.is_empty()) {
                    "Copy selection"
                } else {
                    "Copy"
                };

                let action_indicator: Element<'a, Message> = if *is_streaming {
                    text("...").size(typography::CAPTION).font(main_font).into()
                } else {
                    button(text(copy_label).size(typography::CAPTION).font(main_font))
                        .on_press(SelectionMenuMsg::CopyClicked(copy_target.clone()).into())
                        .style(toolbar_button_style)
                        .padding([spacing::XXS, spacing::XS])
                        .into()
                };

                let close_btn: Element<'a, Message> =
                    button(text("✕").size(typography::CAPTION).font(main_font))
                        .on_press(SelectionMenuMsg::Dismiss.into())
                        .style(close_button_style)
                        .padding([spacing::XXS, spacing::XS])
                        .into();

                let header = row![
                    title_text,
                    Space::new().width(Length::Fill),
                    action_indicator,
                    close_btn,
                ]
                .spacing(spacing::XS)
                .align_y(Alignment::Center);

                let popup_font_size = state.font_size.clamp(13.0, 15.0);

                let counter = Cell::new(0);

                let body_element: Element<'a, Message> = if blocks.is_empty() {
                    if *is_streaming && content.is_empty() {
                        text("Loading...").size(popup_font_size).into()
                    } else {
                        let font = crate::ui::theme::font::get_main_font(
                            state.config.ui.font_family.as_deref(),
                        );
                        let span = iced::widget::text::Span::new(content.as_str())
                            .font(font)
                            .color(state.app_theme.palette().base.text);
                        crate::ui::components::selectable_text::SelectableText::new(
                            vec![span],
                            popup_font_size,
                        )
                        .app_theme(state.app_theme)
                        .width(Length::Fill)
                        .selection_range(*selection_range)
                        .drag_active(*is_dragging)
                        .block_index(0)
                        .on_selection_change(|s| SelectionMenuMsg::ResultSelectionChanged(s).into())
                        .on_drag_start(|block, offset| {
                            SelectionMenuMsg::ResultDragStart { block, offset }.into()
                        })
                        .on_drag_update(|block, offset| {
                            SelectionMenuMsg::ResultDragUpdate { block, offset }.into()
                        })
                        .on_drag_end(|| SelectionMenuMsg::ResultDragEnd.into())
                        .on_clear_selection(|| SelectionMenuMsg::ResultSelectionClear.into())
                        .into()
                    }
                } else {
                    let mut block_elements: Vec<Element<'a, Message>> =
                        Vec::with_capacity(blocks.len());
                    for (i, block) in blocks.iter().enumerate() {
                        let block_counter = Cell::new(i * 1000);
                        let block_ctx = RenderContext {
                            next_block_index: &block_counter,
                            selection_range: *selection_range,
                            drag_active: *is_dragging,
                            search_query: "",
                            active_match: 0,
                            counter: &counter,
                            theme: state.app_theme,
                            palette: state.app_theme.palette(),
                            modern: crate::ui::theme::modern::palette_for(state.app_theme),
                            font_size: popup_font_size,
                            font_family: state.config.ui.font_family.as_deref(),
                            font_family_mono: state.config.ui.font_family_mono.as_deref(),
                            ruby_display_mode: state.config.ui.ruby_display_mode,
                            line_break_mode: state.config.ui.markdown_line_break_mode,
                            footnotes: None,
                            result_popup: true,
                            show_heading_divider: true,
                            is_epub: false,
                            epub_override_book_font: false,
                            content_width: 500.0,
                            active_audio_id: None,
                            audio_playing: false,
                            audio_loading: false,
                            audio_position_secs: 0.0,
                            audio_duration_secs: 0.0,
                            audio_error: None,
                        };
                        let el = crate::features::markdown::view::render_block(
                            i,
                            block,
                            &state.markdown,
                            &block_ctx,
                        );
                        block_elements.push(el);
                    }
                    column(block_elements).spacing(spacing::S).into()
                };

                let scrollable_body = scrollable(body_element)
                    .id("selection_result_scroll")
                    .height(Length::Fixed(
                        crate::core::selection_action::RESULT_SCROLL_HEIGHT,
                    ))
                    .width(Length::Fill);

                let card_layout = column![header, scrollable_body].spacing(spacing::S);

                let card = container(card_layout)
                    .width(crate::core::selection_action::RESULT_WIDTH)
                    .padding(spacing::M)
                    .style(default_card);

                (
                    iced::widget::opaque(card),
                    crate::core::selection_action::RESULT_WIDTH,
                    crate::core::selection_action::RESULT_HEIGHT,
                )
            }
        };

    let win_w = state.current_window_size.width;
    let win_h = state.current_window_size.height;

    let clamped_x = (pos.x - 24.0).clamp(12.0, (win_w - menu_w - 12.0).max(12.0));
    let clamped_y = if pos.y - menu_h - 12.0 >= 44.0 {
        pos.y - menu_h - 12.0
    } else {
        (pos.y + 16.0).clamp(44.0, (win_h - menu_h - 12.0).max(44.0))
    };

    let positioned_menu = container(content_widget)
        .padding(Padding {
            top: clamped_y,
            left: clamped_x,
            bottom: 0.0,
            right: 0.0,
        })
        .width(Length::Fill)
        .height(Length::Fill);

    if matches!(state.selection_menu, SelectionMenuState::Result { .. }) {
        let backdrop = mouse_area(
            container(Space::new().width(Length::Fill).height(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .on_press(SelectionMenuMsg::Dismiss.into());

        let layer = iced::widget::Stack::new()
            .push(backdrop)
            .push(positioned_menu);

        Some(layer.into())
    } else {
        Some(positioned_menu.into())
    }
}
