use iced::widget::{button, column, container, row, text};
use iced::{Element, Font, Length, Padding};
use kglance_messages::Message;
use kglance_theme::AppTheme;
use kglance_ui::scroll_pane::scroll_pane;
use kglance_ui::sidebar::{
    SIDEBAR_ITEM_SPACING as CHAPTER_LIST_SPACING, collapse_arrow, sidebar_entry_style,
};

use crate::types::{EpubChapterInfo, EpubState};
use crate::view::constants::{
    CHAPTER_ENTRY_SPACING, CHAPTER_LIST_PADDING, ENTRY_PADDING_BOTTOM, ENTRY_PADDING_LEFT_BASE,
    ENTRY_PADDING_RIGHT, ENTRY_PADDING_TOP,
};
use crate::view::helpers::{
    EntryVisualState, calculate_indent, entry_font_size, entry_font_weight, entry_text_color,
};

pub const CHAPTER_ROW_HEIGHT: f32 = 28.0;
pub const CHAPTER_SCROLL_CENTER_OFFSET: f32 = 100.0;

struct ChapterEntryArgs<'a> {
    index: usize,
    chapter: &'a EpubChapterInfo,
    is_active: bool,
    has_children: bool,
    is_collapsed: bool,
    has_hierarchy: bool,
    is_light_background: bool,
    theme: AppTheme,
    main_font: Font,
}

/// Estimates the rendered visual height of a chapter button in the sidebar based on title length and wrapping.
pub fn estimate_chapter_entry_height(
    title: &str,
    level: u8,
    has_hierarchy: bool,
    sidebar_width: f32,
) -> f32 {
    let indent = if has_hierarchy {
        calculate_indent(level)
    } else {
        0.0
    };
    let title_font_size = entry_font_size(level);

    // Reserved horizontal space: left padding + right padding + indent + icon spacer (18) + spacing (4)
    let extra_w = ENTRY_PADDING_LEFT_BASE + indent + ENTRY_PADDING_RIGHT + 22.0;
    let available_w = (sidebar_width - extra_w).max(80.0);

    // Approximate char width (~0.54 for proportional Latin/ASCII, ~1.0 for CJK/Fullwidth)
    let approx_text_w: f32 = title
        .chars()
        .map(|c| {
            let cp = c as u32;
            if (0x0300..=0x036F).contains(&cp) || cp == 0x200B || cp == 0xFEFF {
                0.0
            } else if cp >= 0x2E80 {
                title_font_size * 1.0
            } else {
                title_font_size * 0.54
            }
        })
        .sum();
    let lines = (approx_text_w / available_w).ceil().max(1.0);

    let line_height = title_font_size * 1.35;
    let content_h = lines * line_height;
    (ENTRY_PADDING_TOP + ENTRY_PADDING_BOTTOM + content_h).max(CHAPTER_ROW_HEIGHT)
}

/// Rebuilds precomputed center Y coordinates for every chapter in the sidebar.
pub fn rebuild_chapter_y_offsets(state: &mut EpubState) {
    let has_hierarchy = state.chapters.windows(2).any(|w| w[1].level > w[0].level);
    let sidebar_w = if state.sidebar_width > 0.0 {
        state.sidebar_width
    } else {
        240.0
    };

    let mut offsets = Vec::with_capacity(state.chapters.len());
    let mut accumulated_y = CHAPTER_LIST_PADDING;
    let mut skip_until_level: Option<u8> = None;
    let mut last_visible_center = accumulated_y;

    for (index, chapter) in state.chapters.iter().enumerate() {
        if let Some(target_level) = skip_until_level {
            if chapter.level > target_level {
                // If collapsed, store the parent's center so scrolling here centers on the parent
                offsets.push(last_visible_center);
                continue;
            }
            skip_until_level = None;
        }

        let entry_h =
            estimate_chapter_entry_height(&chapter.title, chapter.level, has_hierarchy, sidebar_w);
        let entry_center = accumulated_y + (entry_h * 0.5);
        last_visible_center = entry_center;
        offsets.push(entry_center);

        let has_children = state
            .chapters
            .get(index + 1)
            .is_some_and(|next| next.level > chapter.level);

        let is_collapsed = state.collapsed_chapters.contains(&index);
        if is_collapsed && has_children {
            skip_until_level = Some(chapter.level);
        }

        accumulated_y += entry_h + CHAPTER_LIST_SPACING;
    }

    state.chapter_y_offsets = offsets;
}

/// Calculates the target scroll offset in the chapter sidebar to keep the active chapter centered.
pub fn calculate_chapter_target_scroll_y(state: &EpubState, active_idx: usize) -> f32 {
    let vh = state.markdown_state.viewport_height;
    let center_offset = if vh > 0.0 {
        (vh * 0.40).max(60.0)
    } else {
        CHAPTER_SCROLL_CENTER_OFFSET
    };

    if let Some(&entry_center) = state.chapter_y_offsets.get(active_idx) {
        (entry_center - center_offset).max(0.0)
    } else {
        0.0
    }
}

