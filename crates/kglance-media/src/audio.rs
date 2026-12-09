use gst::prelude::*;

pub struct AudioPlayer {
    pipeline: gst::Element,
    duration_secs: f64,
    is_paused: bool,
}

impl AudioPlayer {
    pub fn new(source: &str, duration_secs: f64) -> Result<Self, String> {
        gst::init().map_err(|e| format!("Failed to initialize GStreamer: {e}"))?;
        let url = crate::source_to_url(source)?;

        let pipeline = gst::ElementFactory::make("playbin")
            .build()
            .map_err(|e| format!("Failed to create playbin element: {e}"))?;

        pipeline.set_property("uri", url.as_str());

        let res = pipeline.set_state(gst::State::Playing);
        if res.is_err() {
            let _ = pipeline.set_state(gst::State::Null);
            return Err("Failed to start audio playback".to_string());
        }

        Ok(Self {
            pipeline,
            duration_secs,
            is_paused: false,
        })
    }

    pub fn toggle_play_pause(&mut self) -> Result<bool, String> {
        if self.is_playing() {
            self.pause()?;
            Ok(false)
        } else {
            self.play()?;
            Ok(true)
        }
    }

    pub fn play(&mut self) -> Result<(), String> {
        let pos = self.position_secs();
        let dur = self.duration_secs();
        if dur > 0.0 && pos >= dur - 0.2 {
            self.seek_to_secs(0.0);
        }
        self.pipeline
            .set_state(gst::State::Playing)
            .map_err(|e| format!("Failed to play: {e:?}"))?;
        self.is_paused = false;
        Ok(())
    }

    pub fn pause(&mut self) -> Result<(), String> {
        self.pipeline
            .set_state(gst::State::Paused)
            .map_err(|e| format!("Failed to pause: {e:?}"))?;
        self.is_paused = true;
        Ok(())
    }

    pub fn is_playing(&self) -> bool {
        !self.is_paused
    }

    pub fn query_position_secs(&self) -> Option<f64> {
        self.pipeline
            .query_position::<gst::ClockTime>()
            .map(|t| t.nseconds() as f64 / 1_000_000_000.0)
    }

    pub fn position_secs(&self) -> f64 {
        self.query_position_secs().unwrap_or(0.0)
    }

    pub fn duration_secs(&self) -> f64 {
        let gst_dur = self
            .pipeline
            .query_duration::<gst::ClockTime>()
            .map(|t| t.nseconds() as f64 / 1_000_000_000.0)
            .unwrap_or(0.0);
        if gst_dur > 0.0 {
            gst_dur
        } else {
            self.duration_secs
        }
    }

    pub fn seek_to_ratio(&self, ratio: f64) {
        if let Some(target) = compute_ratio_target_secs(ratio, self.duration_secs()) {
            self.seek_to_secs(target);
        }
    }

    pub fn seek_relative(&self, delta_secs: f64) {
        if let Some(target) =
            compute_relative_target_secs(self.position_secs(), delta_secs, self.duration_secs())
        {
            self.seek_to_secs(target);
        }
    }

    pub fn seek_to_secs(&self, secs: f64) {
        let Some(clock_time) = secs_to_clock_time(secs, self.duration_secs()) else {
            return;
        };
        let res = self
            .pipeline
            .seek_simple(gst::SeekFlags::FLUSH | gst::SeekFlags::KEY_UNIT, clock_time);
        if res.is_err() {
            let _ = self
                .pipeline
                .seek_simple(gst::SeekFlags::FLUSH | gst::SeekFlags::ACCURATE, clock_time);
        }
        if !self.is_paused {
            let _ = self.pipeline.set_state(gst::State::Playing);
        }
    }

    pub fn set_volume(&self, vol: f64) {
        if let Some(clamped) = clamp_volume(vol) {
            self.pipeline.set_property("volume", clamped);
        }
    }

    pub fn volume(&self) -> f64 {
        self.pipeline.property::<f64>("volume")
    }

    pub fn poll_eos(&mut self) -> bool {
        if let Some(bus) = self.pipeline.bus() {
            while let Some(msg) = bus.pop() {
                match msg.view() {
                    gst::MessageView::Eos(..) => {
                        let _ = self.pipeline.set_state(gst::State::Paused);
                        self.is_paused = true;
                        return true;
                    }
                    gst::MessageView::Error(err) => {
                        eprintln!("GStreamer audio error: {} ({:?})", err.error(), err.debug());
                        let _ = self.pipeline.set_state(gst::State::Null);
                        self.is_paused = true;
                    }
                    gst::MessageView::Buffering(b) if !self.is_paused => {
                        let target_state = if b.percent() < 100 {
                            gst::State::Paused
                        } else {
                            gst::State::Playing
                        };
                        let _ = self.pipeline.set_state(target_state);
                    }
                    _ => {}
                }
            }
        }
        false
    }
}

