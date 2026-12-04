use iced::widget::{Column, button, container, opaque, row, scrollable, text};
use iced::{Alignment, Border, ContentFit, Element, Length, Padding};

use super::types::{
    COMIC_CONTINUOUS_SCROLL_ID, COMIC_SINGLE_SCROLL_ID, CONTINUOUS_PAGE_SPACING,
    CONTINUOUS_TOP_PADDING, ComicFitMode, ComicReadingMode, ComicState,
};
use crate::app::Message;
use crate::app::messages::ComicMsg;
use crate::ui::components::sidebar::sidebar_entry_style;
use crate::ui::theme::AppTheme;
use crate::ui::theme::tokens::{border, sidebar as sidebar_tokens, spacing, typography};

pub fn view_comic<'a>(
    state: &'a ComicState,
    reading_mode: ComicReadingMode,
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

    let main_viewport: Element<'a, Message> = match reading_mode {
        ComicReadingMode::SinglePage => view_single_page(state, theme, font),
        ComicReadingMode::Continuous => view_continuous_pages(state, theme, font),
    };

    if state.show_sidebar {
        row![view_page_sidebar(state, theme, font), main_viewport]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    } else {
        main_viewport
    }
}

fn view_page_sidebar<'a>(
    state: &'a ComicState,
    theme: AppTheme,
    font: iced::Font,
) -> Element<'a, Message> {
    let palette = theme.palette();
    let header = container(
        text(format!("Pages ({})", state.total_pages))
            .size(typography::BODY_MD)
            .font(font)
            .style(move |_: &iced::Theme| text::Style {
                color: Some(palette.base.text),
            }),
    )
    .padding(Padding {
        top: spacing::M,
        right: spacing::M,
        bottom: spacing::S,
        left: spacing::M,
    });

    let mut list = Column::new().spacing(spacing::XXS).width(Length::Fill);
    for page in &state.pages {
        let is_active = page.page_index == state.current_page;
        let label = format!("Page {}", page.page_index.saturating_add(1));
        let btn = button(
            text(label)
                .size(typography::BODY)
                .font(font)
                .width(Length::Fill),
        )
        .width(Length::Fill)
        .padding([spacing::XS, spacing::S])
        .on_press(ComicMsg::GotoPage(page.page_index).into())
        .style(move |t, status| sidebar_entry_style(t, status, is_active, theme));
        list = list.push(btn);
    }

    opaque(
        container(
            Column::new()
                .push(header)
                .push(
                    scrollable(list.padding(Padding {
                        top: spacing::NONE,
                        right: spacing::S,
                        bottom: spacing::M,
                        left: spacing::S,
                    }))
                    .width(Length::Fill)
                    .height(Length::Fill),
                )
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .width(Length::Fixed(sidebar_tokens::DEFAULT_WIDTH))
        .height(Length::Fill)
        .style(move |_: &iced::Theme| container::Style {
            background: Some(palette.base.surface.into()),
            border: Border {
                width: border::THIN,
                color: palette.base.border,
                ..Default::default()
            },
            ..Default::default()
        }),
    )
}

