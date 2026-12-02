use iced::widget::{Space, Stack, button, container, row, scrollable, text};
use iced::{Alignment, Border, ContentFit, Element, Length, Padding};

use super::types::{ComicFitMode, ComicState, ReadingDirection};
use crate::app::Message;
use crate::app::messages::ComicMsg;
use crate::ui::components::button::breeze;
use crate::ui::theme::AppTheme;
use crate::ui::theme::tokens::{elevation, radius, spacing, typography};

pub fn view_comic<'a>(
    state: &'a ComicState,
    theme: AppTheme,
    font_family: Option<&str>,
) -> Element<'a, Message> {
    if state.total_pages == 0 {
        return container(
            text("No comic pages found.")
                .size(typography::DISPLAY)
                .font(crate::ui::theme::font::get_main_font(font_family)),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into();
    }

    let font = crate::ui::theme::font::get_main_font(font_family);
    let palette = theme.palette();

    // 1. Center Image / Loading / Error View
    let content: Element<'a, Message> = if let Some(ref handle) = state.current_image {
        match state.fit_mode {
            ComicFitMode::FitBoth => iced::widget::image(handle.clone())
                .content_fit(ContentFit::Contain)
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
            ComicFitMode::FitWidth => scrollable(
                iced::widget::image(handle.clone())
                    .content_fit(ContentFit::Contain)
                    .width(Length::Fill)
                    .height(Length::Shrink),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .into(),
            ComicFitMode::FitHeight => scrollable(
                container(
                    iced::widget::image(handle.clone())
                        .content_fit(ContentFit::Contain)
                        .width(Length::Shrink)
                        .height(Length::Fill),
                )
                .center_x(Length::Shrink),
            )
            .direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::default(),
            ))
            .width(Length::Fill)
            .height(Length::Fill)
            .into(),
        }
    } else if let Some(ref err) = state.page_error {
        container(
            text(format!(
                "Failed to load page {}: {err}",
                state.current_page.saturating_add(1)
            ))
            .size(typography::BODY_LG)
            .font(font)
            .style(move |_: &iced::Theme| text::Style {
                color: Some(palette.roles.danger),
            }),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into()
    } else {
        container(
            text(format!(
                "Loading page {}...",
                state.current_page.saturating_add(1)
            ))
            .size(typography::BODY_LG)
            .font(font)
            .style(move |_: &iced::Theme| text::Style {
                color: Some(palette.base.text_dim),
            }),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into()
    };

    let main_viewport = container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill);

    // 2. Top Info Pill (Title, Series, Page, Manga badge)
    let title_text = if let Some(ref series) = state.metadata.series {
        if let Some(ref num) = state.metadata.number {
            format!("{series} #{num}")
        } else {
            series.clone()
        }
    } else if let Some(ref title) = state.metadata.title {
        title.clone()
    } else {
        std::path::Path::new(&state.file_path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Comic Book")
            .to_string()
    };

    let page_str = format!(
        "Page {} of {}",
        state.current_page.saturating_add(1),
        state.total_pages
    );

    let top_row = row![
        text(title_text)
            .size(typography::BODY_MD)
            .font(font)
            .style(move |_: &iced::Theme| text::Style {
                color: Some(palette.base.text),
            }),
        text("•")
            .size(typography::BODY_MD)
            .font(font)
            .style(move |_: &iced::Theme| text::Style {
                color: Some(palette.base.text_dim),
            }),
        text(page_str)
            .size(typography::BODY_MD)
            .font(font)
            .style(move |_: &iced::Theme| text::Style {
                color: Some(palette.roles.accent),
            }),
        Space::new().width(spacing::S),
        container(
            text(state.reading_direction.display_label())
                .size(typography::BADGE)
                .font(font)
                .style(move |_: &iced::Theme| text::Style {
                    color: Some(if state.reading_direction.is_manga() {
                        palette.roles.accent
                    } else {
                        palette.base.text_dim
                    }),
                })
        )
        .padding([spacing::XXS, spacing::XS])
        .style(move |_: &iced::Theme| container::Style {
            background: Some(palette.base.surface_raised.into()),
            border: Border {
                radius: radius::SM.into(),
                width: 1.0,
                color: palette.base.border,
            },
            ..Default::default()
        })
    ]
    .spacing(spacing::S)
    .align_y(Alignment::Center);

    let top_pill = container(top_row)
        .padding(Padding {
            top: spacing::XS,
            right: spacing::M,
            bottom: spacing::XS,
            left: spacing::M,
        })
        .style(move |_: &iced::Theme| {
            let mut bg = palette.base.surface;
            bg.a = 0.90;
            container::Style {
                background: Some(bg.into()),
                border: Border {
                    radius: radius::FLOATING_PILL.into(),
                    width: 1.0,
                    color: palette.base.border,
                },
                shadow: elevation::floating_pill(palette.base.shadow),
                ..Default::default()
            }
        });

    let top_overlay = container(top_pill)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(spacing::M)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Top);

    // 3. Bottom Floating Navigation Toolbar
    let is_first_page = state.current_page == 0;
    let is_last_page = state.current_page + 1 >= state.total_pages;

    let (left_label, left_msg, left_disabled, right_label, right_msg, right_disabled): (
        &str,
        Message,
        bool,
        &str,
        Message,
        bool,
    ) = if state.reading_direction == ReadingDirection::RightToLeft {
        // Manga RTL: Left button advances to next page, Right button goes back to previous page
        (
            "◀ Next",
            ComicMsg::NextPage.into(),
            is_last_page,
            "Prev ▶",
            ComicMsg::PrevPage.into(),
            is_first_page,
        )
    } else {
        (
            "◀ Prev",
            ComicMsg::PrevPage.into(),
            is_first_page,
            "Next ▶",
            ComicMsg::NextPage.into(),
            is_last_page,
        )
    };

    let prev_btn = {
        let mut b = button(text(left_label).size(typography::BODY).font(font)).style(breeze);
        if !left_disabled {
            b = b.on_press(left_msg);
        }
        b
    };

    let next_btn = {
        let mut b = button(text(right_label).size(typography::BODY).font(font)).style(breeze);
        if !right_disabled {
            b = b.on_press(right_msg);
        }
        b
    };

    let mode_toggle_btn = button(
        text(if state.reading_direction.is_manga() {
            "Manga Mode (RTL)"
        } else {
            "Comic Mode (LTR)"
        })
        .size(typography::BODY)
        .font(font),
    )
    .on_press(ComicMsg::ToggleDirection.into())
    .style(breeze);

    let fit_btn = button(
        text(state.fit_mode.display_label())
            .size(typography::BODY)
            .font(font),
    )
    .on_press(ComicMsg::ToggleFitMode.into())
    .style(breeze);

    let bottom_row = row![
        prev_btn,
        Space::new().width(spacing::XS),
        next_btn,
        Space::new().width(spacing::M),
        mode_toggle_btn,
        Space::new().width(spacing::XS),
        fit_btn,
    ]
    .spacing(spacing::S)
    .align_y(Alignment::Center);

    let bottom_pill = container(bottom_row)
        .padding(Padding {
            top: spacing::XS,
            right: spacing::M,
            bottom: spacing::XS,
            left: spacing::M,
        })
        .style(move |_: &iced::Theme| {
            let mut bg = palette.base.surface;
            bg.a = 0.90;
            container::Style {
                background: Some(bg.into()),
                border: Border {
                    radius: radius::FLOATING_PILL.into(),
                    width: 1.0,
                    color: palette.base.border,
                },
                shadow: elevation::floating_pill(palette.base.shadow),
                ..Default::default()
            }
        });

    let bottom_overlay = container(bottom_pill)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(spacing::M)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Bottom);

    Stack::new()
        .push(main_viewport)
        .push(top_overlay)
        .push(bottom_overlay)
        .into()
}
