pub mod player_bar;
pub mod sidebar;
pub mod theme;
pub mod topbar;
pub mod views;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use egui::{ColorImage, TextureHandle, TextureOptions};
use shadcn_egui::components::button::{Button as ShadButton, ButtonSize, ButtonVariant};
use shadcn_egui::components::dialog::{self as shadcn_dialog, Dialog};
use shadcn_egui::icons::phosphor;

use crate::audio::mixer::MixerEvent;
use crate::audio::AudioEngine;
use crate::db::{AppSettings, EmberDb, HistoryEntry, UserPlaylist};
use crate::library::{LibraryWatcher, MusicLibrary};
use crate::metadata::SUPPORTED_EXTENSIONS;
use crate::queue::PlayQueue;
use crate::ui::views::{ViewContext, ViewEvent};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NavPage {
    Home,
    Explore,
    Library,
    Liked,
    History,
    Queue,
    Settings,
    FolderPlaylist(String),
    UserPlaylist(i64),
    Album { title: String, artist: String },
    Artist(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryTab {
    Songs,
    Playlists,
    Albums,
    Artists,
}

pub struct EmberApp {
    engine: AudioEngine,
    db: Option<EmberDb>,
    settings: AppSettings,
    library: MusicLibrary,
    watcher: Option<LibraryWatcher>,
    user_playlists: Vec<UserPlaylist>,
    liked: HashSet<PathBuf>,
    history: Vec<HistoryEntry>,
    queue: PlayQueue,
    active_page: NavPage,
    library_tab: LibraryTab,
    search_query: String,
    creating_playlist: bool,
    new_playlist_draft: String,
    rename_playlist_draft: String,
    pending_delete_playlist: Option<(i64, String)>,
    textures: HashMap<PathBuf, TextureHandle>,
    ui_error: Option<String>,
    last_position_save: Instant,
}

impl EmberApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        initial_file: Option<PathBuf>,
        initial_music_dir: Option<PathBuf>,
    ) -> Self {
        theme::apply_ember_theme(&cc.egui_ctx);

        let db = EmberDb::open_default().ok();
        let mut settings = db
            .as_ref()
            .map(|d| d.load_settings())
            .unwrap_or_default();

        let engine = AudioEngine::new();
        engine.set_volume(settings.volume);
        engine.set_muted(settings.muted);
        engine.configure(
            settings.crossfade_enabled,
            settings.crossfade_secs,
            settings.dj_mode,
            settings.volume_leveling,
            settings.gapless,
        );

        let mut library = MusicLibrary::new();
        if let Some(d) = &db {
            if let Ok(cached) = d.load_cached_tracks() {
                library.seed_from_cached(cached);
            }
        }

        let user_playlists = db
            .as_ref()
            .and_then(|d| d.load_playlists().ok())
            .unwrap_or_default();
        let liked = db
            .as_ref()
            .and_then(|d| d.load_liked_songs().ok())
            .unwrap_or_default();
        let history = db
            .as_ref()
            .and_then(|d| d.load_history(100).ok())
            .unwrap_or_default();

        let mut queue = PlayQueue::new();
        queue.shuffle = settings.shuffle;
        queue.repeat_mode = settings.repeat_mode;
        if let Some(d) = &db {
            if let Ok(saved_q) = d.load_queue() {
                queue.set_queue(saved_q, settings.queue_index);
            }
        }

        if let Some(dir) = initial_music_dir {
            settings.music_dir = Some(dir);
        }

        let mut app = Self {
            engine,
            db,
            settings,
            library,
            watcher: None,
            user_playlists,
            liked,
            history,
            queue,
            active_page: NavPage::Home,
            library_tab: LibraryTab::Songs,
            search_query: String::new(),
            creating_playlist: false,
            new_playlist_draft: String::new(),
            rename_playlist_draft: String::new(),
            pending_delete_playlist: None,
            textures: HashMap::new(),
            ui_error: None,
            last_position_save: Instant::now(),
        };

        if let Some(dir) = app.settings.music_dir.clone() {
            app.set_music_folder(dir);
        }

        if let Some(path) = initial_file {
            app.queue.set_queue(vec![path.clone()], Some(0));
            app.play_path(&path, false, true);
            app.save_queue_and_settings();
        } else if let Some(saved_track) = app.queue.current().cloned() {
            // Restore saved track & playback position (paused on startup)
            if saved_track.exists() {
                let loud = app.db.as_ref().and_then(|d| d.get_track_loudness(&saved_track));
                if app.engine.transition_to(&saved_track, false, false, loud).is_ok() {
                    if app.settings.playback_position_secs > 0.5 {
                        app.engine.seek(app.settings.playback_position_secs);
                    }
                    app.preload_next_standby();
                }
            }
        }

        app
    }

    fn apply_engine_settings(&self) {
        self.engine.configure(
            self.settings.crossfade_enabled,
            self.settings.crossfade_secs,
            self.settings.dj_mode,
            self.settings.volume_leveling,
            self.settings.gapless,
        );
    }

    fn save_settings(&self) {
        if let Some(db) = &self.db {
            let _ = db.save_settings(&self.settings);
        }
    }

    fn save_queue_and_settings(&mut self) {
        self.settings.queue_index = self.queue.current_index;
        self.settings.shuffle = self.queue.shuffle;
        self.settings.repeat_mode = self.queue.repeat_mode;
        if let Some(db) = &mut self.db {
            let _ = db.save_queue(&self.queue.items);
            let _ = db.save_settings(&self.settings);
        }
    }

    fn set_music_folder(&mut self, dir: PathBuf) {
        match self.library.set_root_dir(dir.clone()) {
            Ok(_) => {
                self.ui_error = None;
                self.settings.music_dir = Some(dir.clone());
                self.watcher = LibraryWatcher::watch(&dir).ok();
                if let Some(db) = &mut self.db {
                    let _ = db.upsert_tracks(self.library.tracks.values());
                    let _ = db.save_settings(&self.settings);
                }
            }
            Err(err) => {
                self.ui_error = Some(err);
            }
        }
    }

    fn rescan_library(&mut self) {
        if self.library.rescan().is_ok() {
            if let Some(db) = &mut self.db {
                let _ = db.upsert_tracks(self.library.tracks.values());
            }
        }
    }

    fn play_path(&mut self, path: &Path, allow_crossfade: bool, auto_play: bool) {
        let loud = self.db.as_ref().and_then(|d| d.get_track_loudness(path));
        match self
            .engine
            .transition_to(path, auto_play, allow_crossfade, loud)
        {
            Ok(_) => {
                self.ui_error = None;
                if let Some(db) = &self.db {
                    let _ = db.record_history(path);
                    if let Ok(h) = db.load_history(100) {
                        self.history = h;
                    }
                }
                self.preload_next_standby();
            }
            Err(err) => {
                self.ui_error = Some(err);
            }
        }
    }

    fn preload_next_standby(&self) {
        if let Some(next_path) = self.queue.peek_next() {
            if next_path.exists() {
                let loud = self.db.as_ref().and_then(|d| d.get_track_loudness(&next_path));
                let _ = self.engine.preload_standby(&next_path, loud);
                return;
            }
        }
        self.engine.clear_standby();
    }

    fn handle_next(&mut self) {
        if let Some(next_path) = self.queue.advance_next(true) {
            self.play_path(&next_path, true, true);
            self.save_queue_and_settings();
        }
    }

    fn handle_prev(&mut self, current_pos_secs: f64) {
        if current_pos_secs > self.settings.restart_threshold_secs {
            self.engine.restart();
            return;
        }
        if let Some(prev_path) = self.queue.step_prev() {
            self.play_path(&prev_path, true, true);
            self.save_queue_and_settings();
        } else {
            self.engine.restart();
        }
    }

    fn select_folder_dialog(&mut self) {
        if let Some(dir) = rfd::FileDialog::new()
            .set_title("Select Main Music Directory")
            .pick_folder()
        {
            self.set_music_folder(dir);
        }
    }

    fn open_file_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Open Audio File")
            .add_filter("Audio Files", SUPPORTED_EXTENSIONS)
            .pick_file()
        {
            self.queue.set_queue(vec![path.clone()], Some(0));
            self.play_path(&path, true, true);
            self.save_queue_and_settings();
        }
    }

    fn sync_textures(&mut self, ctx: &egui::Context, snap: &crate::audio::PlaybackSnapshot) {
        for path in &self.library.ordered_paths {
            if self.textures.contains_key(path) {
                continue;
            }
            if let Some(bytes) = self
                .library
                .tracks
                .get(path)
                .and_then(|t| t.metadata.cover_art.as_deref())
            {
                if let Some(tex) = decode_texture(ctx, &path.to_string_lossy(), bytes) {
                    self.textures.insert(path.clone(), tex);
                }
            }
        }
        if let Some(track) = &snap.track {
            if !self.textures.contains_key(&track.path) {
                if let Some(bytes) = track.cover_art.as_deref() {
                    if let Some(tex) = decode_texture(ctx, &track.path.to_string_lossy(), bytes) {
                        self.textures.insert(track.path.clone(), tex);
                    }
                }
            }
        }
    }

    fn handle_shortcuts_and_drops(&mut self, ctx: &egui::Context, snap: &crate::audio::PlaybackSnapshot) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        if let Some(path) = dropped.into_iter().next() {
            if path.is_dir() {
                self.set_music_folder(path);
            } else {
                self.queue.set_queue(vec![path.clone()], Some(0));
                self.play_path(&path, true, true);
                self.save_queue_and_settings();
            }
        }

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.pending_delete_playlist.is_some() {
                self.pending_delete_playlist = None;
                return;
            }
            if !self.search_query.is_empty() {
                self.search_query.clear();
                return;
            }
        }

        if self.pending_delete_playlist.is_some() {
            return;
        }

        if !ctx.egui_wants_keyboard_input() {
            let mut go_next = false;
            let mut go_prev = false;
            let mut nav_target: Option<NavPage> = None;
            ctx.input(|i| {
                if i.key_pressed(egui::Key::Space) {
                    self.engine.toggle_play_pause();
                }
                if i.key_pressed(egui::Key::ArrowRight) && snap.track.is_some() {
                    self.engine.seek((snap.position_secs + 5.0).min(snap.duration_secs));
                }
                if i.key_pressed(egui::Key::ArrowLeft) && snap.track.is_some() {
                    self.engine.seek((snap.position_secs - 5.0).max(0.0));
                }
                if i.key_pressed(egui::Key::M) {
                    self.engine.toggle_mute();
                }
                if i.key_pressed(egui::Key::N) {
                    go_next = true;
                }
                if i.key_pressed(egui::Key::P) {
                    go_prev = true;
                }
                if i.modifiers.alt {
                    if i.key_pressed(egui::Key::Num1) { nav_target = Some(NavPage::Home); }
                    if i.key_pressed(egui::Key::Num2) { nav_target = Some(NavPage::Explore); }
                    if i.key_pressed(egui::Key::Num3) { nav_target = Some(NavPage::Library); }
                    if i.key_pressed(egui::Key::Num4) { nav_target = Some(NavPage::Liked); }
                    if i.key_pressed(egui::Key::Num5) { nav_target = Some(NavPage::History); }
                    if i.key_pressed(egui::Key::Num6) { nav_target = Some(NavPage::Queue); }
                    if i.key_pressed(egui::Key::Num7) { nav_target = Some(NavPage::Settings); }
                }
            });
            if let Some(page) = nav_target {
                self.active_page = page;
            }
            if go_next {
                self.handle_next();
            }
            if go_prev {
                self.handle_prev(snap.position_secs);
            }
        }
    }
}

