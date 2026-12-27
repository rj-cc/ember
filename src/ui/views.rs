use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use egui::{
    Button, Checkbox, Color32, CornerRadius, Frame, Margin, Pos2, Rect, RichText, ScrollArea,
    Sense, Stroke, TextEdit, TextureHandle, Vec2,
};

use crate::audio::output::OutputBackend;
use crate::audio::PlaybackSnapshot;
use crate::db::{AppSettings, HistoryEntry, UserPlaylist};
use crate::library::{LibraryTrack, MusicLibrary};
use crate::queue::PlayQueue;
use crate::ui::theme::{
    format_time, icon_button, paint_close_icon, paint_ember_logo,
    paint_fallback_artwork, paint_heart_icon, visible_slider, ACCENT, ACCENT_SOFT, BG_CARD,
    BG_CARD_HOVER, BG_INPUT, BG_MAIN, BORDER_SUBTLE, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use crate::ui::{LibraryTab, NavPage};

pub enum ViewEvent {
    None,
    SelectFolder,
    OpenFile,
    PlayQueueList {
        tracks: Vec<PathBuf>,
        start_index: usize,
        shuffle: bool,
    },
    Enqueue(PathBuf),
    ToggleLike(PathBuf),
    AddToUserPlaylist {
        playlist_id: i64,
        track_path: PathBuf,
    },
    RemoveFromUserPlaylist {
        playlist_id: i64,
        position: usize,
    },
    RenameUserPlaylist {
        playlist_id: i64,
        new_name: String,
    },
    DeleteUserPlaylist(i64),
    QueueJump(usize),
    QueueMoveUp(usize),
    QueueMoveDown(usize),
    QueueMoveTo { from: usize, to: usize },
    QueueRemove(usize),
    QueueClear,
    Navigate(NavPage),
    SwitchLibraryTab(LibraryTab),
    SettingsChanged,
    CreatePlaylistWithTrack(PathBuf),
}

pub struct ViewContext<'a> {
    pub page: &'a NavPage,
    pub library_tab: LibraryTab,
    pub search_query: &'a str,
    pub library: &'a MusicLibrary,
    pub user_playlists: &'a [UserPlaylist],
    pub liked: &'a HashSet<PathBuf>,
    pub history: &'a [HistoryEntry],
    pub queue: &'a PlayQueue,
    pub snap: &'a PlaybackSnapshot,
    pub textures: &'a HashMap<PathBuf, TextureHandle>,
}

pub fn show_main_content(
    ctx: &egui::Context,
    vc: &ViewContext<'_>,
    settings: &mut AppSettings,
    rename_draft: &mut String,
) -> ViewEvent {
    let mut event = ViewEvent::None;

    egui::CentralPanel::default()
        .frame(
            Frame::NONE
                .fill(BG_MAIN)
                .inner_margin(Margin::symmetric(18, 14)),
        )
        .show(ctx, |ui| {
            ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                if let Some(err) = &vc.snap.last_error {
                    Frame::NONE
                        .fill(Color32::from_rgb(56, 20, 16))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(160, 54, 40)))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            ui.label(RichText::new(err).color(Color32::from_rgb(255, 190, 180)));
                        });
                    ui.add_space(12.0);
                }

                // Live Search overrides main page while typing
                if !vc.search_query.trim().is_empty() {
                    event = show_search_results(ui, vc);
                    return;
                }

                match vc.page {
                    NavPage::Home => event = show_home(ui, vc),
                    NavPage::Explore => event = show_explore(ui, vc),
                    NavPage::Library => event = show_library(ui, vc),
                    NavPage::Liked => event = show_liked(ui, vc),
                    NavPage::History => event = show_history(ui, vc),
                    NavPage::Queue => event = show_queue(ui, vc),
                    NavPage::Settings => event = show_settings(ui, vc, settings),
                    NavPage::FolderPlaylist(name) => {
                        event = show_folder_playlist_detail(ui, name, vc);
                    }
                    NavPage::UserPlaylist(id) => {
                        event = show_user_playlist_detail(ui, *id, vc, rename_draft);
                    }
                    NavPage::Album { title, artist } => {
                        event = show_album_detail(ui, title, artist, vc);
                    }
                    NavPage::Artist(name) => {
                        event = show_artist_detail(ui, name, vc);
                    }
                }
            });
        });

    event
}

