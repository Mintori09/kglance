use crate::app::KglanceApp;
use crate::app::messages::Message;
use crate::features::video::subtitles::{SubtitleTrack, find_active_subtitle};
use iced::Task;

pub fn handle_play_pause(app: &mut KglanceApp) -> Task<Message> {
    if let Some(video) = &mut app.video {
        // If video ended, seek to start before playing again.
        if app.state.media.video_ended {
            app.state.media.video_ended = false;
            let dur = video.duration().as_secs_f64();
            app.state.media.sync_time_display(0.0, dur);
            let _ = video.seek(std::time::Duration::ZERO, true);
        }
        crate::features::video::handler::toggle_play_pause(video);
        app.state.media.playing = !video.paused();
    }
    Task::none()
}

pub fn handle_seek(app: &mut KglanceApp, pct: f32) -> Task<Message> {
    if let Some(video) = &mut app.video {
        let ratio = (pct as f64).clamp(0.0, 1.0);
        let dur = video.duration().as_secs_f64();
        let target = ratio * dur;
        crate::features::video::handler::seek_to_ratio(video, ratio);
        app.state.media.video_ended = false;
        app.state.media.sync_time_display(target, dur);
        sync_active_subtitle(&mut app.state.media, target);
    }
    Task::none()
}

pub fn handle_seek_relative(app: &mut KglanceApp, secs: f32) -> Task<Message> {
    if let Some(video) = &mut app.video {
        let cur = video.position().as_secs_f64();
        let dur = video.duration().as_secs_f64();
        let target = (cur + secs as f64).clamp(0.0, dur);
        crate::features::video::handler::seek_relative(video, secs as f64);
        app.state.media.video_ended = false;
        app.state.media.sync_time_display(target, dur);
        sync_active_subtitle(&mut app.state.media, target);
    }
    Task::none()
}

pub fn handle_volume_change(app: &mut KglanceApp, vol: f32) -> Task<Message> {
    let clamped = vol.clamp(0.0, 1.0);
    app.state.media.volume = clamped;
    app.state.media.muted = clamped == 0.0;
    if clamped > 0.0 {
        app.state.media.volume_before_mute = clamped;
    }
    if let Some(video) = &mut app.video {
        crate::features::video::handler::set_volume(video, clamped as f64);
    }
    Task::none()
}

pub fn handle_toggle_mute(app: &mut KglanceApp) -> Task<Message> {
    if app.state.media.muted {
        let restored = if app.state.media.volume_before_mute > 0.0 {
            app.state.media.volume_before_mute
        } else {
            1.0
        };
        app.state.media.volume = restored;
        app.state.media.muted = false;
        if let Some(video) = &mut app.video {
            crate::features::video::handler::set_volume(video, restored as f64);
        }
    } else {
        app.state.media.volume_before_mute = app.state.media.volume;
        app.state.media.volume = 0.0;
        app.state.media.muted = true;
        if let Some(video) = &mut app.video {
            crate::features::video::handler::set_volume(video, 0.0);
        }
    }
    Task::none()
}

pub fn handle_video_new_frame(app: &mut KglanceApp) -> Task<Message> {
    if let Some(video) = &app.video {
        let position = video.position().as_secs_f64();
        let duration = video.duration().as_secs_f64();
        app.state.media.playing = !video.paused();
        app.state.media.sync_time_display(position, duration);
        sync_active_subtitle(&mut app.state.media, position);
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

pub fn handle_video_end_of_stream(app: &mut KglanceApp) -> Task<Message> {
    app.state.media.playing = false;
    app.state.media.video_ended = true;
    app.state.media.current_subtitle_text = None;
    Task::none()
}

pub fn handle_media_mouse_enter(app: &mut KglanceApp) -> Task<Message> {
    app.state.media.show_controls = true;
    Task::none()
}

pub fn handle_media_mouse_leave(app: &mut KglanceApp) -> Task<Message> {
    app.state.media.show_controls = false;
    Task::none()
}

pub fn handle_subtitles_loaded(app: &mut KglanceApp, tracks: Vec<SubtitleTrack>) -> Task<Message> {
    if !app.state.media.has_video {
        return Task::none();
    }
    if !tracks.is_empty() {
        let pos = app.state.media.position_secs;
        app.state.media.subtitle_tracks = tracks;
        app.state.media.active_subtitle_track = Some(0);
        app.state.media.subtitles_enabled = true;
        sync_active_subtitle(&mut app.state.media, pos);
    } else {
        app.state.media.subtitle_tracks.clear();
        app.state.media.active_subtitle_track = None;
        app.state.media.subtitles_enabled = false;
        app.state.media.current_subtitle_text = None;
    }
    Task::none()
}

pub fn handle_toggle_subtitles(app: &mut KglanceApp) -> Task<Message> {
    if !app.state.media.subtitle_tracks.is_empty() {
        let pos = app.state.media.position_secs;
        app.state.media.subtitles_enabled = !app.state.media.subtitles_enabled;
        sync_active_subtitle(&mut app.state.media, pos);
    }
    Task::none()
}

pub fn handle_cycle_subtitle_track(app: &mut KglanceApp) -> Task<Message> {
    let count = app.state.media.subtitle_tracks.len();
    if count > 0 {
        let pos = app.state.media.position_secs;
        if let Some(current) = app.state.media.active_subtitle_track {
            if current + 1 < count {
                app.state.media.active_subtitle_track = Some(current + 1);
                app.state.media.subtitles_enabled = true;
            } else {
                app.state.media.active_subtitle_track = Some(0);
                app.state.media.subtitles_enabled = false;
            }
        } else {
            app.state.media.active_subtitle_track = Some(0);
            app.state.media.subtitles_enabled = true;
        }
        sync_active_subtitle(&mut app.state.media, pos);
    }
    Task::none()
}
