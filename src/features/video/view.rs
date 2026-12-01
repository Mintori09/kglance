use crate::app::Message;
use crate::core::MediaState;
use crate::ui::theme::{video_controls_pill, video_pill_button, video_slider};
use iced::widget::{
    Space, button, column, container, image, mouse_area, row, slider, stack, svg, text,
};
use iced::{Alignment, Color, Element, Length, Padding};
use iced_video_player::VideoPlayer;

use crate::ui::theme::tokens::{elevation, radius, spacing, typography};

const SEEK_STEP: f32 = 0.001;
const SEEK_SKIP_SECONDS: f32 = 10.0;
const VOLUME_STEP: f32 = 0.02;

use std::sync::LazyLock;

static SVG_PLAY: &[u8] =
    br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M8 5v14l11-7z"/></svg>"#;
static SVG_PAUSE: &[u8] =
    br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M6 19h4V5H6v14zm8-14v14h4V5h-4z"/></svg>"#;
static SVG_REWIND: &[u8] =
    br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M11 18V6l-8.5 6 8.5 6zm.5-6l8.5 6V6l-8.5 6z"/></svg>"#;
static SVG_FAST_FORWARD: &[u8] =
    br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M4 18l8.5-6L4 6v12zm9-12v12l8.5-6L13 6z"/></svg>"#;
static SVG_VOLUME_HIGH: &[u8] =
    br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M3 9v6h4l5 5V4L7 9H3zm13.5 3c0-1.77-1.02-3.29-2.5-4.03v8.05c1.48-.73 2.5-2.25 2.5-4.02zM14 3.23v2.06c2.89.86 5 3.54 5 6.71s-2.11 5.85-5 6.71v2.06c4.01-.91 7-4.49 7-8.77s-2.99-7.86-7-8.77z"/></svg>"#;
static SVG_VOLUME_MUTE: &[u8] =
    br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M16.5 12c0-1.77-1.02-3.29-2.5-4.03v2.21l2.45 2.45c.03-.2.05-.41.05-.63zm2.5 0c0 .94-.2 1.82-.54 2.64l1.51 1.51C20.63 14.91 21 13.5 21 12c0-4.28-2.99-7.86-7-8.77v2.06c2.89.86 5 3.54 5 6.71zM4.27 3L3 4.27l4.05 4.05L7 9H3v6h4l5 5v-6.73l4.25 4.25c-.67.52-1.42.93-2.25 1.18v2.06c1.38-.31 2.63-.95 3.69-1.81L19.73 21 21 19.73l-9-9L4.27 3zM12 4L9.91 6.09 12 8.18V4z"/></svg>"#;

static HANDLE_PLAY: LazyLock<svg::Handle> = LazyLock::new(|| svg::Handle::from_memory(SVG_PLAY));
static HANDLE_PAUSE: LazyLock<svg::Handle> = LazyLock::new(|| svg::Handle::from_memory(SVG_PAUSE));
static HANDLE_REWIND: LazyLock<svg::Handle> =
    LazyLock::new(|| svg::Handle::from_memory(SVG_REWIND));
static HANDLE_FAST_FORWARD: LazyLock<svg::Handle> =
    LazyLock::new(|| svg::Handle::from_memory(SVG_FAST_FORWARD));
static HANDLE_VOLUME_HIGH: LazyLock<svg::Handle> =
    LazyLock::new(|| svg::Handle::from_memory(SVG_VOLUME_HIGH));
static HANDLE_VOLUME_MUTE: LazyLock<svg::Handle> =
    LazyLock::new(|| svg::Handle::from_memory(SVG_VOLUME_MUTE));

const STATUS_TEXT_SIZE: f32 = typography::TITLE_SM;
const TIME_TEXT_SIZE: f32 = typography::BODY;

const PILL_MAX_WIDTH: f32 = 620.0;
const PILL_PADDING: Padding = Padding {
    top: spacing::S,
    right: spacing::M,
    bottom: spacing::S,
    left: spacing::M,
};
const PILL_BOTTOM_MARGIN: f32 = spacing::L;
const PILL_SIDE_MARGIN: f32 = spacing::XL;

const BOTTOM_TRIGGER_ZONE_HEIGHT: f32 = 110.0;

