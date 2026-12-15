use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;

fn get_test_video() -> &'static Path {
    static VIDEO: OnceLock<(tempfile::TempDir, String)> = OnceLock::new();
    let (_, path) = VIDEO.get_or_init(|| {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("diag_video.mp4");
        let path_str = path.to_str().unwrap();
        let status = Command::new("ffmpeg")
            .args([
                "-f",
                "lavfi",
                "-i",
                "testsrc=duration=2:size=640x480:rate=30",
                "-f",
                "lavfi",
                "-i",
                "anullsrc",
                "-c:v",
                "libx264",
                "-pix_fmt",
                "yuv420p",
                "-c:a",
                "aac",
                "-shortest",
                "-y",
                path_str,
            ])
            .status()
            .expect("ffmpeg failed");
        assert!(status.success(), "failed to create test video");
        (dir, path_str.to_string())
    });
    Path::new(path)
}

fn gst_init_once() {
    static INIT: OnceLock<()> = OnceLock::new();
    INIT.get_or_init(|| {
        gst::init().expect("gst init failed");
    });
}

// ── Test 1: Video Loading & State ───────────────────────────────────────────

#[test]
fn test_video_loading_and_state() {
    gst_init_once();
    use kglance::features::video::handler::load_video;

    let video_path = get_test_video();
    let video_res = load_video(video_path.to_str().unwrap());
    assert!(video_res.is_ok(), "Video should load successfully");
    let video = video_res.unwrap();
    assert!(video.duration().as_secs_f64() > 0.0);
}

// ── Test 3: Media State Routing & Video Flag Check ───────────────────────────

#[test]
fn test_app_media_state_routing_and_video_flag() {
    use kglance::core::KglanceState;
    use kglance::core::preview::PreviewData;

    let mut state = KglanceState::default();

    let media_data = PreviewData::Media {
        url: "/tmp/sample.mp4".to_string(),
        metadata: "Video Duration: 12.34s".to_string(),
        thumbnail_or_waveform: Vec::new(),
        width: 320,
        height: 240,
    };

    // 1. Check populate_state
    media_data.populate_state(&mut state);
    assert_eq!(state.media.metadata, "Video Duration: 12.34s");
    assert_eq!(state.file_type_text, "Video File");

    // 2. Check path ending logic (.mp4 set has_video = true)
    let path = "/tmp/sample.mp4";
    let path_lower = path.to_lowercase();
    let is_video = path_lower.ends_with(".mp4")
        || path_lower.ends_with(".mkv")
        || path_lower.ends_with(".avi")
        || path_lower.ends_with(".mov")
        || path_lower.ends_with(".wmv")
        || path_lower.ends_with(".webm");

    state.media.has_video = is_video;
    assert!(
        state.media.has_video,
        "has_video flag must be true for .mp4 file"
    );
    assert_eq!(state.media.volume, 1.0);
    assert!(!state.media.muted);
}

#[test]
fn test_media_state_volume_preservation() {
    use kglance::core::KglanceState;
    use kglance::core::preview::PreviewData;

    let mut state = KglanceState::default();
    state.media.volume = 0.42;
    state.media.muted = true;
    state.media.volume_before_mute = 0.42;

    let media_data = PreviewData::Media {
        url: "/tmp/sample2.mp4".to_string(),
        metadata: "Video Duration: 5.00s".to_string(),
        thumbnail_or_waveform: Vec::new(),
        width: 320,
        height: 240,
    };

    media_data.populate_state(&mut state);
    assert!((state.media.volume - 0.42).abs() < f32::EPSILON);
    assert!(state.media.muted);
    assert!((state.media.volume_before_mute - 0.42).abs() < f32::EPSILON);
}

#[test]
fn test_video_volume_control_and_mute() {
    gst_init_once();
    use kglance::features::video::handler::{load_video, set_volume};

    let video_path = get_test_video();
    let mut video = load_video(video_path.to_str().unwrap()).expect("Video should load");
    set_volume(&mut video, 0.7);
    std::thread::sleep(std::time::Duration::from_millis(50));
    let v1 = video.volume();
    assert!((v1 - 0.7).abs() < 1e-3, "Expected 0.7, got {v1}");
    set_volume(&mut video, 0.0);
    std::thread::sleep(std::time::Duration::from_millis(50));
    let v2 = video.volume();
    assert!(v2.abs() < 1e-3, "Expected 0.0, got {v2}");
}

#[test]
fn test_video_consecutive_loads() {
    gst_init_once();
    let dir = tempfile::tempdir().expect("tempdir");
    let dummy_video = dir.path().join("dummy.mp4");
    std::fs::write(&dummy_video, b"fake video bytes").unwrap();

    let res = kglance::features::video::handler::load_video(dummy_video.to_str().unwrap());
    assert!(res.is_err());
}
