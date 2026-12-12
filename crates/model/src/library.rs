//! Index of files on disk for the Browser: audio, MIDI and Sets.

use std::path::{Path, PathBuf};

/// What a library item is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemKind {
    Audio,
    Midi,
    Set,
    Other,
}

impl ItemKind {
    pub fn label(self) -> &'static str {
        match self {
            ItemKind::Audio => "audio",
            ItemKind::Midi => "midi",
            ItemKind::Set => "set",
            ItemKind::Other => "file",
        }
    }

    fn from_path(path: &Path) -> Self {
        match path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .as_deref()
        {
            Some("wav") | Some("aif") | Some("aiff") | Some("flac") | Some("mp3") => {
                ItemKind::Audio
            }
            Some("mid") | Some("midi") => ItemKind::Midi,
            Some("ablt") | Some("als") => ItemKind::Set,
            _ => ItemKind::Other,
        }
    }
}

/// One file in the library.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub name: String,
    pub path: PathBuf,
    pub kind: ItemKind,
    pub bytes: u64,
}

/// Walk `root` and list the files it holds. Hidden entries and folders deeper than `depth` are
/// skipped. The result is sorted by name.
pub fn index(root: &Path) -> Vec<Item> {
    let mut out = Vec::new();
    walk(root, 0, 8, &mut out);
    out.sort_by_key(|item| item.name.to_lowercase());
    out
}

fn walk(dir: &Path, depth: usize, max: usize, out: &mut Vec<Item>) {
    if depth > max {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => walk(&path, depth + 1, max, out),
            Ok(kind) if kind.is_file() => {
                let bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
                out.push(Item {
                    name,
                    kind: ItemKind::from_path(&path),
                    path,
                    bytes,
                });
            }
            _ => {}
        }
    }
}

/// Case-insensitive substring search over names and paths.
pub fn search<'a>(items: &'a [Item], query: &str) -> Vec<&'a Item> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return items.iter().collect();
    }
    items
        .iter()
        .filter(|item| {
            item.name.to_lowercase().contains(&query)
                || item.path.to_string_lossy().to_lowercase().contains(&query)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ableton-library-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        dir
    }

    #[test]
    fn index_finds_files_and_search_filters_them() {
        let dir = temp_dir("index");
        std::fs::write(dir.join("kick.wav"), b"x").unwrap();
        std::fs::write(dir.join("hook.mid"), b"x").unwrap();
        std::fs::write(dir.join("sub").join("song.ablt"), b"x").unwrap();
        std::fs::write(dir.join(".hidden.wav"), b"x").unwrap();
        let items = index(&dir);
        assert_eq!(items.len(), 3, "{items:?}");
        assert_eq!(items[0].kind, ItemKind::Midi);
        assert_eq!(search(&items, "kick").len(), 1);
        assert_eq!(search(&items, "sub").len(), 1);
        assert_eq!(search(&items, "").len(), 3);
        assert_eq!(search(&items, "zzz").len(), 0);
    }

    #[test]
    fn a_thousand_items_index_under_a_second() {
        let dir = temp_dir("thousand");
        for i in 0..1000 {
            std::fs::write(dir.join(format!("item{i:04}.wav")), b"x").unwrap();
        }
        let start = std::time::Instant::now();
        let items = index(&dir);
        let elapsed = start.elapsed();
        assert_eq!(items.len(), 1000);
        assert!(
            elapsed < std::time::Duration::from_secs(1),
            "index took {elapsed:?}"
        );
    }

    #[test]
    fn kinds_come_from_the_extension() {
        assert_eq!(ItemKind::from_path(Path::new("a.WAV")), ItemKind::Audio);
        assert_eq!(ItemKind::from_path(Path::new("a.midi")), ItemKind::Midi);
        assert_eq!(ItemKind::from_path(Path::new("a.als")), ItemKind::Set);
        assert_eq!(ItemKind::from_path(Path::new("a.txt")), ItemKind::Other);
    }
}