const CONTROLS_SPACING: f32 = spacing::XS;
const ACTION_ROW_SPACING: f32 = spacing::XS;

pub fn view_media<'a>(
    state: &'a MediaState,
    data: &'a [u8],
    video: Option<&'a iced_video_player::Video>,
    _wf_width: u32,
    _wf_height: u32,
) -> Element<'a, Message> {
    let media_display = render_media_display(state, data, video);
    let center_badge = render_center_status_badge(state);
    let metadata_badge = render_metadata_badge(state);
    let subtitles_layer = render_subtitles_overlay(state);
    let controls_layer = render_bottom_controls_layer(state);

    match (center_badge, metadata_badge, subtitles_layer) {
        (None, None, None) => stack([media_display, controls_layer])
            .width(Length::Fill)
            .height(Length::Fill)
            .into(),
        (None, None, Some(sub)) => stack([media_display, sub, controls_layer])
            .width(Length::Fill)
            .height(Length::Fill)
            .into(),
        (center, meta, sub) => {
            let mut layers = Vec::with_capacity(5);
            layers.push(media_display);
            if let Some(m) = meta {
                layers.push(m);
            }
            if let Some(c) = center {
                layers.push(c);
            }
            if let Some(s) = sub {
                layers.push(s);
            }
            layers.push(controls_layer);
            stack(layers)
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        }
    }
}

fn render_metadata_badge<'a>(state: &'a MediaState) -> Option<Element<'a, Message>> {
    let controls_visible = state.show_controls || !state.playing || state.video_ended;
    if !controls_visible || !state.has_video || state.metadata.is_empty() || state.error.is_some() {
        return None;
    }

    let badge = container(
        text(state.metadata.as_str())
            .size(typography::CAPTION)
            .style(|theme: &iced::Theme| {
                let overlay = crate::ui::theme::AppTheme::from(theme).palette().overlay;
                iced::widget::text::Style {
                    color: Some(overlay.floating_text_dim),
                }
            }),
    )
    .style(video_controls_pill)
    .padding(Padding {
        top: spacing::XS,
        right: spacing::S,
        bottom: spacing::XS,
        left: spacing::S,
    });

    Some(
        container(badge)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(Padding {
                top: spacing::M,
                right: spacing::M,
                bottom: 0.0,
                left: spacing::M,
            })
            .align_x(Alignment::Start)
            .align_y(iced::alignment::Vertical::Top)
            .into(),
    )
}

fn render_center_status_badge<'a>(state: &'a MediaState) -> Option<Element<'a, Message>> {
    if !state.has_video || state.playing || state.error.is_some() {
        return None;
    }

    let label = if state.video_ended {
        "Replay"
    } else {
        "Paused"
    };
    let badge = container(
        row![
            svg(HANDLE_PLAY.clone())
                .width(Length::Fixed(typography::TITLE))
                .height(Length::Fixed(typography::TITLE))
                .style(|theme: &iced::Theme, _status| {
                    let overlay = crate::ui::theme::AppTheme::from(theme).palette().overlay;
                    svg::Style {
                        color: Some(overlay.floating_fg),
                    }
                }),
            text(label)
                .size(typography::BODY)
                .style(|theme: &iced::Theme| {
                    let overlay = crate::ui::theme::AppTheme::from(theme).palette().overlay;
                    iced::widget::text::Style {
                        color: Some(overlay.floating_fg),
                    }
                }),
        ]
        .spacing(spacing::XS)
        .align_y(Alignment::Center),
    )
    .style(video_controls_pill)
    .padding(Padding {
        top: spacing::S,
        right: spacing::M,
        bottom: spacing::S,
        left: spacing::M,
    });

    Some(
        container(
            mouse_area(badge).on_press(crate::app::messages::MediaMsg::PlayPauseClicked.into()),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into(),
    )
}

fn render_media_display<'a>(
    state: &'a MediaState,
    data: &'a [u8],
    video: Option<&'a iced_video_player::Video>,
) -> Element<'a, Message> {
    let content: Element<'a, Message> = if let Some(err) = &state.error {
        text(err.as_str())
            .size(STATUS_TEXT_SIZE)
            .style(|theme: &iced::Theme| iced::widget::text::Style {
                color: Some(crate::ui::theme::color::roles::palette(theme).danger),
            })
            .into()
    } else if state.has_video {
        render_video_player(video, state)
    } else if !data.is_empty() {
        render_image_preview(data)
    } else {
        render_placeholder_text(&state.metadata)
    };

    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into()
}

