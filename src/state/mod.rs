use crate::services::updater::UpdateInfo;
use crate::services::{default_disk_cache_dir, LoadedPhoto};
use crate::settings::{default_settings_path, load_settings_from, UserSettings};
use iced::widget::image as iced_image;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use tiya_cache::{DiskThumbnailCache, MemoryImageCache};
use tiya_core::{CancellationToken, Dimensions};
use tiya_database::{AlbumRecord, Database};
use tiya_editor::EditHistory;
use tiya_gallery::{GalleryItem, SelectionState, SortBy, SortOrder};
use tiya_viewer::ViewerSession;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NavSection {
    #[default]
    Home,
    Photos,
    Folders,
    Albums,
    Favorites,
    RecentlyViewed,
    Trash,
    Settings,
}

impl NavSection {
    pub fn label(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Photos => "Photos",
            Self::Folders => "Folders",
            Self::Albums => "Albums",
            Self::Favorites => "Favorites",
            Self::RecentlyViewed => "Recently Viewed",
            Self::Trash => "Trash",
            Self::Settings => "Settings",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Self::Home => "Your photos. Your memories. Your world.",
            Self::Photos => "All indexed photographs across your library",
            Self::Folders => "Browse monitored folders on your PC",
            Self::Albums => "Curated collections and smart albums",
            Self::Favorites => "Your starred photographs",
            Self::RecentlyViewed => "Quickly jump back to recent photos",
            Self::Trash => "Items moved to Trash from Tiya Photos",
            Self::Settings => "Appearance, cache, viewer, and shortcuts",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseTarget {
    ExitToLibrary,
    CloseWindow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ViewerTransition {
    #[default]
    Zoom,
    SlideNext,
    SlidePrev,
}

pub struct AppState {
    pub active_section: NavSection,
    pub launch_path: Option<PathBuf>,
    pub search_query: String,
    pub sort_by: SortBy,
    pub sort_order: SortOrder,
    pub settings: UserSettings,
    // Database & Library state
    pub db: Option<Database>,
    pub library_items: Vec<GalleryItem>,
    pub recent_items: Vec<GalleryItem>,
    pub albums: Vec<AlbumRecord>,
    pub new_album_name: String,
    pub duplicate_groups: Vec<Vec<PathBuf>>,
    pub active_folder: Option<PathBuf>,
    pub watcher: Option<notify::RecommendedWatcher>,
    pub is_scanning: bool,
    pub selection: SelectionState,
    pub thumbnails: HashMap<PathBuf, iced_image::Handle>,
    pub thumbnail_dimensions: HashMap<PathBuf, Dimensions>,
    pub pending_thumbnails: HashSet<PathBuf>,
    pub gallery_scroll_y: f32,
    pub disk_cache: Arc<DiskThumbnailCache>,
    pub disk_cache_bytes: u64,
    // Editor state
    pub in_editor: bool,
    pub edit_history: EditHistory,
    pub edited_image_handle: Option<iced_image::Handle>,
    pub editor_preview_rgba: Option<(Dimensions, Arc<Vec<u8>>)>,
    pub editor_render_seq: u64,
    pub editor_show_before: bool,
    pub editor_status: Option<String>,
    pub windows_status: Option<String>,
    // Auto-update state
    pub available_update: Option<UpdateInfo>,
    pub update_status: Option<String>,
    pub is_checking_update: bool,
    pub is_downloading_update: bool,
    // Viewer state
    pub in_viewer: bool,
    pub viewer_session: ViewerSession,
    pub active_photo: Option<LoadedPhoto>,
    pub active_image_handle: Option<iced_image::Handle>,
    pub active_image_dimensions: Dimensions,
    pub viewer_handle_cache: HashMap<PathBuf, (iced_image::Handle, Dimensions, bool)>,
    pub viewer_handle_order: VecDeque<PathBuf>,
    pub prev_viewer_snapshot: Option<(iced_image::Handle, Dimensions, bool)>,
    pub viewer_preview_path: Option<PathBuf>,
    pub section_anim_started: Option<std::time::Instant>,
    pub section_anim_progress: f32,
    pub viewer_backdrop_handle: Option<iced_image::Handle>,
    pub active_anim_frame: usize,
    pub viewer_open_progress: f32,
    pub viewer_open_started: Option<std::time::Instant>,
    pub viewer_last_frame: Option<std::time::Instant>,
    pub viewer_transition: ViewerTransition,
    pub viewer_hud_hovered: bool,
    pub viewer_hud_progress: f32,
    pub closing_target: Option<CloseTarget>,
    pub closing_started: Option<std::time::Instant>,
    pub app_open_started: Option<std::time::Instant>,
    pub app_open_progress: f32,
    pub show_info_panel: bool,
    pub viewer_error: Option<String>,
    pub decode_cancel: Option<CancellationToken>,
    pub preload_cancel: Option<CancellationToken>,
    pub active_is_full_res: bool,
    pub memory_cache: Arc<MemoryImageCache>,
}

impl Default for AppState {
    fn default() -> Self {
        #[cfg(not(test))]
        let settings = load_settings_from(&default_settings_path());
        #[cfg(test)]
        let settings = UserSettings::default();
        let cache_bytes = (settings.cache_max_mb as usize)
            .saturating_mul(1024 * 1024)
            .min(256 * 1024 * 1024);
        let disk_cache = Arc::new(DiskThumbnailCache::new(default_disk_cache_dir()));
        let disk_cache_bytes = disk_cache.total_bytes();
        Self {
            active_section: NavSection::default(),
            launch_path: None,
            search_query: String::new(),
            sort_by: SortBy::default(),
            sort_order: SortOrder::default(),
            settings,
            db: None,
            library_items: Vec::new(),
            recent_items: Vec::new(),
            albums: Vec::new(),
            new_album_name: String::new(),
            duplicate_groups: Vec::new(),
            active_folder: None,
            watcher: None,
            is_scanning: false,
            selection: SelectionState::default(),
            thumbnails: HashMap::new(),
            thumbnail_dimensions: HashMap::new(),
            pending_thumbnails: HashSet::new(),
            gallery_scroll_y: 0.0,
            disk_cache,
            disk_cache_bytes,
            in_editor: false,
            edit_history: EditHistory::default(),
            edited_image_handle: None,
            editor_preview_rgba: None,
            editor_render_seq: 0,
            editor_show_before: false,
            editor_status: None,
            windows_status: None,
            available_update: None,
            update_status: None,
            is_checking_update: false,
            is_downloading_update: false,
            in_viewer: false,
            viewer_session: ViewerSession::default(),
            active_photo: None,
            active_image_handle: None,
            active_image_dimensions: Dimensions::new(1, 1),
            viewer_handle_cache: HashMap::new(),
            viewer_handle_order: VecDeque::new(),
            prev_viewer_snapshot: None,
            viewer_preview_path: None,
            section_anim_started: None,
            section_anim_progress: 1.0,
            viewer_backdrop_handle: None,
            active_anim_frame: 0,
            viewer_open_progress: 1.0,
            viewer_open_started: None,
            viewer_last_frame: None,
            viewer_transition: ViewerTransition::Zoom,
            viewer_hud_hovered: false,
            viewer_hud_progress: 0.0,
            closing_target: None,
            closing_started: None,
            app_open_started: Some(std::time::Instant::now()),
            app_open_progress: 0.0,
            show_info_panel: false,
            viewer_error: None,
            decode_cancel: None,
            preload_cancel: None,
            active_is_full_res: false,
            memory_cache: Arc::new(MemoryImageCache::new(cache_bytes, 256)),
        }
    }
}