fn decode_texture(ctx: &egui::Context, id: &str, bytes: &[u8]) -> Option<TextureHandle> {
    let img = image::load_from_memory(bytes).ok()?;
    let rgba = img.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    let color_image = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
    Some(ctx.load_texture(id, color_image, TextureOptions::LINEAR))
}

impl eframe::App for EmberApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let ctx = &ctx;
        // 1. Poll filesystem watcher for automatic rescan
        if let Some(watcher) = &mut self.watcher {
            if watcher.poll_needs_rescan(Duration::from_millis(350)) {
                self.rescan_library();
            }
        }

        // 2. Poll dual-deck mixer events (gapless handoff / auto-crossfade / track ended)
        while let Some(ev) = self.engine.poll_event() {
            match ev {
                MixerEvent::AutoAdvancedToStandby => {
                    if let Some(path) = self.queue.advance_next(false) {
                        if let Some(db) = &self.db {
                            let _ = db.record_history(&path);
                            if let Ok(h) = db.load_history(100) {
                                self.history = h;
                            }
                        }
                    }
                    self.preload_next_standby();
                    self.save_queue_and_settings();
                }
                MixerEvent::TrackEnded => {
                    if let Some(next) = self.queue.advance_next(false) {
                        self.play_path(&next, false, true);
                        self.save_queue_and_settings();
                    }
                }
            }
        }

        let mut snap = self.engine.snapshot();
        if snap.last_error.is_none() {
            snap.last_error = self.ui_error.clone();
        }

        // Periodically persist playback position & volume
        if self.last_position_save.elapsed() >= Duration::from_secs(3) {
            self.settings.volume = snap.volume;
            self.settings.muted = snap.muted;
            self.settings.playback_position_secs = snap.position_secs;
            self.save_settings();
            self.last_position_save = Instant::now();
        }

        self.sync_textures(ctx, &snap);
        self.handle_shortcuts_and_drops(ctx, &snap);

        let current_cover = snap.track.as_ref().and_then(|t| self.textures.get(&t.path));
        let current_liked = snap
            .track
            .as_ref()
            .map(|t| self.liked.contains(&t.path))
            .unwrap_or(false);

        let bar_action = player_bar::show_player_bar(
            ui,
            &self.engine,
            &snap,
            &self.settings,
            current_liked,
            current_cover,
        );

        let side_action = sidebar::show_sidebar(
            ui,
            &mut self.active_page,
            &self.library.folder_playlists,
            &self.user_playlists,
            self.liked.len(),
            self.queue.items.len(),
            &mut self.creating_playlist,
            &mut self.new_playlist_draft,
        );

        let top_action = topbar::show_topbar(
            ui,
            &mut self.search_query,
            self.library.root_dir.as_deref(),
        );

        let vc = ViewContext {
            page: &self.active_page,
            library_tab: self.library_tab,
            search_query: &self.search_query,
            library: &self.library,
            user_playlists: &self.user_playlists,
            liked: &self.liked,
            history: &self.history,
            queue: &self.queue,
            snap: &snap,
            textures: &self.textures,
        };
        let view_event = views::show_main_content(
            ui,
            &vc,
            &mut self.settings,
            &mut self.rename_playlist_draft,
        );

        // Handle sidebar playlist creation
        if let Some(name) = side_action.create_playlist_name {
            if let Some(db) = &self.db {
                if let Ok(id) = db.create_playlist(&name) {
                    if let Ok(pls) = db.load_playlists() {
                        self.user_playlists = pls;
                    }
                    self.active_page = NavPage::UserPlaylist(id);
                }
            }
        }

        // Handle topbar actions
        if top_action.select_folder_clicked {
            self.select_folder_dialog();
        }
        if top_action.rescan_clicked {
            self.rescan_library();
        }
        if top_action.open_file_clicked {
            self.open_file_dialog();
        }

        // Handle player bar actions
        if bar_action.prev_clicked {
            self.handle_prev(snap.position_secs);
        }
        if bar_action.next_clicked {
            self.handle_next();
        }
        if bar_action.toggle_like {
            if let Some(track) = &snap.track {
                if let Some(db) = &self.db {
                    if let Ok(now_liked) = db.toggle_like(&track.path) {
                        if now_liked {
                            self.liked.insert(track.path.clone());
                        } else {
                            self.liked.remove(&track.path);
                        }
                    }
                }
            }
        }
        if bar_action.toggle_shuffle {
            self.queue.shuffle = !self.queue.shuffle;
            self.settings.shuffle = self.queue.shuffle;
            self.save_settings();
        }
        if bar_action.cycle_repeat {
            self.queue.repeat_mode = self.queue.repeat_mode.next();
            self.settings.repeat_mode = self.queue.repeat_mode;
            self.preload_next_standby();
            self.save_settings();
        }
        if bar_action.toggle_crossfade {
            self.settings.crossfade_enabled = !self.settings.crossfade_enabled;
            self.apply_engine_settings();
            self.save_settings();
        }
        if bar_action.toggle_dj {
            self.settings.dj_mode = !self.settings.dj_mode;
            if self.settings.dj_mode {
                self.settings.crossfade_enabled = true;
            }
            self.apply_engine_settings();
            self.save_settings();
        }
        if bar_action.open_queue {
            self.active_page = NavPage::Queue;
        }

        // Handle main view events
        match view_event {
            ViewEvent::None => {}
            ViewEvent::SelectFolder => self.select_folder_dialog(),
            ViewEvent::OpenFile => self.open_file_dialog(),
            ViewEvent::PlayQueueList {
                tracks,
                start_index,
                shuffle,
            } => {
                if !tracks.is_empty() {
                    self.queue.shuffle = shuffle;
                    self.settings.shuffle = shuffle;
                    self.queue.set_queue(tracks, Some(start_index));
                    if let Some(path) = self.queue.current().cloned() {
                        self.play_path(&path, true, true);
                    }
                    self.save_queue_and_settings();
                }
            }
            ViewEvent::Enqueue(path) => {
                self.queue.enqueue(path);
                self.preload_next_standby();
                self.save_queue_and_settings();
            }
            ViewEvent::ToggleLike(path) => {
                if let Some(db) = &self.db {
                    if let Ok(now_liked) = db.toggle_like(&path) {
                        if now_liked {
                            self.liked.insert(path);
                        } else {
                            self.liked.remove(&path);
                        }
                    }
                }
            }
            ViewEvent::AddToUserPlaylist {
                playlist_id,
                track_path,
            } => {
                if let Some(db) = &self.db {
                    if db.add_track_to_playlist(playlist_id, &track_path).is_ok() {
                        if let Ok(pls) = db.load_playlists() {
                            self.user_playlists = pls;
                        }
                    }
                }
            }
            ViewEvent::RemoveFromUserPlaylist {
                playlist_id,
                position,
            } => {
                if let Some(db) = &self.db {
                    if db.remove_track_from_playlist(playlist_id, position).is_ok() {
                        if let Ok(pls) = db.load_playlists() {
                            self.user_playlists = pls;
                        }
                    }
                }
            }
            ViewEvent::RenameUserPlaylist {
                playlist_id,
                new_name,
            } => {
                if let Some(db) = &self.db {
                    if db.rename_playlist(playlist_id, &new_name).is_ok() {
                        if let Ok(pls) = db.load_playlists() {
                            self.user_playlists = pls;
                        }
                    }
                }
            }
            ViewEvent::DeleteUserPlaylist(playlist_id) => {
                let name = self
                    .user_playlists
                    .iter()
                    .find(|p| p.id == playlist_id)
                    .map(|p| p.name.clone())
                    .unwrap_or_else(|| "this playlist".to_string());
                self.pending_delete_playlist = Some((playlist_id, name));
            }
            ViewEvent::QueueJump(idx) => {
                if idx < self.queue.items.len() {
                    self.queue.current_index = Some(idx);
                    if let Some(path) = self.queue.current().cloned() {
                        self.play_path(&path, true, true);
                    }
                    self.save_queue_and_settings();
                }
            }
            ViewEvent::QueueMoveUp(idx) => {
                self.queue.move_up(idx);
                self.preload_next_standby();
                self.save_queue_and_settings();
            }
            ViewEvent::QueueMoveDown(idx) => {
                self.queue.move_down(idx);
                self.preload_next_standby();
                self.save_queue_and_settings();
            }
            ViewEvent::QueueMoveTo { from, to } => {
                self.queue.move_to(from, to);
                self.preload_next_standby();
                self.save_queue_and_settings();
            }
            ViewEvent::QueueRemove(idx) => {
                self.queue.remove(idx);
                self.preload_next_standby();
                self.save_queue_and_settings();
            }
            ViewEvent::QueueClear => {
                self.queue.clear();
                self.engine.clear_standby();
                self.save_queue_and_settings();
            }
            ViewEvent::Navigate(page) => {
                self.active_page = page;
            }
            ViewEvent::SwitchLibraryTab(tab) => {
                self.library_tab = tab;
            }
            ViewEvent::CreatePlaylistWithTrack(track_path) => {
                if let Some(db) = &self.db {
                    let existing: Vec<String> =
                        self.user_playlists.iter().map(|p| p.name.clone()).collect();
                    let mut n = self.user_playlists.len() + 1;
                    let mut name = format!("Playlist {n}");
                    while existing.contains(&name) {
                        n += 1;
                        name = format!("Playlist {n}");
                    }
                    if let Ok(id) = db.create_playlist(&name) {
                        let _ = db.add_track_to_playlist(id, &track_path);
                        if let Ok(pls) = db.load_playlists() {
                            self.user_playlists = pls;
                        }
                    }
                }
            }
            ViewEvent::SettingsChanged => {
                self.apply_engine_settings();
                self.save_settings();
            }
        }

        if let Some((playlist_id, playlist_name)) = self.pending_delete_playlist.clone() {
            let mut open = true;
            let mut confirm_delete = false;
            let mut cancel_delete = false;
            let desc = format!(
                "Delete \"{playlist_name}\"? Your local audio files will not be deleted."
            );
            Dialog::new("ember-confirm-delete-playlist", "Delete playlist?")
                .description(&desc)
                .width(380.0)
                .show(ctx, &mut open, |ui| {
                    shadcn_dialog::footer(ui, |ui| {
                        if ui
                            .add(
                                ShadButton::new("Cancel")
                                    .variant(ButtonVariant::Outline)
                                    .size(ButtonSize::Sm),
                            )
                            .clicked()
                        {
                            cancel_delete = true;
                        }
                        if ui
                            .add(
                                ShadButton::new("Delete")
                                    .icon(phosphor::TRASH)
                                    .variant(ButtonVariant::Destructive)
                                    .size(ButtonSize::Sm),
                            )
                            .clicked()
                        {
                            confirm_delete = true;
                        }
                    });
                });
            if confirm_delete {
                if let Some(db) = &self.db {
                    if db.delete_playlist(playlist_id).is_ok() {
                        if let Ok(pls) = db.load_playlists() {
                            self.user_playlists = pls;
                        }
                        self.active_page = NavPage::Library;
                    }
                }
                self.pending_delete_playlist = None;
            } else if cancel_delete || !open {
                self.pending_delete_playlist = None;
            }
        }

        theme::apply_click_cursor(ctx);
        ctx.request_repaint_after(Duration::from_millis(if snap.is_playing { 50 } else { 250 }));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let snap = self.engine.snapshot();
        self.settings.volume = snap.volume;
        self.settings.muted = snap.muted;
        self.settings.playback_position_secs = snap.position_secs;
        self.save_queue_and_settings();
    }
}

