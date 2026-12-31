//! Download file naming and discovery on disk.

use crate::domain::model::source::ContentId;
use crate::infra::paths;
use std::path::PathBuf;

/// The file and the marker for one part of a video at one quality. The part
/// and the quality are part of the name: switching either starts a different
/// file instead of resuming bytes that belong to another part or rendition.
/// The content id is filtered to ASCII alphanumerics first, so it can never escape
/// the download directory.
pub(super) fn file_paths(
    dir: &std::path::Path,
    id: &ContentId,
    cid: i64,
    quality: u8,
) -> (PathBuf, PathBuf) {
    let safe: String = id
        .display()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    let name = format!("{}-{safe}-p{cid}-q{quality}.mp4", id.source().key());
    let path = dir.join(&name);
    let marker = dir.join(format!("{name}.done"));
    (path, marker)
}

fn prefix(id: &ContentId) -> String {
    let safe: String = id
        .display()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    format!("{}-{safe}-", id.source().key())
}

/// Find an existing file for `id` in `dir`: the exact part and quality first,
/// then a file for the same part, then any other file of the video.
fn find_in(dir: &std::path::Path, id: &ContentId, cid: i64, quality: u8) -> Option<PathBuf> {
    let (exact, _) = file_paths(dir, id, cid, quality);
    if exact.is_file() {
        return Some(exact);
    }
    let prefix = prefix(id);
    let part = format!("-p{cid}-");
    let mut same_part = None;
    let mut fallback = None;
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with(&prefix) || !name.ends_with(".mp4") {
            continue;
        }
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        if cid > 0 && name.contains(&part) {
            same_part = Some(path);
        } else if fallback.is_none() {
            fallback = Some(path);
        }
    }
    same_part.or(fallback)
}

/// The video a saved file name belongs to, from
/// `{source}-{safe}-p{cid}-q{quality}.mp4`.
fn saved_id(name: &str) -> Option<ContentId> {
    let stem = name.strip_suffix(".mp4")?;
    let (source, rest) = stem.split_once('-')?;
    let (safe, _) = rest.split_once("-p")?;
    if safe.is_empty() {
        return None;
    }
    match source {
        "bilibili" => Some(ContentId::bilibili(safe, 0)),
        "youtube" => Some(ContentId::youtube(safe)),
        _ => None,
    }
}

/// The distinct videos that already have a file in `dir`.
pub(crate) fn saved(dir: &std::path::Path) -> Vec<ContentId> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut ids: Vec<ContentId> = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(id) = saved_id(&name.to_string_lossy()) else {
            continue;
        };
        if !ids.iter().any(|seen| seen.display() == id.display()) {
            ids.push(id);
        }
    }
    ids
}

/// The distinct videos whose download finished in `dir`: a `.done` marker
/// exists beside the file, so a partial download is not counted.
pub(crate) fn completed(dir: &std::path::Path) -> Vec<ContentId> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut ids: Vec<ContentId> = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let Some(video) = name.strip_suffix(".mp4.done") else {
            continue;
        };
        let Some(id) = saved_id(&format!("{video}.mp4")) else {
            continue;
        };
        if !ids.iter().any(|seen| seen.display() == id.display()) {
            ids.push(id);
        }
    }
    ids
}

/// A downloaded or cached file for `id`: the user's download folder first,
/// then the streaming cache.
pub(crate) fn local(id: &ContentId, cid: i64, quality: u8) -> Option<PathBuf> {
    find_in(&paths::download_dir(), id, cid, quality)
        .or_else(|| find_in(&paths::video_dir(), id, cid, quality))
}

/// Delete every file saved for `id` in the download folder.
pub(crate) fn remove_saved(id: &ContentId) {
    let dir = paths::download_dir();
    let prefix = prefix(id);
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if name.to_string_lossy().starts_with(&prefix) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// At most this many videos stay in the download directory.
const KEEP_VIDEOS: usize = 8;

/// Keep the download directory from filling up: only the few most recently
/// played videos are kept. The one a resume would need is the newest by
/// definition, so it is never the one dropped.
pub(super) fn prune(keep: &PathBuf) {
    let Ok(entries) = std::fs::read_dir(paths::video_dir()) else {
        return;
    };
    let mut videos: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        // The `.done` marker goes away with its video.
        if !name.ends_with(".mp4") {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let Ok(at) = meta.modified() else {
            continue;
        };
        if meta.is_file() {
            videos.push((at, entry.path()));
        }
    }
    if videos.len() <= KEEP_VIDEOS {
        return;
    }
    // Newest first: the tail is the videos nobody came back to.
    videos.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    for (_, path) in videos.into_iter().skip(KEEP_VIDEOS) {
        if &path == keep {
            continue;
        }
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_extension("mp4.done"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_quality_gets_its_own_file() {
        let dir = paths::video_dir();
        let (low, low_marker) = file_paths(&dir, &ContentId::bilibili("BV1xx411c7mD", 1), 1, 32);
        let (high, high_marker) = file_paths(&dir, &ContentId::bilibili("BV1xx411c7mD", 1), 1, 80);
        assert_ne!(low, high, "a quality change must not resume the old bytes");
        assert_ne!(low_marker, high_marker);
        assert!(low.to_string_lossy().contains("BV1xx411c7mD"));
        assert!(low.to_string_lossy().contains("q32"));
        assert_eq!(
            low.parent(),
            Some(dir.as_path()),
            "in the private download dir"
        );
    }

    #[test]
    fn a_bvid_cannot_escape_the_download_dir() {
        let dir = paths::video_dir();
        let (path, _) = file_paths(&dir, &ContentId::bilibili("../../evil", 1), 1, 32);
        assert_eq!(
            path.parent(),
            Some(dir.as_path()),
            "the file must stay in the private download dir"
        );
        assert!(!path.to_string_lossy().contains(".."));
    }

    #[test]
    fn a_local_file_is_found_for_its_video() {
        let dir = std::env::temp_dir().join(format!("biliterm-find-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let id = ContentId::bilibili("BV1xx411c7mD", 1);
        let (path, _) = file_paths(&dir, &id, 0, 32);
        std::fs::write(&path, b"video").expect("write video");
        assert_eq!(
            find_in(&dir, &id, 2, 64),
            Some(path),
            "a file saved for the video should be found even from another part/quality"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn saved_files_are_recognised_by_their_video() {
        let dir = std::env::temp_dir().join(format!("biliterm-saved-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let id = ContentId::bilibili("BV1xx411c7mD", 1);
        let (path, _) = file_paths(&dir, &id, 1, 80);
        std::fs::write(&path, b"video").expect("write video");
        let (other, _) = file_paths(&dir, &id, 2, 80);
        std::fs::write(&other, b"video").expect("write second part");
        let ids = saved(&dir);
        assert_eq!(ids.len(), 1);
        assert_eq!(ids[0].display(), "BV1xx411c7mD");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