fn compute_ratio_target_secs(ratio: f64, dur: f64) -> Option<f64> {
    if !ratio.is_finite() || !dur.is_finite() || dur <= 0.0 {
        return None;
    }
    Some((ratio * dur).clamp(0.0, dur))
}

fn compute_relative_target_secs(cur: f64, delta_secs: f64, dur: f64) -> Option<f64> {
    if !cur.is_finite() || !delta_secs.is_finite() {
        return None;
    }
    let raw = cur + delta_secs;
    if dur.is_finite() && dur > 0.0 {
        Some(raw.clamp(0.0, dur))
    } else {
        Some(raw.max(0.0))
    }
}

fn secs_to_clock_time(secs: f64, dur: f64) -> Option<gst::ClockTime> {
    if !secs.is_finite() {
        return None;
    }
    let clamped = if dur.is_finite() && dur > 0.0 {
        secs.clamp(0.0, dur)
    } else {
        secs.max(0.0)
    };
    let ns = clamped * 1_000_000_000.0;
    if !ns.is_finite() || ns < 0.0 {
        return None;
    }
    let ns_u64 = (ns as u64).min(u64::MAX - 1);
    Some(gst::ClockTime::from_nseconds(ns_u64))
}

fn clamp_volume(vol: f64) -> Option<f64> {
    vol.is_finite().then(|| vol.clamp(0.0, 1.5))
}

impl Drop for AudioPlayer {
    fn drop(&mut self) {
        let pipeline = self.pipeline.clone();
        if std::thread::Builder::new()
            .name("kglance-audio-teardown".into())
            .spawn(move || {
                let _ = pipeline.set_state(gst::State::Null);
            })
            .is_err()
        {
            let _ = self.pipeline.set_state(gst::State::Null);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        clamp_volume, compute_ratio_target_secs, compute_relative_target_secs, secs_to_clock_time,
    };

    #[test]
    fn secs_to_clock_time_rejects_non_finite_and_clamps_overflow() {
        assert_eq!(secs_to_clock_time(f64::NAN, 10.0), None);
        assert_eq!(secs_to_clock_time(f64::INFINITY, 0.0), None);
        assert_eq!(secs_to_clock_time(f64::NEG_INFINITY, 10.0), None);
        assert_eq!(secs_to_clock_time(f64::MAX, 0.0), None);
        assert_eq!(
            secs_to_clock_time(18_446_744_073.709552, 0.0),
            Some(gst::ClockTime::from_nseconds(u64::MAX - 1))
        );
    }

    #[test]
    fn secs_to_clock_time_clamps_to_duration() {
        assert_eq!(secs_to_clock_time(-5.0, 10.0), Some(gst::ClockTime::ZERO));
        assert_eq!(
            secs_to_clock_time(25.0, 10.0),
            Some(gst::ClockTime::from_seconds(10))
        );
        assert_eq!(
            secs_to_clock_time(2.5, 10.0),
            Some(gst::ClockTime::from_mseconds(2500))
        );
    }

    #[test]
    fn ratio_and_relative_targets_handle_edge_cases() {
        assert_eq!(compute_ratio_target_secs(f64::NAN, 10.0), None);
        assert_eq!(compute_ratio_target_secs(0.5, 0.0), None);
        assert_eq!(compute_ratio_target_secs(0.5, 10.0), Some(5.0));

        assert_eq!(compute_relative_target_secs(5.0, f64::NAN, 10.0), None);
        assert_eq!(compute_relative_target_secs(2.0, -5.0, 10.0), Some(0.0));
        assert_eq!(compute_relative_target_secs(8.0, 5.0, 10.0), Some(10.0));
        assert_eq!(compute_relative_target_secs(2.0, 3.0, 0.0), Some(5.0));
    }

    #[test]
    fn clamp_volume_guards_non_finite_and_bounds() {
        assert_eq!(clamp_volume(f64::NAN), None);
        assert_eq!(clamp_volume(f64::INFINITY), None);
        assert_eq!(clamp_volume(-0.5), Some(0.0));
        assert_eq!(clamp_volume(0.8), Some(0.8));
        assert_eq!(clamp_volume(2.0), Some(1.5));
    }
}