pub(super) fn build_sidebar_chapter_list<'a>(
    state: &'a EpubState,
    theme: AppTheme,
    main_font: Font,
) -> Element<'a, Message> {
    let palette = theme.palette().base;
    let is_light_background = palette.bg.r > 0.5;

    let mut entries: Vec<Element<'a, Message>> = Vec::new();
    let mut skip_until_level: Option<u8> = None;

    let has_hierarchy = state.chapters.windows(2).any(|w| w[1].level > w[0].level);

    for (index, chapter) in state.chapters.iter().enumerate() {
        if let Some(target_level) = skip_until_level {
            if chapter.level > target_level {
                continue;
            }
            skip_until_level = None;
        }

        let has_children = state
            .chapters
            .get(index + 1)
            .is_some_and(|next| next.level > chapter.level);

        let is_collapsed = state.collapsed_chapters.contains(&index);
        if is_collapsed && has_children {
            skip_until_level = Some(chapter.level);
        }

        let entry = build_chapter_entry(ChapterEntryArgs {
            index,
            chapter,
            is_active: index == state.active_chapter,
            has_children,
            is_collapsed,
            has_hierarchy,
            is_light_background,
            theme,
            main_font,
        });
        entries.push(entry);
    }

    scroll_pane(
        "chapter_scroll",
        column(entries)
            .spacing(CHAPTER_LIST_SPACING)
            .padding(CHAPTER_LIST_PADDING),
    )
    .build()
}

fn build_chapter_entry<'a>(args: ChapterEntryArgs<'a>) -> Element<'a, Message> {
    let indent = if args.has_hierarchy {
        calculate_indent(args.chapter.level)
    } else {
        0.0
    };
    let font_weight = entry_font_weight(args.chapter.level);
    let title_font_size = entry_font_size(args.chapter.level);
    let visual_state = EntryVisualState::new(args.is_active, args.is_light_background);
    let text_color = entry_text_color(visual_state, args.chapter.level);

    let label = text(&args.chapter.title).size(title_font_size).font(Font {
        weight: font_weight,
        ..args.main_font
    });

    let arrow_element: Option<Element<'a, Message>> = if args.has_hierarchy {
        if args.has_children {
            let collapse_message =
                kglance_messages::EpubMsg::ChapterToggleCollapse(args.index).into();
            Some(collapse_arrow(
                args.is_collapsed,
                args.theme,
                collapse_message,
            ))
        } else {
            // Reserve exact same width as collapse_arrow (ARROW_FONT_SIZE + padding) for alignment
            Some(iced::widget::Space::new().width(Length::Fixed(18.0)).into())
        }
    } else {
        None
    };

    let is_active = args.is_active;
    let theme = args.theme;
    let entry_button = button(label)
        .on_press(kglance_messages::EpubMsg::ChapterClicked(args.index).into())
        .width(Length::Fill)
        .style(move |iced_theme, status| {
            let mut style = sidebar_entry_style(iced_theme, status, is_active, theme);
            if let Some(color) = text_color {
                style.text_color = color;
            }
            style
        })
        .padding(Padding {
            top: ENTRY_PADDING_TOP,
            right: ENTRY_PADDING_RIGHT,
            bottom: ENTRY_PADDING_BOTTOM,
            left: ENTRY_PADDING_LEFT_BASE + indent,
        });

    let mut outer_row = row![]
        .spacing(CHAPTER_ENTRY_SPACING)
        .align_y(iced::Alignment::Center)
        .width(Length::Fill);

    if let Some(arrow) = arrow_element {
        outer_row = outer_row.push(arrow);
    }
    outer_row = outer_row.push(entry_button);

    container(outer_row).width(Length::Fill).into()
}

#[cfg(test)]
mod tests {
    use super::*;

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
            markdown_state: kglance_markdown::types::MarkdownState {
                viewport_height: 800.0,
                ..Default::default()
            },
            ..Default::default()
        };
        rebuild_chapter_y_offsets(&mut state);

        let y_ch0 = calculate_chapter_target_scroll_y(&state, 0);
        assert_eq!(y_ch0, 0.0);

        let y_sec = calculate_chapter_target_scroll_y(&state, 2);
        let h_wrapped = estimate_chapter_entry_height(&state.chapters[1].title, 1, true, 240.0);
        assert!(h_wrapped > CHAPTER_ROW_HEIGHT);
        assert!(y_sec >= 0.0);

        state.collapsed_chapters.insert(1);
        rebuild_chapter_y_offsets(&mut state);
        assert_eq!(state.chapter_y_offsets[1], state.chapter_y_offsets[2]);
    }
}
