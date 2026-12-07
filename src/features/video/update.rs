use crate::core::KglanceState;

pub trait VideoHost {
    fn state(&self) -> &KglanceState;
    fn state_mut(&mut self) -> &mut KglanceState;
    fn video(&self) -> Option<&iced_video_player::Video>;
    fn split_state_and_video(
        &mut self,
    ) -> (&mut KglanceState, Option<&mut iced_video_player::Video>);
}
use crate::app::messages::Message;
use crate::features::video::subtitles::{SubtitleTrack, find_active_subtitle};
use iced::Task;

pub fn handle_play_pause(host: &mut impl VideoHost) -> Task<Message> {
    let (state, video) = host.split_state_and_video();
    if let Some(video) = video {
        // If video ended, seek to start before playing again.
        if state.media.video_ended {
            state.media.video_ended = false;
            let dur = video.duration().as_secs_f64();
            state.media.sync_time_display(0.0, dur);
            let _ = video.seek(std::time::Duration::ZERO, true);
        }
        crate::features::video::handler::toggle_play_pause(video);
        state.media.playing = !video.paused();
    }
    Task::none()
}

pub fn handle_seek(host: &mut impl VideoHost, pct: f32) -> Task<Message> {
    if let Some(video) = host.split_state_and_video().1 {
        let ratio = (pct as f64).clamp(0.0, 1.0);
        let dur = video.duration().as_secs_f64();
        let target = ratio * dur;
        crate::features::video::handler::seek_to_ratio(video, ratio);
        host.state_mut().media.video_ended = false;
        host.state_mut().media.sync_time_display(target, dur);
        sync_active_subtitle(&mut host.state_mut().media, target);
    }
    Task::none()
}

pub fn handle_seek_relative(host: &mut impl VideoHost, secs: f32) -> Task<Message> {
    if let Some(video) = host.split_state_and_video().1 {
        let cur = video.position().as_secs_f64();
        let dur = video.duration().as_secs_f64();
        let target = (cur + secs as f64).clamp(0.0, dur);
        crate::features::video::handler::seek_relative(video, secs as f64);
        host.state_mut().media.video_ended = false;
        host.state_mut().media.sync_time_display(target, dur);
        sync_active_subtitle(&mut host.state_mut().media, target);
    }
    Task::none()
}

pub fn handle_volume_change(host: &mut impl VideoHost, vol: f32) -> Task<Message> {
    let clamped = vol.clamp(0.0, 1.0);
    host.state_mut().media.volume = clamped;
    host.state_mut().media.muted = clamped == 0.0;
    if clamped > 0.0 {
        host.state_mut().media.volume_before_mute = clamped;
    }
    if let Some(video) = host.split_state_and_video().1 {
        crate::features::video::handler::set_volume(video, clamped as f64);
    }
    Task::none()
}

pub fn handle_toggle_mute(host: &mut impl VideoHost) -> Task<Message> {
    if host.state_mut().media.muted {
        let restored = if host.state_mut().media.volume_before_mute > 0.0 {
            host.state_mut().media.volume_before_mute
        } else {
            1.0
        };
        host.state_mut().media.volume = restored;
        host.state_mut().media.muted = false;
        if let Some(video) = host.split_state_and_video().1 {
            crate::features::video::handler::set_volume(video, restored as f64);
        }
    } else {
        host.state_mut().media.volume_before_mute = host.state_mut().media.volume;
        host.state_mut().media.volume = 0.0;
        host.state_mut().media.muted = true;
        if let Some(video) = host.split_state_and_video().1 {
            crate::features::video::handler::set_volume(video, 0.0);
        }
    }
    Task::none()
}

pub fn handle_video_new_frame(host: &mut impl VideoHost) -> Task<Message> {
    if let Some(video) = host.video() {
        let position = video.position().as_secs_f64();
        let duration = video.duration().as_secs_f64();
        host.state_mut().media.playing = !video.paused();
        host.state_mut().media.sync_time_display(position, duration);
        sync_active_subtitle(&mut host.state_mut().media, position);
    }
    Task::none()
}

fn sync_active_subtitle(media: &mut crate::core::MediaState, position: f64) {
    // Update active subtitle text only when changed to avoid allocating String on every frame
    let new_sub = if media.subtitles_enabled {
        media
            .active_subtitle_track
            .and_then(|idx| media.subtitle_tracks.get(idx))
            .and_then(|track| find_active_subtitle(&track.entries, position))
    } else {
        None
    };

    match (new_sub, &media.current_subtitle_text) {
        (Some(text), Some(curr)) if text == curr.as_str() => {}
        (Some(text), _) => {
            media.current_subtitle_text = Some(text.to_string());
        }
        (None, None) => {}
        (None, Some(_)) => {
            media.current_subtitle_text = None;
        }
    }
}

pub fn handle_video_end_of_stream(host: &mut impl VideoHost) -> Task<Message> {
    host.state_mut().media.playing = false;
    host.state_mut().media.video_ended = true;
    host.state_mut().media.current_subtitle_text = None;
    Task::none()
}

pub fn handle_media_mouse_enter(host: &mut impl VideoHost) -> Task<Message> {
    host.state_mut().media.show_controls = true;
    Task::none()
}

pub fn handle_media_mouse_leave(host: &mut impl VideoHost) -> Task<Message> {
    host.state_mut().media.show_controls = false;
    Task::none()
}

pub fn handle_subtitles_loaded(
    host: &mut impl VideoHost,
    tracks: Vec<SubtitleTrack>,
) -> Task<Message> {
    if !host.state_mut().media.has_video {
        return Task::none();
    }
    if !tracks.is_empty() {
        let pos = host.state_mut().media.position_secs;
        host.state_mut().media.subtitle_tracks = tracks;
        host.state_mut().media.active_subtitle_track = Some(0);
        host.state_mut().media.subtitles_enabled = true;
        sync_active_subtitle(&mut host.state_mut().media, pos);
    } else {
        host.state_mut().media.subtitle_tracks.clear();
        host.state_mut().media.active_subtitle_track = None;
        host.state_mut().media.subtitles_enabled = false;
        host.state_mut().media.current_subtitle_text = None;
    }
    Task::none()
}

pub fn handle_toggle_subtitles(host: &mut impl VideoHost) -> Task<Message> {
    if !host.state_mut().media.subtitle_tracks.is_empty() {
        let pos = host.state_mut().media.position_secs;
        host.state_mut().media.subtitles_enabled = !host.state_mut().media.subtitles_enabled;
        sync_active_subtitle(&mut host.state_mut().media, pos);
    }
    Task::none()
}

pub fn handle_cycle_subtitle_track(host: &mut impl VideoHost) -> Task<Message> {
    let count = host.state_mut().media.subtitle_tracks.len();
    if count > 0 {
        let pos = host.state_mut().media.position_secs;
        if let Some(current) = host.state_mut().media.active_subtitle_track {
            if current + 1 < count {
                host.state_mut().media.active_subtitle_track = Some(current + 1);
                host.state_mut().media.subtitles_enabled = true;
            } else {
                host.state_mut().media.active_subtitle_track = Some(0);
                host.state_mut().media.subtitles_enabled = false;
            }
        } else {
            host.state_mut().media.active_subtitle_track = Some(0);
            host.state_mut().media.subtitles_enabled = true;
        }
        sync_active_subtitle(&mut host.state_mut().media, pos);
    }
    Task::none()
}
