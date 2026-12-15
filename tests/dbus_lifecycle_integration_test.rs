mod common;

use kglance::dbus::{DaemonCommand, send_multiple_via_dbus_to, send_via_dbus_to};
use std::fs::File;
use std::io::Write;
use std::time::Duration;
use tempfile::tempdir;

#[tokio::test]
async fn test_dbus_full_lifecycle_ipc() {
    let (service_name, mut rx, _is_gui_open, _) =
        common::spawn_test_dbus_daemon("Lifecycle", false).await;

    let dir = tempdir().expect("Failed to create tempdir");
    let file1 = dir.path().join("doc1.txt");
    let file2 = dir.path().join("doc2.txt");

    File::create(&file1)
        .unwrap()
        .write_all(b"Content 1")
        .unwrap();
    File::create(&file2)
        .unwrap()
        .write_all(b"Content 2")
        .unwrap();

    // 1. Send single file via DBus client
    let res = send_via_dbus_to(&service_name, file1.to_str().unwrap());
    assert!(res.is_ok(), "send_via_dbus failed: {:?}", res.err());

    let received = tokio::time::timeout(Duration::from_secs(5), rx.recv())
        .await
        .expect("Timeout waiting for OpenWindowWithContent via DBus");

    match received {
        Some(DaemonCommand::OpenWindowWithContent { path, content }) => {
            assert_eq!(path, file1.to_str().unwrap());
            assert!(matches!(
                content.downcast_ref::<kglance::core::preview::PreviewData>(),
                Some(kglance::core::preview::PreviewData::Text { .. })
            ));
        }
        other => panic!("Expected OpenWindowWithContent, got {:?}", other.is_some()),
    }

    // 2. Send multiple files via DBus client
    let files = vec![
        file1.to_str().unwrap().to_string(),
        file2.to_str().unwrap().to_string(),
    ];
    let res_mult = send_multiple_via_dbus_to(&service_name, &files);
    assert!(
        res_mult.is_ok(),
        "send_multiple_via_dbus failed: {:?}",
        res_mult.err()
    );

    let received_mult = tokio::time::timeout(Duration::from_secs(5), rx.recv())
        .await
        .expect("Timeout waiting for OpenWindowWithPlaylist via DBus");

    match received_mult {
        Some(DaemonCommand::OpenWindowWithPlaylist {
            path,
            content,
            playlist,
        }) => {
            assert_eq!(path, file1.to_str().unwrap());
            assert_eq!(playlist.len(), 2);
            assert!(matches!(
                content.downcast_ref::<kglance::core::preview::PreviewData>(),
                Some(kglance::core::preview::PreviewData::Text { .. })
            ));
        }
        other => panic!("Expected OpenWindowWithPlaylist, got {:?}", other.is_some()),
    }
}
