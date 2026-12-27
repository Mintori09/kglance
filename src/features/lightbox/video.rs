use iced::widget::{Space, button, column, container, row, slider, svg, text};
use iced::{Alignment, Background, Border, Color, Element, Length};
use iced_video_player::VideoPlayer;

use crate::features::markdown::types::VideoLightboxState;
use crate::ui::theme::ColorPalette;
use kglance_messages::Message;
use kglance_messages::{InlineMediaMsg, MediaMsg};

const PLAY_SVG: &[u8] =
    br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M8 5.14v14l11-7-11-7z"/></svg>"#;
const PAUSE_SVG: &[u8] =
    br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M6 5h4v14H6zm8 0h4v14h-4z"/></svg>"#;
const CLOSE_SVG: &[u8] =
    br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="M18 6L6 18M6 6l12 12"/></svg>"#;
const VOL_SVG: &[u8] =
    br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><path d="M15.54 8.46a5 5 0 0 1 0 7.07"/><path d="M19.07 4.93a10 10 0 0 1 0 14.14"/></svg>"#;
const MUTE_SVG: &[u8] =
    br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><line x1="23" y1="9" x2="17" y2="15"/><line x1="17" y1="9" x2="23" y2="15"/></svg>"#;

pub fn view_video_lightbox<'a>(
    lb: &'a VideoLightboxState,
    video: Option<&'a iced_video_player::Video>,
    palette: &'static ColorPalette,
) -> Element<'a, Message> {
    let text_color = palette.base.text;
    let muted = palette.base.text_dim;
    let accent = palette.roles.accent;
    let surface = palette.base.surface;
    let border = palette.base.border;

    let close_btn = button(
        row![
            svg(svg::Handle::from_memory(CLOSE_SVG))
                .width(Length::Fixed(14.0))
                .height(Length::Fixed(14.0))
                .style(move |_theme, _status| svg::Style {
                    color: Some(text_color),
                }),
            text("Close (Esc)").size(12).color(text_color),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding([6, 10])
    .style(move |_theme, _status| button::Style {
        background: Some(Background::Color(surface)),
        border: Border {
            color: border,
            width: 1.0,
            radius: 6.0.into(),
        },
        ..Default::default()
    })
    .on_press(InlineMediaMsg::CloseVideoLightbox.into());

    let top_bar = row![
        text(&lb.title).size(14).color(text_color),
        Space::new().width(Length::Fill),
        text("Space: Play/Pause · Left/Right: +/-10s · m: Mute")
            .size(11.5)
            .color(muted),
        close_btn,
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    let stage: Element<'a, Message> = if let Some(err) = &lb.error {
        container(
            text(format!("Failed to load video: {err}"))
                .size(14)
                .color(muted),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .into()
    } else if lb.loading || video.is_none() {
        container(text("Loading video...").size(14).color(muted))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .into()
    } else if let Some(v) = video {
        container(
            VideoPlayer::new(v)
                .width(Length::Fill)
                .height(Length::Fill)
                .on_new_frame(MediaMsg::VideoNewFrame.into())
                .on_end_of_stream(MediaMsg::VideoEndOfStream.into()),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .into()
    } else {
        Space::new().into()
    };

    let (is_paused, is_muted, pos_secs, dur_secs) = if let Some(v) = video {
        (
            v.paused(),
            v.muted(),
            v.position().as_secs_f64(),
            v.duration().as_secs_f64(),
        )
    } else {
        (true, false, 0.0, 0.0)
    };

    let progress = if dur_secs > 0.0 && pos_secs.is_finite() {
        (pos_secs / dur_secs).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };

    let play_icon = if is_paused {
        svg::Handle::from_memory(PLAY_SVG)
    } else {
        svg::Handle::from_memory(PAUSE_SVG)
    };
    let play_btn = button(
        svg(play_icon)
            .width(Length::Fixed(14.0))
            .height(Length::Fixed(14.0))
            .style(|_theme, _status| svg::Style {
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
    .on_press(MediaMsg::PlayPauseClicked.into());

    let seek_bar = slider(0.0..=1.0, progress, |val| MediaMsg::SeekClicked(val).into())
        .step(0.005_f32)
        .width(Length::Fill);

    let time_str = crate::features::markdown::view::components::media::format_inline_audio_time(
        pos_secs, dur_secs,
    );

    let mute_icon = if is_muted {
        svg::Handle::from_memory(MUTE_SVG)
    } else {
        svg::Handle::from_memory(VOL_SVG)
    };
    let mute_btn = button(
        svg(mute_icon)
            .width(Length::Fixed(15.0))
            .height(Length::Fixed(15.0))
            .style(move |_theme, _status| svg::Style {
                color: Some(text_color),
            }),
    )
    .padding([6, 8])
    .style(move |_theme, _status| button::Style {
        background: Some(Background::Color(surface)),
        border: Border {
            color: border,
            width: 1.0,
            radius: 6.0.into(),
        },
        ..Default::default()
    })
    .on_press(MediaMsg::ToggleMuteClicked.into());

    let controls = container(
        row![
            play_btn,
            seek_bar,
            text(time_str).size(12).color(muted),
            mute_btn
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([8, 12])
    .style(move |_theme| container::Style {
        background: Some(Background::Color(surface)),
        border: Border {
            color: border,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    });

    container(column![top_bar, stage, controls].spacing(12))
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(18)
        .style(|_theme| container::Style {
            background: Some(Background::Color(Color::from_rgba(0.04, 0.05, 0.07, 0.94))),
            ..Default::default()
        })
        .into()
}
