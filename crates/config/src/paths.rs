//! Where biliterm keeps its files.
//!
//! Everything lives under the user's own directories, so a session signed in
//! here is separate from the `bili` CLI's. Unix uses the XDG directories;
//! Windows uses `%APPDATA%` and `%LOCALAPPDATA%`:
//!
//! - `$XDG_CONFIG_HOME/biliterm/cookies.json` — the login cookie jar (0600)
//! - `$XDG_CONFIG_HOME/biliterm/settings.json` — the startup choices (0600)
//! - `$XDG_CONFIG_HOME/biliterm/downloads.json` — the download queue (0600)
//! - `$XDG_CACHE_HOME/biliterm/pages/*.json` — the on-disk cache entries
//! - `$XDG_CACHE_HOME/biliterm/videos/` — the streaming cache (0700)
//! - `~/Downloads/biliterm/` — downloaded videos
//! - `$XDG_RUNTIME_DIR/biliterm/` — the external player's socket and playlist

use std::path::{Path, PathBuf};

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

fn env_path(variable: &str) -> Option<PathBuf> {
    std::env::var_os(variable).map(PathBuf::from)
}

#[cfg(not(windows))]
fn xdg(variable: &str, fallback: &str) -> Option<PathBuf> {
    env_path(variable).or_else(|| home().map(|home| home.join(fallback)))
}

#[cfg(windows)]
fn config_root() -> Option<PathBuf> {
    env_path("APPDATA").or_else(|| home().map(|home| home.join("AppData").join("Roaming")))
}

#[cfg(not(windows))]
fn config_root() -> Option<PathBuf> {
    xdg("XDG_CONFIG_HOME", ".config")
}

#[cfg(windows)]
fn cache_root() -> Option<PathBuf> {
    env_path("LOCALAPPDATA").or_else(|| home().map(|home| home.join("AppData").join("Local")))
}

#[cfg(not(windows))]
fn cache_root() -> Option<PathBuf> {
    xdg("XDG_CACHE_HOME", ".cache")
}

/// The per-user config directory.
pub fn config_dir() -> Option<PathBuf> {
    config_root().map(|dir| dir.join("biliterm"))
}

/// biliterm's own cookie jar.
pub fn cookie_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("cookies.json"))
}

/// The startup choices saved across restarts.
pub fn settings_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("settings.json"))
}

/// The download queue, kept across restarts.
pub fn downloads_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("downloads.json"))
}

/// The page cache directory.
pub fn cache_dir() -> Option<PathBuf> {
    cache_root().map(|dir| dir.join("biliterm").join("pages"))
}

/// `$XDG_RUNTIME_DIR/biliterm`, or biliterm's cache directory when the session
/// has no runtime dir. The external player's socket and playlist live there.
///
/// Never a fixed `/tmp` path: on a shared machine anyone could place the socket
/// first and feed the player their own commands.
pub fn run_dir() -> PathBuf {
    match env_path("XDG_RUNTIME_DIR") {
        Some(dir) => dir.join("biliterm"),
        None => cache_root()
            .map(|dir| dir.join("biliterm").join("run"))
            // No runtime dir and no cache dir: fall back to a per-process
            // directory, so nobody can pre-create a shared name and plant a
            // socket in it.
            .unwrap_or_else(|| {
                std::env::temp_dir().join(format!("biliterm-run-{}", std::process::id()))
            }),
    }
}

/// `$XDG_CACHE_HOME/biliterm/videos`: the streaming cache the player reads.
///
/// A private directory rather than the shared temp dir, because the file name
/// comes from the bvid: in a world-writable `/tmp` another user could create it
/// first and have the player open their bytes instead.
pub fn video_dir() -> PathBuf {
    cache_root()
        .map(|dir| dir.join("biliterm").join("videos"))
        // No cache dir at all: a per-process directory, so the file name (which
        // comes from the bvid) cannot be pre-created by another user.
        .unwrap_or_else(|| {
            std::env::temp_dir().join(format!("biliterm-videos-{}", std::process::id()))
        })
}

/// `~/Downloads/biliterm`: the default folder downloaded videos are saved to.
pub fn download_dir() -> PathBuf {
    home()
        .map(|home| home.join("Downloads").join("biliterm"))
        .unwrap_or_else(|| {
            std::env::temp_dir().join(format!("biliterm-downloads-{}", std::process::id()))
        })
}

/// Create `dir`, giving it owner-only permissions. Not fatal when the chmod
/// fails: a directory that already existed is better than no directory.
pub fn ensure_private_dir(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
    }
    Ok(())
}

/// Write `data` to `path`, with mode 0600 from the moment the file exists on
/// Unix. Other platforms rely on the per-user profile directory.
pub fn write_private(path: &Path, data: &[u8]) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)?;
        // `mode` only applies on creation; tighten a file that already existed.
        file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        file.write_all(data)?;
        file.sync_all()
    }
    #[cfg(not(unix))]
    {
        std::fs::write(path, data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cookie_jar_sits_in_the_config_directory() {
        let path = cookie_path().expect("a home directory is set");
        assert!(
            path.ends_with(Path::new("biliterm").join("cookies.json")),
            "{path:?}"
        );
        assert_eq!(path.parent(), config_dir().as_deref());
    }

    #[test]
    fn settings_sit_next_to_the_cookie_jar() {
        let path = settings_path().expect("a home directory is set");
        assert!(
            path.ends_with(Path::new("biliterm").join("settings.json")),
            "{path:?}"
        );
        assert_eq!(path.parent(), config_dir().as_deref());
    }

    #[test]
    fn downloads_sit_next_to_the_cookie_jar() {
        let path = downloads_path().expect("a home directory is set");
        assert!(
            path.ends_with(Path::new("biliterm").join("downloads.json")),
            "{path:?}"
        );
        assert_eq!(path.parent(), config_dir().as_deref());
    }

    #[test]
    fn cache_pages_sit_in_the_cache_directory() {
        let path = cache_dir().expect("a home directory is set");
        assert!(
            path.ends_with(Path::new("biliterm").join("pages")),
            "{path:?}"
        );
    }

    #[test]
    fn videos_sit_in_their_own_cache_directory() {
        let dir = video_dir();
        assert!(
            dir.ends_with(Path::new("biliterm").join("videos")),
            "{dir:?}"
        );
    }

    #[test]
    fn downloads_sit_under_the_users_downloads_folder() {
        let dir = download_dir();
        assert!(
            dir.ends_with(Path::new("Downloads").join("biliterm")),
            "{dir:?}"
        );
    }

    #[test]
    fn a_private_directory_is_owner_only() {
        let dir = std::env::temp_dir().join(format!("biliterm-private-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        ensure_private_dir(&dir).expect("the directory should be made");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o700, "nobody else may write the download dir");
        }

        let _ = std::fs::remove_dir_all(&dir);
    }
}
