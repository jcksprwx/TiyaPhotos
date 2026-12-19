use crate::messages::Message;
use crate::services::updater::{check_for_updates, download_and_launch_update, CURRENT_VERSION};
use crate::services::{
    decode_photo_async, decode_preview_async, default_database_path, discover_folder_images,
    load_thumbnail_async, preload_display_async, scan_folder_async, start_folder_watcher,
};
use crate::settings::{default_settings_path, save_settings_to, UpdateChannel, UserSettings};
use crate::state::{AppState, CloseTarget, NavSection, ViewerTransition};
use chrono::Utc;
use iced::keyboard;
use iced::widget::image as iced_image;
use iced::window;
use iced::{Element, Subscription, Task, Theme};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tiya_core::{CancellationToken, Dimensions};
use tiya_database::Database;
use tiya_editor::{
    apply_adjustments, export_rgba_to_path, make_editor_preview, transform_rgba, EditHistory,
};
use tiya_gallery::{
    filter_and_sort, find_duplicate_groups, visible_range, GalleryFilter, SortOrder,
};
use tiya_viewer::{ViewerBackground, ViewerSession, ViewportTransform};
use tiya_windows::{
    capture_blurred_backdrop, fit_window_to_work_area, restore_windowed_bounds, LaunchArgs,
};

pub struct TiyaPhotosApp {
    state: AppState,
}

impl TiyaPhotosApp {
    pub fn boot(launch_args: LaunchArgs) -> (Self, Task<Message>) {
        let mut state = AppState::default();
        state.launch_path = launch_args.initial_path.clone();
        let mut app = Self { state };

        let db_task = Task::perform(
            async {
                let db = Database::connect(&default_database_path())
                    .await
                    .map_err(|e| e.to_string())?;
                let photos = db.list_all_photos().await.unwrap_or_default();
                let albums = db.list_albums().await.unwrap_or_default();
                let settings_json = db.load_settings_json().await.unwrap_or(None);
                Ok((db, photos, albums, settings_json))
            },
            Message::DatabaseReady,
        );

        let backdrop_task = window::oldest().and_then(|id| {
            window::raw_id::<Message>(id).map(Message::ApplyBackdrop)
        });
        let update_task = Task::perform(
            check_for_updates(app.state.settings.update_channel),
            Message::UpdateCheckFinished,
        );

        let open_task = if let Some(path) = launch_args.initial_path {
            app.open_path(path)
        } else {
            Task::none()
        };

        (app, Task::batch([db_task, backdrop_task, update_task, open_task]))
    }

    fn persist_settings(&self) -> Task<Message> {
        #[cfg(not(test))]
        save_settings_to(&default_settings_path(), &self.state.settings);
        let Some(db) = self.state.db.clone() else {
            return Task::none();
        };
        let Ok(json) = serde_json::to_string(&self.state.settings) else {
            return Task::none();
        };
        Task::perform(
            async move {
                let _ = db.save_settings_json(&json).await;
            },
            |_| Message::AnimationTick,
        )
    }

    fn cache_viewer_handle(
        &mut self,
        path: PathBuf,
        handle: iced_image::Handle,
        dims: Dimensions,
        is_full_res: bool,
    ) {
        if !self.state.viewer_handle_cache.contains_key(&path) {
            if self.state.viewer_handle_order.len() >= 12 {
                if let Some(old) = self.state.viewer_handle_order.pop_front() {
                    self.state.viewer_handle_cache.remove(&old);
                }
            }
            self.state.viewer_handle_order.push_back(path.clone());
        }
        self.state
            .viewer_handle_cache
            .insert(path, (handle, dims, is_full_res));
    }

    fn upgrade_to_full_res_if_needed(&mut self) {
        if self.state.active_is_full_res {
            return;
        }
        let Some(photo) = &self.state.active_photo else {
            return;
        };
        let t = self.state.viewer_session.transform;
        let (dims, rgba) = if t.rotation_quarters.rem_euclid(4) != 0
            || t.flip_horizontal
            || t.flip_vertical
        {
            transform_rgba(
                &photo.rgba8,
                photo.dimensions,
                t.rotation_quarters,
                t.flip_horizontal,
                t.flip_vertical,
            )
        } else if photo.dimensions.width > 8192 || photo.dimensions.height > 8192 {
            make_editor_preview(&photo.rgba8, photo.dimensions, 8192)
        } else {
            (photo.dimensions, photo.rgba8.as_ref().clone())
        };
        let (dims, rgba) = if dims.width > 8192 || dims.height > 8192 {
            make_editor_preview(&rgba, dims, 8192)
        } else {
            (dims, rgba)
        };
        let handle = iced_image::Handle::from_rgba(dims.width, dims.height, rgba);
        self.state.active_is_full_res = true;
        self.state.active_image_dimensions = dims;
        self.state.active_image_handle = Some(handle);
    }

    fn schedule_neighbor_preload(&mut self) -> Task<Message> {
        if let Some(prev) = self.state.preload_cancel.take() {
            prev.cancel();
        }
        let next_path = self
            .state
            .viewer_session
            .preload_neighbors()
            .into_iter()
            .find(|p| !self.state.viewer_handle_cache.contains_key(p));
        let Some(path) = next_path else {
            return Task::none();
        };
        let cancel = CancellationToken::new();
        self.state.preload_cancel = Some(cancel.clone());
        Task::perform(
            preload_display_async(path, cancel),
            Message::PreloadReady,
        )
    }

    fn rebuild_viewer_transformed_handle(&mut self) {
        let Some(photo) = &self.state.active_photo else {
            return;
        };
        let t = self.state.viewer_session.transform;
        let (dims, rgba) = transform_rgba(
            &photo.rgba8,
            photo.dimensions,
            t.rotation_quarters,
            t.flip_horizontal,
            t.flip_vertical,
        );
        let (dims, rgba) = if dims.width > 8192 || dims.height > 8192 {
            make_editor_preview(&rgba, dims, 8192)
        } else {
            (dims, rgba)
        };
        self.state.active_is_full_res = true;
        self.state.active_image_dimensions = dims;
        self.state.active_image_handle =
            Some(iced_image::Handle::from_rgba(dims.width, dims.height, rgba));
    }

    fn snapshot_outgoing_photo(&mut self) {
        self.state.prev_viewer_snapshot = self.state.active_image_handle.clone().map(|h| {
            (
                h,
                self.state.active_image_dimensions,
                self.state.viewer_session.fit_to_window,
            )
        });
    }

    fn open_path(&mut self, path: PathBuf) -> Task<Message> {
        self.state.viewer_session = ViewerSession::from_items(vec![path.clone()], 0);
        self.state.in_viewer = true;
        self.state.viewer_transition = ViewerTransition::Zoom;
        self.state.prev_viewer_snapshot = None;
        self.state.viewer_preview_path = None;
        self.state.viewer_hud_hovered = false;
        self.state.viewer_hud_progress = 0.0;

        let siblings_task = Task::perform(
            {
                let p = path.clone();
                async move {
                    let items = tokio::task::spawn_blocking(move || discover_folder_images(&p))
                        .await
                        .unwrap_or_default();
                    (path, items)
                }
            },
            |(p, items)| Message::FolderSiblingsDiscovered(p, items),
        );

        let mark_task = if let Some(db) = self.state.db.clone() {
            let p = self
                .state
                .viewer_session
                .current_path()
                .map(PathBuf::from)
                .unwrap_or_default();
            let now = Utc::now().timestamp();
            Task::perform(
                async move {
                    let _ = db.mark_viewed(&p, now).await;
                },
                |_| Message::AnimationTick,
            )
        } else {
            Task::none()
        };

        let fit_win = if self.state.viewer_backdrop_handle.is_none() {
            window::oldest().and_then(|id| window::raw_id::<Message>(id).map(Message::ApplyBackdrop))
        } else {
            Task::none()
        };
        Task::batch([
            self.load_current_viewer_photo(),
            siblings_task,
            mark_task,
            fit_win,
        ])
    }

