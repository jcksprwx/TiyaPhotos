//! Virtualized gallery layout, sorting, filtering, search, and multi-select state for Tiya Photos.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::PathBuf;
use tiya_core::{Dimensions, ImageFormat};

/// Gallery sort criterion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SortBy {
    #[default]
    DateModified,
    Name,
    FileSize,
    Resolution,
}

/// Sort direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SortOrder {
    #[default]
    Descending,
    Ascending,
}

/// Lightweight indexed photo record used by the virtualized gallery grid.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GalleryItem {
    pub path: PathBuf,
    pub file_name: String,
    pub format: ImageFormat,
    pub file_size: u64,
    pub dimensions: Option<Dimensions>,
    pub modified_unix_secs: i64,
    pub is_favorite: bool,
    pub is_trashed: bool,
}

/// Section-level filter applied before search & sort.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum GalleryFilter {
    #[default]
    ActiveLibrary,
    FavoritesOnly,
    TrashedOnly,
    Folder(PathBuf),
}

/// Filter and sort `items`, returning indices into `items`.
pub fn filter_and_sort(
    items: &[GalleryItem],
    filter: &GalleryFilter,
    search_query: &str,
    sort_by: SortBy,
    sort_order: SortOrder,
) -> Vec<usize> {
    let q = search_query.trim().to_ascii_lowercase();

    let mut indices: Vec<usize> = items
        .iter()
        .enumerate()
        .filter(|(_, item)| {
            let section_ok = match filter {
                GalleryFilter::ActiveLibrary => !item.is_trashed,
                GalleryFilter::FavoritesOnly => !item.is_trashed && item.is_favorite,
                GalleryFilter::TrashedOnly => item.is_trashed,
                GalleryFilter::Folder(dir) => !item.is_trashed && item.path.starts_with(dir),
            };
            if !section_ok {
                return false;
            }
            if q.is_empty() {
                return true;
            }
            item.file_name.to_ascii_lowercase().contains(&q)
                || item.format.display_name().to_ascii_lowercase().contains(&q)
        })
        .map(|(idx, _)| idx)
        .collect();

    indices.sort_by(|&a, &b| {
        let ia = &items[a];
        let ib = &items[b];
        let ord = match sort_by {
            SortBy::DateModified => ia.modified_unix_secs.cmp(&ib.modified_unix_secs),
            SortBy::Name => cmp_ascii_ignore_case(&ia.file_name, &ib.file_name),
            SortBy::FileSize => ia.file_size.cmp(&ib.file_size),
            SortBy::Resolution => {
                let pa = ia
                    .dimensions
                    .map(|d| d.width as u64 * d.height as u64)
                    .unwrap_or(0);
                let pb = ib
                    .dimensions
                    .map(|d| d.width as u64 * d.height as u64)
                    .unwrap_or(0);
                pa.cmp(&pb)
            }
        };
        match sort_order {
            SortOrder::Ascending => ord,
            SortOrder::Descending => ord.reverse(),
        }
    });

    indices
}

#[inline]
fn cmp_ascii_ignore_case(a: &str, b: &str) -> std::cmp::Ordering {
    for (ca, cb) in a.bytes().zip(b.bytes()) {
        let ord = ca.to_ascii_lowercase().cmp(&cb.to_ascii_lowercase());
        if ord != std::cmp::Ordering::Equal {
            return ord;
        }
    }
    a.len().cmp(&b.len())
}

/// Multi-select state for the gallery grid.
#[derive(Debug, Clone, Default)]
pub struct SelectionState {
    pub selected: HashSet<PathBuf>,
    pub anchor_index: Option<usize>,
}

impl SelectionState {
    pub fn select_single(&mut self, index: usize, path: PathBuf) {
        self.selected.clear();
        self.selected.insert(path);
        self.anchor_index = Some(index);
    }

    pub fn toggle(&mut self, index: usize, path: PathBuf) {
        if !self.selected.remove(&path) {
            self.selected.insert(path);
        }
        self.anchor_index = Some(index);
    }

    pub fn select_range(&mut self, target_index: usize, visible_paths: &[PathBuf]) {
        let anchor = self.anchor_index.unwrap_or(0).min(visible_paths.len().saturating_sub(1));
        let (start, end) = if anchor <= target_index {
            (anchor, target_index)
        } else {
            (target_index, anchor)
        };
        for idx in start..=end {
            if let Some(p) = visible_paths.get(idx) {
                self.selected.insert(p.clone());
            }
        }
    }

    pub fn clear(&mut self) {
        self.selected.clear();
        self.anchor_index = None;
    }
}

