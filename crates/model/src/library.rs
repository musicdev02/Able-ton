//! Index of files on disk for the Browser: audio, MIDI and Sets.

use std::path::{Path, PathBuf};

/// What a library item is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemKind {
    Audio,
    Midi,
    Set,
    /// A device preset file: `<device>-preset.ablt` holding one DeviceState as JSON.
    Preset,
    Other,
}

impl ItemKind {
    pub fn label(self) -> &'static str {
        match self {
            ItemKind::Audio => "audio",
            ItemKind::Midi => "midi",
            ItemKind::Set => "set",
            ItemKind::Preset => "preset",
            ItemKind::Other => "file",
        }
    }

    fn from_path(path: &Path) -> Self {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase());
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        match ext.as_deref() {
            Some("wav") | Some("aif") | Some("aiff") | Some("flac") | Some("mp3") => {
                ItemKind::Audio
            }
            Some("mid") | Some("midi") => ItemKind::Midi,
            Some("ablt") if stem.ends_with("-preset") => ItemKind::Preset,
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
    /// Top-level folder under the indexed root (the item's pack), if any.
    pub pack: Option<String>,
    /// Filename tokens (split on `-`/`_`, lowercased) usable as tags.
    pub tags: Vec<String>,
}

fn tags_of(name: &str) -> Vec<String> {
    let stem = Path::new(name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(name);
    stem.split(['-', '_'])
        .map(|t| t.trim().to_ascii_lowercase())
        .filter(|t| !t.is_empty())
        .collect()
}

/// Walk `root` and list the files it holds. Hidden entries and folders deeper than `depth` are
/// skipped. The result is sorted by name. An item's pack is the top-level
/// folder under `root` it lives in (ours is the only pack notion), and its
/// tags are the filename tokens from [`tags_of`].
pub fn index(root: &Path) -> Vec<Item> {
    let mut out = Vec::new();
    walk(root, 0, 8, None, &mut out);
    out.sort_by_key(|item| item.name.to_lowercase());
    out
}

fn walk(dir: &Path, depth: usize, max: usize, pack: Option<String>, out: &mut Vec<Item>) {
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
            Ok(kind) if kind.is_dir() => {
                let child_pack = if depth == 0 {
                    Some(name.clone())
                } else {
                    pack.clone()
                };
                walk(&path, depth + 1, max, child_pack, out)
            }
            Ok(kind) if kind.is_file() => {
                let bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
                out.push(Item {
                    tags: tags_of(&name),
                    kind: ItemKind::from_path(&path),
                    pack: pack.clone(),
                    name,
                    path,
                    bytes,
                });
            }
            _ => {}
        }
    }
}

/// Sorted unique pack names present in the items.
pub fn packs(items: &[Item]) -> Vec<String> {
    let mut out: Vec<String> = items.iter().filter_map(|i| i.pack.clone()).collect();
    out.sort();
    out.dedup();
    out
}

/// Sorted unique tags present in the items.
pub fn tags(items: &[Item]) -> Vec<String> {
    let mut out: Vec<String> = items.iter().flat_map(|i| i.tags.clone()).collect();
    out.sort();
    out.dedup();
    out
}

/// Items in one pack; an empty pack name selects loose (packless) items.
pub fn filter_pack<'a>(items: &'a [Item], pack: &str) -> Vec<&'a Item> {
    if pack.is_empty() {
        items.iter().filter(|i| i.pack.is_none()).collect()
    } else {
        items
            .iter()
            .filter(|i| i.pack.as_deref() == Some(pack))
            .collect()
    }
}

/// Items carrying a tag (case-insensitive exact token match).
pub fn filter_tag<'a>(items: &'a [Item], tag: &str) -> Vec<&'a Item> {
    let tag = tag.trim().to_ascii_lowercase();
    if tag.is_empty() {
        return items.iter().collect();
    }
    items
        .iter()
        .filter(|i| i.tags.iter().any(|t| t == &tag))
        .collect()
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
    fn packs_tags_and_preset_files_are_indexed() {
        let dir = temp_dir("packs");
        std::fs::write(dir.join("loose-loop.wav"), b"x").unwrap();
        std::fs::create_dir_all(dir.join("DeepPack")).unwrap();
        std::fs::write(dir.join("DeepPack").join("kick-deep.wav"), b"x").unwrap();
        std::fs::create_dir_all(dir.join("DeepPack").join("sub")).unwrap();
        std::fs::write(dir.join("DeepPack").join("sub").join("pad_soft.wav"), b"x").unwrap();
        std::fs::write(dir.join("DeepPack").join("utility-preset.ablt"), b"{}").unwrap();
        let items = index(&dir);
        assert_eq!(packs(&items), vec!["DeepPack".to_string()]);
        let kick = items.iter().find(|i| i.name == "kick-deep.wav").unwrap();
        assert_eq!(kick.pack.as_deref(), Some("DeepPack"));
        assert_eq!(kick.tags, vec!["kick".to_string(), "deep".to_string()]);
        let pad = items.iter().find(|i| i.name == "pad_soft.wav").unwrap();
        assert_eq!(pad.pack.as_deref(), Some("DeepPack"));
        assert_eq!(pad.tags, vec!["pad".to_string(), "soft".to_string()]);
        let preset = items
            .iter()
            .find(|i| i.name == "utility-preset.ablt")
            .unwrap();
        assert_eq!(preset.kind, ItemKind::Preset);
        let loose = items.iter().find(|i| i.name == "loose-loop.wav").unwrap();
        assert_eq!(loose.pack, None);
        assert_eq!(filter_pack(&items, "").len(), 1);
        assert_eq!(filter_pack(&items, "DeepPack").len(), 3);
        assert_eq!(filter_tag(&items, "DEEP").len(), 1);
        assert_eq!(filter_tag(&items, "soft").len(), 1);
        assert_eq!(filter_tag(&items, "").len(), items.len());
        assert!(tags(&items).contains(&"kick".to_string()));
    }

    #[test]
    fn kinds_come_from_the_extension() {
        assert_eq!(ItemKind::from_path(Path::new("a.WAV")), ItemKind::Audio);
        assert_eq!(ItemKind::from_path(Path::new("a.midi")), ItemKind::Midi);
        assert_eq!(ItemKind::from_path(Path::new("a.als")), ItemKind::Set);
        assert_eq!(
            ItemKind::from_path(Path::new("utility-preset.ablt")),
            ItemKind::Preset
        );
        assert_eq!(ItemKind::from_path(Path::new("a.txt")), ItemKind::Other);
    }
}