fn show_home(ui: &mut egui::Ui, vc: &ViewContext<'_>) -> ViewEvent {
    let mut event = ViewEvent::None;

    ui.horizontal(|ui| {
        ui.label(RichText::new("Home").size(21.0).strong().color(TEXT_PRIMARY));
        if let Some(root) = &vc.library.root_dir {
            ui.add_space(12.0);
            ui.label(
                RichText::new(format!(
                    "{} · {} songs · {} folder playlists",
                    root.display(),
                    vc.library.available_tracks().len(),
                    vc.library.folder_playlists.len()
                ))
                .size(12.5)
                .color(TEXT_MUTED),
            );
        }
    });
    ui.add_space(18.0);

    if vc.library.root_dir.is_none() && vc.library.tracks.is_empty() {
        Frame::NONE
            .fill(BG_CARD)
            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(Margin::same(28))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (logo_rect, _) = ui.allocate_exact_size(Vec2::splat(64.0), Sense::hover());
                    paint_ember_logo(ui.painter(), logo_rect);
                    ui.add_space(20.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("Welcome to Ember")
                                .size(22.0)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(
                                "Select your main music folder to scan local songs and turn subfolders into playlists automatically, or open a single audio file.",
                            )
                            .size(14.0)
                            .color(TEXT_SECONDARY),
                        );
                        ui.add_space(14.0);
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    Button::new(
                                        RichText::new("Select Music Folder")
                                            .color(Color32::BLACK)
                                            .strong()
                                            .size(14.0),
                                    )
                                    .fill(ACCENT)
                                    .corner_radius(CornerRadius::same(18))
                                    .min_size(Vec2::new(172.0, 38.0)),
                                )
                                .clicked()
                            {
                                event = ViewEvent::SelectFolder;
                            }
                            if ui
                                .add(
                                    Button::new(
                                        RichText::new("Open Single File")
                                            .color(TEXT_PRIMARY)
                                            .size(13.5),
                                    )
                                    .corner_radius(CornerRadius::same(18))
                                    .min_size(Vec2::new(140.0, 38.0)),
                                )
                                .clicked()
                            {
                                event = ViewEvent::OpenFile;
                            }
                        });
                    });
                });
            });
        return event;
    }

    // Folder Playlists shelf
    if !vc.library.folder_playlists.is_empty() {
        ui.label(RichText::new("Folder Playlists").size(18.0).strong().color(TEXT_PRIMARY));
        ui.add_space(10.0);
        ScrollArea::horizontal()
            .id_salt("home_folder_playlists")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for pl in &vc.library.folder_playlists {
                        let tex = pl.track_paths.iter().find_map(|p| vc.textures.get(p));
                        if media_card(
                            ui,
                            &pl.name,
                            &format!("Folder · {} tracks", pl.track_paths.len()),
                            tex,
                        ) {
                            event = ViewEvent::Navigate(NavPage::FolderPlaylist(pl.name.clone()));
                        }
                        ui.add_space(10.0);
                    }
                });
            });
        ui.add_space(20.0);
    }

    // User Playlists shelf
    if !vc.user_playlists.is_empty() {
        ui.label(RichText::new("Your Playlists").size(18.0).strong().color(TEXT_PRIMARY));
        ui.add_space(10.0);
        ScrollArea::horizontal()
            .id_salt("home_user_playlists")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for pl in vc.user_playlists {
                        let tex = pl.track_paths.iter().find_map(|p| vc.textures.get(p));
                        if media_card(
                            ui,
                            &pl.name,
                            &format!("Playlist · {} tracks", pl.track_paths.len()),
                            tex,
                        ) {
                            event = ViewEvent::Navigate(NavPage::UserPlaylist(pl.id));
                        }
                        ui.add_space(10.0);
                    }
                });
            });
        ui.add_space(20.0);
    }

    // Albums shelf
    if !vc.library.albums.is_empty() {
        ui.label(RichText::new("Albums").size(18.0).strong().color(TEXT_PRIMARY));
        ui.add_space(10.0);
        ScrollArea::horizontal()
            .id_salt("home_albums")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for album in &vc.library.albums {
                        let tex = album.track_paths.iter().find_map(|p| vc.textures.get(p));
                        if media_card(ui, &album.title, &album.artist, tex) {
                            event = ViewEvent::Navigate(NavPage::Album {
                                title: album.title.clone(),
                                artist: album.artist.clone(),
                            });
                        }
                        ui.add_space(10.0);
                    }
                });
            });
        ui.add_space(20.0);
    }

    // Quick Picks
    let songs = vc.library.available_tracks();
    if !songs.is_empty() {
        ui.label(RichText::new("Quick Picks").size(18.0).strong().color(TEXT_PRIMARY));
        ui.add_space(10.0);
        let list_paths: Vec<PathBuf> = songs.iter().take(15).map(|t| t.path().to_path_buf()).collect();
        for (idx, track) in songs.iter().take(15).enumerate() {
            let row_ev = track_row(ui, idx + 1, track, vc, &list_paths, idx, None);
            if !matches!(row_ev, ViewEvent::None) {
                event = row_ev;
            }
        }
    }

    event
}

fn show_explore(ui: &mut egui::Ui, vc: &ViewContext<'_>) -> ViewEvent {
    let mut event = ViewEvent::None;

    ui.label(RichText::new("Explore").size(26.0).strong().color(TEXT_PRIMARY));
    ui.add_space(4.0);
    ui.label(
        RichText::new("Browse your local music by artists and albums.")
            .size(13.5)
            .color(TEXT_SECONDARY),
    );
    ui.add_space(20.0);

    if vc.library.artists.is_empty() && vc.library.albums.is_empty() {
        ui.label(RichText::new("No local tracks scanned yet.").color(TEXT_MUTED));
        return event;
    }

    ui.label(RichText::new("Artists").size(18.0).strong().color(TEXT_PRIMARY));
    ui.add_space(10.0);
    let artists = &vc.library.artists;
    if let Some(i) = spread_card_grid(ui, artists.len(), |ui, i| {
        let artist = &artists[i];
        let tex = artist.track_paths.iter().find_map(|p| vc.textures.get(p));
        media_card(
            ui,
            &artist.name,
            &format!("{} tracks · {} albums", artist.track_paths.len(), artist.album_titles.len()),
            tex,
        )
    }) {
        event = ViewEvent::Navigate(NavPage::Artist(artists[i].name.clone()));
    }

    ui.add_space(24.0);

    ui.label(RichText::new("Albums").size(18.0).strong().color(TEXT_PRIMARY));
    ui.add_space(10.0);
    let albums = &vc.library.albums;
    if let Some(i) = spread_card_grid(ui, albums.len(), |ui, i| {
        let album = &albums[i];
        let tex = album.track_paths.iter().find_map(|p| vc.textures.get(p));
        media_card(ui, &album.title, &album.artist, tex)
    }) {
        event = ViewEvent::Navigate(NavPage::Album {
            title: albums[i].title.clone(),
            artist: albums[i].artist.clone(),
        });
    }

    event
}