    fn schedule_filmstrip_thumbnails(&mut self) -> Task<Message> {
        let session = &self.state.viewer_session;
        let len = session.items.len();
        if len == 0 {
            return Task::none();
        }
        let center = session.current_index.min(len - 1);
        let max_offset = 16usize.min(len);
        let mut ordered = Vec::with_capacity(max_offset * 2 + 1);
        ordered.push(center);
        for offset in 1..=max_offset {
            if center + offset < len {
                ordered.push(center + offset);
            }
            if let Some(left) = center.checked_sub(offset) {
                ordered.push(left);
            }
        }

        let mut tasks = Vec::new();
        for idx in ordered {
            if self.state.pending_thumbnails.len() >= 4 || tasks.len() >= 4 {
                break;
            }
            let path = &session.items[idx];
            if self.state.thumbnails.contains_key(path)
                || self.state.pending_thumbnails.contains(path)
            {
                continue;
            }
            self.state.pending_thumbnails.insert(path.clone());
            let p = path.clone();
            let cache = Arc::clone(&self.state.disk_cache);
            tasks.push(Task::perform(
                async move { load_thumbnail_async(p, 0, 128, cache).await },
                Message::ThumbnailLoaded,
            ));
        }
        Task::batch(tasks)
    }

    fn load_current_viewer_photo(&mut self) -> Task<Message> {
        if let Some(prev_cancel) = self.state.decode_cancel.take() {
            prev_cancel.cancel();
        }
        if let Some(prev_preload) = self.state.preload_cancel.take() {
            prev_preload.cancel();
        }

        let Some(path) = self.state.viewer_session.current_path().map(PathBuf::from) else {
            return Task::none();
        };

        let cancel = CancellationToken::new();
        self.state.decode_cancel = Some(cancel.clone());
        self.state.viewer_error = None;
        self.state.active_anim_frame = 0;
        if self
            .state
            .active_photo
            .as_ref()
            .is_some_and(|p| p.path != path)
        {
            self.state.active_photo = None;
        }

        let mut need_preview = false;
        if let Some((cached_handle, cached_dims, is_full)) =
            self.state.viewer_handle_cache.get(&path).cloned()
        {
            let fit = ViewportTransform::fit_zoom(cached_dims, (1100.0, 700.0));
            let mut t = ViewportTransform::default();
            t.zoom = fit;
            self.state.viewer_session.snap_transform(t);
            self.state.active_image_handle = Some(cached_handle);
            self.state.active_image_dimensions = cached_dims;
            self.state.active_is_full_res = is_full;
            self.state.viewer_preview_path = Some(path.clone());
            self.state.viewer_open_progress = 0.0;
            self.state.viewer_open_started = Some(std::time::Instant::now());
            self.state.viewer_last_frame = Some(std::time::Instant::now());
        } else if let Some(cached) = self.state.memory_cache.get_decoded(&path) {
            let fit = ViewportTransform::fit_zoom(cached.dimensions, (1100.0, 700.0));
            let mut t = ViewportTransform::default();
            t.zoom = fit;
            self.state.viewer_session.snap_transform(t);
            let handle = iced_image::Handle::from_rgba(
                cached.dimensions.width,
                cached.dimensions.height,
                cached.rgba8.as_ref().clone(),
            );
            self.cache_viewer_handle(path.clone(), handle.clone(), cached.dimensions, true);
            self.state.active_image_handle = Some(handle);
            self.state.active_image_dimensions = cached.dimensions;
            self.state.active_is_full_res = true;
            self.state.viewer_preview_path = Some(path.clone());
            self.state.viewer_open_progress = 0.0;
            self.state.viewer_open_started = Some(std::time::Instant::now());
            self.state.viewer_last_frame = Some(std::time::Instant::now());
        } else if let Some(thumb_handle) = self.state.thumbnails.get(&path) {
            if let Some(&thumb_dims) = self.state.thumbnail_dimensions.get(&path) {
                let fit = ViewportTransform::fit_zoom(thumb_dims, (1100.0, 700.0));
                let mut t = ViewportTransform::default();
                t.zoom = fit;
                self.state.viewer_session.snap_transform(t);
                self.state.active_image_dimensions = thumb_dims;
            }
            self.state.active_is_full_res = false;
            self.state.active_image_handle = Some(thumb_handle.clone());
            self.state.viewer_preview_path = Some(path.clone());
            self.state.viewer_open_progress = 0.0;
            self.state.viewer_open_started = Some(std::time::Instant::now());
            self.state.viewer_last_frame = Some(std::time::Instant::now());
        } else {
            self.state.active_is_full_res = false;
            self.state.viewer_preview_path = None;
            need_preview = true;
        }

        let cache = Arc::clone(&self.state.memory_cache);

        let decode_task = Task::perform(
            {
                let p = path.clone();
                let c = cancel.clone();
                async move {
                    decode_photo_async(p, cache, c)
                        .await
                        .map_err(|e| e.to_string())
                }
            },
            Message::PhotoDecoded,
        );

        let preview_task = if need_preview {
            Task::perform(
                decode_preview_async(path, cancel),
                Message::PreviewDecoded,
            )
        } else {
            Task::none()
        };

        Task::batch([preview_task, decode_task])
    }

    fn schedule_visible_thumbnails(&mut self) -> Task<Message> {
        let filter = match self.state.active_section {
            NavSection::Favorites => GalleryFilter::FavoritesOnly,
            NavSection::Trash => GalleryFilter::TrashedOnly,
            NavSection::Folders => match &self.state.active_folder {
                Some(dir) => GalleryFilter::Folder(dir.clone()),
                None => GalleryFilter::ActiveLibrary,
            },
            _ => GalleryFilter::ActiveLibrary,
        };

        let items_source = if self.state.active_section == NavSection::RecentlyViewed {
            &self.state.recent_items
        } else {
            &self.state.library_items
        };

        let indices = filter_and_sort(
            items_source,
            &filter,
            &self.state.search_query,
            self.state.sort_by,
            self.state.sort_order,
        );

        let cell_h = self.state.settings.thumbnail_size_px as f32 + 48.0 + 12.0;
        let vis = visible_range(self.state.gallery_scroll_y, 760.0, cell_h, 5, indices.len(), 2);

        let mut tasks = Vec::new();
        let max_dim = self.state.settings.thumbnail_size_px.max(128);

        for &item_idx in &indices[vis] {
            let item = &items_source[item_idx];
            if self.state.thumbnails.contains_key(&item.path)
                || self.state.pending_thumbnails.contains(&item.path)
            {
                continue;
            }
            self.state.pending_thumbnails.insert(item.path.clone());
            let path = item.path.clone();
            let mtime = item.modified_unix_secs;
            let cache = Arc::clone(&self.state.disk_cache);

            tasks.push(Task::perform(
                async move { load_thumbnail_async(path, mtime, max_dim, cache).await },
                Message::ThumbnailLoaded,
            ));

            if tasks.len() >= 12 {
                break;
            }
        }

        Task::batch(tasks)
    }

