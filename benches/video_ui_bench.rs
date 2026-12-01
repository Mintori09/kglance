use criterion::{Criterion, criterion_group, criterion_main};
use kglance::core::MediaState;
use kglance::features::video::subtitles::{SubtitleEntry, SubtitleTrack, find_active_subtitle};
use kglance::features::video::view_media;
use std::hint::black_box;
use std::time::Duration;

fn sample_tracks() -> Vec<SubtitleTrack> {
    let entries = (0..500)
        .map(|i| SubtitleEntry {
            start_secs: i as f64 * 3.0,
            end_secs: i as f64 * 3.0 + 2.5,
            text: format!("Subtitle line {i} for testing video overlay"),
        })
        .collect();
    vec![
        SubtitleTrack {
            label: "English".to_string(),
            entries,
        },
        SubtitleTrack {
            label: "Japanese".to_string(),
            entries: Vec::new(),
        },
    ]
}

fn bench_video_ui(c: &mut Criterion) {
    let mut group = c.benchmark_group("video_ui");
    group.measurement_time(Duration::from_secs(2));
    group.sample_size(50);

    let tracks = sample_tracks();

    let playing_state = MediaState {
        playing: true,
        has_video: true,
        show_controls: false,
        progress: 0.42,
        position_secs: 126.0,
        duration_secs: 300.0,
        time: "2:06 / 5:00".to_string(),
        metadata: "1920x1080 • H.264 • 24fps".to_string(),
        subtitles_enabled: true,
        subtitle_tracks: tracks.clone(),
        active_subtitle_track: Some(0),
        current_subtitle_text: Some("Subtitle line 42 for testing video overlay".to_string()),
        ..Default::default()
    };

    let paused_state = MediaState {
        playing: false,
        has_video: true,
        show_controls: true,
        progress: 0.42,
        position_secs: 126.0,
        duration_secs: 300.0,
        time: "2:06 / 5:00".to_string(),
        metadata: "1920x1080 • H.264 • 24fps".to_string(),
        subtitles_enabled: true,
        subtitle_tracks: tracks.clone(),
        active_subtitle_track: Some(0),
        current_subtitle_text: Some("Subtitle line 42 for testing video overlay".to_string()),
        ..Default::default()
    };

    group.bench_function("view_playing_subtitles", |b| {
        b.iter(|| {
            let elem = view_media(black_box(&playing_state), black_box(&[]), None, 1280, 720);
            black_box(elem);
        });
    });

    group.bench_function("view_paused_controls", |b| {
        b.iter(|| {
            let elem = view_media(black_box(&paused_state), black_box(&[]), None, 1280, 720);
            black_box(elem);
        });
    });

    let entries = &tracks[0].entries;
    group.bench_function("subtitle_lookup_500", |b| {
        b.iter(|| {
            let hit = find_active_subtitle(black_box(entries), black_box(750.5));
            black_box(hit);
        });
    });

    group.finish();
}

criterion_group!(benches, bench_video_ui);
criterion_main!(benches);