fn render_video_player<'a>(
    video: Option<&'a iced_video_player::Video>,
    _state: &'a MediaState,
) -> Element<'a, Message> {
    let Some(video) = video else {
        return text("Loading video...").size(STATUS_TEXT_SIZE).into();
    };

    mouse_area(
        VideoPlayer::new(video)
            .width(Length::Fill)
            .height(Length::Fill)
            .content_fit(iced::ContentFit::Contain)
            .on_end_of_stream(crate::app::messages::MediaMsg::VideoEndOfStream.into())
            .on_new_frame(crate::app::messages::MediaMsg::VideoNewFrame.into()),
    )
    .on_press(crate::app::messages::MediaMsg::PlayPauseClicked.into())
    .into()
}

fn render_image_preview<'a>(data: &[u8]) -> Element<'a, Message> {
    let image_handle = image::Handle::from_bytes(data.to_vec());
    image(image_handle)
        .width(Length::Fill)
        .height(Length::Fill)
        .content_fit(iced::ContentFit::Contain)
        .into()
}

fn render_placeholder_text<'a>(_metadata: &str) -> Element<'a, Message> {
    text("No preview")
        .size(STATUS_TEXT_SIZE)
        .style(|theme: &iced::Theme| iced::widget::text::Style {
            color: Some(
                crate::ui::theme::AppTheme::from(theme)
                    .palette()
                    .base
                    .text_dim,
            ),
        })
        .into()
}

fn render_subtitles_overlay<'a>(state: &'a MediaState) -> Option<Element<'a, Message>> {
    if !state.subtitles_enabled {
        return None;
    }

    let sub_text = state.current_subtitle_text.as_deref()?;
    if sub_text.is_empty() {
        return None;
    }

    let controls_visible = state.show_controls || !state.playing || state.video_ended;
    // Place subtitle above the floating controls pill when controls are visible
    let bottom_margin = if controls_visible { 116.0 } else { 35.0 };

    let sub_box = container(
        text(sub_text)
            .size(typography::TITLE)
            .align_x(iced::alignment::Horizontal::Center)
            .style(|theme: &iced::Theme| {
                let overlay = crate::ui::theme::AppTheme::from(theme).palette().overlay;
                iced::widget::text::Style {
                    color: Some(overlay.floating_fg),
                }
            }),
    )
    .style(|theme: &iced::Theme| {
        let overlay = crate::ui::theme::AppTheme::from(theme).palette().overlay;
        container::Style {
            background: Some(overlay.floating_bg.into()),
            border: iced::Border {
                radius: radius::MD.into(),
                width: 0.0,
                color: Color::TRANSPARENT,
            },
            shadow: elevation::medium(overlay.floating_shadow),
            snap: false,
            ..Default::default()
        }
    })
    .padding(Padding {
        top: spacing::XS,
        right: spacing::M,
        bottom: spacing::XS,
        left: spacing::M,
    })
    .max_width(720.0);

    Some(
        container(sub_box)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(Padding {
                top: 0.0,
                right: spacing::XL,
                bottom: bottom_margin,
                left: spacing::XL,
            })
            .align_x(Alignment::Center)
            .align_y(iced::alignment::Vertical::Bottom)
            .into(),
    )
}

fn render_bottom_controls_layer<'a>(state: &'a MediaState) -> Element<'a, Message> {
    let controls_visible = state.show_controls || !state.playing || state.video_ended;
    let bottom_content: Element<'a, Message> = if controls_visible {
        render_controls_overlay(state)
    } else {
        Space::new()
            .width(Length::Fill)
            .height(Length::Fixed(BOTTOM_TRIGGER_ZONE_HEIGHT))
            .into()
    };

    let bottom_hover_area = mouse_area(bottom_content)
        .on_enter(crate::app::messages::MediaMsg::MouseEnter.into())
        .on_exit(crate::app::messages::MediaMsg::MouseLeave.into());

    container(bottom_hover_area)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_y(iced::alignment::Vertical::Bottom)
        .into()
}

