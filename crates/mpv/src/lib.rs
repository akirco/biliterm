//! The external player: one mpv in the background, told what to play over its
//! IPC socket (a Unix socket, or a named pipe on Windows).
//!
//! mpv is started once with `--idle=yes` and an IPC endpoint; a click only sends
//! `loadfile`, and a queue sends `loadlist` with an m3u, so the same window
//! replaces its stream instead of a new mpv starting for every video.

use biliterm_config::paths;
use std::borrow::Cow;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// The Unix socket the background player listens on. One path, so a second
/// biliterm finds the player the first one started.
#[cfg(unix)]
fn socket() -> PathBuf {
    paths::run_dir().join("mpv.sock")
}

/// A per-user named pipe for the background player on Windows. A short
/// stable FNV hash of the config directory keeps two Windows accounts from
/// sharing the same pipe.
#[cfg(windows)]
fn pipe_name() -> String {
    let mut hash = 0xcbf29ce484222325u64;
    let dir = paths::config_dir().unwrap_or_default();
    for byte in dir.to_string_lossy().as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!(r"\\.\pipe\biliterm-mpv-{hash:016x}")
}

/// The IPC endpoint mpv binds, using the platform's native syntax.
#[cfg(unix)]
fn ipc_endpoint() -> String {
    socket().display().to_string()
}

#[cfg(windows)]
fn ipc_endpoint() -> String {
    pipe_name()
}

/// The playlist mpv reads, rewritten for every queue.
fn playlist() -> PathBuf {
    paths::run_dir().join("playlist.m3u")
}

/// Create the runtime directory with owner-only permissions, so nobody else
/// can place a socket or playlist in it.
fn prepare_dir() {
    let _ = paths::ensure_private_dir(&paths::run_dir());
}

/// Whether an mpv is already listening on the IPC endpoint.
#[cfg(unix)]
fn running() -> bool {
    std::os::unix::net::UnixStream::connect(socket()).is_ok()
}

#[cfg(windows)]
fn running() -> bool {
    // Open the pipe directly instead of through Tokio: `start` runs before the
    // event loop exists, and Tokio's named-pipe handle needs a runtime.
    std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(pipe_name())
        .is_ok()
}

