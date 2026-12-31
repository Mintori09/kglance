use iced::widget::{button, column, container, row, text, text_input};
use iced::{Border, Color, Element, Font, Length, Padding, Shadow};
use kglance_messages::Message;
use kglance_theme::{AppTheme, default_text_input};
use kglance_ui::scroll_pane::scroll_pane;

use crate::types::EpubState;
use crate::view::constants::CHAPTER_LIST_PADDING;

pub(super) fn build_sidebar_search_bar<'a>(
    state: &'a EpubState,
    main_font: Font,
    theme: AppTheme,
) -> Element<'a, Message> {
    let palette = theme.palette().base;
    let is_searching = !state.search.is_empty();

    let input = text_input("Search in book...", &state.search.query)
        .id("epub_sidebar_search_input")
        .on_input(|q| kglance_messages::EpubMsg::SearchQueryChanged(q).into())
        .on_submit(kglance_messages::EpubMsg::SearchNext.into())
        .size(12)
        .font(main_font)
        .padding([5, 8])
        .style(default_text_input);

    let mut row_items = row![input].spacing(4).align_y(iced::Alignment::Center);

    if is_searching {
        let total = state.search.total_matches();
        let active = state.search.active_match_index + 1;
        let count_str = if total == 0 {
            "0/0".to_string()
        } else if total >= crate::search::MAX_SEARCH_RESULTS {
            format!("{active}/{total}+")
        } else {
            format!("{active}/{total}")
        };
        let count_badge = text(count_str)
            .size(11)
            .font(main_font)
            .color(palette.text_dim);

        let text_color = palette.text;
        let text_dim_color = palette.text_dim;

        let mut prev_btn = button(text("▲").size(10).font(main_font))
            .padding([2, 5])
            .style(move |_, _| button::Style {
                background: None,
                text_color: if total > 0 {
                    text_color
                } else {
                    text_dim_color
                },
                ..Default::default()
            });
        if total > 0 {
            prev_btn = prev_btn.on_press(kglance_messages::EpubMsg::SearchPrev.into());
        }

        let mut next_btn = button(text("▼").size(10).font(main_font))
            .padding([2, 5])
            .style(move |_, _| button::Style {
                background: None,
                text_color: if total > 0 {
                    text_color
                } else {
                    text_dim_color
                },
                ..Default::default()
            });
        if total > 0 {
            next_btn = next_btn.on_press(kglance_messages::EpubMsg::SearchNext.into());
        }

        let clear_btn = button(text("✕").size(11).font(main_font))
            .on_press(kglance_messages::EpubMsg::SearchClear.into())
            .padding([2, 5])
            .style(move |_, _| button::Style {
                background: None,
                text_color: text_dim_color,
                ..Default::default()
            });

        row_items = row_items
            .push(count_badge)
            .push(
                iced::widget::tooltip(
                    prev_btn,
                    text("Previous match").size(kglance_theme::tokens::typography::CAPTION),
                    iced::widget::tooltip::Position::Bottom,
                )
                .style(kglance_theme::default_tooltip),
            )
            .push(
                iced::widget::tooltip(
                    next_btn,
                    text("Next match").size(kglance_theme::tokens::typography::CAPTION),
                    iced::widget::tooltip::Position::Bottom,
                )
                .style(kglance_theme::default_tooltip),
            )
            .push(
                iced::widget::tooltip(
                    clear_btn,
                    text("Clear search").size(kglance_theme::tokens::typography::CAPTION),
                    iced::widget::tooltip::Position::Bottom,
                )
                .style(kglance_theme::default_tooltip),
            );
    }

    container(row_items)
        .padding(Padding {
            top: 4.0,
            right: 8.0,
            bottom: 8.0,
            left: 8.0,
        })
        .width(Length::Fill)
        .into()
}

pub(super) fn build_sidebar_search_results<'a>(
    state: &'a EpubState,
    theme: AppTheme,
    main_font: Font,
    main_font_bold: Font,
) -> Element<'a, Message> {
    let palette = theme.palette().base;
    let mut elements: Vec<Element<'a, Message>> = Vec::new();

    if state.search.matches.is_empty() {
        elements.push(
            container(
                text("No matches found")
                    .size(12)
                    .font(main_font)
                    .color(palette.text_dim),
            )
            .padding(16)
            .into(),
        );
    } else {
        let mut last_chapter: Option<usize> = None;

        for (match_idx, m) in state.search.matches.iter().enumerate() {
            if last_chapter != Some(m.chapter_index) {
                last_chapter = Some(m.chapter_index);
                let ch_title = state
                    .chapters
                    .get(m.chapter_index)
                    .map_or("Chapter", |c| c.title.as_str());

                elements.push(
                    container(
                        text(ch_title)
                            .size(11)
                            .font(main_font_bold)
                            .color(palette.text_dim),
                    )
                    .padding(Padding {
                        top: 8.0,
                        right: 8.0,
                        bottom: 2.0,
                        left: 8.0,
                    })
                    .into(),
                );
            }

            let is_active = match_idx == state.search.active_match_index;
            let card_bg = if is_active {
                Color::from_rgba(0.23, 0.51, 0.96, 0.2)
            } else {
                Color::from_rgba(palette.surface.r, palette.surface.g, palette.surface.b, 0.4)
            };

            let card = button(
                text(&m.snippet)
                    .size(11)
                    .font(main_font)
                    .color(if is_active {
                        palette.text
                    } else {
                        palette.text_dim
                    }),
            )
            .on_press(kglance_messages::EpubMsg::SearchResultClicked(match_idx).into())
            .padding([6, 8])
            .width(Length::Fill)
            .style(move |_, status| button::Style {
                background: Some(match status {
                    button::Status::Hovered => Color::from_rgba(0.23, 0.51, 0.96, 0.15).into(),
                    button::Status::Active | button::Status::Pressed | button::Status::Disabled => {
                        card_bg.into()
                    }
                }),
                text_color: if is_active {
                    palette.text
                } else {
                    palette.text_dim
                },
                border: Border {
                    width: if is_active { 1.0 } else { 0.5 },
                    color: if is_active {
                        Color::from_rgb(0.23, 0.51, 0.96)
                    } else {
                        palette.border
                    },
                    radius: 4.0.into(),
                },
                shadow: Shadow::default(),
                snap: false,
            });

            elements.push(card.into());
        }

        if state.search.matches.len() >= crate::search::MAX_SEARCH_RESULTS {
            let max_results = crate::search::MAX_SEARCH_RESULTS;
            elements.push(
                container(
                    text(format!(
                        "Showing first {max_results} matches. Refine query for more."
                    ))
                    .size(11)
                    .font(main_font)
                    .color(palette.text_dim),
                )
                .padding(Padding {
                    top: 10.0,
                    right: 8.0,
                    bottom: 10.0,
                    left: 8.0,
                })
                .into(),
            );
        }
    }

    scroll_pane(
        "search_scroll",
        column(elements).spacing(4).padding(CHAPTER_LIST_PADDING),
    )
    .build()
}
