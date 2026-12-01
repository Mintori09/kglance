use iced::widget::{column, container, text, toggler};
use iced::{Element, Font, Theme};

use super::{build_setting_row, slider_row};
use crate::app::messages::{Message, SettingsMsg};
use crate::core::config::{CacheConfig, ScrollConfigOptions};
use crate::ui::theme::color::BaseColors;
use crate::ui::theme::tokens::{spacing, typography};
use crate::ui::theme::{default_card, default_toggler};

const MIN_MEMORY_MB: usize = 128;
const MAX_MEMORY_MB: usize = 2048;
const STEP_MEMORY_MB: usize = 128;

const MIN_DISK_MB: usize = 256;
const MAX_DISK_MB: usize = 4096;
const STEP_DISK_MB: usize = 256;

const MIN_FRICTION: f32 = 0.5;
const MAX_FRICTION: f32 = 5.0;
const STEP_FRICTION: f32 = 0.1;

const MIN_SPRING: f32 = 50.0;
const MAX_SPRING: f32 = 400.0;
const STEP_SPRING: f32 = 10.0;

pub fn cache_scroll_tab<'a>(
    theme: &Theme,
    cache_config: &CacheConfig,
    scroll_config: &ScrollConfigOptions,
    main_font: Font,
) -> Element<'a, Message> {
    let base_colors = BaseColors::palette(theme);

    // --- CARD 1: STORAGE & MEMORY CACHE ---
    let mem_mb = cache_config.max_memory_mb;
    let mem_row = slider_row(
        "Memory cache (RAM)",
        "Ceiling for in-memory parsed documents and decoded image bitmaps",
        (MIN_MEMORY_MB as f32)..=(MAX_MEMORY_MB as f32),
        mem_mb as f32,
        STEP_MEMORY_MB as f32,
        format!("{mem_mb} MB"),
        |val| Message::Settings(SettingsMsg::MaxMemoryMbChanged(val as usize)),
        main_font,
        base_colors.text,
        base_colors.text_dim,
    );

    let disk_mb = cache_config.max_disk_cache_mb;
    let disk_row = slider_row(
        "Disk cache storage",
        "Storage limit for persistent PDF pages and thumbnails in ~/.cache/kglance",
        (MIN_DISK_MB as f32)..=(MAX_DISK_MB as f32),
        disk_mb as f32,
        STEP_DISK_MB as f32,
        format!("{disk_mb} MB"),
        |val| Message::Settings(SettingsMsg::MaxDiskCacheMbChanged(val as usize)),
        main_font,
        base_colors.text,
        base_colors.text_dim,
    );

    let cache_card = container(
        column![
            text("Storage & memory limits")
                .size(typography::CAPTION)
                .font(main_font)
                .style(move |_| iced::widget::text::Style {
                    color: Some(base_colors.text_dim)
                }),
            mem_row,
            disk_row,
        ]
        .spacing(spacing::M),
    )
    .padding(spacing::M)
    .style(default_card);

    // --- CARD 2: SMOOTH SCROLLING PHYSICS ---
    let smooth_cb = toggler(scroll_config.smooth_scroll_enabled)
        .on_toggle(|enabled| Message::Settings(SettingsMsg::SmoothScrollChanged(enabled)))
        .style(default_toggler);

    let smooth_row = build_setting_row(
        "Kinetic smooth scrolling",
        "Enable high-framerate interpolated scrolling for touchpad & mouse wheel",
        smooth_cb,
        main_font,
        base_colors.text,
        base_colors.text_dim,
    );

    let friction = scroll_config.friction;
    let friction_row = slider_row(
        "Kinetic scroll friction",
        "Deceleration rate for inertia glide gestures (lower = longer slide)",
        MIN_FRICTION..=MAX_FRICTION,
        friction,
        STEP_FRICTION,
        format!("{friction:.1}"),
        |val| Message::Settings(SettingsMsg::ScrollFrictionChanged(val)),
        main_font,
        base_colors.text,
        base_colors.text_dim,
    );

    let spring = scroll_config.spring_stiffness;
    let spring_row = slider_row(
        "Spring stiffness",
        "Rubber-band bounce resistance coefficient at viewport boundaries",
        MIN_SPRING..=MAX_SPRING,
        spring,
        STEP_SPRING,
        format!("{spring:.0}"),
        |val| Message::Settings(SettingsMsg::ScrollSpringStiffnessChanged(val)),
        main_font,
        base_colors.text,
        base_colors.text_dim,
    );

    let scroll_card = container(
        column![
            text("Smooth scrolling physics")
                .size(typography::CAPTION)
                .font(main_font)
                .style(move |_| iced::widget::text::Style {
                    color: Some(base_colors.text_dim)
                }),
            smooth_row,
            friction_row,
            spring_row,
        ]
        .spacing(spacing::M),
    )
    .padding(spacing::M)
    .style(default_card);

    column![cache_card, scroll_card].spacing(spacing::M).into()
}