fn show_library(ui: &mut egui::Ui, vc: &ViewContext<'_>) -> ViewEvent {
    let mut event = ViewEvent::None;

    ui.label(RichText::new("Library").size(26.0).strong().color(TEXT_PRIMARY));
    ui.add_space(12.0);

    ui.horizontal(|ui| {
        for (t, label) in [
            (LibraryTab::Songs, "Songs"),
            (LibraryTab::Playlists, "Playlists"),
            (LibraryTab::Albums, "Albums"),
            (LibraryTab::Artists, "Artists"),
        ] {
            let active = vc.library_tab == t;
            let btn = Button::new(
                RichText::new(label)
                    .color(if active { Color32::BLACK } else { TEXT_PRIMARY })
                    .strong(),
            )
            .fill(if active { ACCENT } else { BG_CARD })
            .corner_radius(CornerRadius::same(16))
            .min_size(Vec2::new(88.0, 32.0));
            if ui.add(btn).clicked() {
                event = ViewEvent::SwitchLibraryTab(t);
            }
        }
    });

    ui.add_space(18.0);

    match vc.library_tab {
        LibraryTab::Songs => {
            let tracks = vc.library.available_tracks();
            if tracks.is_empty() {
                ui.label(RichText::new("No songs found. Select a music folder.").color(TEXT_MUTED));
            } else {
                let list_paths: Vec<PathBuf> = tracks.iter().map(|t| t.path().to_path_buf()).collect();
                for (idx, track) in tracks.iter().enumerate() {
                    let row_ev = track_row(ui, idx + 1, track, vc, &list_paths, idx, None);
                    if !matches!(row_ev, ViewEvent::None) {
                        event = row_ev;
                    }
                }
            }
        }
        LibraryTab::Playlists => {
            if !vc.user_playlists.is_empty() {
                ui.label(RichText::new("Your Playlists").size(16.0).strong().color(TEXT_PRIMARY));
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    for pl in vc.user_playlists {
                        let tex = pl.track_paths.iter().find_map(|p| vc.textures.get(p));
                        if media_card(ui, &pl.name, &format!("{} tracks", pl.track_paths.len()), tex) {
                            event = ViewEvent::Navigate(NavPage::UserPlaylist(pl.id));
                        }
                    }
                });
                ui.add_space(18.0);
            }
            ui.label(RichText::new("Folder Playlists").size(16.0).strong().color(TEXT_PRIMARY));
            ui.add_space(8.0);
            if vc.library.folder_playlists.is_empty() {
                ui.label(RichText::new("No folder playlists found.").color(TEXT_MUTED));
            } else {
                ui.horizontal_wrapped(|ui| {
                    for pl in &vc.library.folder_playlists {
                        let tex = pl.track_paths.iter().find_map(|p| vc.textures.get(p));
                        if media_card(ui, &pl.name, &format!("{} tracks", pl.track_paths.len()), tex) {
                            event = ViewEvent::Navigate(NavPage::FolderPlaylist(pl.name.clone()));
                        }
                    }
                });
            }
        }
        LibraryTab::Albums => {
            ui.horizontal_wrapped(|ui| {
                for album in &vc.library.albums {
                    let tex = album.track_paths.iter().find_map(|p| vc.textures.get(p));
                    if media_card(ui, &album.title, &album.artist, tex) {
                        event = ViewEvent::Navigate(NavPage::Album {
                            title: album.title.clone(),
                            artist: album.artist.clone(),
                        });
                    }
                }
            });
        }
        LibraryTab::Artists => {
            ui.horizontal_wrapped(|ui| {
                for artist in &vc.library.artists {
                    let tex = artist.track_paths.iter().find_map(|p| vc.textures.get(p));
                    if media_card(ui, &artist.name, &format!("{} tracks", artist.track_paths.len()), tex) {
                        event = ViewEvent::Navigate(NavPage::Artist(artist.name.clone()));
                    }
                }
            });
        }
    }

    event
}

fn show_liked(ui: &mut egui::Ui, vc: &ViewContext<'_>) -> ViewEvent {
    let mut event = ViewEvent::None;
    ui.label(RichText::new("Liked Songs").size(26.0).strong().color(TEXT_PRIMARY));
    ui.add_space(14.0);

    let liked_tracks: Vec<&LibraryTrack> = vc
        .library
        .ordered_paths
        .iter()
        .filter(|p| vc.liked.contains(*p))
        .filter_map(|p| vc.library.tracks.get(p))
        .collect();

    if liked_tracks.is_empty() {
        ui.label(RichText::new("No liked songs yet. Click the heart on any track to save it here.").color(TEXT_MUTED));
        return event;
    }

    let list_paths: Vec<PathBuf> = liked_tracks
        .iter()
        .filter(|t| t.available)
        .map(|t| t.path().to_path_buf())
        .collect();

    for (idx, track) in liked_tracks.iter().enumerate() {
        let row_ev = track_row(ui, idx + 1, track, vc, &list_paths, idx.min(list_paths.len().saturating_sub(1)), None);
        if !matches!(row_ev, ViewEvent::None) {
            event = row_ev;
        }
    }
    event
}

