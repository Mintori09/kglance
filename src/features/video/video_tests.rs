use crate::core::MediaState;
use crate::features::video::subtitles::{SubtitleEntry, SubtitleTrack, find_active_subtitle};
use crate::features::video::view_media;

#[test]
fn sync_time_display_formats_and_clamps() {
    let mut state = MediaState::default();
    state.sync_time_display(65.9, 3661.0);
    assert_eq!(state.time, "1:05 / 1:01:01");
    assert!((state.progress - (65.9 / 3661.0) as f32).abs() < 1e-5);

    // Clamping negative and over-duration values
    state.sync_time_display(-5.0, 100.0);
    assert_eq!(state.position_secs, 0.0);
    assert_eq!(state.progress, 0.0);
    assert_eq!(state.time, "0:00 / 1:40");

    state.sync_time_display(150.0, 100.0);
    assert_eq!(state.position_secs, 100.0);
    assert_eq!(state.progress, 1.0);
    assert_eq!(state.time, "1:40 / 1:40");

    // NaN safety
    state.sync_time_display(f64::NAN, f64::NAN);
    assert_eq!(state.position_secs, 0.0);
    assert_eq!(state.duration_secs, 0.0);
    assert_eq!(state.progress, 0.0);
    assert_eq!(state.time, "0:00 / 0:00");
}

#[test]
fn sync_time_display_skips_reformat_within_same_second() {
    let mut state = MediaState::default();
    state.sync_time_display(12.1, 60.0);
    let ptr_before = state.time.as_ptr();
    let cap_before = state.time.capacity();

    // Same integer second: progress updates, string buffer untouched
    state.sync_time_display(12.9, 60.0);
    assert_eq!(state.time, "0:12 / 1:00");
    assert_eq!(state.time.as_ptr(), ptr_before);
    assert_eq!(state.time.capacity(), cap_before);
    assert!((state.progress - (12.9 / 60.0) as f32).abs() < 1e-5);
}

#[test]
fn find_active_subtitle_handles_gaps_and_overlaps() {
    let entries = vec![
        SubtitleEntry {
            start_secs: 1.0,
            end_secs: 5.0,
            text: "First".to_string(),
        },
        SubtitleEntry {
            start_secs: 3.0,
            end_secs: 4.0,
            text: "Overlap".to_string(),
        },
        SubtitleEntry {
            start_secs: 8.0,
            end_secs: 10.0,
            text: "Later".to_string(),
        },
    ];

    assert_eq!(find_active_subtitle(&[], 2.0), None);
    assert_eq!(find_active_subtitle(&entries, 0.5), None);
    assert_eq!(find_active_subtitle(&entries, 1.0), Some("First"));
    assert_eq!(find_active_subtitle(&entries, 3.5), Some("Overlap"));
    assert_eq!(find_active_subtitle(&entries, 4.5), Some("First"));
    assert_eq!(find_active_subtitle(&entries, 6.0), None);
    assert_eq!(find_active_subtitle(&entries, 9.0), Some("Later"));
    assert_eq!(find_active_subtitle(&entries, 11.0), None);
}

#[test]
fn view_media_renders_all_states_without_panic() {
    let tracks = vec![SubtitleTrack {
        label: "English".to_string(),
        entries: vec![],
    }];

    // Playing with subtitles
    let playing = MediaState {
        playing: true,
        has_video: true,
        subtitles_enabled: true,
        subtitle_tracks: tracks.clone(),
        active_subtitle_track: Some(0),
        current_subtitle_text: Some("Hello world".to_string()),
        ..Default::default()
    };
    let _ = view_media(&playing, &[], None, 1280, 720);

    // Paused with metadata and controls
    let paused = MediaState {
        playing: false,
        has_video: true,
        show_controls: true,
        metadata: "1920x1080 • H.264".to_string(),
        subtitle_tracks: tracks,
        ..Default::default()
    };
    let _ = view_media(&paused, &[], None, 1280, 720);

    // Video ended (Replay badge)
    let ended = MediaState {
        playing: false,
        has_video: true,
        video_ended: true,
        ..Default::default()
    };
    let _ = view_media(&ended, &[], None, 1280, 720);

    // Error state
    let errored = MediaState {
        error: Some("Failed to decode".to_string()),
        ..Default::default()
    };
    let _ = view_media(&errored, &[], None, 1280, 720);

    // Placeholder state
    let empty = MediaState::default();
    let _ = view_media(&empty, &[], None, 1280, 720);
}
