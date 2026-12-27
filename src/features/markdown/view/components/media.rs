use std::path::Path;

use iced::widget::{Space, button, column, container, row, slider, svg, text};
use iced::{Alignment, Background, Border, Color, Element, Length};

use crate::ui::types::RenderContext;
use kglance_messages::InlineMediaMsg;
use kglance_messages::Message;

const PLAY_SVG: &[u8] =
    br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M8 5.14v14l11-7-11-7z"/></svg>"#;
const PAUSE_SVG: &[u8] =
    br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M6 5h4v14H6zm8 0h4v14h-4z"/></svg>"#;

pub fn format_inline_audio_time(pos_secs: f64, dur_secs: f64) -> String {
    let pos = if pos_secs.is_finite() && pos_secs >= 0.0 {
        pos_secs.floor() as u64
    } else {
        0
    };
    let pos_str = format!("{}:{:02}", pos / 60, pos % 60);
    if !dur_secs.is_finite() || dur_secs <= 0.0 {
        format!("{pos_str} / LIVE")
    } else {
        let dur = dur_secs.floor() as u64;
        format!("{pos_str} / {}:{:02}", dur / 60, dur % 60)
    }
}

pub fn classify_source_badge(src: &str) -> &'static str {
    let lower = src.trim().to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        "URL"
    } else if lower.starts_with("epub-media://") {
        "EPUB"
    } else {
        "Local"
    }
}

fn display_media_title<'a>(src: &'a str, title: Option<&'a str>) -> &'a str {
    if let Some(t) = title.filter(|t| !t.trim().is_empty()) {
        return t;
    }
    let clean = src.split('#').next().unwrap_or(src);
    let clean = clean.split('?').next().unwrap_or(clean);
    Path::new(clean)
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| !n.is_empty())
        .unwrap_or(src)
}

pub(crate) fn render_audio_card<'a>(
    block_index: usize,
    src: &'a str,
    title: Option<&'a str>,
    ctx: &RenderContext<'_>,
) -> Element<'a, Message> {
    let card_id = format!("{block_index}:{src}");
    let is_active = ctx.active_audio_id == Some(card_id.as_str());
    let is_playing = is_active && ctx.audio_playing;
    let pos = if is_active {
        ctx.audio_position_secs
    } else {
        0.0
    };
    let dur = if is_active {
        ctx.audio_duration_secs
    } else {
        0.0
    };
    let progress = if is_active && dur > 0.0 && pos.is_finite() {
        (pos / dur).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };

    let icon_handle = if is_playing {
        svg::Handle::from_memory(PAUSE_SVG)
    } else {
        svg::Handle::from_memory(PLAY_SVG)
    };
    let accent = ctx.palette.roles.accent;
    let text_color = ctx.palette.base.text;
    let muted = ctx.palette.base.text_dim;
    let surface = ctx.palette.base.surface;
    let border_color = if is_active {
        accent
    } else {
        ctx.palette.base.border
    };

    let play_btn = button(
        svg(icon_handle)
            .width(Length::Fixed(14.0))
            .height(Length::Fixed(14.0))
            .style(move |_theme, _status| svg::Style {
                color: Some(Color::from_rgb(0.05, 0.08, 0.14)),
            }),
    )
    .width(Length::Fixed(32.0))
    .height(Length::Fixed(32.0))
    .padding(9)
    .style(move |_theme, _status| button::Style {
        background: Some(Background::Color(accent)),
        border: Border {
            radius: 16.0.into(),
            ..Default::default()
        },
        ..Default::default()
    })
    .on_press(if is_active {
        InlineMediaMsg::ToggleAudioPlayPause.into()
    } else {
        InlineMediaMsg::PlayAudio {
            id: card_id,
            src: src.to_string(),
        }
        .into()
    });

    let label = display_media_title(src, title);
    let source_kind = classify_source_badge(src);
    let subtitle = if is_active {
        if let Some(err) = ctx.audio_error {
            format!("{source_kind} · {err}")
        } else if ctx.audio_loading {
            format!("{source_kind} · Loading...")
        } else {
            source_kind.to_string()
        }
    } else {
        source_kind.to_string()
    };

    let meta_col = column![
        text(label)
            .size(13)
            .color(text_color)
            .wrapping(text::Wrapping::None),
        text(subtitle)
            .size(11)
            .color(muted)
            .wrapping(text::Wrapping::None),
    ]
    .spacing(2)
    .width(Length::Fixed(185.0));

    let seek_slider: Element<'a, Message> = if is_active && dur > 0.0 {
        slider(0.0..=1.0, progress, |val| {
            InlineMediaMsg::SeekAudio(val).into()
        })
        .step(0.005_f32)
        .width(Length::Fill)
        .into()
    } else {
        slider(0.0..=1.0, progress, |_| Message::None)
            .width(Length::Fill)
            .into()
    };

    let time_str = if is_active {
        format_inline_audio_time(pos, dur)
    } else {
        "0:00".to_string()
    };
    let time_label = text(time_str).size(12).color(muted);

    let content = row![play_btn, meta_col, seek_slider, time_label]
        .spacing(12)
        .align_y(Alignment::Center);

    container(content)
        .width(Length::Fill)
        .height(Length::Fixed(56.0))
        .padding([0, 14])
        .align_y(Alignment::Center)
        .style(move |_theme| container::Style {
            background: Some(Background::Color(surface)),
            border: Border {
                color: border_color,
                width: 1.0,
                radius: 10.0.into(),
            },
            ..Default::default()
        })
        .into()
}