fn show_history(ui: &mut egui::Ui, vc: &ViewContext<'_>) -> ViewEvent {
    let mut event = ViewEvent::None;
    ui.label(RichText::new("Listening History").size(26.0).strong().color(TEXT_PRIMARY));
    ui.add_space(14.0);

    if vc.history.is_empty() {
        ui.label(RichText::new("Songs you play will appear here.").color(TEXT_MUTED));
        return event;
    }

    let mut list_paths = Vec::new();
    let mut entries = Vec::new();
    for h in vc.history {
        if let Some(t) = vc.library.tracks.get(&h.track_path) {
            list_paths.push(t.path().to_path_buf());
            entries.push(t);
        }
    }

    for (idx, track) in entries.iter().enumerate() {
        let row_ev = track_row(ui, idx + 1, track, vc, &list_paths, idx, None);
        if !matches!(row_ev, ViewEvent::None) {
            event = row_ev;
        }
    }
    event
}

fn show_queue(ui: &mut egui::Ui, vc: &ViewContext<'_>) -> ViewEvent {
    let mut event = ViewEvent::None;

    ui.horizontal(|ui| {
        ui.label(RichText::new("Playback Queue").size(26.0).strong().color(TEXT_PRIMARY));
        ui.add_space(12.0);
        if !vc.queue.items.is_empty() {
            if ui
                .add(Button::new(RichText::new("Clear Queue").color(TEXT_SECONDARY)))
                .clicked()
            {
                event = ViewEvent::QueueClear;
            }
        }
    });
    ui.add_space(14.0);

    if vc.queue.items.is_empty() {
        ui.label(RichText::new("Your queue is empty. Play a song or playlist to populate it.").color(TEXT_MUTED));
        return event;
    }

    // Index of the queue row being dragged, if any.
    #[derive(Clone, Copy)]
    struct QueueDrag(usize);

    let dragging = egui::DragAndDrop::payload::<QueueDrag>(ui.ctx()).map(|d| d.0);

    for (idx, path) in vc.queue.items.iter().enumerate() {
        let is_current = vc.queue.current_index == Some(idx);
        let title = vc
            .library
            .tracks
            .get(path)
            .map(|t| t.metadata.title.clone())
            .unwrap_or_else(|| {
                path.file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Track")
                    .to_string()
            });
        let artist = vc
            .library
            .tracks
            .get(path)
            .map(|t| t.metadata.artist.as_str())
            .unwrap_or("Local File");

        let drop_hover = dragging.is_some_and(|from| from != idx);
        let row = Frame::NONE
            .fill(if is_current { ACCENT_SOFT } else { BG_CARD })
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::symmetric(14, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.set_min_height(26.0);

                    // Drag handle: six dots. Drag a row onto another row to reorder.
                    let (grip_rect, _) = ui.allocate_exact_size(Vec2::new(16.0, 26.0), Sense::hover());
                    let grip_id = ui.id().with(("queue_drag_handle", idx));
                    let grip = ui
                        .interact(grip_rect, grip_id, Sense::drag())
                        .on_hover_text("Drag to reorder");
                    if grip.dragged() {
                        egui::DragAndDrop::set_payload(ui.ctx(), QueueDrag(idx));
                    }
                    if grip.hovered() || grip.dragged() {
                        ui.ctx().set_cursor_icon(if grip.dragged() {
                            egui::CursorIcon::Grabbing
                        } else {
                            egui::CursorIcon::Grab
                        });
                    }
                    let dot_color = if grip.hovered() || grip.dragged() || dragging == Some(idx) {
                        TEXT_PRIMARY
                    } else {
                        TEXT_MUTED
                    };
                    let gc = grip_rect.center();
                    for dx in [-3.0_f32, 3.0] {
                        for dy in [-7.0_f32, 0.0, 7.0] {
                            ui.painter()
                                .circle_filled(Pos2::new(gc.x + dx, gc.y + dy), 1.6, dot_color);
                        }
                    }

                    // Fixed-width, right-aligned number column, vertically centered with the title.
                    let (num_rect, _) = ui.allocate_exact_size(Vec2::new(30.0, 26.0), Sense::hover());
                    ui.painter().text(
                        Pos2::new(num_rect.right() - 4.0, num_rect.center().y),
                        egui::Align2::RIGHT_CENTER,
                        format!("{}", idx + 1),
                        egui::FontId::proportional(14.0),
                        if is_current { ACCENT } else { TEXT_SECONDARY },
                    );
                    ui.add_space(6.0);

                    if ui
                        .add(
                            Button::new(
                                RichText::new(&title)
                                    .strong()
                                    .color(if is_current { ACCENT } else { TEXT_PRIMARY }),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE),
                        )
                        .clicked()
                    {
                        event = ViewEvent::QueueJump(idx);
                    }
                    ui.label(RichText::new(artist).size(12.0).color(TEXT_SECONDARY));

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button(ui, 22.0, |p, r, c| paint_close_icon(p, r, c), TEXT_SECONDARY)
                            .on_hover_text("Remove")
                            .clicked()
                        {
                            event = ViewEvent::QueueRemove(idx);
                        }
                    });
                });
            });

        let row_resp = row.response;
        // Dragging anywhere on the row (except the remove button) starts a reorder.
        // A plain click still reaches the title button and jumps to that song.
        let remove_zone = Rect::from_min_max(
            Pos2::new(row_resp.rect.right() - 44.0, row_resp.rect.top()),
            row_resp.rect.right_bottom(),
        );
        let press_origin = ui.input(|i| i.pointer.press_origin());
        let row_drag = ui.input(|i| i.pointer.is_decidedly_dragging())
            && press_origin.is_some_and(|o| row_resp.rect.contains(o) && !remove_zone.contains(o));
        if row_drag {
            egui::DragAndDrop::set_payload(ui.ctx(), QueueDrag(idx));
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        if drop_hover && row_resp.contains_pointer() {
            ui.painter().rect_stroke(
                row_resp.rect,
                CornerRadius::same(8),
                Stroke::new(1.5_f32, ACCENT),
                egui::StrokeKind::Inside,
            );
            // Insertion marker on the side the dragged row will land.
            if let Some(from) = dragging {
                let y = if from > idx { row_resp.rect.top() - 2.0 } else { row_resp.rect.bottom() + 2.0 };
                ui.painter().line_segment(
                    [Pos2::new(row_resp.rect.left(), y), Pos2::new(row_resp.rect.right(), y)],
                    Stroke::new(2.0_f32, ACCENT),
                );
            }
        }
        if let Some(QueueDrag(from)) = row_resp.dnd_release_payload::<QueueDrag>().map(|p| *p) {
            if from != idx {
                event = ViewEvent::QueueMoveTo { from, to: idx };
            }
        }
        ui.add_space(4.0);
    }

    event
}

