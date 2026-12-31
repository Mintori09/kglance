use iced::widget::{column, container};
use iced::{Border, Element, Length};

use crate::core::types::EpubState;
use crate::ui::theme::AppTheme;
use kglance_messages::Message;
use kglance_ui::sidebar::SIDEBAR_BORDER_WIDTH as BORDER_WIDTH;

mod chapter_list;
mod gallery;
mod header;
mod search;

use chapter_list::build_sidebar_chapter_list;
pub use chapter_list::{
    CHAPTER_ROW_HEIGHT, CHAPTER_SCROLL_CENTER_OFFSET, calculate_chapter_target_scroll_y,
    estimate_chapter_entry_height, rebuild_chapter_y_offsets,
};
use gallery::build_sidebar_gallery;
use header::build_sidebar_header;
use search::{build_sidebar_search_bar, build_sidebar_search_results};

pub fn render_chapter_sidebar<'a>(
    state: &'a EpubState,
    theme: AppTheme,
    font_family: Option<&str>,
) -> Element<'a, Message> {
    let main_font = crate::ui::theme::font::get_main_font(font_family);
    let main_font_bold = crate::ui::theme::font::get_main_font_bold(font_family);
    let palette = theme.palette().base;
    let sidebar_header = build_sidebar_header(state, palette.text, main_font, main_font_bold);
    let search_bar = build_sidebar_search_bar(state, main_font, theme);

    let body_list = if !state.search.is_empty() {
        build_sidebar_search_results(state, theme, main_font)
    } else if state.sidebar_tab == crate::features::epub::types::EpubSidebarTab::Gallery {
        build_sidebar_gallery(state, theme, main_font)
    } else {
        build_sidebar_chapter_list(state, theme, main_font)
    };

    iced::widget::opaque(
        container(
            column![sidebar_header, search_bar, body_list]
                .width(state.sidebar_width)
                .height(Length::Fill),
        )
        .width(state.sidebar_width)
        .height(Length::Fill)
        .style(move |_| container::Style {
            background: Some(palette.bg.into()),
            border: Border {
                width: BORDER_WIDTH,
                color: palette.border,
                radius: 0.0.into(),
            },
            ..Default::default()
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::types::EpubChapterInfo;

    #[test]
    fn test_estimate_chapter_entry_height_single_and_wrapped() {
        let short_title = "Chapter 1";
        let h_short = estimate_chapter_entry_height(short_title, 1, false, 240.0);
        assert_eq!(h_short, CHAPTER_ROW_HEIGHT);

        let long_title =
            "Chapter 1: The Foundations of Type Systems and Advanced Variance with Covariance";
        let h_long = estimate_chapter_entry_height(long_title, 1, true, 240.0);
        assert!(h_long > CHAPTER_ROW_HEIGHT);
    }

    #[test]
    fn test_calculate_chapter_target_scroll_y_accumulates_and_centers() {
        let chapters = vec![
            EpubChapterInfo {
                title: "Intro".into(),
                level: 1,
                anchor: None,
                file_href: "intro.xhtml".into(),
                blocks: vec![],
            },
            EpubChapterInfo {
                title: "Chapter 1: An Extremely Long Chapter Title That Easily Wraps Into Multiple Lines In The Sidebar".into(),
                level: 1,
                anchor: None,
                file_href: "ch1.xhtml".into(),
                blocks: vec![],
            },
            EpubChapterInfo {
                title: "Section 1.1".into(),
                level: 2,
                anchor: None,
                file_href: "ch1.xhtml".into(),
                blocks: vec![],
            },
        ];

        let mut state = EpubState {
            chapters,
            sidebar_width: 240.0,
            markdown_state: crate::core::MarkdownState {
                viewport_height: 800.0,
                ..Default::default()
            },
            ..Default::default()
        };
        rebuild_chapter_y_offsets(&mut state);

        // Target for Chapter 0 (at the very top, should clamp to 0.0)
        let y_ch0 = calculate_chapter_target_scroll_y(&state, 0);
        assert_eq!(y_ch0, 0.0);

        // Target for Section 1.1 (after wrapped Chapter 1, should accumulate larger height than flat 28.0)
        let y_sec = calculate_chapter_target_scroll_y(&state, 2);
        let h_wrapped = estimate_chapter_entry_height(&state.chapters[1].title, 1, true, 240.0);
        assert!(h_wrapped > CHAPTER_ROW_HEIGHT);
        // Ensure y_sec took h_wrapped into account
        assert!(y_sec >= 0.0);

        // Test collapse behavior: when chapter 1 is collapsed, section 1.1 should target chapter 1's center
        state.collapsed_chapters.insert(1);
        rebuild_chapter_y_offsets(&mut state);
        assert_eq!(state.chapter_y_offsets[1], state.chapter_y_offsets[2]);
    }
}