fn render_controls_overlay<'a>(state: &'a MediaState) -> Element<'a, Message> {
    let play_pause_handle = if state.playing {
        HANDLE_PAUSE.clone()
    } else {
        HANDLE_PLAY.clone()
    };

    let seek_bar = slider(0.0..=1.0, state.progress, |val| {
        crate::app::messages::MediaMsg::SeekClicked(val).into()
    })
    .step(SEEK_STEP)
    .style(video_slider)
    .width(Length::Fill);

    let rewind_icon = svg(HANDLE_REWIND.clone())
        .width(Length::Fixed(typography::BODY_LG))
        .height(Length::Fixed(typography::BODY_LG))
        .style(|theme: &iced::Theme, _status| {
            let overlay = crate::ui::theme::AppTheme::from(theme).palette().overlay;
            svg::Style {
                color: Some(overlay.floating_fg),
            }
        });

    let play_pause_icon = svg(play_pause_handle)
        .width(Length::Fixed(typography::TITLE))
        .height(Length::Fixed(typography::TITLE))
        .style(|theme: &iced::Theme, _status| {
            let overlay = crate::ui::theme::AppTheme::from(theme).palette().overlay;
            svg::Style {
                color: Some(overlay.floating_fg),
            }
        });

    let fast_forward_icon = svg(HANDLE_FAST_FORWARD.clone())
        .width(Length::Fixed(typography::BODY_LG))
        .height(Length::Fixed(typography::BODY_LG))
        .style(|theme: &iced::Theme, _status| {
            let overlay = crate::ui::theme::AppTheme::from(theme).palette().overlay;
            svg::Style {
                color: Some(overlay.floating_fg),
            }
        });

    let rewind_btn = iced::widget::tooltip(
        button(rewind_icon)
            .on_press(
                crate::app::messages::MediaMsg::SeekRelativeClicked(-SEEK_SKIP_SECONDS).into(),
            )
            .style(video_pill_button)
            .padding([spacing::XS as u16, spacing::S as u16]),
        text("Rewind 10s (J)").size(typography::CAPTION),
        iced::widget::tooltip::Position::Top,
    )
    .style(crate::ui::theme::default_tooltip);

    let play_tooltip = if state.video_ended {
        "Replay (Space / K)"
    } else if state.playing {
        "Pause (Space / K)"
    } else {
        "Play (Space / K)"
    };
    let play_pause_btn = iced::widget::tooltip(
        button(play_pause_icon)
            .on_press(crate::app::messages::MediaMsg::PlayPauseClicked.into())
            .style(video_pill_button)
            .padding([spacing::XS as u16, spacing::M as u16]),
        text(play_tooltip).size(typography::CAPTION),
        iced::widget::tooltip::Position::Top,
    )
    .style(crate::ui::theme::default_tooltip);

    let fast_forward_btn = iced::widget::tooltip(
        button(fast_forward_icon)
            .on_press(crate::app::messages::MediaMsg::SeekRelativeClicked(SEEK_SKIP_SECONDS).into())
            .style(video_pill_button)
            .padding([spacing::XS as u16, spacing::S as u16]),
        text("Forward 10s (L)").size(typography::CAPTION),
        iced::widget::tooltip::Position::Top,
    )
    .style(crate::ui::theme::default_tooltip);

    let vol_handle = if state.muted || state.volume == 0.0 {
        HANDLE_VOLUME_MUTE.clone()
    } else {
        HANDLE_VOLUME_HIGH.clone()
    };
    let vol_icon = svg(vol_handle)
        .width(Length::Fixed(typography::BODY_LG))
        .height(Length::Fixed(typography::BODY_LG))
        .style(|theme: &iced::Theme, _status| {
            let overlay = crate::ui::theme::AppTheme::from(theme).palette().overlay;
            svg::Style {
                color: Some(overlay.floating_fg),
            }
        });
    let mute_tooltip = if state.muted {
        "Unmute (M)"
    } else {
        "Mute (M)"
    };
    let mute_btn = iced::widget::tooltip(
        button(vol_icon)
            .on_press(crate::app::messages::MediaMsg::ToggleMuteClicked.into())
            .style(video_pill_button)
            .padding([spacing::XS as u16, spacing::S as u16]),
        text(mute_tooltip).size(typography::CAPTION),
        iced::widget::tooltip::Position::Top,
    )
    .style(crate::ui::theme::default_tooltip);

    let vol_val = if state.muted { 0.0 } else { state.volume };
    let volume_slider = slider(0.0..=1.0, vol_val, |val| {
        crate::app::messages::MediaMsg::VolumeChanged(val).into()
    })
    .step(VOLUME_STEP)
    .width(Length::Fixed(60.0))
    .style(video_slider);

    let vol_pct = if state.muted || state.volume == 0.0 {
        0u8
    } else {
        (state.volume * 100.0).round().clamp(0.0, 100.0) as u8
    };
    let vol_pct_text =
        text(format!("{vol_pct}%"))
            .size(typography::CAPTION)
            .style(|theme: &iced::Theme| {
                let overlay = crate::ui::theme::AppTheme::from(theme).palette().overlay;
                iced::widget::text::Style {
                    color: Some(overlay.floating_text_dim),
                }
            });

    let time_label = if state.time.is_empty() {
        "0:00 / 0:00"
    } else {
        state.time.as_str()
    };

    let mut action_items: Vec<Element<'a, Message>> = Vec::with_capacity(10);
    action_items.push(rewind_btn.into());
    action_items.push(play_pause_btn.into());
    action_items.push(fast_forward_btn.into());
    action_items.push(mute_btn.into());
    action_items.push(volume_slider.into());
    action_items.push(vol_pct_text.into());
    action_items.push(Space::new().width(Length::Fill).into());

    // Subtitle button if tracks exist
    if !state.subtitle_tracks.is_empty() {
        let is_on = state.subtitles_enabled;
        let label = if let (true, Some(idx)) = (is_on, state.active_subtitle_track) {
            if let Some(track) = state.subtitle_tracks.get(idx) {
                let track_label = &track.label;
                format!("CC • {track_label}")
            } else {
                "CC".to_string()
            }
        } else {
            "CC".to_string()
        };

        let cc_btn = button(text(label).size(typography::CAPTION).style(
            move |theme: &iced::Theme| {
                let overlay = crate::ui::theme::AppTheme::from(theme).palette().overlay;
                let cc_color = if is_on {
                    overlay.floating_fg
                } else {
                    overlay.floating_text_muted
                };
                iced::widget::text::Style {
                    color: Some(cc_color),
                }
            },
        ))
        .on_press(crate::app::messages::MediaMsg::CycleSubtitleTrack.into())
        .style(video_pill_button)
        .padding([3, 7]);

        action_items.push(
            iced::widget::tooltip(
                cc_btn,
                text("Cycle subtitle track (C)").size(typography::CAPTION),
                iced::widget::tooltip::Position::Top,
            )
            .style(crate::ui::theme::default_tooltip)
            .into(),
        );
    }

    action_items.push(
        text(time_label)
            .size(TIME_TEXT_SIZE)
            .style(|theme: &iced::Theme| {
                let overlay = crate::ui::theme::AppTheme::from(theme).palette().overlay;
                iced::widget::text::Style {
                    color: Some(overlay.floating_text_dim),
                }
            })
            .into(),
    );

    let action_row = row(action_items)
        .spacing(ACTION_ROW_SPACING)
        .align_y(Alignment::Center);

    let pill = container(column![seek_bar, action_row].spacing(CONTROLS_SPACING))
        .style(video_controls_pill)
        .padding(PILL_PADDING)
        .max_width(PILL_MAX_WIDTH)
        .width(Length::Fill);

    container(pill)
        .width(Length::Fill)
        .height(Length::Fixed(BOTTOM_TRIGGER_ZONE_HEIGHT))
        .align_x(Alignment::Center)
        .align_y(iced::alignment::Vertical::Bottom)
        .padding(Padding {
            top: 0.0,
            right: PILL_SIDE_MARGIN,
            bottom: PILL_BOTTOM_MARGIN,
            left: PILL_SIDE_MARGIN,
        })
        .into()
}