fn show_settings(
    ui: &mut egui::Ui,
    vc: &ViewContext<'_>,
    settings: &mut AppSettings,
) -> ViewEvent {
    let mut event = ViewEvent::None;

    ui.label(RichText::new("Audio & Library Settings").size(26.0).strong().color(TEXT_PRIMARY));
    ui.add_space(18.0);

    Frame::NONE
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(20))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Main Music Directory").size(16.0).strong().color(TEXT_PRIMARY));
            ui.add_space(6.0);
            let dir_text = vc
                .library
                .root_dir
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "Not selected".to_string());
            ui.label(RichText::new(dir_text).size(13.0).color(TEXT_SECONDARY));
            ui.add_space(10.0);
            if ui
                .add(
                    Button::new(RichText::new("Change Music Folder").color(Color32::BLACK).strong())
                        .fill(ACCENT)
                        .corner_radius(CornerRadius::same(16)),
                )
                .clicked()
            {
                event = ViewEvent::SelectFolder;
            }
        });

    ui.add_space(16.0);

    Frame::NONE
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(20))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Dual-Deck Playback & Mixing").size(16.0).strong().color(TEXT_PRIMARY));
            ui.add_space(12.0);

            let mut changed = false;

            if ui
                .add(Checkbox::new(
                    &mut settings.crossfade_enabled,
                    "Overlapping Crossfade (auto end-of-track + manual Next & Previous)",
                ))
                .changed()
            {
                changed = true;
            }

            ui.horizontal(|ui| {
                ui.label(RichText::new("Crossfade Duration:").color(TEXT_SECONDARY));
                let mut v = settings.crossfade_secs as f32;
                if visible_slider(ui, &mut v, 1.0..=12.0, 180.0) {
                    settings.crossfade_secs = (v * 2.0).round() / 2.0;
                    changed = true;
                }
                ui.label(
                    RichText::new(format!("{:.1} s", settings.crossfade_secs))
                        .color(TEXT_PRIMARY)
                        .strong(),
                );
            });

            if ui
                .add(Checkbox::new(
                    &mut settings.dj_mode,
                    "DJ Mode (Low-Pass sweep on outgoing deck + High-Pass sweep on incoming deck)",
                ))
                .changed()
            {
                changed = true;
            }

            if ui
                .add(Checkbox::new(
                    &mut settings.gapless,
                    "Gapless Playback (active when Crossfade is off)",
                ))
                .changed()
            {
                changed = true;
            }

            if ui
                .add(Checkbox::new(
                    &mut settings.volume_leveling,
                    "Volume Leveling (normalize track loudness to -14 dBFS RMS)",
                ))
                .changed()
            {
                changed = true;
            }

            ui.horizontal(|ui| {
                ui.label(RichText::new("Previous Restart Threshold:").color(TEXT_SECONDARY));
                let mut v = settings.restart_threshold_secs as f32;
                if visible_slider(ui, &mut v, 1.0..=10.0, 180.0) {
                    settings.restart_threshold_secs = ((v * 2.0).round() / 2.0) as f64;
                    changed = true;
                }
                ui.label(
                    RichText::new(format!("{:.1} s", settings.restart_threshold_secs))
                        .color(TEXT_PRIMARY)
                        .strong(),
                );
            });

            ui.add_space(8.0);
            let backend_label = match &vc.snap.backend {
                OutputBackend::Cpal(name) => format!("Active Audio Output: {name}"),
                OutputBackend::VirtualSink => "Active Audio Output: Virtual Sink".to_string(),
            };
            ui.label(RichText::new(backend_label).size(12.0).color(TEXT_MUTED));

            if changed {
                event = ViewEvent::SettingsChanged;
            }
        });

    event
}