pub(crate) fn render_video_card<'a>(
    src: &'a str,
    title: Option<&'a str>,
    _poster: Option<&'a str>,
    ctx: &RenderContext<'_>,
) -> Element<'a, Message> {
    let label = display_media_title(src, title);
    let source_kind = classify_source_badge(src);
    let accent = ctx.palette.roles.accent;
    let text_color = ctx.palette.base.text;
    let muted = ctx.palette.base.text_dim;
    let surface = ctx.palette.base.surface;
    let border_color = ctx.palette.base.border;

    let play_badge = container(
        svg(svg::Handle::from_memory(PLAY_SVG))
            .width(Length::Fixed(20.0))
            .height(Length::Fixed(20.0))
            .style(|_theme, _status| svg::Style {
                color: Some(Color::from_rgb(0.05, 0.08, 0.14)),
            }),
    )
    .width(Length::Fixed(48.0))
    .height(Length::Fixed(48.0))
    .align_x(Alignment::Center)
    .align_y(Alignment::Center)
    .style(move |_theme| container::Style {
        background: Some(Background::Color(accent)),
        border: Border {
            radius: 24.0.into(),
            ..Default::default()
        },
        ..Default::default()
    });

    let thumb_area = button(
        container(
            column![
                play_badge,
                text("Click to open Video Lightbox").size(12).color(muted),
            ]
            .spacing(8)
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fixed(156.0))
    .style(|_theme, _status| button::Style {
        background: Some(Background::Color(Color::from_rgb(0.09, 0.11, 0.16))),
        ..Default::default()
    })
    .on_press(
        InlineMediaMsg::OpenVideoLightbox {
            src: src.to_string(),
            title: label.to_string(),
        }
        .into(),
    );

    let footer = container(
        row![
            text(label).size(12.5).color(text_color),
            Space::new().width(Length::Fill),
            text(source_kind).size(11.5).color(muted),
        ]
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fixed(38.0))
    .padding([0, 14])
    .align_y(Alignment::Center);

    container(column![thumb_area, footer])
        .width(Length::Fill)
        .height(Length::Fixed(196.0))
        .style(move |_theme| container::Style {
            background: Some(Background::Color(surface)),
            border: Border {
                color: border_color,
                width: 1.0,
                radius: 10.0.into(),
            },
            ..Default::default()
        })
        .into()
}

#[cfg(test)]
mod tests {
    use super::{classify_source_badge, format_inline_audio_time};

    #[test]
    fn format_inline_audio_time_formats_bounded_and_live() {
        assert_eq!(format_inline_audio_time(12.0, 45.0), "0:12 / 0:45");
        assert_eq!(format_inline_audio_time(12.0, 0.0), "0:12 / LIVE");
        assert_eq!(format_inline_audio_time(f64::NAN, 0.0), "0:00 / LIVE");
    }

    #[test]
    fn classify_source_badge_returns_plain_labels() {
        assert_eq!(
            classify_source_badge("https://cdn.example.com/a.mp3"),
            "URL"
        );
        assert_eq!(classify_source_badge("epub-media://OEBPS/a.mp3"), "EPUB");
        assert_eq!(classify_source_badge("/tmp/a.mp3"), "Local");
    }
}
