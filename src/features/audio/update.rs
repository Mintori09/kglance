use crate::app::messages::Message;
use crate::core::KglanceState;
use crate::features::audio::AudioPlayer;
use iced::Task;

pub trait AudioHost {
    fn state(&self) -> &KglanceState;
    fn state_mut(&mut self) -> &mut KglanceState;
    fn audio(&self) -> Option<&AudioPlayer>;
    fn split_state_and_audio(&mut self) -> (&mut KglanceState, Option<&mut AudioPlayer>);
}

pub fn handle_play_pause(host: &mut impl AudioHost) -> Task<Message> {
    let (state, audio) = host.split_state_and_audio();
    if let Some(audio) = audio {
        match audio.toggle_play_pause() {
            Ok(playing) => {
                state.audio.playing = playing;
            }
            Err(e) => {
                crate::log_error!("Failed to toggle audio playback: {e}");
                state.audio.error = Some(e);
            }
        }
    }
    Task::none()
}

pub fn handle_seek(host: &mut impl AudioHost, pct: f32) -> Task<Message> {
    let (state, audio) = host.split_state_and_audio();
    let clamped = pct.clamp(0.0, 1.0);
    let total_dur = state.audio.duration_secs;
    let pos = clamped as f64 * total_dur;
    state.audio.progress = clamped;
    state.audio.position_secs = pos;
    if total_dur > 0.0 {
        state.audio.time = format_time_label(pos, total_dur);
    }
    if let Some(audio) = audio {
        audio.seek_to_secs(pos);
    }
    Task::none()
}

pub fn handle_seek_relative(host: &mut impl AudioHost, secs: f32) -> Task<Message> {
    let (state, audio) = host.split_state_and_audio();
    let total_dur = state.audio.duration_secs;
    let cur_pos = state.audio.position_secs;
    let new_pos = if total_dur > 0.0 {
        (cur_pos + secs as f64).clamp(0.0, total_dur)
    } else {
        (cur_pos + secs as f64).max(0.0)
    };
    state.audio.position_secs = new_pos;
    if total_dur > 0.0 {
        state.audio.progress = (new_pos / total_dur).clamp(0.0, 1.0) as f32;
        state.audio.time = format_time_label(new_pos, total_dur);
    }
    if let Some(audio) = audio {
        audio.seek_to_secs(new_pos);
    }
    Task::none()
}

pub fn handle_volume_change(host: &mut impl AudioHost, vol: f32) -> Task<Message> {
    let clamped = vol.clamp(0.0, 1.0);
    let state = host.state_mut();
    state.audio.volume = clamped;
    state.audio.muted = clamped == 0.0;
    if clamped > 0.0 {
        state.audio.volume_before_mute = clamped;
    }
    if let Some(audio) = host.audio() {
        audio.set_volume(clamped as f64);
    }
    Task::none()
}

pub fn handle_toggle_mute(host: &mut impl AudioHost) -> Task<Message> {
    if host.state().audio.muted {
        let restored = if host.state().audio.volume_before_mute > 0.0 {
            host.state().audio.volume_before_mute
        } else {
            1.0
        };
        let state = host.state_mut();
        state.audio.volume = restored;
        state.audio.muted = false;
        if let Some(audio) = host.audio() {
            audio.set_volume(restored as f64);
        }
    } else {
        let state = host.state_mut();
        state.audio.volume_before_mute = state.audio.volume;
        state.audio.volume = 0.0;
        state.audio.muted = true;
        if let Some(audio) = host.audio() {
            audio.set_volume(0.0);
        }
    }
    Task::none()
}

pub fn handle_tick(host: &mut impl AudioHost) -> Task<Message> {
    let (state, audio) = host.split_state_and_audio();
    if let Some(audio) = audio {
        if audio.poll_eos() {
            state.audio.playing = false;
            state.audio.progress = 1.0;
            let total_dur = state.audio.duration_secs;
            state.audio.position_secs = total_dur;
            state.audio.time = format_time_label(total_dur, total_dur);
            return Task::none();
        }

        state.audio.playing = audio.is_playing();
        if let Some(position) = audio.query_position_secs() {
            let duration = audio.duration_secs();
            state.audio.position_secs = position;
            let total_dur = if duration > 0.0 {
                duration
            } else {
                state.audio.duration_secs
            };
            if total_dur > 0.0 {
                state.audio.duration_secs = total_dur;
                state.audio.progress = (position / total_dur).clamp(0.0, 1.0) as f32;
                state.audio.time = format_time_label(position, total_dur);
            }
        }
    }
    Task::none()
}

pub fn handle_end_of_stream(host: &mut impl AudioHost) -> Task<Message> {
    host.state_mut().audio.playing = false;
    Task::none()
}

pub(crate) fn format_time_label(pos: f64, dur: f64) -> String {
    let pos_str = format_seconds(pos);
    let dur_str = format_seconds(dur);
    format!("{pos_str} / {dur_str}")
}

pub(crate) fn format_seconds(secs: f64) -> String {
    let total_secs = secs.max(0.0) as u64;
    let hours = total_secs / 3600;
    let mins = (total_secs % 3600) / 60;
    let rem_secs = total_secs % 60;
    if hours > 0 {
        format!("{hours}:{mins:02}:{rem_secs:02}")
    } else {
        format!("{mins}:{rem_secs:02}")
    }
}