fn show_search_results(ui: &mut egui::Ui, vc: &ViewContext<'_>) -> ViewEvent {
    let mut event = ViewEvent::None;
    let q = vc.search_query.trim();
    let res = vc.library.search(q);

    ui.label(
        RichText::new(format!("Search results for '{q}'"))
            .size(24.0)
            .strong()
            .color(TEXT_PRIMARY),
    );
    ui.add_space(16.0);

    let matching_user_playlists: Vec<&UserPlaylist> = vc
        .user_playlists
        .iter()
        .filter(|p| p.name.to_lowercase().contains(&q.to_lowercase()))
        .collect();

    if res.track_paths.is_empty()
        && res.album_indices.is_empty()
        && res.artist_indices.is_empty()
        && res.folder_playlist_names.is_empty()
        && matching_user_playlists.is_empty()
    {
        ui.label(RichText::new("No matching songs, artists, albums, or playlists.").color(TEXT_MUTED));
        return event;
    }

    if !res.track_paths.is_empty() {
        ui.label(RichText::new("Songs").size(17.0).strong().color(TEXT_PRIMARY));
        ui.add_space(8.0);
        for (idx, path) in res.track_paths.iter().enumerate() {
            if let Some(track) = vc.library.tracks.get(path) {
                let row_ev = track_row(ui, idx + 1, track, vc, &res.track_paths, idx, None);
                if !matches!(row_ev, ViewEvent::None) {
                    event = row_ev;
                }
            }
        }
        ui.add_space(16.0);
    }

    if !res.album_indices.is_empty() {
        ui.label(RichText::new("Albums").size(17.0).strong().color(TEXT_PRIMARY));
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            for &i in &res.album_indices {
                let album = &vc.library.albums[i];
                let tex = album.track_paths.iter().find_map(|p| vc.textures.get(p));
                if media_card(ui, &album.title, &album.artist, tex) {
                    event = ViewEvent::Navigate(NavPage::Album {
                        title: album.title.clone(),
                        artist: album.artist.clone(),
                    });
                }
            }
        });
        ui.add_space(16.0);
    }

    if !res.artist_indices.is_empty() {
        ui.label(RichText::new("Artists").size(17.0).strong().color(TEXT_PRIMARY));
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            for &i in &res.artist_indices {
                let artist = &vc.library.artists[i];
                let tex = artist.track_paths.iter().find_map(|p| vc.textures.get(p));
                if media_card(ui, &artist.name, &format!("{} tracks", artist.track_paths.len()), tex) {
                    event = ViewEvent::Navigate(NavPage::Artist(artist.name.clone()));
                }
            }
        });
    }

    event
}

fn show_folder_playlist_detail(ui: &mut egui::Ui, name: &str, vc: &ViewContext<'_>) -> ViewEvent {
    let Some(pl) = vc.library.folder_playlists.iter().find(|p| p.name == name) else {
        ui.label(RichText::new("Folder playlist not found.").color(TEXT_MUTED));
        return ViewEvent::None;
    };
    let tracks: Vec<&LibraryTrack> = pl
        .track_paths
        .iter()
        .filter_map(|p| vc.library.tracks.get(p))
        .collect();
    let tex = pl.track_paths.iter().find_map(|p| vc.textures.get(p));
    split_detail_page(
        ui,
        "FOLDER PLAYLIST",
        &pl.name,
        &format!("{} tracks · {}", tracks.len(), pl.folder_path.display()),
        tex,
        &tracks,
        vc,
        None,
    )
}

fn show_user_playlist_detail(
    ui: &mut egui::Ui,
    playlist_id: i64,
    vc: &ViewContext<'_>,
    rename_draft: &mut String,
) -> ViewEvent {
    let Some(pl) = vc.user_playlists.iter().find(|p| p.id == playlist_id) else {
        ui.label(RichText::new("Playlist not found.").color(TEXT_MUTED));
        return ViewEvent::None;
    };
    let tracks: Vec<&LibraryTrack> = pl
        .track_paths
        .iter()
        .filter_map(|p| vc.library.tracks.get(p))
        .collect();
    let tex = pl.track_paths.iter().find_map(|p| vc.textures.get(p));

    let mut event = split_detail_page(
        ui,
        "PLAYLIST",
        &pl.name,
        &format!("{} tracks · Custom Playlist", tracks.len()),
        tex,
        &tracks,
        vc,
        Some(playlist_id),
    );

    ui.add_space(18.0);
    ui.separator();
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        Frame::NONE
            .fill(BG_INPUT)
            .corner_radius(CornerRadius::same(6))
            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
            .inner_margin(Margin::symmetric(10, 5))
            .show(ui, |ui| {
                ui.add(
                    TextEdit::singleline(rename_draft)
                        .frame(false)
                        .hint_text("Rename playlist...")
                        .desired_width(180.0),
                );
            });
        if ui.button("Rename").clicked() && !rename_draft.trim().is_empty() {
            event = ViewEvent::RenameUserPlaylist {
                playlist_id,
                new_name: rename_draft.trim().to_string(),
            };
            rename_draft.clear();
        }
        if ui
            .add(Button::new(RichText::new("Delete Playlist").color(Color32::from_rgb(255, 130, 120))))
            .clicked()
        {
            event = ViewEvent::DeleteUserPlaylist(playlist_id);
        }
    });

    event
}

fn show_album_detail(
    ui: &mut egui::Ui,
    title: &str,
    artist: &str,
    vc: &ViewContext<'_>,
) -> ViewEvent {
    let Some(album) = vc
        .library
        .albums
        .iter()
        .find(|a| a.title == title && a.artist == artist)
    else {
        ui.label(RichText::new("Album not found.").color(TEXT_MUTED));
        return ViewEvent::None;
    };
    let tracks: Vec<&LibraryTrack> = album
        .track_paths
        .iter()
        .filter_map(|p| vc.library.tracks.get(p))
        .collect();
    let tex = album.track_paths.iter().find_map(|p| vc.textures.get(p));
    split_detail_page(
        ui,
        "ALBUM",
        &album.title,
        &format!("{} · {} tracks", album.artist, tracks.len()),
        tex,
        &tracks,
        vc,
        None,
    )
}

fn show_artist_detail(ui: &mut egui::Ui, name: &str, vc: &ViewContext<'_>) -> ViewEvent {
    let Some(artist) = vc.library.artists.iter().find(|a| a.name == name) else {
        ui.label(RichText::new("Artist not found.").color(TEXT_MUTED));
        return ViewEvent::None;
    };
    let tracks: Vec<&LibraryTrack> = artist
        .track_paths
        .iter()
        .filter_map(|p| vc.library.tracks.get(p))
        .collect();
    let tex = artist.track_paths.iter().find_map(|p| vc.textures.get(p));
    split_detail_page(
        ui,
        "ARTIST",
        &artist.name,
        &format!("{} tracks · {} albums", tracks.len(), artist.album_titles.len()),
        tex,
        &tracks,
        vc,
        None,
    )
}

