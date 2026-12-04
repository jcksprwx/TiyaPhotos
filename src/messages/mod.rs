use crate::services::updater::UpdateInfo;
use crate::services::{LoadedPhoto, LoadedThumbnail};
use crate::settings::UpdateChannel;
use crate::state::NavSection;
use crate::theme::{AccentColor, ThemeMode};
use std::path::PathBuf;
use tiya_database::{AlbumRecord, Database};
use tiya_editor::EditAdjustments;
use tiya_gallery::{GalleryItem, SortBy};
use tiya_viewer::ViewerBackground;

#[derive(Debug, Clone)]
pub enum Message {
    DatabaseReady(Result<(Database, Vec<GalleryItem>, Vec<AlbumRecord>, Option<String>), String>),
    RecentLoaded(Vec<GalleryItem>),
    AlbumsLoaded(Vec<AlbumRecord>),
    NewAlbumNameChanged(String),
    CreateAlbum,
    AddSelectedToAlbum(i64),
    ScanDuplicates,
    DuplicatesFound(Vec<Vec<PathBuf>>),
    Navigate(NavSection),
    SearchChanged(String),
    SortChanged(SortBy),
    ToggleSortOrder,
    SetThemeMode(ThemeMode),
    SetAccentColor(AccentColor),
    SetThumbnailSize(u32),
    SetCacheMaxMb(u64),
    SetSlideshowInterval(u64),
    SetViewerBackground(ViewerBackground),
    ResetSettings,
    ClearDiskCache,
    // Gallery & Scanning
    OpenFolderDialog,
    FolderPicked(Option<PathBuf>),
    FolderScanned(Vec<GalleryItem>),
    GalleryScrolled(f32),
    ThumbnailLoaded(Option<LoadedThumbnail>),
    GallerySelectItem(usize, PathBuf),
    GalleryToggleSelect(usize, PathBuf),
    GalleryOpenViewer(PathBuf),
    ToggleFavoriteSelected,
    MoveSelectedToTrash,
    ClearSelection,
    // Viewer & File Opening
    OpenFileDialog,
    OpenPhotoPath(Option<PathBuf>),
    PreviewDecoded(Option<(PathBuf, tiya_core::Dimensions, Vec<u8>)>),
    PhotoDecoded(Result<LoadedPhoto, String>),
    ExitViewer,
    ViewerNext,
    ViewerPrev,
    ViewerFirst,
    ViewerLast,
    ViewerSelectIndex(usize),
    ViewerZoomAt {
        factor: f32,
        cursor_x: f32,
        cursor_y: f32,
    },
    ViewerZoomStep(f32),
    ViewerPan {
        dx: f32,
        dy: f32,
    },
    ViewerFit,
    ViewerActualSize,
    ViewerRotateLeft,
    ViewerRotateRight,
    ViewerFlipHorizontal,
    ViewerFlipVertical,
    ViewerToggleSlideshow,
    ViewerToggleFilmstrip,
    ViewerToggleFullscreen,
    ViewerToggleInfo,
    ViewerHudHover(bool),
    SlideshowTick,
    AnimationTick,
    // Editor
    EnterEditor,
    ExitEditor,
    EditorUpdate(EditAdjustments),
    EditorUndo,
    EditorRedo,
    EditorReset,
    EditorToggleBeforeAfter,
    EditorRendered(u64, u32, u32, Vec<u8>),
    EditorSaveCopyDialog,
    EditorExportPath(Option<PathBuf>),
    EditorExportFinished(Result<String, String>),
    // Windows Integration & Drag-and-Drop
    FileDropped(PathBuf),
    RegisterWindowsAssociations,
    UnregisterWindowsAssociations,
    WindowDrag,
    WindowMinimize,
    WindowToggleMaximize,
    WindowClose,
    ApplyBackdrop(u64),
    WindowOpened(iced::window::Id),
    ViewerFrameTick(std::time::Instant),
    // Auto-update
    SetUpdateChannel(UpdateChannel),
    CheckForUpdates,
    UpdateCheckFinished(Result<Option<UpdateInfo>, String>),
    DownloadAndInstallUpdate,
    UpdateDownloadFinished(Result<PathBuf, String>),
}