/// Computes the visible item range for a virtualized thumbnail grid.
pub fn visible_range(
    scroll_offset_y: f32,
    viewport_height: f32,
    row_height: f32,
    columns: usize,
    total_items: usize,
    overscan_rows: usize,
) -> std::ops::Range<usize> {
    if total_items == 0 || columns == 0 || row_height <= 0.0 {
        return 0..0;
    }
    let first_row = (scroll_offset_y / row_height).floor().max(0.0) as usize;
    let visible_rows = (viewport_height / row_height).ceil().max(1.0) as usize;

    let start_row = first_row.saturating_sub(overscan_rows);
    let end_row = first_row + visible_rows + overscan_rows;

    let start_idx = (start_row * columns).min(total_items);
    let end_idx = (end_row * columns).min(total_items);
    start_idx..end_idx
}

/// Detect exact duplicate files by grouping on `file_size` first, then verifying with BLAKE3.
pub fn find_duplicate_groups(items: &[GalleryItem]) -> Vec<Vec<PathBuf>> {
    use std::collections::HashMap;
    use std::io::Read;

    let mut by_size: HashMap<u64, Vec<&PathBuf>> = HashMap::new();
    for item in items.iter().filter(|i| !i.is_trashed && i.file_size > 0) {
        by_size.entry(item.file_size).or_default().push(&item.path);
    }

    let mut by_hash: HashMap<blake3::Hash, Vec<PathBuf>> = HashMap::new();
    for (_size, paths) in by_size {
        if paths.len() < 2 {
            continue;
        }
        for path in paths {
            if let Ok(mut file) = std::fs::File::open(path) {
                let mut hasher = blake3::Hasher::new();
                let mut buf = [0u8; 65536];
                let mut ok = true;
                loop {
                    match file.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            hasher.update(&buf[..n]);
                        }
                        Err(_) => {
                            ok = false;
                            break;
                        }
                    }
                }
                if ok {
                    by_hash
                        .entry(hasher.finalize())
                        .or_default()
                        .push(path.clone());
                }
            }
        }
    }

    by_hash
        .into_values()
        .filter(|group| group.len() > 1)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_items(count: usize) -> Vec<GalleryItem> {
        (0..count)
            .map(|i| GalleryItem {
                path: PathBuf::from(format!("photo_{i:05}.jpg")),
                file_name: format!("photo_{i:05}.jpg"),
                format: ImageFormat::Jpeg,
                file_size: (i as u64 + 1) * 1024,
                dimensions: Some(Dimensions::new(1920, 1080)),
                modified_unix_secs: i as i64,
                is_favorite: i % 10 == 0,
                is_trashed: false,
            })
            .collect()
    }

    #[test]
    fn visible_range_windows_large_gallery() {
        let range = visible_range(400.0, 600.0, 200.0, 5, 50_000, 1);
        assert_eq!(range, 5..30);
    }

    #[test]
    fn filter_and_sort_scales_to_50k_items() {
        let items = make_items(50_000);
        let favs = filter_and_sort(
            &items,
            &GalleryFilter::FavoritesOnly,
            "photo_00",
            SortBy::Name,
            SortOrder::Ascending,
        );
        assert_eq!(favs.len(), 100);
        assert_eq!(items[favs[0]].file_name, "photo_00000.jpg");
    }

    #[test]
    fn multi_select_range_and_toggle_work() {
        let paths: Vec<PathBuf> = (0..5).map(|i| PathBuf::from(format!("{i}.jpg"))).collect();
        let mut sel = SelectionState::default();
        sel.select_single(1, paths[1].clone());
        sel.select_range(3, &paths);
        assert_eq!(sel.selected.len(), 3);
        sel.toggle(2, paths[2].clone());
        assert_eq!(sel.selected.len(), 2);
    }

    #[test]
    fn duplicate_detection_finds_identical_files() {
        let dir = std::env::temp_dir().join("tiya_photos_dedup_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");

        let a = dir.join("a.jpg");
        let b = dir.join("b.jpg");
        let c = dir.join("c.jpg");
        std::fs::write(&a, b"SAME_CONTENT_123").expect("write a");
        std::fs::write(&b, b"SAME_CONTENT_123").expect("write b");
        std::fs::write(&c, b"DIFF_CONTENT_456").expect("write c");

        let items = vec![a.clone(), b.clone(), c.clone()]
            .into_iter()
            .map(|p| GalleryItem {
                file_name: p.file_name().unwrap().to_string_lossy().into_owned(),
                path: p,
                format: ImageFormat::Jpeg,
                file_size: 16,
                dimensions: None,
                modified_unix_secs: 0,
                is_favorite: false,
                is_trashed: false,
            })
            .collect::<Vec<_>>();

        let groups = find_duplicate_groups(&items);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].len(), 2);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
