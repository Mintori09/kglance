use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn socket_path() -> PathBuf {
    if let Ok(runtime_dir) = std::env::var("XDG_RUNTIME_DIR")
        && !runtime_dir.is_empty()
    {
        return PathBuf::from(runtime_dir).join("kglance.sock");
    }
    PathBuf::from("/tmp/kglance.sock")
}

fn daemon_exe() -> PathBuf {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let sibling = dir.join("kglance-daemon");
        if sibling.exists() {
            return sibling;
        }
    }
    PathBuf::from("kglance-daemon")
}

fn exec_daemon(args: &[String]) -> ! {
    let err = Command::new(daemon_exe()).args(args).exec();
    eprintln!("Failed to execute kglance-daemon: {err}");
    std::process::exit(1);
}

fn send_uds(sock: &Path, payload: &[u8]) -> std::io::Result<(u8, String)> {
    let mut stream = UnixStream::connect(sock)?;
    let len = payload.len() as u32;
    stream.write_all(&len.to_le_bytes())?;
    stream.write_all(payload)?;
    stream.flush()?;

    let mut len_buf = [0u8; 4];
    stream.read_exact(&mut len_buf)?;
    let resp_len = u32::from_le_bytes(len_buf) as usize;
    if resp_len == 0 || resp_len > 1024 * 1024 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Invalid response length",
        ));
    }
    let mut buf = vec![0u8; resp_len];
    stream.read_exact(&mut buf)?;
    let status = buf[0];
    let msg = String::from_utf8_lossy(&buf[1..]).into_owned();
    Ok((status, msg))
}

fn ensure_daemon_running(sock: &Path) -> std::io::Result<()> {
    if UnixStream::connect(sock).is_ok() {
        return Ok(());
    }
    if sock.exists() {
        let _ = std::fs::remove_file(sock);
    }
    Command::new(daemon_exe())
        .arg("daemon")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;

    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(500) {
        if UnixStream::connect(sock).is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::TimedOut,
        "Timed out waiting for kglance-daemon socket",
    ))
}

fn build_payload(cmd: &str, paths: &[String]) -> Vec<u8> {
    let mut payload = cmd.as_bytes().to_vec();
    for p in paths {
        payload.push(0);
        payload.extend_from_slice(p.as_bytes());
    }
    payload
}

fn print_usage() {
    println!("Usage:");
    println!("  kglance daemon                  Start preview daemon (autostart)");
    println!("  kglance update <file-path> [...] Update currently open preview (daemon mode only)");
    println!("  kglance <file-path> [...]       Preview file(s)");
    println!("  kglance --standalone <file-path> [...] Preview file(s) in standalone mode");
    println!("  kglance version                 Display version");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let raw_args = &args[1..];

    if raw_args.iter().any(|s| {
        matches!(
            s.as_str(),
            "daemon" | "--standalone" | "-s" | "--bench" | "--profile-startup"
        )
    }) {
        exec_daemon(raw_args);
    }

    match raw_args.first().map(String::as_str) {
        Some("version" | "-v" | "--version") => {
            const VERSION: &str = env!("CARGO_PKG_VERSION");
            println!("Kglance: v{VERSION}");
            return;
        }
        Some("help" | "-h" | "--help") => {
            print_usage();
            return;
        }
        _ => {}
    }

    let file_paths: Vec<String> = raw_args
        .iter()
        .filter(|s| !s.starts_with('-') && s.as_str() != "update")
        .filter_map(|s| std::fs::canonicalize(s).ok())
        .map(|p| p.to_string_lossy().into_owned())
        .collect();

    if file_paths.is_empty() {
        print_usage();
        std::process::exit(1);
    }

    let sock = socket_path();

    if raw_args.first().map(String::as_str) == Some("update") {
        if let Ok((3, _)) = send_uds(&sock, b"IS_GUI_OPEN") {
            let payload = build_payload("UPDATE", &file_paths);
            if let Ok((status, msg)) = send_uds(&sock, &payload)
                && status != 0
            {
                eprintln!("Failed to update preview: {msg}");
                std::process::exit(1);
            }
        }
        return;
    }

    let payload = build_payload("SHOW", &file_paths);
    if ensure_daemon_running(&sock).is_ok()
        && let Ok((0, _)) = send_uds(&sock, &payload)
    {
        return;
    }

    let mut fallback = vec!["--standalone".to_string()];
    fallback.extend(file_paths);
    exec_daemon(&fallback);
}