    fn render_editor_preview(&mut self) -> Task<Message> {
        let (src_dims, src_rgba) = if let Some((dims, rgba)) = &self.state.editor_preview_rgba {
            (*dims, Arc::clone(rgba))
        } else if let Some(photo) = &self.state.active_photo {
            (photo.dimensions, Arc::clone(&photo.rgba8))
        } else {
            return Task::none();
        };

        self.state.editor_render_seq = self.state.editor_render_seq.wrapping_add(1);
        let seq = self.state.editor_render_seq;
        let adj = *self.state.edit_history.current();

        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    let (dims, out) = apply_adjustments(&src_rgba, src_dims, &adj);
                    (dims.width, dims.height, out)
                })
                .await
                .unwrap_or((src_dims.width, src_dims.height, Vec::new()))
            },
            move |(w, h, rgba)| Message::EditorRendered(seq, w, h, rgba),
        )
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::DatabaseReady(Ok((db, photos, albums, settings_json))) => {
                self.state.db = Some(db);
                if self.state.library_items.is_empty() && !photos.is_empty() {
                    self.state.library_items = photos;
                }
                self.state.albums = albums;
                if let Some(json) = settings_json {
                    if !default_settings_path().exists() {
                        if let Ok(parsed) = serde_json::from_str::<UserSettings>(&json) {
                            self.state.settings = parsed;
                            save_settings_to(&default_settings_path(), &self.state.settings);
                        }
                    }
                }
                return self.schedule_visible_thumbnails();
            }
            Message::DatabaseReady(Err(err)) => {
                tracing::error!(%err, "Failed to initialize SQLite database");
            }
            Message::RecentLoaded(items) => {
                self.state.recent_items = items;
                return self.schedule_visible_thumbnails();
            }
            Message::AlbumsLoaded(albums) => {
                self.state.albums = albums;
            }
            Message::NewAlbumNameChanged(name) => {
                self.state.new_album_name = name;
            }
            Message::CreateAlbum => {
                let name = self.state.new_album_name.trim().to_string();
                if !name.is_empty() {
                    self.state.new_album_name.clear();
                    if let Some(db) = self.state.db.clone() {
                        let now = Utc::now().timestamp();
                        return Task::perform(
                            async move {
                                let _ = db.create_album(&name, now).await;
                                db.list_albums().await.unwrap_or_default()
                            },
                            Message::AlbumsLoaded,
                        );
                    }
                }
            }
            Message::AddSelectedToAlbum(album_id) => {
                if let Some(db) = self.state.db.clone() {
                    let paths: Vec<PathBuf> =
                        self.state.selection.selected.iter().cloned().collect();
                    return Task::perform(
                        async move {
                            for p in paths {
                                let _ = db.add_photo_to_album(album_id, &p).await;
                            }
                            db.list_albums().await.unwrap_or_default()
                        },
                        Message::AlbumsLoaded,
                    );
                }
            }
            Message::ScanDuplicates => {
                let items = self.state.library_items.clone();
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || find_duplicate_groups(&items))
                            .await
                            .unwrap_or_default()
                    },
                    Message::DuplicatesFound,
                );
            }
            Message::DuplicatesFound(groups) => {
                self.state.duplicate_groups = groups;
            }
            Message::Navigate(section) => {
                self.state.in_viewer = false;
                if self.state.active_section != section {
                    self.state.section_anim_started = Some(std::time::Instant::now());
                    self.state.section_anim_progress = 0.0;
                }
                self.state.active_section = section;
                if section == NavSection::RecentlyViewed {
                    if let Some(db) = self.state.db.clone() {
                        return Task::perform(
                            async move { db.list_recently_viewed(100).await.unwrap_or_default() },
                            Message::RecentLoaded,
                        );
                    }
                }
                return self.schedule_visible_thumbnails();
            }
            Message::SearchChanged(q) => {
                self.state.search_query = q;
                return self.schedule_visible_thumbnails();
            }
            Message::SortChanged(sort_by) => {
                self.state.sort_by = sort_by;
                return self.schedule_visible_thumbnails();
            }
            Message::ToggleSortOrder => {
                self.state.sort_order = match self.state.sort_order {
                    SortOrder::Descending => SortOrder::Ascending,
                    SortOrder::Ascending => SortOrder::Descending,
                };
                return self.schedule_visible_thumbnails();
            }
            Message::SetThemeMode(mode) => {
                self.state.settings.theme_mode = mode;
                return self.persist_settings();
            }
            Message::SetAccentColor(accent) => {
                self.state.settings.accent_color = accent;
                return self.persist_settings();
            }
            Message::SetThumbnailSize(px) => {
                self.state.settings.thumbnail_size_px = px.clamp(96, 360);
                return self.persist_settings();
            }
            Message::SetCacheMaxMb(mb) => {
                self.state.settings.cache_max_mb = mb.clamp(128, 8192);
                return self.persist_settings();
            }
            Message::SetSlideshowInterval(secs) => {
                self.state.settings.slideshow_interval_secs = secs.clamp(1, 30);
                return self.persist_settings();
            }
            Message::SetViewerBackground(bg) => {
                self.state.settings.viewer_background = bg;
                return self.persist_settings();
            }
            Message::SetViewerScreenFit(pct) => {
                self.state.settings.viewer_screen_fit_percent = pct.clamp(50, 100);
                return self.persist_settings();
            }
            Message::SetFilmstripThumbSize(px) => {
                self.state.settings.filmstrip_thumb_size_px = px.clamp(32, 100);
                return self.persist_settings();
            }
            Message::ResetSettings => {
                self.state.settings = UserSettings::default();
                return self.persist_settings();
            }
            Message::ClearDiskCache => {
                let _ = self.state.disk_cache.clear();
                self.state.thumbnails.clear();
                self.state.pending_thumbnails.clear();
                self.state.disk_cache_bytes = self.state.disk_cache.total_bytes();
            }

            // Gallery & Scanning
            Message::OpenFolderDialog => {
                return Task::perform(
                    async {
                        rfd::AsyncFileDialog::new()
                            .set_title("Select Photo Folder — Tiya Photos")
                            .pick_folder()
                            .await
                            .map(|f| f.path().to_path_buf())
                    },
                    Message::FolderPicked,
                );
            }
            Message::FolderPicked(Some(folder)) => {
                self.state.active_folder = Some(folder.clone());
                self.state.active_section = NavSection::Photos;
                self.state.is_scanning = true;
                self.state.in_viewer = false;
                self.state.watcher = start_folder_watcher(&folder, || {
                    tracing::debug!("Detected filesystem change in watched photo folder");
                });
                return Task::perform(scan_folder_async(folder), Message::FolderScanned);
            }
            Message::FolderPicked(None) => {}
            Message::FolderScanned(items) => {
                self.state.is_scanning = false;
                self.state.library_items = items.clone();
                self.state.selection.clear();
                self.state.gallery_scroll_y = 0.0;

                let db_task = if let Some(db) = self.state.db.clone() {
                    let folder = self.state.active_folder.clone();
                    let now = Utc::now().timestamp();
                    Task::perform(
                        async move {
                            if let Some(f) = folder {
                                let _ = db.upsert_folder(&f, now).await;
                            }
                            let _ = db.upsert_photos_batch(&items).await;
                        },
                        |_| Message::AnimationTick,
                    )
                } else {
                    Task::none()
                };

                return Task::batch([db_task, self.schedule_visible_thumbnails()]);
            }
            Message::GalleryScrolled(y) => {
                self.state.gallery_scroll_y = y;
                return self.schedule_visible_thumbnails();
            }
            Message::ThumbnailLoaded(Some(loaded)) => {
                self.state.pending_thumbnails.remove(&loaded.path);
                let handle = iced_image::Handle::from_rgba(
                    loaded.thumb.dimensions.width,
                    loaded.thumb.dimensions.height,
                    loaded.thumb.rgba8,
                );
                self.state
                    .thumbnail_dimensions
                    .insert(loaded.path.clone(), loaded.thumb.dimensions);
                self.state.thumbnails.insert(loaded.path, handle);
                self.state.disk_cache_bytes = self.state.disk_cache.total_bytes();
                if self.state.in_viewer {
                    return self.schedule_filmstrip_thumbnails();
                }
            }
            Message::ThumbnailLoaded(None) => {
                if self.state.in_viewer {
                    return self.schedule_filmstrip_thumbnails();
                }
            }
            Message::GallerySelectItem(idx, path) => {
                self.state.selection.select_single(idx, path);
            }
            Message::GalleryToggleSelect(idx, path) => {
                self.state.selection.toggle(idx, path);
            }
            Message::GalleryOpenViewer(path) => {
                return self.open_path(path);
            }
            Message::ToggleFavoriteSelected => {
                let mut updates = Vec::new();
                for item in &mut self.state.library_items {
                    if self.state.selection.selected.contains(&item.path) {
                        item.is_favorite = !item.is_favorite;
                        updates.push((item.path.clone(), item.is_favorite));
                    }
                }
                if let Some(db) = self.state.db.clone() {
                    return Task::perform(
                        async move {
                            for (p, fav) in updates {
                                let _ = db.set_favorite(&p, fav).await;
                            }
                        },
                        |_| Message::AnimationTick,
                    );
                }
            }
            Message::MoveSelectedToTrash => {
                let mut trashed_paths = Vec::new();
                for item in &mut self.state.library_items {
                    if self.state.selection.selected.contains(&item.path) {
                        item.is_trashed = true;
                        trashed_paths.push(item.path.clone());
                    }
                }
                self.state.selection.clear();
                if let Some(db) = self.state.db.clone() {
                    return Task::perform(
                        async move {
                            for p in trashed_paths {
                                let _ = db.set_trashed(&p, true).await;
                            }
                        },
                        |_| Message::AnimationTick,
                    );
                }
            }
            Message::ClearSelection => {
                self.state.selection.clear();
            }

            // Viewer & File Opening
            Message::OpenFileDialog => {
                return Task::perform(
                    async {
                        rfd::AsyncFileDialog::new()
                            .set_title("Open Photo — Tiya Photos")
                            .pick_file()
                            .await
                            .map(|f| f.path().to_path_buf())
                    },
                    Message::OpenPhotoPath,
                );
            }
            Message::OpenPhotoPath(Some(path)) => {
                return self.open_path(path);
            }
            Message::OpenPhotoPath(None) => {}
            Message::PreviewDecoded(Some((path, dims, rgba))) => {
                let handle = iced_image::Handle::from_rgba(dims.width, dims.height, rgba);
                if !self.state.thumbnails.contains_key(&path) {
                    self.state
                        .thumbnail_dimensions
                        .insert(path.clone(), dims);
                    self.state.thumbnails.insert(path.clone(), handle.clone());
                }
                if self.state.viewer_session.current_path() == Some(path.as_path())
                    && self.state.viewer_preview_path.as_ref() != Some(&path)
                {
                    let fit = ViewportTransform::fit_zoom(dims, (1100.0, 700.0));
                    let mut t = ViewportTransform::default();
                    t.zoom = fit;
                    self.state.viewer_session.snap_transform(t);
                    self.state.viewer_open_progress = 0.0;
                    self.state.viewer_open_started = Some(std::time::Instant::now());
                    self.state.viewer_last_frame = Some(std::time::Instant::now());
                    self.state.active_image_handle = Some(handle);
                    self.state.active_image_dimensions = dims;
                    self.state.viewer_preview_path = Some(path);
                }
            }
            Message::PreviewDecoded(None) => {}
            Message::PreloadReady(Some((path, dims, rgba))) => {
                if self.state.in_viewer
                    && !self
                        .state
                        .preload_cancel
                        .as_ref()
                        .is_some_and(|c| c.is_cancelled())
                {
                    let backfill_task = if !self.state.thumbnails.contains_key(&path)
                        && !self.state.pending_thumbnails.contains(&path)
                    {
                        self.state.pending_thumbnails.insert(path.clone());
                        let p = path.clone();
                        let src_rgba = rgba.clone();
                        let cache = Arc::clone(&self.state.disk_cache);
                        Task::perform(
                            async move {
                                tokio::task::spawn_blocking(move || {
                                    let (tdims, trgba) = make_editor_preview(&src_rgba, dims, 128);
                                    let thumb = tiya_cache::ThumbnailData {
                                        dimensions: tdims,
                                        rgba8: trgba,
                                    };
                                    let _ = cache.store(&p, 0, 128, &thumb);
                                    Some(crate::services::LoadedThumbnail { path: p, thumb })
                                })
                                .await
                                .ok()
                                .flatten()
                            },
                            Message::ThumbnailLoaded,
                        )
                    } else {
                        Task::none()
                    };
                    let handle = iced_image::Handle::from_rgba(dims.width, dims.height, rgba);
                    self.cache_viewer_handle(path, handle, dims, false);
                    return Task::batch([self.schedule_neighbor_preload(), backfill_task]);
                }
            }
            Message::PreloadReady(None) => {
                if self.state.in_viewer
                    && !self
                        .state
                        .preload_cancel
                        .as_ref()
                        .is_some_and(|c| c.is_cancelled())
                {
                    return self.schedule_neighbor_preload();
                }
            }
            Message::PhotoDecoded(Ok(loaded)) => {
                if self.state.viewer_session.current_path() == Some(loaded.path.as_path()) {
                    if self.state.viewer_session.fit_to_window {
                        let fit = ViewportTransform::fit_zoom(loaded.dimensions, (1100.0, 700.0));
                        let mut t = ViewportTransform::default();
                        t.zoom = fit;
                        self.state.viewer_session.snap_transform(t);
                    }
                    if self.state.viewer_preview_path.as_ref() != Some(&loaded.path) {
                        self.state.viewer_open_progress = 0.0;
                        self.state.viewer_open_started = Some(std::time::Instant::now());
                        self.state.viewer_last_frame = Some(std::time::Instant::now());
                    }
                    self.state.viewer_preview_path = Some(loaded.path.clone());

                    let is_full = loaded.display_rgba8.is_none() || !self.state.viewer_session.fit_to_window;
                    let (disp_dims, handle) = if is_full {
                        (
                            loaded.dimensions,
                            iced_image::Handle::from_rgba(
                                loaded.dimensions.width,
                                loaded.dimensions.height,
                                loaded.rgba8.as_ref().clone(),
                            ),
                        )
                    } else {
                        let disp_bytes = loaded
                            .display_rgba8
                            .as_ref()
                            .cloned()
                            .unwrap_or_else(|| loaded.rgba8.as_ref().clone());
                        (
                            loaded.display_dimensions,
                            iced_image::Handle::from_rgba(
                                loaded.display_dimensions.width,
                                loaded.display_dimensions.height,
                                disp_bytes,
                            ),
                        )
                    };
                    self.cache_viewer_handle(
                        loaded.path.clone(),
                        handle.clone(),
                        disp_dims,
                        is_full,
                    );
                    self.state.active_is_full_res = is_full;
                    self.state.active_image_handle = Some(handle);
                    self.state.active_image_dimensions = disp_dims;
                    self.state.active_photo = Some(loaded);
                    let t = self.state.viewer_session.transform;
                    if t.rotation_quarters.rem_euclid(4) != 0
                        || t.flip_horizontal
                        || t.flip_vertical
                    {
                        self.rebuild_viewer_transformed_handle();
                    }
                    self.state.viewer_error = None;
                    let preload_task = self.schedule_neighbor_preload();
                    let thumb_task = self.schedule_filmstrip_thumbnails();
                    let persist_thumb_task = if let Some(photo) = &self.state.active_photo {
                        if !self.state.thumbnails.contains_key(&photo.path)
                            && !self.state.pending_thumbnails.contains(&photo.path)
                        {
                            self.state.pending_thumbnails.insert(photo.path.clone());
                            let p = photo.path.clone();
                            let (src_dims, src_rgba) = if let Some(disp) = &photo.display_rgba8 {
                                (photo.display_dimensions, Arc::new(disp.clone()))
                            } else {
                                (photo.dimensions, Arc::clone(&photo.rgba8))
                            };
                            let cache = Arc::clone(&self.state.disk_cache);
                            Task::perform(
                                async move {
                                    tokio::task::spawn_blocking(move || {
                                        let (tdims, trgba) =
                                            make_editor_preview(&src_rgba, src_dims, 128);
                                        let thumb = tiya_cache::ThumbnailData {
                                            dimensions: tdims,
                                            rgba8: trgba,
                                        };
                                        let _ = cache.store(&p, 0, 128, &thumb);
                                        Some(crate::services::LoadedThumbnail { path: p, thumb })
                                    })
                                    .await
                                    .ok()
                                    .flatten()
                                },
                                Message::ThumbnailLoaded,
                            )
                        } else {
                            Task::none()
                        }
                    } else {
                        Task::none()
                    };
                    if self.state.in_editor {
                        if let Some(photo) = &self.state.active_photo {
                            let (pdims, prgba) =
                                make_editor_preview(&photo.rgba8, photo.dimensions, 1400);
                            self.state.edited_image_handle = Some(iced_image::Handle::from_rgba(
                                pdims.width,
                                pdims.height,
                                prgba.clone(),
                            ));
                            self.state.editor_preview_rgba = Some((pdims, Arc::new(prgba)));
                            self.state.editor_status = None;
                        }
                        return Task::batch([
                            thumb_task,
                            preload_task,
                            persist_thumb_task,
                            self.render_editor_preview(),
                        ]);
                    }
                    return Task::batch([thumb_task, preload_task, persist_thumb_task]);
                }
            }
            Message::PhotoDecoded(Err(err)) => {
                if !err.contains("cancelled") {
                    self.state.viewer_error = Some(err);
                }
            }
            Message::ExitViewer => {
                self.state.viewer_session.slideshow_active = false;
                self.state.prev_viewer_snapshot = None;
                if self.state.in_viewer && self.state.active_image_handle.is_some() {
                    self.state.viewer_transition = ViewerTransition::Zoom;
                    self.state.closing_target = Some(CloseTarget::ExitToLibrary);
                    self.state.closing_started = Some(std::time::Instant::now());
                    self.state.viewer_open_started = None;
                } else {
                    self.state.in_viewer = false;
                }
            }
            Message::ViewerNext | Message::SlideshowTick => {
                if self.state.in_viewer {
                    self.snapshot_outgoing_photo();
                    self.state.viewer_transition = ViewerTransition::SlideNext;
                    self.state.viewer_session.next();
                    return self.load_current_viewer_photo();
                }
            }
            Message::ViewerPrev => {
                if self.state.in_viewer {
                    self.snapshot_outgoing_photo();
                    self.state.viewer_transition = ViewerTransition::SlidePrev;
                    self.state.viewer_session.prev();
                    return self.load_current_viewer_photo();
                }
            }
            Message::ViewerFirst => {
                if self.state.in_viewer {
                    self.snapshot_outgoing_photo();
                    self.state.viewer_transition = ViewerTransition::SlidePrev;
                    self.state.viewer_session.select(0);
                    return self.load_current_viewer_photo();
                }
            }
            Message::ViewerLast => {
                if self.state.in_viewer && !self.state.viewer_session.items.is_empty() {
                    let last = self.state.viewer_session.items.len() - 1;
                    self.snapshot_outgoing_photo();
                    self.state.viewer_transition = ViewerTransition::SlideNext;
                    self.state.viewer_session.select(last);
                    return self.load_current_viewer_photo();
                }
            }
            Message::ViewerSelectIndex(idx) => {
                self.snapshot_outgoing_photo();
                self.state.viewer_transition = if idx >= self.state.viewer_session.current_index {
                    ViewerTransition::SlideNext
                } else {
                    ViewerTransition::SlidePrev
                };
                self.state.viewer_session.select(idx);
                return self.load_current_viewer_photo();
            }
            Message::ViewerZoomAt {
                factor,
                cursor_x,
                cursor_y,
            } => {
                self.upgrade_to_full_res_if_needed();
                if self.state.viewer_session.fit_to_window {
                    self.state.viewer_session.fit_to_window = false;
                    let fit = ViewportTransform::fit_zoom(
                        self.state.active_image_dimensions,
                        (1100.0, 700.0),
                    );
                    let mut t = self.state.viewer_session.transform;
                    t.zoom = fit;
                    self.state.viewer_session.snap_transform(t);
                }
                self.state
                    .viewer_session
                    .target_transform
                    .zoom_around_cursor(factor, cursor_x, cursor_y);
                if self.state.viewer_last_frame.is_none() {
                    self.state.viewer_last_frame = Some(std::time::Instant::now());
                }
            }
            Message::ViewerZoomStep(factor) => {
                self.upgrade_to_full_res_if_needed();
                if self.state.viewer_session.fit_to_window {
                    self.state.viewer_session.fit_to_window = false;
                    let fit = ViewportTransform::fit_zoom(
                        self.state.active_image_dimensions,
                        (1100.0, 700.0),
                    );
                    let mut t = self.state.viewer_session.transform;
                    t.zoom = fit;
                    self.state.viewer_session.snap_transform(t);
                }
                self.state
                    .viewer_session
                    .target_transform
                    .zoom_around_cursor(factor, 0.0, 0.0);
                if self.state.viewer_last_frame.is_none() {
                    self.state.viewer_last_frame = Some(std::time::Instant::now());
                }
            }
            Message::ViewerPan { dx, dy } => {
                if self.state.viewer_session.fit_to_window {
                    self.state.viewer_session.fit_to_window = false;
                    let fit = ViewportTransform::fit_zoom(
                        self.state.active_image_dimensions,
                        (1100.0, 700.0),
                    );
                    let mut t = self.state.viewer_session.transform;
                    t.zoom = fit;
                    self.state.viewer_session.snap_transform(t);
                }
                self.state.viewer_session.transform.pan_by(dx, dy);
                self.state.viewer_session.target_transform.pan_by(dx, dy);
            }
            Message::ViewerFit => {
                self.state.viewer_session.fit_to_window = true;
                self.state.viewer_session.transform.pan_x = 0.0;
                self.state.viewer_session.transform.pan_y = 0.0;
                self.state.viewer_session.target_transform.pan_x = 0.0;
                self.state.viewer_session.target_transform.pan_y = 0.0;
                if let Some(photo) = &self.state.active_photo {
                    self.state
                        .viewer_session
                        .target_transform
                        .fit_to_window(photo.dimensions, (1100.0, 700.0));
                    if self.state.viewer_last_frame.is_none() {
                        self.state.viewer_last_frame = Some(std::time::Instant::now());
                    }
                }
            }
            Message::ViewerActualSize => {
                self.upgrade_to_full_res_if_needed();
                self.state.viewer_session.fit_to_window = false;
                self.state.viewer_session.target_transform.actual_size();
                if self.state.viewer_last_frame.is_none() {
                    self.state.viewer_last_frame = Some(std::time::Instant::now());
                }
            }
            Message::ViewerRotateLeft => {
                self.state.viewer_session.transform.rotate_left();
                self.state.viewer_session.target_transform.rotate_left();
                self.rebuild_viewer_transformed_handle();
            }
            Message::ViewerRotateRight => {
                self.state.viewer_session.transform.rotate_right();
                self.state.viewer_session.target_transform.rotate_right();
                self.rebuild_viewer_transformed_handle();
            }
            Message::ViewerFlipHorizontal => {
                self.state.viewer_session.transform.toggle_flip_horizontal();
                self.state
                    .viewer_session
                    .target_transform
                    .toggle_flip_horizontal();
                self.rebuild_viewer_transformed_handle();
            }
            Message::ViewerFlipVertical => {
                self.state.viewer_session.transform.toggle_flip_vertical();
                self.state
                    .viewer_session
                    .target_transform
                    .toggle_flip_vertical();
                self.rebuild_viewer_transformed_handle();
            }
            Message::ViewerToggleSlideshow => {
                self.state.viewer_session.slideshow_active =
                    !self.state.viewer_session.slideshow_active;
            }
            Message::ViewerToggleFilmstrip => {
                self.state.viewer_session.show_filmstrip =
                    !self.state.viewer_session.show_filmstrip;
            }
            Message::ViewerToggleInfo => {
                self.state.show_info_panel = !self.state.show_info_panel;
            }
            Message::ViewerHudHover(hovered) => {
                self.state.viewer_hud_hovered = hovered;
            }
            Message::ViewerOpenGpsMap(lat, lon) => {
                let url = format!("https://www.google.com/maps?q={lat},{lon}");
                let _ = std::process::Command::new("cmd")
                    .args(["/C", "start", "", &url])
                    .spawn();
            }
            Message::ViewerCopyInfo => {
                if let Some(photo) = &self.state.active_photo {
                    let m = &photo.metadata;
                    let summary = format!(
                        "File: {}\nDimensions: {} x {}\nCamera: {} {}\nLens: {}\nISO: {} | Aperture: {} | Shutter: {} | Focal: {}",
                        m.file_name,
                        photo.dimensions.width,
                        photo.dimensions.height,
                        m.camera_make.as_deref().unwrap_or(""),
                        m.camera_model.as_deref().unwrap_or("—"),
                        m.lens_model.as_deref().unwrap_or("—"),
                        m.iso.map(|v| v.to_string()).unwrap_or_else(|| "—".into()),
                        m.aperture_f_number.map(|f| format!("f/{f:.1}")).unwrap_or_else(|| "—".into()),
                        m.shutter_speed.as_deref().unwrap_or("—"),
                        m.focal_length_mm.map(|fl| format!("{fl:.1} mm")).unwrap_or_else(|| "—".into()),
                    );
                    return iced::clipboard::write(summary);
                }
            }
            Message::ViewerCopyPath => {
                if let Some(path) = self.state.viewer_session.current_path() {
                    return iced::clipboard::write(path.display().to_string());
                }
            }
            Message::ViewerShowInExplorer => {
                if let Some(path) = self.state.viewer_session.current_path() {
                    let arg = format!("/select,{}", path.display());
                    let _ = std::process::Command::new("explorer.exe")
                        .arg(arg)
                        .spawn();
                }
            }
            Message::ViewerTrashCurrent => {
                if let Some(path) = self.state.viewer_session.current_path().map(PathBuf::from) {
                    for item in &mut self.state.library_items {
                        if item.path == path {
                            item.is_trashed = true;
                        }
                    }
                    let db_task = if let Some(db) = self.state.db.clone() {
                        let p = path.clone();
                        Task::perform(
                            async move {
                                let _ = db.set_trashed(&p, true).await;
                            },
                            |_| Message::AnimationTick,
                        )
                    } else {
                        Task::none()
                    };
                    let cur = self.state.viewer_session.current_index;
                    if cur < self.state.viewer_session.items.len() {
                        self.state.viewer_session.items.remove(cur);
                    }
                    if self.state.viewer_session.items.is_empty() {
                        self.state.in_viewer = false;
                        self.state.active_photo = None;
                        self.state.active_image_handle = None;
                        return db_task;
                    }
                    if cur >= self.state.viewer_session.items.len() {
                        self.state.viewer_session.current_index =
                            self.state.viewer_session.items.len() - 1;
                    }
                    return Task::batch([db_task, self.load_current_viewer_photo()]);
                }
            }
            Message::ViewerToggleFullscreen => {
                self.state.viewer_session.is_fullscreen =
                    !self.state.viewer_session.is_fullscreen;
                let mode = if self.state.viewer_session.is_fullscreen {
                    window::Mode::Fullscreen
                } else {
                    window::Mode::Windowed
                };
                return window::oldest().and_then(move |id| window::set_mode(id, mode));
            }
            Message::AnimationTick => {
                if self.state.in_viewer {
                    if let Some(photo) = &self.state.active_photo {
                        if photo.frames.len() > 1 {
                            self.state.active_anim_frame =
                                (self.state.active_anim_frame + 1) % photo.frames.len();
                            let frame = &photo.frames[self.state.active_anim_frame];
                            self.state.active_image_handle = Some(iced_image::Handle::from_rgba(
                                frame.dimensions.width,
                                frame.dimensions.height,
                                frame.rgba8.clone(),
                            ));
                        }
                    }
                }
            }
            // Editor
            Message::EnterEditor => {
                if self.state.active_photo.is_some() || self.state.active_image_handle.is_some() {
                    self.state.in_editor = true;
                    self.state.edit_history = EditHistory::default();
                    self.state.editor_show_before = false;
                    if let Some(photo) = &self.state.active_photo {
                        let (pdims, prgba) =
                            make_editor_preview(&photo.rgba8, photo.dimensions, 1400);
                        self.state.edited_image_handle = Some(iced_image::Handle::from_rgba(
                            pdims.width,
                            pdims.height,
                            prgba.clone(),
                        ));
                        self.state.editor_preview_rgba = Some((pdims, Arc::new(prgba)));
                        self.state.editor_status = None;
                    } else {
                        self.state.editor_preview_rgba = None;
                        self.state.edited_image_handle = self.state.active_image_handle.clone();
                        self.state.editor_status = Some("Loading full resolution...".into());
                    }
                }
            }
            Message::ExitEditor => {
                self.state.in_editor = false;
            }
            Message::EditorUpdate(adj) => {
                self.state.edit_history.apply(adj);
                self.state.editor_show_before = false;
                return self.render_editor_preview();
            }
            Message::EditorUndo => {
                if self.state.edit_history.undo() {
                    return self.render_editor_preview();
                }
            }
            Message::EditorRedo => {
                if self.state.edit_history.redo() {
                    return self.render_editor_preview();
                }
            }
            Message::EditorReset => {
                self.state.edit_history.reset();
                return self.render_editor_preview();
            }
            Message::EditorToggleBeforeAfter => {
                self.state.editor_show_before = !self.state.editor_show_before;
            }
            Message::EditorRendered(seq, w, h, rgba) => {
                if seq == self.state.editor_render_seq && !rgba.is_empty() {
                    self.state.edited_image_handle =
                        Some(iced_image::Handle::from_rgba(w, h, rgba));
                }
            }
            Message::EditorSaveCopyDialog => {
                return Task::perform(
                    async {
                        rfd::AsyncFileDialog::new()
                            .set_title("Export Copy — Tiya Photos")
                            .add_filter("JPEG", &["jpg", "jpeg"])
                            .add_filter("PNG", &["png"])
                            .add_filter("WebP", &["webp"])
                            .add_filter("TIFF", &["tiff"])
                            .add_filter("BMP", &["bmp"])
                            .set_file_name("edited_copy.jpg")
                            .save_file()
                            .await
                            .map(|f| f.path().to_path_buf())
                    },
                    Message::EditorExportPath,
                );
            }
            Message::EditorExportPath(Some(out_path)) => {
                if let Some(photo) = &self.state.active_photo {
                    let src_rgba = photo.rgba8.clone();
                    let src_dims = photo.dimensions;
                    let adj = *self.state.edit_history.current();
                    return Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || {
                                let (dims, out) = apply_adjustments(&src_rgba, src_dims, &adj);
                                export_rgba_to_path(&out, dims, &out_path)
                                    .map(|_| format!("Exported to {}", out_path.display()))
                                    .map_err(|e| e.to_string())
                            })
                            .await
                            .map_err(|e| e.to_string())?
                        },
                        Message::EditorExportFinished,
                    );
                }
            }
            Message::EditorExportPath(None) => {}
            Message::EditorExportFinished(Ok(msg)) => {
                self.state.editor_status = Some(msg);
            }
            Message::EditorExportFinished(Err(err)) => {
                self.state.editor_status = Some(format!("Export failed: {err}"));
            }
            // Windows Integration & Drag-and-Drop
            Message::FileDropped(path) => {
                if path.is_dir() {
                    return self.update(Message::FolderPicked(Some(path)));
                } else if path.is_file() {
                    self.state.in_editor = false;
                    return self.open_path(path);
                }
            }
            Message::RegisterWindowsAssociations => {
                if let Ok(exe) = std::env::current_exe() {
                    match tiya_windows::register_file_associations(&exe) {
                        Ok(()) => {
                            self.state.windows_status = Some(
                                "Registered Open With, Default Apps, and Explorer context menu."
                                    .into(),
                            );
                        }
                        Err(e) => {
                            self.state.windows_status = Some(format!("Registration error: {e}"));
                        }
                    }
                }
            }
            Message::UnregisterWindowsAssociations => {
                match tiya_windows::unregister_file_associations() {
                    Ok(()) => {
                        self.state.windows_status =
                            Some("Removed Tiya Photos Windows associations.".into());
                    }
                    Err(e) => {
                        self.state.windows_status = Some(format!("Unregister error: {e}"));
                    }
                }
            }
            Message::WindowDrag => {
                return window::oldest().and_then(window::drag);
            }
            Message::WindowMinimize => {
                return window::oldest().and_then(|id| window::minimize(id, true));
            }
            Message::WindowToggleMaximize => {
                return window::oldest().and_then(window::toggle_maximize);
            }
            Message::WindowClose => {
                if self.state.closing_target.is_none() {
                    self.state.prev_viewer_snapshot = None;
                    self.state.viewer_transition = ViewerTransition::Zoom;
                    self.state.closing_target = Some(CloseTarget::CloseWindow);
                    self.state.closing_started = Some(std::time::Instant::now());
                    self.state.viewer_open_started = None;
                    return Task::none();
                }
                return window::oldest().and_then(window::close);
            }
            Message::ApplyBackdrop(raw_hwnd) => {
                if self.state.in_viewer {
                    fit_window_to_work_area(raw_hwnd);
                }
                if self.state.in_viewer && self.state.viewer_backdrop_handle.is_none() {
                    if let Some((x, y, w, h)) = tiya_windows::list_monitors()
                        .into_iter()
                        .find(|m| m.is_primary)
                        .map(|m| (m.left, m.top, m.width, m.height))
                    {
                        return Task::perform(
                            async move {
                                tokio::task::spawn_blocking(move || {
                                    capture_blurred_backdrop(x, y, w, h)
                                })
                                .await
                                .ok()
                                .flatten()
                            },
                            Message::BackdropReady,
                        );
                    }
                }
            }
            Message::ViewerEnterWindowed => {
                return window::oldest()
                    .and_then(|id| window::raw_id::<Message>(id).map(Message::ApplyWindowed));
            }
            Message::ApplyWindowed(raw_hwnd) => {
                if self.state.in_viewer {
                    restore_windowed_bounds(raw_hwnd, 1180, 780);
                    self.state.viewer_backdrop_handle = None;
                }
            }
            Message::BackdropReady(Some((bw, bh, rgba))) => {
                self.state.viewer_backdrop_handle =
                    Some(iced_image::Handle::from_rgba(bw, bh, rgba));
            }
            Message::BackdropReady(None) => {}
            Message::FolderSiblingsDiscovered(path, items) => {
                if self.state.viewer_session.current_path() == Some(path.as_path())
                    && !items.is_empty()
                {
                    let idx = items.iter().position(|p| p == &path).unwrap_or(0);
                    self.state.viewer_session.items = items;
                    self.state.viewer_session.current_index = idx;
                    // Defer background thumbnail/neighbor work until the active first photo finishes decoding
                    // so the initial photo gets 100% of CPU & disk I/O.
                    if self.state.active_photo.is_some() {
                        return Task::batch([
                            self.schedule_filmstrip_thumbnails(),
                            self.schedule_neighbor_preload(),
                        ]);
                    }
                }
            }
            Message::WindowOpened(id) => {
                return window::raw_id::<Message>(id).map(Message::ApplyBackdrop);
            }
            Message::ViewerFrameTick(now) => {
                let dt = self
                    .state
                    .viewer_last_frame
                    .map(|prev| now.duration_since(prev).as_secs_f32())
                    .unwrap_or(1.0 / 60.0);
                self.state.viewer_last_frame = Some(now);

                if let Some(app_started) = self.state.app_open_started {
                    let elapsed = now.duration_since(app_started).as_secs_f32();
                    self.state.app_open_progress = (elapsed / 0.16).min(1.0);
                    if self.state.app_open_progress >= 1.0 {
                        self.state.app_open_started = None;
                    }
                }

                if let Some(sec_started) = self.state.section_anim_started {
                    let elapsed = now.duration_since(sec_started).as_secs_f32();
                    self.state.section_anim_progress = (elapsed / 0.15).min(1.0);
                    if self.state.section_anim_progress >= 1.0 {
                        self.state.section_anim_started = None;
                    }
                }

                if let Some(close_started) = self.state.closing_started {
                    let elapsed = now.duration_since(close_started).as_secs_f32();
                    let t = (elapsed / 0.13).min(1.0);
                    self.state.viewer_open_progress = 1.0 - t;
                    self.state.app_open_progress = 1.0 - t;
                    if t >= 1.0 {
                        self.state.closing_started = None;
                        self.state.prev_viewer_snapshot = None;
                        match self.state.closing_target.take() {
                            Some(CloseTarget::ExitToLibrary) => {
                                self.state.in_viewer = false;
                                self.state.viewer_open_progress = 1.0;
                                self.state.app_open_progress = 1.0;
                            }
                            Some(CloseTarget::CloseWindow) => {
                                return window::oldest().and_then(window::close);
                            }
                            None => {}
                        }
                    }
                    return Task::none();
                }

                if !self.state.viewer_session.is_settled() {
                    self.state.viewer_session.step_smooth(dt);
                }

                let hud_step = dt.clamp(0.001, 0.05) / 0.12;
                if self.state.viewer_hud_hovered {
                    self.state.viewer_hud_progress =
                        (self.state.viewer_hud_progress + hud_step).min(1.0);
                } else {
                    self.state.viewer_hud_progress =
                        (self.state.viewer_hud_progress - hud_step).max(0.0);
                }

                if let Some(started) = self.state.viewer_open_started {
                    let elapsed = now.duration_since(started).as_secs_f32();
                    let dur = match self.state.viewer_transition {
                        ViewerTransition::Zoom => 0.18,
                        ViewerTransition::SlideNext | ViewerTransition::SlidePrev => 0.16,
                    };
                    self.state.viewer_open_progress = (elapsed / dur).min(1.0);
                    if self.state.viewer_open_progress >= 1.0 {
                        self.state.viewer_open_started = None;
                        self.state.prev_viewer_snapshot = None;
                    }
                } else {
                    self.state.viewer_open_progress = 1.0;
                    self.state.prev_viewer_snapshot = None;
                }

                if self.state.viewer_open_progress >= 1.0
                    && self.state.app_open_progress >= 1.0
                    && self.state.section_anim_progress >= 1.0
                    && self.state.viewer_session.is_settled()
                {
                    self.state.viewer_last_frame = None;
                }
            }
            Message::SetUpdateChannel(channel) => {
                self.state.settings.update_channel = channel;
                self.state.available_update = None;
                self.state.update_status = Some(match channel {
                    UpdateChannel::Stable => "Switched to Stable channel.".into(),
                    UpdateChannel::Beta => {
                        "Switched to Beta channel (includes pre-releases).".into()
                    }
                });
                save_settings_to(&default_settings_path(), &self.state.settings);
                return self.persist_settings();
            }
            Message::CheckForUpdates => {
                self.state.is_checking_update = true;
                let channel = self.state.settings.update_channel;
                self.state.update_status = Some(match channel {
                    UpdateChannel::Stable => "Checking GitHub for stable updates...".into(),
                    UpdateChannel::Beta => "Checking GitHub for beta & stable updates...".into(),
                });
                return Task::perform(check_for_updates(channel), Message::UpdateCheckFinished);
            }
            Message::UpdateCheckFinished(Ok(Some(info))) => {
                self.state.is_checking_update = false;
                let kind = if info.is_prerelease { "Beta" } else { "Stable" };
                self.state.update_status = Some(format!(
                    "{kind} update {} available! Click Update & Restart to install.",
                    info.latest_version
                ));
                self.state.available_update = Some(info);
            }
            Message::UpdateCheckFinished(Ok(None)) => {
                self.state.is_checking_update = false;
                self.state.available_update = None;
                self.state.update_status =
                    Some(format!("You are on the latest version (v{CURRENT_VERSION})."));
            }
            Message::UpdateCheckFinished(Err(err)) => {
                self.state.is_checking_update = false;
                self.state.update_status = Some(format!("Update check failed: {err}"));
            }
            Message::DownloadAndInstallUpdate => {
                if let Some(info) = self.state.available_update.clone() {
                    self.state.is_downloading_update = true;
                    self.state.update_status = Some(format!(
                        "Downloading {} and restarting...",
                        info.asset_name
                    ));
                    return Task::perform(
                        download_and_launch_update(info),
                        Message::UpdateDownloadFinished,
                    );
                }
            }
            Message::UpdateDownloadFinished(Ok(_path)) => {
                return window::oldest().and_then(window::close);
            }
            Message::UpdateDownloadFinished(Err(err)) => {
                self.state.is_downloading_update = false;
                self.state.update_status = Some(format!("Auto-update failed: {err}"));
            }
        }
        Task::none()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![
            window::open_events().map(Message::WindowOpened),
            window::close_requests().map(|_| Message::WindowClose),
            window::events().filter_map(|(_id, event)| match event {
                window::Event::FileDropped(path) => Some(Message::FileDropped(path)),
                _ => None,
            }),
        ];

        let hud_animating = (self.state.viewer_hud_hovered && self.state.viewer_hud_progress < 1.0)
            || (!self.state.viewer_hud_hovered && self.state.viewer_hud_progress > 0.0);

        if self.state.app_open_progress < 1.0
            || self.state.section_anim_progress < 1.0
            || self.state.closing_started.is_some()
            || (self.state.in_viewer
                && (self.state.viewer_open_progress < 1.0
                    || !self.state.viewer_session.is_settled()
                    || hud_animating))
        {
            subs.push(window::frames().map(Message::ViewerFrameTick));
        }

        if self.state.in_viewer {
            subs.push(keyboard::listen().filter_map(|event| match event {
                keyboard::Event::KeyPressed { key, modifiers, .. } => {
                    crate::shortcuts::handle_key_pressed(key, modifiers)
                }
                _ => None,
            }));

            if self.state.viewer_session.slideshow_active {
                let secs = self.state.settings.slideshow_interval_secs.max(1);
                subs.push(iced::time::every(Duration::from_secs(secs)).map(|_| Message::SlideshowTick));
            }

            if let Some(photo) = &self.state.active_photo {
                if photo.frames.len() > 1 {
                    let delay_ms = photo.frames[self.state.active_anim_frame]
                        .delay_ms
                        .max(16) as u64;
                    subs.push(
                        iced::time::every(Duration::from_millis(delay_ms))
                            .map(|_| Message::AnimationTick),
                    );
                }
            }
        }

        Subscription::batch(subs)
    }

    pub fn view(&self) -> Element<'_, Message> {
        crate::views::render_shell(&self.state)
    }

    pub fn theme(&self) -> Theme {
        crate::theme::build_iced_theme(
            self.state.settings.theme_mode,
            self.state.settings.accent_color,
        )
    }

    pub fn style(&self, theme: &Theme) -> iced::theme::Style {
        let bg = if self.state.in_viewer
            && self.state.settings.viewer_background == ViewerBackground::DarkBlur
        {
            iced::Color::TRANSPARENT
        } else {
            theme.palette().background
        };
        iced::theme::Style {
            background_color: bg,
            text_color: theme.palette().text,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{AccentColor, ThemeMode};
    use tiya_core::ImageFormat;
    use tiya_gallery::GalleryItem;

    #[test]
    fn navigation_and_settings_update_cleanly() {
        let (mut app, _) = TiyaPhotosApp::boot(LaunchArgs::default());
        assert_eq!(app.state.active_section, NavSection::Home);

        let _ = app.update(Message::Navigate(NavSection::Settings));
        assert_eq!(app.state.active_section, NavSection::Settings);

        let _ = app.update(Message::SetThemeMode(ThemeMode::Light));
        let _ = app.update(Message::SetAccentColor(AccentColor::Violet));
        let _ = app.update(Message::SetThumbnailSize(500));
        assert_eq!(app.state.settings.theme_mode, ThemeMode::Light);
        assert_eq!(app.state.settings.accent_color, AccentColor::Violet);
        assert_eq!(app.state.settings.thumbnail_size_px, 360);
    }

    #[test]
    fn gallery_selection_favorite_and_trash_work() {
        let (mut app, _) = TiyaPhotosApp::boot(LaunchArgs::default());
        let p1 = PathBuf::from("a.jpg");
        let items = vec![GalleryItem {
            path: p1.clone(),
            file_name: "a.jpg".into(),
            format: ImageFormat::Jpeg,
            file_size: 2048,
            dimensions: None,
            modified_unix_secs: 100,
            is_favorite: false,
            is_trashed: false,
        }];
        let _ = app.update(Message::FolderScanned(items));
        let _ = app.update(Message::GallerySelectItem(0, p1.clone()));
        let _ = app.update(Message::ToggleFavoriteSelected);
        assert!(app.state.library_items[0].is_favorite);

        let _ = app.update(Message::MoveSelectedToTrash);
        assert!(app.state.library_items[0].is_trashed);
        assert!(app.state.selection.selected.is_empty());
    }
}