fn split_detail_page(
    ui: &mut egui::Ui,
    kind: &str,
    title: &str,
    subtitle: &str,
    cover: Option<&TextureHandle>,
    tracks: &[&LibraryTrack],
    vc: &ViewContext<'_>,
    removable_playlist_id: Option<i64>,
) -> ViewEvent {
    let mut event = ViewEvent::None;
    let playable_paths: Vec<PathBuf> = tracks
        .iter()
        .filter(|t| t.available)
        .map(|t| t.path().to_path_buf())
        .collect();

    ui.horizontal_top(|ui| {
        // LEFT: Cover art & metadata
        ui.vertical(|ui| {
            ui.set_width(180.0);
            let (art_rect, _) = ui.allocate_exact_size(Vec2::splat(164.0), Sense::hover());
            if let Some(tex) = cover {
                ui.painter().image(
                    tex.id(),
                    art_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            } else {
                paint_fallback_artwork(ui.painter(), art_rect, 12);
            }
            ui.add_space(14.0);
            ui.label(RichText::new(kind).size(11.0).strong().color(ACCENT));
            ui.add_space(4.0);
            ui.label(RichText::new(title).size(22.0).strong().color(TEXT_PRIMARY));
            ui.add_space(4.0);
            ui.label(RichText::new(subtitle).size(12.5).color(TEXT_SECONDARY));
            ui.add_space(14.0);

            if !playable_paths.is_empty() {
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            Button::new(RichText::new("Play All").color(Color32::BLACK).strong())
                                .fill(ACCENT)
                                .corner_radius(CornerRadius::same(18))
                                .min_size(Vec2::new(104.0, 36.0)),
                        )
                        .clicked()
                    {
                        event = ViewEvent::PlayQueueList {
                            tracks: playable_paths.clone(),
                            start_index: 0,
                            shuffle: false,
                        };
                    }
                    if ui
                        .add(
                            Button::new(RichText::new("Shuffle").color(TEXT_PRIMARY))
                                .corner_radius(CornerRadius::same(18))
                                .min_size(Vec2::new(88.0, 36.0)),
                        )
                        .clicked()
                    {
                        event = ViewEvent::PlayQueueList {
                            tracks: playable_paths.clone(),
                            start_index: 0,
                            shuffle: true,
                        };
                    }
                });
            }
        });

        ui.add_space(24.0);

        // RIGHT: Track listing
        ui.vertical(|ui| {
            ui.set_width(ui.available_width());
            if tracks.is_empty() {
                ui.label(RichText::new("No tracks in this playlist yet.").color(TEXT_MUTED));
            }
            for (idx, track) in tracks.iter().enumerate() {
                let start_idx = playable_paths
                    .iter()
                    .position(|p| p == track.path())
                    .unwrap_or(0);
                let row_ev = track_row(
                    ui,
                    idx + 1,
                    track,
                    vc,
                    &playable_paths,
                    start_idx,
                    removable_playlist_id.map(|pid| (pid, idx)),
                );
                if !matches!(row_ev, ViewEvent::None) {
                    event = row_ev;
                }
            }
        });
    });

    event
}

const MEDIA_CARD_SIZE: Vec2 = Vec2::new(136.0, 176.0);

/// Lays out fixed-size media cards in a left-aligned grid across the full
/// content width. Neighboring cards keep a small, constant gap, and a row holds
/// as many cards as fit before wrapping. Extra space stays on the right, free
/// for more cards.
/// Returns the index of the clicked card, if any.
fn spread_card_grid(
    ui: &mut egui::Ui,
    count: usize,
    mut draw: impl FnMut(&mut egui::Ui, usize) -> bool,
) -> Option<usize> {
    if count == 0 {
        return None;
    }
    let card = MEDIA_CARD_SIZE;
    let gap = 12.0;
    let avail = ui.available_width().max(card.x);
    let cols = (((avail + gap) / (card.x + gap)).floor() as usize).max(1);
    let mut clicked = None;

    let mut i = 0;
    while i < count {
        let row_len = (count - i).min(cols);
        let (row_rect, _) = ui.allocate_exact_size(Vec2::new(avail, card.y), Sense::hover());
        for c in 0..row_len {
            let x = c as f32 * (card.x + gap);
            let rect = Rect::from_min_size(Pos2::new(row_rect.left() + x, row_rect.top()), card);
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(rect)
                    .layout(egui::Layout::left_to_right(egui::Align::Min)),
            );
            if draw(&mut child, i + c) {
                clicked = Some(i + c);
            }
        }
        i += row_len;
        if i < count {
            ui.add_space(gap);
        }
    }
    clicked
}

fn media_card(
    ui: &mut egui::Ui,
    title: &str,
    subtitle: &str,
    cover: Option<&TextureHandle>,
) -> bool {
    let card_size = MEDIA_CARD_SIZE;
    let (rect, resp) = ui.allocate_exact_size(card_size, Sense::click());
    let fill = if resp.hovered() { BG_CARD_HOVER } else { BG_CARD };
    ui.painter().rect_filled(rect, CornerRadius::same(10), fill);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(10),
        Stroke::new(1.0_f32, if resp.hovered() { ACCENT } else { BORDER_SUBTLE }),
        egui::StrokeKind::Inside,
    );

    let art_rect = Rect::from_min_size(
        Pos2::new(rect.left() + 10.0, rect.top() + 10.0),
        Vec2::splat(116.0),
    );
    if let Some(tex) = cover {
        ui.painter().image(
            tex.id(),
            art_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        paint_fallback_artwork(ui.painter(), art_rect, 8);
    }

    ui.painter().text(
        Pos2::new(rect.left() + 10.0, art_rect.bottom() + 15.0),
        egui::Align2::LEFT_CENTER,
        truncate_label(title, 18),
        egui::FontId::proportional(13.5),
        TEXT_PRIMARY,
    );
    ui.painter().text(
        Pos2::new(rect.left() + 10.0, art_rect.bottom() + 31.0),
        egui::Align2::LEFT_CENTER,
        truncate_label(subtitle, 22),
        egui::FontId::proportional(11.5),
        TEXT_SECONDARY,
    );

    resp.clicked()
}