fn view_single_page<'a>(
    state: &'a ComicState,
    theme: AppTheme,
    font: iced::Font,
) -> Element<'a, Message> {
    let palette = theme.palette();
    let content: Element<'a, Message> = if let Some(ref handle) = state.current_image {
        let zoom = state.effective_zoom_scale();
        if (zoom - 1.0).abs() > 0.001 {
            let zoomed_w = state.continuous_page_width();
            let zoomed_h = state.estimated_page_height(state.current_page);
            let container_w = zoomed_w.max(state.viewport_width);
            let container_h = zoomed_h.max(state.viewport_height);
            let scroll_dir = if zoomed_w > state.viewport_width {
                scrollable::Direction::Both {
                    vertical: scrollable::Scrollbar::default(),
                    horizontal: scrollable::Scrollbar::default(),
                }
            } else {
                scrollable::Direction::Vertical(scrollable::Scrollbar::default())
            };
            scrollable(
                container(
                    iced::widget::image(handle.clone())
                        .content_fit(ContentFit::Contain)
                        .width(Length::Fixed(zoomed_w))
                        .height(Length::Fixed(zoomed_h)),
                )
                .width(Length::Fixed(container_w))
                .height(Length::Fixed(container_h))
                .center_x(Length::Fixed(container_w))
                .center_y(Length::Fixed(container_h)),
            )
            .id(iced::widget::Id::new(COMIC_SINGLE_SCROLL_ID))
            .direction(scroll_dir)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
        } else {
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
                .id(iced::widget::Id::new(COMIC_SINGLE_SCROLL_ID))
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
                .id(iced::widget::Id::new(COMIC_SINGLE_SCROLL_ID))
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
            }
        }
    } else if let Some(ref err) = state.page_error {
        status_placeholder(
            format!(
                "Failed to load page {}: {err}",
                state.current_page.saturating_add(1)
            ),
            palette.roles.danger,
            font,
            Length::Fill,
            Length::Fill,
            None,
        )
    } else {
        status_placeholder(
            format!("Loading page {}...", state.current_page.saturating_add(1)),
            palette.base.text_dim,
            font,
            Length::Fill,
            Length::Fill,
            None,
        )
    };

    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into()
}

fn view_continuous_pages<'a>(
    state: &'a ComicState,
    theme: AppTheme,
    font: iced::Font,
) -> Element<'a, Message> {
    let palette = theme.palette();
    let page_width = state.continuous_page_width();
    let container_w = page_width.max(state.viewport_width);
    let mut pages_col = Column::new()
        .spacing(CONTINUOUS_PAGE_SPACING)
        .align_x(Alignment::Center)
        .width(Length::Shrink);

    for idx in 0..state.total_pages {
        let page_height = state.estimated_page_height(idx);
        let page_widget: Element<'a, Message> = if let Some(handle) = state.page_cache.get(&idx) {
            iced::widget::image(handle.clone())
                .content_fit(ContentFit::Contain)
                .width(Length::Fixed(page_width))
                .height(Length::Fixed(page_height))
                .into()
        } else {
            let (label, color) = if let Some(err) = state.failed_pages.get(&idx) {
                (
                    format!("Failed to load page {}: {err}", idx.saturating_add(1)),
                    palette.roles.danger,
                )
            } else {
                (
                    format!("Loading page {}...", idx.saturating_add(1)),
                    palette.base.text_dim,
                )
            };
            status_placeholder(
                label,
                color,
                font,
                Length::Fixed(page_width),
                Length::Fixed(page_height),
                Some(palette.base.surface),
            )
        };

        pages_col = pages_col.push(page_widget);
    }

    let scroll_dir = if page_width > state.viewport_width {
        scrollable::Direction::Both {
            vertical: scrollable::Scrollbar::default(),
            horizontal: scrollable::Scrollbar::default(),
        }
    } else {
        scrollable::Direction::Vertical(scrollable::Scrollbar::default())
    };

    scrollable(
        container(pages_col)
            .width(Length::Fixed(container_w))
            .padding(Padding {
                top: CONTINUOUS_TOP_PADDING,
                right: spacing::NONE,
                bottom: spacing::XXL,
                left: spacing::NONE,
            })
            .center_x(Length::Fixed(container_w)),
    )
    .direction(scroll_dir)
    .id(iced::widget::Id::new(COMIC_CONTINUOUS_SCROLL_ID))
    .on_scroll(|vp| ComicMsg::ContinuousScrolled(vp).into())
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn status_placeholder<'a>(
    label: String,
    color: iced::Color,
    font: iced::Font,
    width: Length,
    height: Length,
    background: Option<iced::Color>,
) -> Element<'a, Message> {
    let mut c = container(
        text(label)
            .size(typography::BODY_LG)
            .font(font)
            .style(move |_: &iced::Theme| text::Style { color: Some(color) }),
    )
    .width(width)
    .height(height)
    .center_x(width)
    .center_y(height);

    if let Some(bg) = background {
        c = c.style(move |_: &iced::Theme| container::Style {
            background: Some(bg.into()),
            ..Default::default()
        });
    }

    c.into()
}
