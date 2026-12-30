use std::sync::Arc;
use std::time::Instant;
use tokio::sync::mpsc;

use zbus::interface;

use kglance_core::{DaemonPreviewer, OpaquePayload};

fn to_fdo_error(e: String) -> zbus::fdo::Error {
    zbus::fdo::Error::Failed(e)
}

/// Commands sent from the DBus service thread to the Iced event loop.
pub enum DaemonCommand {
    /// Instructs the UI to open (or un-hide) the window with content already parsed.
    /// Sending a single merged event avoids two separate Iced subscription poll cycles.
    OpenWindowWithContent {
        path: String,
        content: OpaquePayload,
    },
    /// Open window with content and a pre-populated playlist for navigation.
    OpenWindowWithPlaylist {
        path: String,
        content: OpaquePayload,
        playlist: Vec<String>,
    },
    /// Instructs the UI to update the active window ONLY if it is currently visible.
    UpdateWindowWithContent {
        path: String,
        content: OpaquePayload,
    },
    /// Instructs the UI to update content and playlist ONLY if it is currently visible.
    UpdateWindowWithPlaylist {
        path: String,
        content: OpaquePayload,
        playlist: Vec<String>,
    },
    /// Re-show an already-open window for the same content path without re-parsing.
    ShowPreviewExisting {
        path: String,
        content: OpaquePayload,
    },
    /// Instructs the UI to open window immediately with loading spinner while parsing occurs asynchronously.
    OpenWindowLoading {
        path: String,
        playlist: Vec<String>,
    },
    /// Instructs the UI to update window with loading spinner while parsing occurs asynchronously.
    UpdateWindowLoading {
        path: String,
        playlist: Vec<String>,
    },
    HidePreview,
}

pub struct DaemonService {
    parser_registry: Arc<dyn DaemonPreviewer>,
    tx: mpsc::Sender<DaemonCommand>,
    is_gui_open: Arc<std::sync::atomic::AtomicBool>,
}

impl DaemonService {
    pub fn new(
        parser_registry: Arc<dyn DaemonPreviewer>,
        tx: mpsc::Sender<DaemonCommand>,
        is_gui_open: Arc<std::sync::atomic::AtomicBool>,
    ) -> Self {
        Self {
            parser_registry,
            tx,
            is_gui_open,
        }
    }

    pub fn handle_is_gui_open(&self) -> bool {
        self.is_gui_open.load(std::sync::atomic::Ordering::Acquire)
    }

