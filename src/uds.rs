use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use tokio::sync::mpsc;

use kglance_core::{DaemonPreviewer, log_error, log_info};
use kglance_dbus::{DaemonCommand, DaemonService};

pub fn socket_path() -> PathBuf {
    if let Ok(runtime_dir) = std::env::var("XDG_RUNTIME_DIR")
        && !runtime_dir.is_empty()
    {
        return PathBuf::from(runtime_dir).join("kglance.sock");
    }
    PathBuf::from("/tmp/kglance.sock")
}

#[derive(Debug, PartialEq, Eq)]
pub enum UdsRequest {
    Show(Vec<String>),
    Update(Vec<String>),
    Hide,
    Quit,
    IsGuiOpen,
}

impl UdsRequest {
    pub fn parse(payload: &[u8]) -> Result<Self, String> {
        let text = std::str::from_utf8(payload).map_err(|_| "Invalid UTF-8".to_string())?;
        let mut parts = text.split('\0');
        let cmd = parts.next().ok_or_else(|| "Empty command".to_string())?;
        let args: Vec<String> = parts
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .collect();

        match cmd {
            "SHOW" => {
                if args.is_empty() {
                    return Err("SHOW requires at least one path".to_string());
                }
                Ok(Self::Show(args))
            }
            "UPDATE" => {
                if args.is_empty() {
                    return Err("UPDATE requires at least one path".to_string());
                }
                Ok(Self::Update(args))
            }
            "HIDE" => Ok(Self::Hide),
            "QUIT" => Ok(Self::Quit),
            "IS_GUI_OPEN" => Ok(Self::IsGuiOpen),
            other => Err(format!("Unknown command: {other}")),
        }
    }
}

pub fn read_frame(stream: &mut UnixStream) -> std::io::Result<Vec<u8>> {
    let mut len_buf = [0u8; 4];
    stream.read_exact(&mut len_buf)?;
    let len = u32::from_le_bytes(len_buf) as usize;
    if len > 1024 * 1024 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Frame too large",
        ));
    }
    let mut buf = vec![0u8; len];
    stream.read_exact(&mut buf)?;
    Ok(buf)
}

pub fn write_response(stream: &mut UnixStream, status: u8, msg: &[u8]) -> std::io::Result<()> {
    let len = (1 + msg.len()) as u32;
    stream.write_all(&len.to_le_bytes())?;
    stream.write_all(&[status])?;
    if !msg.is_empty() {
        stream.write_all(msg)?;
    }
    stream.flush()
}

fn bind_listener(path: &Path) -> std::io::Result<UnixListener> {
    if path.exists() {
        if UnixStream::connect(path).is_ok() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AddrInUse,
                "Daemon already listening on socket",
            ));
        }
        let _ = std::fs::remove_file(path);
    }
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    UnixListener::bind(path)
}

pub fn spawn_uds_listener(
    registry: Arc<dyn DaemonPreviewer>,
    tx: mpsc::Sender<DaemonCommand>,
    is_gui_open: Arc<AtomicBool>,
) {
    std::thread::spawn(move || {
        let path = socket_path();
        let listener = match bind_listener(&path) {
            Ok(l) => l,
            Err(e) => {
                log_error!("UDS: Failed to bind {}: {e}", path.display());
                return;
            }
        };
        log_info!("UDS: Listening on {}", path.display());

        let rt = match tokio::runtime::Runtime::new() {
            Ok(rt) => rt,
            Err(e) => {
                log_error!("UDS: Failed to create tokio runtime: {e}");
                return;
            }
        };

        let mut service = DaemonService::new(registry, tx, is_gui_open);

        for stream in listener.incoming() {
            match stream {
                Ok(mut stream) => {
                    let payload = match read_frame(&mut stream) {
                        Ok(p) => p,
                        Err(e) => {
                            log_error!("UDS: Failed to read frame: {e}");
                            continue;
                        }
                    };
                    let req = match UdsRequest::parse(&payload) {
                        Ok(r) => r,
                        Err(e) => {
                            let _ = write_response(&mut stream, 1, e.as_bytes());
                            continue;
                        }
                    };

                    let res: Result<(u8, Vec<u8>), String> = rt.block_on(async {
                        match req {
                            UdsRequest::Show(paths) => {
                                if paths.len() == 1 {
                                    service
                                        .handle_show_preview(&paths[0])
                                        .await
                                        .map(|()| (0, Vec::new()))
                                } else {
                                    service
                                        .handle_show_multiple_previews(paths)
                                        .await
                                        .map(|()| (0, Vec::new()))
                                }
                            }
                            UdsRequest::Update(paths) => {
                                if paths.len() == 1 {
                                    service
                                        .handle_update_preview(&paths[0])
                                        .await
                                        .map(|()| (0, Vec::new()))
                                } else {
                                    service
                                        .handle_update_multiple_previews(paths)
                                        .await
                                        .map(|()| (0, Vec::new()))
                                }
                            }
                            UdsRequest::Hide => service
                                .handle_hide_preview()
                                .await
                                .map(|()| (0, Vec::new())),
                            UdsRequest::Quit => {
                                let _ = write_response(&mut stream, 0, &[]);
                                let _ = std::fs::remove_file(&path);
                                service.handle_quit().await;
                                Ok((0, Vec::new()))
                            }
                            UdsRequest::IsGuiOpen => {
                                let open = service.handle_is_gui_open();
                                Ok((if open { 3 } else { 2 }, Vec::new()))
                            }
                        }
                    });

                    match res {
                        Ok((status, msg)) => {
                            let _ = write_response(&mut stream, status, &msg);
                        }
                        Err(e) => {
                            let _ = write_response(&mut stream, 1, e.as_bytes());
                        }
                    }
                }
                Err(e) => {
                    log_error!("UDS: Accept error: {e}");
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_uds_requests() {
        assert_eq!(
            UdsRequest::parse(b"SHOW\0/tmp/a.txt").unwrap(),
            UdsRequest::Show(vec!["/tmp/a.txt".to_string()])
        );
        assert_eq!(
            UdsRequest::parse(b"SHOW\0/tmp/a.txt\0/tmp/b.txt").unwrap(),
            UdsRequest::Show(vec!["/tmp/a.txt".to_string(), "/tmp/b.txt".to_string()])
        );
        assert_eq!(
            UdsRequest::parse(b"UPDATE\0/tmp/a.txt").unwrap(),
            UdsRequest::Update(vec!["/tmp/a.txt".to_string()])
        );
        assert_eq!(UdsRequest::parse(b"HIDE").unwrap(), UdsRequest::Hide);
        assert_eq!(UdsRequest::parse(b"QUIT").unwrap(), UdsRequest::Quit);
        assert_eq!(
            UdsRequest::parse(b"IS_GUI_OPEN").unwrap(),
            UdsRequest::IsGuiOpen
        );
        assert!(UdsRequest::parse(b"SHOW").is_err());
        assert!(UdsRequest::parse(b"UNKNOWN").is_err());
    }
}
