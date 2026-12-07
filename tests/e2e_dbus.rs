use std::fs::File;
use std::io::Write;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use iced::futures::StreamExt;
use kglance::core::preview::PreviewData;
use kglance::dbus::{
    DaemonCommand, PreviewDisplayedEvent, is_gui_open_at, quit_via_dbus_to, run_zbus_with_name,
    send_multiple_update_via_dbus_to, send_multiple_via_dbus_to,
};
use kglance::engine::build_registry;
use tempfile::tempdir;

static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);

fn unique_service_name(prefix: &str) -> String {
    let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!(
        "org.mintori.Kglance.E2E_{prefix}_{}_{id}",
        std::process::id()
    )
}

async fn wait_for_service(service_name: &str) {
    let start = std::time::Instant::now();
    while start.elapsed() < Duration::from_secs(3) {
        if is_gui_open_at(service_name).is_ok() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("Timed out waiting for DBus service {service_name} to register");
}

#[test]
fn test_cli_version_flag() {
    let bin = env!("CARGO_BIN_EXE_kglance");
    let output = Command::new(bin)
        .arg("--version")
        .output()
        .expect("Failed to execute kglance --version");

    assert!(
        output.status.success(),
        "kglance --version failed with status: {:?}",
        output.status
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let expected = format!("Kglance: v{}", env!("CARGO_PKG_VERSION"));
    assert!(
        stdout.contains(&expected),
        "Expected stdout to contain '{expected}', got: '{stdout}'"
    );
}

#[test]
fn test_cli_help_flag() {
    let bin = env!("CARGO_BIN_EXE_kglance");
    let output = Command::new(bin)
        .arg("--help")
        .output()
        .expect("Failed to execute kglance --help");

    assert!(
        output.status.success(),
        "kglance --help failed with status: {:?}",
        output.status
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Usage:"), "Missing 'Usage:' in: {stdout}");
    assert!(
        stdout.contains("kglance daemon"),
        "Missing 'kglance daemon' in: {stdout}"
    );
    assert!(
        stdout.contains("kglance update"),
        "Missing 'kglance update' in: {stdout}"
    );
    assert!(
        stdout.contains("--standalone"),
        "Missing '--standalone' in: {stdout}"
    );
}

#[tokio::test]
async fn test_dbus_is_gui_open_and_quit() {
    let service_name = unique_service_name("GuiOpenQuit");
    let (tx, _rx) = tokio::sync::mpsc::channel(16);
    let registry = Arc::new(build_registry());
    let is_gui_open = Arc::new(AtomicBool::new(false));
    let is_gui_open_clone = Arc::clone(&is_gui_open);
    let name_clone = service_name.clone();

    tokio::spawn(async move {
        let _ = run_zbus_with_name(&name_clone, registry, tx, is_gui_open_clone, None).await;
    });

    wait_for_service(&service_name).await;

    let open_initial = is_gui_open_at(&service_name).expect("is_gui_open_at failed");
    assert!(!open_initial, "Expected is_gui_open to be false initially");

    is_gui_open.store(true, Ordering::Release);
    let open_after = is_gui_open_at(&service_name).expect("is_gui_open_at failed");
    assert!(open_after, "Expected is_gui_open to be true after store");

    let quit_res = quit_via_dbus_to(&service_name);
    assert!(quit_res.is_ok(), "quit_via_dbus_to failed: {quit_res:?}");
}

#[tokio::test]
async fn test_dbus_show_and_update_multiple_previews() {
    let service_name = unique_service_name("MultiPreview");
    let (tx, mut rx) = tokio::sync::mpsc::channel(32);
    let registry = Arc::new(build_registry());
    let is_gui_open = Arc::new(AtomicBool::new(false));
    let is_gui_open_clone = Arc::clone(&is_gui_open);
    let name_clone = service_name.clone();

    tokio::spawn(async move {
        let _ = run_zbus_with_name(&name_clone, registry, tx, is_gui_open_clone, None).await;
    });

    wait_for_service(&service_name).await;

    let dir = tempdir().expect("Failed to create tempdir");
    let file1 = dir.path().join("first.txt");
    let file2 = dir.path().join("second.txt");
    File::create(&file1)
        .unwrap()
        .write_all(b"First file")
        .unwrap();
    File::create(&file2)
        .unwrap()
        .write_all(b"Second file")
        .unwrap();

    let files = vec![
        file1.to_str().unwrap().to_string(),
        file2.to_str().unwrap().to_string(),
    ];

    // 1. show_multiple_previews
    send_multiple_via_dbus_to(&service_name, &files).expect("show_multiple_previews failed");
    let cmd = tokio::time::timeout(Duration::from_secs(5), rx.recv())
        .await
        .expect("Timeout waiting for OpenWindowWithPlaylist")
        .expect("Channel closed");

    match cmd {
        DaemonCommand::OpenWindowWithPlaylist {
            path,
            content,
            playlist,
        } => {
            assert_eq!(path, files[0]);
            assert_eq!(playlist, files);
            assert!(matches!(
                content.downcast_ref::<PreviewData>(),
                Some(PreviewData::Text { .. })
            ));
        }
        _ => panic!("Expected OpenWindowWithPlaylist"),
    }

    // 2. update_multiple_previews when GUI is closed -> should be skipped
    send_multiple_update_via_dbus_to(&service_name, &files)
        .expect("update_multiple_previews failed when closed");
    let skipped = tokio::time::timeout(Duration::from_millis(150), rx.recv()).await;
    assert!(skipped.is_err(), "Expected no command when GUI is not open");

    // 3. update_multiple_previews when GUI is open -> should send UpdateWindowWithPlaylist
    is_gui_open.store(true, Ordering::Release);
    send_multiple_update_via_dbus_to(&service_name, &files)
        .expect("update_multiple_previews failed when open");

    let update_cmd = tokio::time::timeout(Duration::from_secs(5), rx.recv())
        .await
        .expect("Timeout waiting for UpdateWindowWithPlaylist")
        .expect("Channel closed");

    match update_cmd {
        DaemonCommand::UpdateWindowWithPlaylist {
            path,
            content,
            playlist,
        } => {
            assert_eq!(path, files[0]);
            assert_eq!(playlist, files);
            assert!(matches!(
                content.downcast_ref::<PreviewData>(),
                Some(PreviewData::Text { .. })
            ));
        }
        _ => panic!("Expected UpdateWindowWithPlaylist"),
    }
}

#[tokio::test]
async fn test_dbus_preview_displayed_signal() {
    let service_name = unique_service_name("Signal");
    let (tx, _rx) = tokio::sync::mpsc::channel(16);
    let registry = Arc::new(build_registry());
    let is_gui_open = Arc::new(AtomicBool::new(false));
    let (preview_tx, preview_rx) = tokio::sync::mpsc::channel(16);
    let name_clone = service_name.clone();

    tokio::spawn(async move {
        let _ = run_zbus_with_name(&name_clone, registry, tx, is_gui_open, Some(preview_rx)).await;
    });

    wait_for_service(&service_name).await;

    let client_conn = zbus::Connection::session()
        .await
        .expect("Failed to connect to session bus");
    let proxy = zbus::Proxy::new(
        &client_conn,
        service_name.as_str(),
        "/org/mintori/Kglance",
        "org.mintori.Kglance",
    )
    .await
    .expect("Failed to create zbus Proxy");

    let mut stream = proxy
        .receive_signal("PreviewDisplayed")
        .await
        .expect("Failed to subscribe to PreviewDisplayed signal");

    preview_tx
        .send(PreviewDisplayedEvent {
            file_path: "/tmp/e2e_signal.txt".to_string(),
            render_time_ms: 42,
        })
        .await
        .expect("Failed to send PreviewDisplayedEvent");

    let msg = tokio::time::timeout(Duration::from_secs(3), stream.next())
        .await
        .expect("Timeout waiting for preview_displayed signal")
        .expect("Signal stream ended");

    let (file_path, render_time_ms): (String, u64) = msg
        .body()
        .deserialize()
        .expect("Failed to deserialize signal body");
    assert_eq!(file_path, "/tmp/e2e_signal.txt");
    assert_eq!(render_time_ms, 42);
}
