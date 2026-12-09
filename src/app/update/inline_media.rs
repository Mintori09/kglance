use iced::Task;

use crate::app::KglanceApp;
use crate::app::messages::{InlineMediaMsg, Message};
use crate::features::markdown::types::VideoLightboxState;
use crate::features::markdown::update::active_markdown_state_mut;

pub(crate) fn stop_inline_audio(app: &mut KglanceApp) {
    app.audio = None;
    let md = active_markdown_state_mut(app);
    md.active_audio_id = None;
    md.active_audio_playing = false;
    md.active_audio_loading = false;
    md.active_audio_position_secs = 0.0;
    md.active_audio_duration_secs = 0.0;
    md.active_audio_error = None;
}

pub(crate) fn sync_inline_audio_tick(app: &mut KglanceApp) {
    let playing = app.state.audio.playing;
    let pos = app.state.audio.position_secs;
    let dur = app.state.audio.duration_secs;
    let md = active_markdown_state_mut(app);
    if md.active_audio_id.is_some() {
        md.active_audio_playing = playing;
        md.active_audio_position_secs = pos;
        md.active_audio_duration_secs = dur;
    }
}

fn resolve_media_source_task(
    app: &KglanceApp,
    src: String,
    on_done: impl FnOnce(Result<String, String>) -> Message + Send + 'static,
) -> Task<Message> {
    if src.starts_with("epub-media://") {
        let epub_path = std::path::PathBuf::from(&app.state.file_name);
        let session_dir =
            std::env::temp_dir().join(format!("kglance-epub-media-{}", std::process::id()));
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    crate::features::epub::media_ops::extract_epub_media_to_temp(
                        &epub_path,
                        &src,
                        &session_dir,
                    )
                    .map(|p| p.to_string_lossy().into_owned())
                })
                .await
                .map_err(|e| format!("Task join error: {e}"))?
            },
            on_done,
        )
    } else {
        Task::done(on_done(Ok(src)))
    }
}

pub(crate) fn handle_inline_media(app: &mut KglanceApp, msg: InlineMediaMsg) -> Task<Message> {
    match msg {
        InlineMediaMsg::PlayAudio { id, src } => {
            stop_inline_audio(app);
            let md = active_markdown_state_mut(app);
            md.active_audio_id = Some(id.clone());
            md.active_audio_loading = true;
            resolve_media_source_task(app, src, move |result| {
                InlineMediaMsg::AudioResolved { id, result }.into()
            })
        }
        InlineMediaMsg::AudioResolved { id, result } => {
            if active_markdown_state_mut(app).active_audio_id.as_deref() != Some(id.as_str()) {
                return Task::none();
            }
            match result {
                Ok(resolved_src) => {
                    match crate::features::audio::AudioPlayer::new(&resolved_src, 0.0) {
                        Ok(player) => {
                            let dur = player.duration_secs();
                            app.audio = Some(player);
                            app.state.audio.playing = true;
                            app.state.audio.position_secs = 0.0;
                            app.state.audio.duration_secs = dur;
                            let md = active_markdown_state_mut(app);
                            md.active_audio_loading = false;
                            md.active_audio_playing = true;
                            md.active_audio_duration_secs = dur;
                        }
                        Err(e) => {
                            let md = active_markdown_state_mut(app);
                            md.active_audio_loading = false;
                            md.active_audio_playing = false;
                            md.active_audio_error = Some(e);
                        }
                    }
                }
                Err(e) => {
                    let md = active_markdown_state_mut(app);
                    md.active_audio_loading = false;
                    md.active_audio_playing = false;
                    md.active_audio_error = Some(e);
                }
            }
            Task::none()
        }
        InlineMediaMsg::ToggleAudioPlayPause => {
            if let Some(audio) = app.audio.as_mut()
                && let Ok(playing) = audio.toggle_play_pause()
            {
                app.state.audio.playing = playing;
                active_markdown_state_mut(app).active_audio_playing = playing;
            }
            Task::none()
        }
        InlineMediaMsg::SeekAudio(pct) => {
            let clamped = pct.clamp(0.0, 1.0);
            if let Some(audio) = app.audio.as_ref() {
                let dur = audio.duration_secs();
                let pos = clamped as f64 * dur;
                audio.seek_to_secs(pos);
                app.state.audio.position_secs = pos;
                active_markdown_state_mut(app).active_audio_position_secs = pos;
            }
            Task::none()
        }
        InlineMediaMsg::OpenVideoLightbox { src, title } => {
            stop_inline_audio(app);
            if let Some(old_video) = app.video.take() {
                let _ = std::thread::Builder::new()
                    .name("kglance-video-teardown".into())
                    .spawn(move || drop(old_video));
            }
            let md = active_markdown_state_mut(app);
            md.video_lightbox = Some(VideoLightboxState {
                src: src.clone(),
                title,
                loading: true,
                error: None,
            });
            let src_key = src.clone();
            resolve_media_source_task(app, src, move |result| {
                InlineMediaMsg::VideoLightboxResolved {
                    src: src_key,
                    result,
                }
                .into()
            })
        }
        InlineMediaMsg::VideoLightboxResolved { src, result } => {
            let matches_open = active_markdown_state_mut(app)
                .video_lightbox
                .as_ref()
                .is_some_and(|lb| lb.src == src);
            if !matches_open {
                return Task::none();
            }
            match result {
                Ok(resolved_src) => match kglance_media::video::load_video(&resolved_src) {
                    Ok(video) => {
                        app.video = Some(video);
                        if let Some(lb) = active_markdown_state_mut(app).video_lightbox.as_mut() {
                            lb.loading = false;
                        }
                    }
                    Err(e) => {
                        if let Some(lb) = active_markdown_state_mut(app).video_lightbox.as_mut() {
                            lb.loading = false;
                            lb.error = Some(e);
                        }
                    }
                },
                Err(e) => {
                    if let Some(lb) = active_markdown_state_mut(app).video_lightbox.as_mut() {
                        lb.loading = false;
                        lb.error = Some(e);
                    }
                }
            }
            Task::none()
        }
        InlineMediaMsg::CloseVideoLightbox => {
            active_markdown_state_mut(app).video_lightbox = None;
            if let Some(video) = app.video.take() {
                let _ = std::thread::Builder::new()
                    .name("kglance-video-teardown".into())
                    .spawn(move || drop(video));
            }
            Task::none()
        }
    }
}
