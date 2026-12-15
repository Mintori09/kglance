#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use kglance::app::KglanceApp;
use kglance::dbus::{DaemonCommand, PreviewDisplayedEvent, is_gui_open_at, run_zbus_with_name};
use kglance::engine::build_registry;
use tokio::sync::mpsc;

static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);

pub async fn spawn_test_dbus_daemon(
    prefix: &str,
    with_preview_channel: bool,
) -> (
    String,
    mpsc::Receiver<DaemonCommand>,
    Arc<AtomicBool>,
    Option<mpsc::Sender<PreviewDisplayedEvent>>,
) {
    let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    let service_name = format!(
        "org.mintori.Kglance.Test_{prefix}_{}_{id}",
        std::process::id()
    );
    let (tx, rx) = mpsc::channel(100);
    let registry = Arc::new(build_registry());
    let is_gui_open = Arc::new(AtomicBool::new(false));
    let is_gui_open_clone = Arc::clone(&is_gui_open);
    let name_clone = service_name.clone();

    let (preview_tx, preview_rx) = if with_preview_channel {
        let (ptx, prx) = mpsc::channel(16);
        (Some(ptx), Some(prx))
    } else {
        (None, None)
    };

    tokio::spawn(async move {
        let _ = run_zbus_with_name(&name_clone, registry, tx, is_gui_open_clone, preview_rx).await;
    });

    let start = std::time::Instant::now();
    while start.elapsed() < Duration::from_secs(3) {
        if is_gui_open_at(&service_name).is_ok() {
            return (service_name, rx, is_gui_open, preview_tx);
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    panic!("Timed out waiting for DBus service {service_name} to register");
}

pub fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/e2e")
        .join(name)
}

pub fn new_test_app() -> KglanceApp {
    KglanceApp {
        registry: Arc::new(build_registry()),
        ..KglanceApp::default()
    }
}