/// Starts mpv in the background if it is not already listening. Idle mode
/// keeps it alive without a window until a file is loaded.
pub fn start() {
    if running() {
        return;
    }
    prepare_dir();
    // A socket left behind by a dead mpv would keep the new one from binding.
    #[cfg(unix)]
    let _ = std::fs::remove_file(socket());
    let _ = Command::new("mpv")
        .arg("--idle=yes")
        .arg("--no-terminal")
        // The CDN rejects a request without the site as its referrer.
        .arg("--referrer=https://www.bilibili.com")
        .arg(format!("--input-ipc-server={}", ipc_endpoint()))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

/// Hands `url` to mpv. With `background` the idle player is told over IPC,
/// replacing what it was playing; without it a one-shot mpv starts and exits
/// when the video ends.
pub async fn play(url: &str, title: &str, background: bool) -> Result<(), String> {
    if background {
        send(commands(url, title), 2).await
    } else {
        spawn(single_args(url, title))
    }
}

/// Plays `entries` (title, URL) as a playlist. mpv loads an m3u, so the
/// titles ride along as `#EXTINF` lines. With `background` the idle player's
/// playlist is replaced over IPC; without it a one-shot mpv runs the playlist
/// and exits when it is done.
pub async fn play_list(entries: Vec<(String, String)>, background: bool) -> Result<(), String> {
    prepare_dir();
    let playlist = playlist();
    tokio::fs::write(&playlist, playlist_text(&entries))
        .await
        .map_err(|error| error.to_string())?;
    if background {
        send(list_commands(&playlist.display().to_string()), 1).await
    } else {
        spawn(playlist_args(&playlist))
    }
}

/// Ask the background player to quit and wait for it to answer, so it is gone
/// by the time the process exits. Does nothing when no player is listening.
pub fn quit() {
    let payload = quit_command();
    #[cfg(unix)]
    {
        use std::io::{Read, Write};
        let Ok(mut stream) = std::os::unix::net::UnixStream::connect(socket()) else {
            return;
        };
        let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
        let _ = stream.write_all(payload.as_bytes());
        let _ = stream.flush();
        // Reading blocks until mpv answers or closes the socket. The timeout
        // keeps a stuck player from hanging the exit.
        let mut buffer = [0u8; 256];
        let _ = stream.read(&mut buffer);
    }
    #[cfg(windows)]
    {
        use std::io::Write;
        let Ok(mut pipe) = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(pipe_name())
        else {
            return;
        };
        let _ = pipe.write_all(payload.as_bytes());
        let _ = pipe.flush();
    }
}

/// The IPC command that closes the background player.
fn quit_command() -> String {
    let mut payload = serde_json::json!({"command": ["quit"]}).to_string();
    payload.push('\n');
    payload
}

/// The command line of a one-shot mpv playing one video.
fn single_args(url: &str, title: &str) -> Vec<String> {
    vec![
        "--no-terminal".to_string(),
        "--referrer=https://www.bilibili.com".to_string(),
        format!("--title={title}"),
        url.to_string(),
    ]
}

/// The command line of a one-shot mpv playing an m3u playlist.
fn playlist_args(path: &Path) -> Vec<String> {
    vec![
        "--no-terminal".to_string(),
        "--referrer=https://www.bilibili.com".to_string(),
        format!("--playlist={}", path.display()),
    ]
}

/// Start mpv detached for a one-shot play; it exits by itself when done.
fn spawn(args: Vec<String>) -> Result<(), String> {
    Command::new("mpv")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

#[cfg(unix)]
type IpcStream = tokio::net::UnixStream;

#[cfg(windows)]
type IpcStream = tokio::net::windows::named_pipe::NamedPipeClient;

#[cfg(unix)]
async fn connect_ipc() -> std::io::Result<IpcStream> {
    tokio::net::UnixStream::connect(socket()).await
}

#[cfg(windows)]
async fn connect_ipc() -> std::io::Result<IpcStream> {
    tokio::net::windows::named_pipe::ClientOptions::new().open(pipe_name())
}

async fn send(payload: String, replies: usize) -> Result<(), String> {
    let mut stream = match connect_ipc().await {
        Ok(stream) => stream,
        Err(_) => {
            // The player was closed since the app started: bring it back and
            // give it a moment to bind the IPC endpoint.
            start();
            tokio::time::sleep(Duration::from_millis(300)).await;
            connect_ipc()
                .await
                .map_err(|error| format!("mpv 没有运行：{error}"))?
        }
    };
    stream
        .write_all(payload.as_bytes())
        .await
        .map_err(|error| error.to_string())?;
    stream.flush().await.map_err(|error| error.to_string())?;
    // mpv answers one line per command. Closing the socket right after the
    // write makes it drop what it has not read yet ("Ignoring unterminated
    // command on disconnect"), so wait for the replies before leaving.
    let mut buffer = [0u8; 4096];
    let mut pending = String::new();
    let mut seen = 0;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
    while seen < replies {
        match tokio::time::timeout_at(deadline, stream.read(&mut buffer)).await {
            Ok(Ok(0)) | Err(_) => break,
            Ok(Ok(read)) => {
                pending.push_str(&String::from_utf8_lossy(&buffer[..read]));
                while let Some(end) = pending.find('\n') {
                    let line: String = pending.drain(..=end).collect();
                    let Ok(value) = serde_json::from_str::<serde_json::Value>(line.trim()) else {
                        continue;
                    };
                    // Events carry no `error`; every command gets a reply.
                    if let Some(error) = value.get("error") {
                        seen += 1;
                        if error.as_str() != Some("success") {
                            return Err(format!("mpv 拒绝了命令：{error}"));
                        }
                    }
                }
            }
            Ok(Err(error)) => return Err(error.to_string()),
        }
    }
    Ok(())
}

/// The two IPC commands, newline separated as mpv reads them: the window
/// title first, then the stream, which replaces the current one.
fn commands(url: &str, title: &str) -> String {
    let mut payload = String::new();
    payload.push_str(&serde_json::json!({"command": ["set", "title", title]}).to_string());
    payload.push('\n');
    payload.push_str(&serde_json::json!({"command": ["loadfile", url, "replace"]}).to_string());
    payload.push('\n');
    payload
}

/// The m3u mpv reads: one `#EXTINF` line with the title, then the URL. A
/// newline in a title would split the entry, so it is flattened.
fn playlist_text(entries: &[(String, String)]) -> String {
    let mut list = String::from("#EXTM3U\n");
    for (title, url) in entries {
        let title = if title.contains(['\n', '\r']) {
            Cow::Owned(title.replace(['\n', '\r'], " "))
        } else {
            Cow::Borrowed(title.as_str())
        };
        let _ = write!(list, "#EXTINF:-1,{title}\n{url}\n");
    }
    list
}

/// `replace` swaps the whole playlist, so the queue starts from scratch.
fn list_commands(path: &str) -> String {
    let mut payload = serde_json::json!({"command": ["loadlist", path, "replace"]}).to_string();
    payload.push('\n');
    payload
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_playlist_is_an_m3u_with_one_entry_per_video() {
        let entries = vec![
            (
                "第一\n个".to_string(),
                "https://www.bilibili.com/video/BV1".to_string(),
            ),
            (
                "第二个".to_string(),
                "https://www.bilibili.com/video/BV2".to_string(),
            ),
        ];
        let text = playlist_text(&entries);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "#EXTM3U");
        assert_eq!(lines[1], "#EXTINF:-1,第一 个");
        assert_eq!(lines[2], "https://www.bilibili.com/video/BV1");
        assert_eq!(lines[3], "#EXTINF:-1,第二个");
        assert_eq!(lines[4], "https://www.bilibili.com/video/BV2");
    }

    #[test]
    fn the_quit_command_is_one_json_line() {
        let payload = quit_command();
        assert!(payload.ends_with('\n'));
        let command: serde_json::Value = serde_json::from_str(payload.trim()).expect("command");
        assert_eq!(command["command"], serde_json::json!(["quit"]));
    }

    #[test]
    fn the_list_command_loads_the_file_in_place_of_the_queue() {
        let payload = list_commands("/run/user/1000/biliterm/playlist.m3u");
        let command: serde_json::Value = serde_json::from_str(payload.trim()).expect("command");
        assert_eq!(
            command["command"],
            serde_json::json!([
                "loadlist",
                "/run/user/1000/biliterm/playlist.m3u",
                "replace"
            ])
        );
    }

    #[test]
    fn one_shot_commands_pass_the_url_or_playlist_to_mpv() {
        let args = single_args("https://www.bilibili.com/video/BV1", "标题");
        assert_eq!(
            args.last().map(String::as_str),
            Some("https://www.bilibili.com/video/BV1")
        );
        assert!(args.iter().any(|arg| arg == "--title=标题"));

        let path = Path::new("/run/user/1000/biliterm/playlist.m3u");
        let args = playlist_args(path);
        let expected = format!("--playlist={}", path.display());
        assert!(args.iter().any(|arg| arg == &expected));
    }

    #[test]
    fn the_payload_is_two_json_lines_with_the_url_escaped() {
        let payload = commands("https://example.com/a?b=1", "一段 \"测试\"");
        let lines: Vec<&str> = payload.lines().collect();
        assert_eq!(lines.len(), 2);

        let title: serde_json::Value = serde_json::from_str(lines[0]).expect("title command");
        assert_eq!(
            title["command"],
            serde_json::json!(["set", "title", "一段 \"测试\""])
        );

        let load: serde_json::Value = serde_json::from_str(lines[1]).expect("load command");
        assert_eq!(
            load["command"],
            serde_json::json!(["loadfile", "https://example.com/a?b=1", "replace"])
        );
    }
}