    pub async fn handle_show_preview(&mut self, file_path: &str) -> Result<(), String> {
        self.show_preview(file_path)
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn handle_show_multiple_previews(
        &mut self,
        file_paths: Vec<String>,
    ) -> Result<(), String> {
        self.show_multiple_previews(file_paths)
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn handle_update_preview(&mut self, file_path: &str) -> Result<(), String> {
        self.update_preview(file_path)
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn handle_update_multiple_previews(
        &mut self,
        file_paths: Vec<String>,
    ) -> Result<(), String> {
        self.update_multiple_previews(file_paths)
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn handle_hide_preview(&mut self) -> Result<(), String> {
        self.hide_preview().await.map_err(|e| e.to_string())
    }

    pub async fn handle_quit(&mut self) {
        let _ = self.quit().await;
    }
}

#[interface(name = "org.mintori.Kglance")]
impl DaemonService {
    #[zbus(signal)]
    pub async fn preview_displayed(
        emitter: &zbus::object_server::SignalEmitter<'_>,
        file_path: &str,
        render_time_ms: u64,
    ) -> zbus::Result<()>;

    async fn is_gui_open(&self) -> zbus::fdo::Result<bool> {
        Ok(self.is_gui_open.load(std::sync::atomic::Ordering::Acquire))
    }

    async fn show_preview(&mut self, file_path: &str) -> zbus::fdo::Result<()> {
        let t0 = Instant::now();
        kglance_core::log_info!(
            "DaemonService: show_preview request received for path: {}",
            file_path
        );

        let path = file_path.to_string();
        let p = std::path::Path::new(file_path);

        if self.parser_registry.is_slow_to_parse(p) {
            kglance_core::log_info!(
                "DaemonService: Path is heavy/slow to parse, opening window with spinner immediately: {}",
                file_path
            );
            self.tx
                .send(DaemonCommand::OpenWindowLoading {
                    path: path.clone(),
                    playlist: vec![path],
                })
                .await
                .map_err(|err| {
                    kglance_core::log_error!(
                        "DaemonService: Failed to send OpenWindowLoading: {:?}",
                        err
                    );
                    zbus::fdo::Error::Failed("Internal error".into())
                })?;
            return Ok(());
        }

        // Parse first for fast files (e.g. text/markdown/image).
        // Then send a single merged event so Iced only needs ONE subscription poll cycle.
        let content = DaemonPreviewer::parse_opaque(&*self.parser_registry, p).map_err(|e| {
            kglance_core::log_error!("DaemonService: Failed to parse path {}: {:?}", path, e);
            to_fdo_error(e)
        })?;

        kglance_core::log_info!(
            "[PERF] parse completed in {:?}, sending OpenWindowWithContent",
            t0.elapsed()
        );

        self.tx
            .send(DaemonCommand::OpenWindowWithContent { path, content })
            .await
            .map_err(|err| {
                kglance_core::log_error!(
                    "DaemonService: Failed to send OpenWindowWithContent: {:?}",
                    err
                );
                zbus::fdo::Error::Failed("Internal error".into())
            })?;

        kglance_core::log_info!(
            "[PERF] show_preview total daemon-side latency: {:?}",
            t0.elapsed()
        );
        Ok(())
    }

    async fn show_multiple_previews(&mut self, file_paths: Vec<String>) -> zbus::fdo::Result<()> {
        if file_paths.is_empty() {
            return Err(zbus::fdo::Error::Failed("No files provided".into()));
        }

        let primary = &file_paths[0];
        let t0 = Instant::now();
        kglance_core::log_info!(
            "DaemonService: show_multiple_previews for {} files, primary: {}",
            file_paths.len(),
            primary
        );

        let p = std::path::Path::new(primary);

        if self.parser_registry.is_slow_to_parse(p) {
            kglance_core::log_info!(
                "DaemonService: Primary path is heavy/slow to parse, opening window with spinner immediately: {}",
                primary
            );
            let path = primary.clone();
            let playlist = file_paths;
            self.tx
                .send(DaemonCommand::OpenWindowLoading { path, playlist })
                .await
                .map_err(|err| {
                    kglance_core::log_error!(
                        "DaemonService: Failed to send OpenWindowLoading: {:?}",
                        err
                    );
                    zbus::fdo::Error::Failed("Internal error".into())
                })?;
            return Ok(());
        }

        let content = DaemonPreviewer::parse_opaque(&*self.parser_registry, p).map_err(|e| {
            kglance_core::log_error!("DaemonService: Failed to parse path {}: {:?}", primary, e);
            to_fdo_error(e)
        })?;

        let path = primary.clone();
        let playlist: Vec<String> = file_paths;

        self.tx
            .send(DaemonCommand::OpenWindowWithPlaylist {
                path,
                content,
                playlist,
            })
            .await
            .map_err(|err| {
                kglance_core::log_error!(
                    "DaemonService: Failed to send OpenWindowWithPlaylist: {:?}",
                    err
                );
                zbus::fdo::Error::Failed("Internal error".into())
            })?;

        kglance_core::log_info!(
            "[PERF] show_multiple_previews total daemon-side latency: {:?}",
            t0.elapsed()
        );
        Ok(())
    }

    async fn update_preview(&mut self, file_path: &str) -> zbus::fdo::Result<()> {
        if !self.is_gui_open.load(std::sync::atomic::Ordering::Acquire) {
            kglance_core::log_info!(
                "DaemonService: GUI is not open/initialized, skipping update for {}",
                file_path
            );
            return Ok(());
        }

        let t0 = Instant::now();
        kglance_core::log_info!(
            "DaemonService: update_preview request received for path: {}",
            file_path
        );

        let path = file_path.to_string();
        let p = std::path::Path::new(file_path);

        if self.parser_registry.is_slow_to_parse(p) {
            kglance_core::log_info!(
                "DaemonService: Fast path - updating window with spinner immediately for slow file: {}",
                file_path
            );
            self.tx
                .send(DaemonCommand::UpdateWindowLoading {
                    path: path.clone(),
                    playlist: vec![path],
                })
                .await
                .map_err(|err| {
                    kglance_core::log_error!(
                        "DaemonService: Failed to send UpdateWindowLoading: {:?}",
                        err
                    );
                    zbus::fdo::Error::Failed("Internal error".into())
                })?;
            return Ok(());
        }

        let content = DaemonPreviewer::parse_opaque(&*self.parser_registry, p).map_err(|e| {
            kglance_core::log_error!("DaemonService: Failed to parse path {}: {:?}", path, e);
            to_fdo_error(e)
        })?;

        self.tx
            .send(DaemonCommand::UpdateWindowWithContent { path, content })
            .await
            .map_err(|err| {
                kglance_core::log_error!(
                    "DaemonService: Failed to send UpdateWindowWithContent: {:?}",
                    err
                );
                zbus::fdo::Error::Failed("Internal error".into())
            })?;

        kglance_core::log_info!(
            "[PERF] update_preview total daemon-side latency: {:?}",
            t0.elapsed()
        );
        Ok(())
    }

    async fn update_multiple_previews(&mut self, file_paths: Vec<String>) -> zbus::fdo::Result<()> {
        if file_paths.is_empty() {
            return Err(zbus::fdo::Error::Failed("No files provided".into()));
        }

        if !self.is_gui_open.load(std::sync::atomic::Ordering::Acquire) {
            kglance_core::log_info!(
                "DaemonService: GUI is not open/initialized, skipping update for {} files",
                file_paths.len()
            );
            return Ok(());
        }

        let primary = &file_paths[0];
        let t0 = Instant::now();
        kglance_core::log_info!(
            "DaemonService: update_multiple_previews for {} files, primary: {}",
            file_paths.len(),
            primary
        );

        let p = std::path::Path::new(primary);

        if self.parser_registry.is_slow_to_parse(p) {
            kglance_core::log_info!(
                "DaemonService: Fast path - updating window with spinner immediately for primary slow file: {}",
                primary
            );
            let path = primary.clone();
            let playlist = file_paths;
            self.tx
                .send(DaemonCommand::UpdateWindowLoading { path, playlist })
                .await
                .map_err(|err| {
                    kglance_core::log_error!(
                        "DaemonService: Failed to send UpdateWindowLoading: {:?}",
                        err
                    );
                    zbus::fdo::Error::Failed("Internal error".into())
                })?;
            return Ok(());
        }

        let content = DaemonPreviewer::parse_opaque(&*self.parser_registry, p).map_err(|e| {
            kglance_core::log_error!("DaemonService: Failed to parse path {}: {:?}", primary, e);
            to_fdo_error(e)
        })?;

        let path = primary.clone();
        let playlist: Vec<String> = file_paths;

        self.tx
            .send(DaemonCommand::UpdateWindowWithPlaylist {
                path,
                content,
                playlist,
            })
            .await
            .map_err(|err| {
                kglance_core::log_error!(
                    "DaemonService: Failed to send UpdateWindowWithPlaylist: {:?}",
                    err
                );
                zbus::fdo::Error::Failed("Internal error".into())
            })?;

        kglance_core::log_info!(
            "[PERF] update_multiple_previews total daemon-side latency: {:?}",
            t0.elapsed()
        );
        Ok(())
    }

    async fn hide_preview(&mut self) -> zbus::fdo::Result<()> {
        kglance_core::log_info!("DaemonService: hide_preview request received");
        self.tx
            .send(DaemonCommand::HidePreview)
            .await
            .map_err(|err| {
                kglance_core::log_error!(
                    "DaemonService: Failed to send HidePreview to channels: {:?}",
                    err
                );
                zbus::fdo::Error::Failed("Internal error".into())
            })?;
        Ok(())
    }

    async fn quit(&mut self) -> zbus::fdo::Result<()> {
        kglance_core::log_info!("DaemonService: quit request received");
        std::process::exit(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    struct StubPreviewer;

    impl DaemonPreviewer for StubPreviewer {
        fn parse_opaque(&self, _path: &std::path::Path) -> Result<OpaquePayload, String> {
            Err("unused in unit test".to_string())
        }

        fn is_slow_to_parse(&self, path: &std::path::Path) -> bool {
            matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("pdf" | "xlsx")
            )
        }
    }

    #[tokio::test]
    async fn test_is_gui_open_method() {
        let registry = Arc::new(StubPreviewer);
        let (tx, _rx) = mpsc::channel(10);
        let is_gui_open = Arc::new(AtomicBool::new(false));
        let service = DaemonService::new(registry, tx, is_gui_open.clone());

        assert!(!service.is_gui_open().await.unwrap());
        is_gui_open.store(true, Ordering::Release);
        assert!(service.is_gui_open().await.unwrap());
    }

    #[tokio::test]
    async fn test_update_preview_skipped_when_gui_not_open() {
        let registry = Arc::new(StubPreviewer);
        let (tx, mut rx) = mpsc::channel(10);
        let is_gui_open = Arc::new(AtomicBool::new(false));
        let mut service = DaemonService::new(registry, tx, is_gui_open);

        let result = service.update_preview("/nonexistent/file.txt").await;
        assert!(result.is_ok());
        assert!(rx.try_recv().is_err());
    }

    #[tokio::test]
    async fn test_show_preview_slow_file_sends_open_window_loading() {
        let registry = Arc::new(StubPreviewer);
        let (tx, mut rx) = mpsc::channel(10);
        let is_gui_open = Arc::new(AtomicBool::new(false));
        let mut service = DaemonService::new(registry, tx, is_gui_open);

        let result = service.show_preview("/path/to/document.pdf").await;
        assert!(result.is_ok());
        match rx.try_recv() {
            Ok(DaemonCommand::OpenWindowLoading { path, playlist }) => {
                assert_eq!(path, "/path/to/document.pdf");
                assert_eq!(playlist, vec!["/path/to/document.pdf".to_string()]);
            }
            other => panic!(
                "expected OpenWindowLoading, got {:?}",
                match other {
                    Ok(_) => "other command",
                    Err(_) => "empty rx",
                }
            ),
        }
    }

    #[tokio::test]
    async fn test_update_preview_slow_file_sends_update_window_loading() {
        let registry = Arc::new(StubPreviewer);
        let (tx, mut rx) = mpsc::channel(10);
        let is_gui_open = Arc::new(AtomicBool::new(true));
        let mut service = DaemonService::new(registry, tx, is_gui_open);

        let result = service.update_preview("/path/to/sheet.xlsx").await;
        assert!(result.is_ok());
        match rx.try_recv() {
            Ok(DaemonCommand::UpdateWindowLoading { path, playlist }) => {
                assert_eq!(path, "/path/to/sheet.xlsx");
                assert_eq!(playlist, vec!["/path/to/sheet.xlsx".to_string()]);
            }
            other => panic!(
                "expected UpdateWindowLoading, got {:?}",
                match other {
                    Ok(_) => "other command",
                    Err(_) => "empty rx",
                }
            ),
        }
    }
}