#[cfg(test)]
mod interaction_tests {
    use super::*;
    use egui::{CursorIcon, Pos2, Rect, Vec2};

    struct Harness {
        ctx: egui::Context,
        time: f64,
        engine: crate::audio::AudioEngine,
        snap: crate::audio::PlaybackSnapshot,
        active: NavPage,
        query: String,
        draft: String,
        creating: bool,
        like: bool,
        next: bool,
        width: f32,
    }

    impl Harness {
        fn new(width: f32) -> Self {
            let ctx = egui::Context::default();
            theme::apply_ember_theme(&ctx);
            let engine = crate::audio::AudioEngine::new_virtual();
            let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("demo_music/Midnight Signal.mp3");
            let mut snap = engine.snapshot();
            snap.track = Some(crate::metadata::TrackMetadata::from_path(&path).unwrap());
            Self {
                ctx, time: 0.0, engine, snap, active: NavPage::Home,
                query: "Search text".into(), draft: "Playlist text".into(),
                creating: true, like: false, next: false, width,
            }
        }

        fn frame(&mut self, dt: f64, events: Vec<egui::Event>) -> egui::FullOutput {
            self.time += dt;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(self.width, 640.0))),
                time: Some(self.time),
                events,
                ..Default::default()
            };
            let out = self.ctx.run_ui(input, |ui| {
                let action = player_bar::show_player_bar(
                    ui, &self.engine, &self.snap, &Default::default(), false, None,
                );
                self.like |= action.toggle_like;
                self.next |= action.next_clicked;
                let playlists = [crate::db::UserPlaylist {
                    id: 1, name: "My Playlist".into(), track_paths: vec![],
                }];
                sidebar::show_sidebar(
                    ui, &mut self.active, &[], &playlists, 0, 1,
                    &mut self.creating, &mut self.draft,
                );
                topbar::show_topbar(ui, &mut self.query, None);
                theme::apply_click_cursor(ui.ctx());
            });
            out
        }

        fn settle(&mut self) -> Vec<TextItem> {
            let mut result=Vec::new();
            for _ in 0..3 {
                let out=self.frame(0.02,vec![]);
                result=texts(&out);
                out.drop_without_applying_deltas();
            }
            result
        }

        fn hover(&mut self, pos: Pos2) -> CursorIcon {
            let mut cursor=CursorIcon::Default;
            for _ in 0..3 {
                let out=self.frame(0.02,vec![egui::Event::PointerMoved(pos)]);
                cursor=out.platform_output.cursor_icon;
                out.drop_without_applying_deltas();
            }
            cursor
        }

        fn click(&mut self,pos:Pos2) {
            self.hover(pos);
            for pressed in [true,false] {
                self.frame(0.02,vec![egui::Event::PointerButton {
                    pos,button:egui::PointerButton::Primary,pressed,
                    modifiers:Default::default()
                }]).drop_without_applying_deltas();
            }
        }
    }

    #[derive(Clone,Debug)]
    struct TextItem { text:String, pos:Pos2, size:Vec2, clip:Rect }

    impl TextItem {
        fn center(&self)->Pos2 { self.pos+self.size*0.5 }
    }

    fn texts(out:&egui::FullOutput)->Vec<TextItem> {
        out.shapes.iter().filter_map(|s| match &s.shape {
            egui::Shape::Text(t)=>Some(TextItem {
                text:t.galley.job.text.clone(),pos:t.pos,size:t.galley.size(),clip:s.clip_rect
            }),
            _=>None
        }).collect()
    }

    fn find<'a>(items:&'a [TextItem],text:&str)->&'a TextItem {
        items.iter().find(|t|t.text==text).unwrap_or_else(||panic!("missing text {text}: {items:?}"))
    }

    #[test]
    fn navigation_clicks_and_cursors_preserve_text_input() {
        let mut h=Harness::new(1100.0);
        let items=h.settle();
        for label in ["Home","Explore","Library","My Playlist"] {
            assert_eq!(h.hover(find(&items,label).center()),CursorIcon::PointingHand,"{label}");
        }
        h.click(find(&items,"Explore").center());
        assert_eq!(h.active,NavPage::Explore);
        h.click(find(&items,"My Playlist").center());
        assert_eq!(h.active,NavPage::UserPlaylist(1));
        let library=find(&items,"Library").center();
        h.click(Pos2::new(200.0,library.y));
        assert_eq!(h.active,NavPage::Library);

        assert_eq!(h.hover(find(&items,"Home").center()),CursorIcon::PointingHand);
        assert_eq!(h.hover(find(&items,"Search text").center()),CursorIcon::Text);
        assert_eq!(h.hover(find(&items,"Playlist text").center()),CursorIcon::Text);
        assert_eq!(h.hover(find(&items,"PLAYLISTS").center()),CursorIcon::Default);
        assert_eq!(h.hover(Pos2::new(h.width*0.5,h.snap_center_y())),CursorIcon::PointingHand);

        h.snap.track=None;
        h.settle();
        assert_ne!(h.hover(Pos2::new(h.width*0.5,h.snap_center_y())),CursorIcon::PointingHand);
    }

    impl Harness {
        fn snap_center_y(&self)->f32 { 640.0-36.0 }
    }

    #[test]
    fn rendered_ticker_is_clipped_and_resets_for_new_tracks() {
        for width in [760.0,1100.0,1600.0] {
            let mut h=Harness::new(width);
            h.snap.track.as_mut().unwrap().title="Blue".into();
            h.snap.track.as_mut().unwrap().artist="Artist".into();
            let initial=h.settle();
            let start=find(&initial,"Blue").pos;
            let out=h.frame(3.0,vec![]);
            let later=texts(&out);
            out.drop_without_applying_deltas();
            assert_eq!(find(&later,"Blue").pos,start);
            // Allow initial layout passes to finish before checking idle repaints.
            let out=h.frame(0.5,vec![]);
            let idle=out.viewport_output.values().map(|v|v.repaint_delay).min().unwrap();
            out.drop_without_applying_deltas();
            assert_eq!(idle,std::time::Duration::MAX);

            let long="Top of the World Carpenters ヴァイオリンで弾いてみた【Violin Covered by AiVIOLIN】";
            h.snap.track.as_mut().unwrap().title=long.into();
            h.snap.track.as_mut().unwrap().path=PathBuf::from("first.mp3");
            let out=h.frame(0.02,vec![]);
            let first=texts(&out);out.drop_without_applying_deltas();
            let title=find(&first,long);
            assert_eq!(title.pos.x,start.x);
            assert!(title.clip.width()<title.size.x);

            let out=h.frame(1.0,vec![]);
            let paused=texts(&out);out.drop_without_applying_deltas();
            assert_eq!(find(&paused,long).pos.x,start.x);

            let out=h.frame(2.5,vec![]);
            let moving=texts(&out);out.drop_without_applying_deltas();
            assert!((find(&moving,long).pos.x-(start.x-70.0)).abs()<0.1);

            h.snap.track.as_mut().unwrap().path=PathBuf::from("second.mp3");
            let out=h.frame(0.1,vec![]);
            let reset=texts(&out);out.drop_without_applying_deltas();
            assert_eq!(find(&reset,long).pos.x,start.x);

            let time=moving.iter().find(|t|t.text.contains(" / ")).unwrap();
            assert!((time.center().x-width*0.5).abs()<=1.0);
        }
    }
}
