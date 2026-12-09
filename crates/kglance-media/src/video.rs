use iced_video_player::Video;
use std::time::Duration;

pub fn load_video(source: &str) -> Result<Video, String> {
    let url = crate::source_to_url(source)?;
    Video::new(&url).map_err(|e| format!("iced_video_player failed to load video: {e:?}"))
}

pub fn toggle_play_pause(video: &mut Video) {
    video.set_paused(!video.paused());
}

pub fn set_volume(video: &mut Video, volume: f64) {
    if volume.is_finite() {
        video.set_volume(volume.clamp(0.0, 1.5));
    }
}

pub fn set_muted(video: &mut Video, muted: bool) {
    video.set_muted(muted);
}

pub fn seek_to_ratio(video: &mut Video, ratio: f64) {
    if let Some(target) = compute_ratio_target(ratio, video.duration().as_secs_f64()) {
        let _ = video.seek(target, true);
    }
}

pub fn seek_relative(video: &mut Video, secs: f64) {
    if let Some(target) = compute_relative_target(
        video.position().as_secs_f64(),
        secs,
        video.duration().as_secs_f64(),
    ) {
        let _ = video.seek(target, true);
    }
}

fn compute_ratio_target(ratio: f64, dur: f64) -> Option<Duration> {
    if !ratio.is_finite() || !dur.is_finite() || dur <= 0.0 {
        return None;
    }
    Duration::try_from_secs_f64((ratio * dur).clamp(0.0, dur)).ok()
}

fn compute_relative_target(cur: f64, secs: f64, dur: f64) -> Option<Duration> {
    if !cur.is_finite() || !secs.is_finite() || !dur.is_finite() || dur < 0.0 {
        return None;
    }
    let target = if dur > 0.0 {
        (cur + secs).clamp(0.0, dur)
    } else {
        (cur + secs).max(0.0)
    };
    Duration::try_from_secs_f64(target).ok()
}

#[cfg(test)]
mod tests {
    use super::{compute_ratio_target, compute_relative_target};
    use std::time::Duration;

    #[test]
    fn ratio_target_handles_non_finite_and_zero_duration() {
        assert_eq!(compute_ratio_target(f64::NAN, 10.0), None);
        assert_eq!(compute_ratio_target(f64::INFINITY, 0.0), None);
        assert_eq!(compute_ratio_target(f64::NEG_INFINITY, 10.0), None);
        assert_eq!(compute_ratio_target(0.5, f64::NAN), None);
        assert_eq!(compute_ratio_target(0.5, 0.0), None);
        assert_eq!(compute_ratio_target(0.5, -5.0), None);
    }

    #[test]
    fn ratio_target_clamps_to_duration() {
        assert_eq!(compute_ratio_target(-0.2, 10.0), Some(Duration::ZERO));
        assert_eq!(
            compute_ratio_target(0.5, 10.0),
            Some(Duration::from_secs(5))
        );
        assert_eq!(
            compute_ratio_target(1.5, 10.0),
            Some(Duration::from_secs(10))
        );
    }

    #[test]
    fn relative_target_handles_non_finite_and_clamps() {
        assert_eq!(compute_relative_target(5.0, f64::NAN, 10.0), None);
        assert_eq!(compute_relative_target(f64::NAN, 2.0, 10.0), None);
        assert_eq!(compute_relative_target(5.0, 2.0, f64::INFINITY), None);
        assert_eq!(
            compute_relative_target(2.0, -5.0, 10.0),
            Some(Duration::ZERO)
        );
        assert_eq!(
            compute_relative_target(8.0, 5.0, 10.0),
            Some(Duration::from_secs(10))
        );
        assert_eq!(
            compute_relative_target(2.0, 3.0, 0.0),
            Some(Duration::from_secs(5))
        );
    }
}