fn track_row(
    ui: &mut egui::Ui,
    index: usize,
    track: &LibraryTrack,
    vc: &ViewContext<'_>,
    context_list: &[PathBuf],
    context_index: usize,
    removable: Option<(i64, usize)>,
) -> ViewEvent {
    let mut event = ViewEvent::None;
    let is_current = vc
        .snap
        .track
        .as_ref()
        .map(|t| t.path == track.metadata.path)
        .unwrap_or(false);
    let is_liked = vc.liked.contains(&track.metadata.path);

    Frame::NONE
        .fill(if is_current { ACCENT_SOFT } else { Color32::TRANSPARENT })
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{index:>2}"))
                        .size(12.0)
                        .color(if is_current { ACCENT } else { TEXT_MUTED }),
                );

                let (art_rect, art_resp) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::click());
                if let Some(tex) = vc.textures.get(track.path()) {
                    ui.painter().image(
                        tex.id(),
                        art_rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                } else {
                    paint_fallback_artwork(ui.painter(), art_rect, 5);
                }
                if track.available && art_resp.clicked() {
                    event = ViewEvent::PlayQueueList {
                        tracks: context_list.to_vec(),
                        start_index: context_index,
                        shuffle: false,
                    };
                }

                ui.vertical(|ui| {
                    let title_label = if track.available {
                        track.metadata.title.clone()
                    } else {
                        format!("{} (Unavailable)", track.metadata.title)
                    };
                    let title_btn = Button::new(
                        RichText::new(title_label)
                            .size(13.5)
                            .strong()
                            .color(if !track.available {
                                TEXT_MUTED
                            } else if is_current {
                                ACCENT
                            } else {
                                TEXT_PRIMARY
                            }),
                    )
                    .fill(Color32::TRANSPARENT)
                    .stroke(Stroke::NONE);
                    if ui.add(title_btn).clicked() && track.available {
                        event = ViewEvent::PlayQueueList {
                            tracks: context_list.to_vec(),
                            start_index: context_index,
                            shuffle: false,
                        };
                    }
                    let folder_tag = track.folder_playlist.as_deref().unwrap_or("Root Folder");
                    ui.label(
                        RichText::new(format!(
                            "{} · {} · {}",
                            track.metadata.artist, track.metadata.album, folder_tag
                        ))
                        .size(11.5)
                        .color(TEXT_SECONDARY),
                    );
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format_time(track.metadata.duration_secs))
                            .size(12.0)
                            .color(TEXT_MUTED),
                    );

                    if let Some((pid, pos)) = removable {
                        if icon_button(ui, 22.0, |p, r, c| paint_close_icon(p, r, c), TEXT_SECONDARY)
                            .on_hover_text("Remove from playlist")
                            .clicked()
                        {
                            event = ViewEvent::RemoveFromUserPlaylist {
                                playlist_id: pid,
                                position: pos,
                            };
                        }
                    }

                    ui.menu_button(
                        RichText::new("Add to Playlist").size(11.5).color(TEXT_PRIMARY),
                        |ui| {
                            ui.set_min_width(160.0);
                            if vc.user_playlists.is_empty() {
                                ui.label(
                                    RichText::new("No playlists yet")
                                        .size(11.5)
                                        .color(TEXT_MUTED),
                                );
                            }
                            for pl in vc.user_playlists {
                                if ui.button(&pl.name).clicked() {
                                    event = ViewEvent::AddToUserPlaylist {
                                        playlist_id: pl.id,
                                        track_path: track.path().to_path_buf(),
                                    };
                                    ui.close_menu();
                                }
                            }
                            if !vc.user_playlists.is_empty() {
                                ui.separator();
                            }
                            if ui.button("+ New playlist and add").clicked() {
                                event = ViewEvent::CreatePlaylistWithTrack(track.path().to_path_buf());
                                ui.close_menu();
                            }
                        },
                    )
                    .response
                    .on_hover_text("Add this song to a playlist");

                    if track.available
                        && ui
                            .add(
                                Button::new(
                                    RichText::new("Add to Queue").size(11.5).color(TEXT_PRIMARY),
                                )
                                .corner_radius(CornerRadius::same(6)),
                            )
                            .on_hover_text("Add this song to the end of the queue")
                            .clicked()
                    {
                        event = ViewEvent::Enqueue(track.path().to_path_buf());
                    }

                    let (heart_rect, heart_resp) =
                        ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                    let heart_color = if is_liked {
                        ACCENT
                    } else if heart_resp.hovered() {
                        TEXT_PRIMARY
                    } else {
                        TEXT_SECONDARY
                    };
                    paint_heart_icon(ui.painter(), heart_rect, is_liked, heart_color);
                    if heart_resp.on_hover_text("Like song").clicked() {

                        event = ViewEvent::ToggleLike(track.path().to_path_buf());
                    }
                });
            });
        });

    event
}

fn truncate_label(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}
