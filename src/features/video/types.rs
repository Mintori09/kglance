use crate::features::video::subtitles::SubtitleTrack;

#[derive(Debug, Clone)]
pub struct MediaState {
    pub playing: bool,
    pub volume: f32,
    pub muted: bool,
    pub volume_before_mute: f32,
    pub time: String,
    pub progress: f32,
    pub metadata: String,
    pub has_video: bool,
    pub show_controls: bool,
    pub position_secs: f64,
    pub duration_secs: f64,
    /// True when playback reached the end of stream; cleared on next play press.
    pub video_ended: bool,
    /// Set when video/audio loading fails; cleared on new file load.
    pub error: Option<String>,
    /// Subtitles enabled flag
    pub subtitles_enabled: bool,
    /// Discovered or extracted subtitle tracks
    pub subtitle_tracks: Vec<SubtitleTrack>,
    /// Index of currently active subtitle track
    pub active_subtitle_track: Option<usize>,
    /// Text of subtitle active at current position
    pub current_subtitle_text: Option<String>,
    /// Cached `(position_secs as u64, duration_secs as u64)` for zero-alloc time formatting
    pub last_time_secs: Option<(u64, u64)>,
}

impl Default for MediaState {
    fn default() -> Self {
        Self {
            playing: false,
            volume: 1.0,
            muted: false,
            volume_before_mute: 1.0,
            time: String::new(),
            progress: 0.0,
            metadata: String::new(),
            has_video: false,
            show_controls: false,
            position_secs: 0.0,
            duration_secs: 0.0,
            video_ended: false,
            error: None,
            subtitles_enabled: false,
            subtitle_tracks: Vec::new(),
            active_subtitle_track: None,
            current_subtitle_text: None,
            last_time_secs: None,
        }
    }
}

impl MediaState {
    /// Sync position/duration/progress and update the formatted `time` label
    /// only when the integer-second pair changes, reusing `self.time`'s buffer.
    pub fn sync_time_display(&mut self, position: f64, duration: f64) {
        let dur = if duration.is_finite() && duration > 0.0 {
            duration
        } else {
            0.0
        };
        let pos = if position.is_finite() && position > 0.0 {
            if dur > 0.0 {
                position.min(dur)
            } else {
                position
            }
        } else {
            0.0
        };

        self.position_secs = pos;
        self.duration_secs = dur;
        self.progress = if dur > 0.0 {
            (pos / dur).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };

        let key = (pos as u64, dur as u64);
        if self.last_time_secs != Some(key) {
            self.last_time_secs = Some(key);
            self.time.clear();
            write_duration(&mut self.time, key.0);
            self.time.push_str(" / ");
            write_duration(&mut self.time, key.1);
        }
    }
}

fn write_duration(buf: &mut String, total: u64) {
    use std::fmt::Write;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        let _ = write!(buf, "{h}:{m:02}:{s:02}");
    } else {
        let _ = write!(buf, "{m}:{s:02}");
    }
}
