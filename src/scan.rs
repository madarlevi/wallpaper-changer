//! Turns a mode folder into groups of images.
//!
//! ```text
//! Filmek-sorozatok/          <- mode folder
//! ├── Avatar/                <- group "Avatar"
//! │   ├── 1.png
//! │   └── extra/2.jpg        <- included when `recursive` is on
//! ├── Éhezők viadala/        <- group "Éhezők viadala"
//! └── loose.jpg              <- handled by `LooseImages`
//! ```

use crate::config::{LooseImages, Selection};
use std::path::{Path, PathBuf};

/// Max folder depth inside a group, protects against junction loops.
const MAX_DEPTH: usize = 16;

/// Group key used for the images that sit directly in the mode folder.
pub const ROOT_GROUP: &str = "";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    /// Subfolder name, [`ROOT_GROUP`] for loose images, or the file name with `EachOwnGroup`.
    pub key: String,
    /// Sorted list of image paths.
    pub images: Vec<PathBuf>,
}

impl Group {
    pub fn display_name(&self) -> &str {
        if self.key == ROOT_GROUP {
            "(a mappa saját képei)"
        } else {
            &self.key
        }
    }
}

/// Scans a mode folder. Groups are sorted by key; empty groups are kept so the UI can show them.
pub fn scan_mode(folder: &Path, sel: &Selection) -> std::io::Result<Vec<Group>> {
    let mut groups = Vec::new();
    let mut loose = Vec::new();

    for entry in std::fs::read_dir(folder)? {
        let Ok(entry) = entry else { continue };
        let path = entry.path();
        let Ok(meta) = std::fs::metadata(&path) else {
            continue;
        };
        if is_hidden(&path, &meta) {
            continue;
        }
        if meta.is_dir() {
            let mut images = Vec::new();
            collect_images(&path, sel, sel.recursive, 0, &mut images);
            images.sort();
            groups.push(Group {
                key: entry.file_name().to_string_lossy().into_owned(),
                images,
            });
        } else if meta.is_file() && is_image(&path, &sel.extensions) {
            loose.push(path);
        }
    }

    loose.sort();
    match sel.loose_images {
        LooseImages::SingleGroup if !loose.is_empty() => groups.push(Group {
            key: ROOT_GROUP.to_string(),
            images: loose,
        }),
        LooseImages::EachOwnGroup => {
            for img in loose {
                let key = img
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                groups.push(Group {
                    key,
                    images: vec![img],
                });
            }
        }
        _ => {}
    }

    groups.sort_by_key(|g| g.key.to_lowercase());
    Ok(groups)
}

fn collect_images(
    dir: &Path,
    sel: &Selection,
    recurse: bool,
    depth: usize,
    out: &mut Vec<PathBuf>,
) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = std::fs::metadata(&path) else {
            continue;
        };
        if is_hidden(&path, &meta) {
            continue;
        }
        if meta.is_file() {
            if is_image(&path, &sel.extensions) {
                out.push(path);
            }
        } else if meta.is_dir() && recurse && depth < MAX_DEPTH {
            collect_images(&path, sel, recurse, depth + 1, out);
        }
    }
}

/// `Group / file.png`, for tooltips, notifications and the settings window.
pub fn image_label(path: &Path) -> String {
    let file = path
        .file_name()
        .map(|f| f.to_string_lossy().into_owned())
        .unwrap_or_default();
    match path.parent().and_then(|p| p.file_name()) {
        Some(parent) => format!("{} / {file}", parent.to_string_lossy()),
        None => file,
    }
}

pub fn is_image(path: &Path, extensions: &[String]) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| extensions.iter().any(|x| x.eq_ignore_ascii_case(e)))
        .unwrap_or(false)
}

fn is_hidden(path: &Path, meta: &std::fs::Metadata) -> bool {
    let dot = path
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with('.'));
    dot || has_hidden_attribute(meta)
}

#[cfg(windows)]
fn has_hidden_attribute(meta: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const HIDDEN: u32 = 0x2;
    const SYSTEM: u32 = 0x4;
    meta.file_attributes() & (HIDDEN | SYSTEM) != 0
}

#[cfg(not(windows))]
fn has_hidden_attribute(_meta: &std::fs::Metadata) -> bool {
    false
}
