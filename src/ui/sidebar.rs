use egui::{
    Align, Button, Color32, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea, Sense,
    Stroke, TextEdit, Vec2,
};

use crate::db::UserPlaylist;
use crate::library::FolderPlaylist;
use crate::ui::theme::{
    paint_ember_logo, paint_explore_icon, paint_home_icon, paint_library_icon, ACCENT, ACCENT_SOFT,
    BG_CARD_HOVER, BG_INPUT, BG_SIDEBAR, BORDER_SUBTLE, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use crate::ui::NavPage;

pub struct SidebarAction {
    pub create_playlist_name: Option<String>,
}

pub fn show_sidebar(
    ctx: &egui::Context,
    active: &mut NavPage,
    folder_playlists: &[FolderPlaylist],
    user_playlists: &[UserPlaylist],
    liked_count: usize,
    queue_count: usize,
    creating_playlist: &mut bool,
    new_playlist_draft: &mut String,
) -> SidebarAction {
    let mut create_playlist_name = None;

    egui::SidePanel::left("ember_sidebar")
        .resizable(false)
        .exact_width(196.0)
        .frame(
            Frame::NONE
                .fill(BG_SIDEBAR)
                .inner_margin(Margin::symmetric(10, 10))
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE)),
        )
        .show(ctx, |ui| {
            // Brand header
            ui.horizontal(|ui| {
                let (logo_rect, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
                paint_ember_logo(ui.painter(), logo_rect);
                ui.add_space(6.0);
                ui.label(
                    RichText::new("Ember")
                        .size(18.0)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
            });

            ui.add_space(10.0);

            nav_item(ui, "Home", NavPage::Home, active, paint_home_icon);
            ui.add_space(3.0);
            nav_item(ui, "Explore", NavPage::Explore, active, paint_explore_icon);
            ui.add_space(3.0);
            nav_item(ui, "Library", NavPage::Library, active, paint_library_icon);

            ui.add_space(12.0);
            ui.separator();
            ui.add_space(8.0);

            compact_nav_item(ui, "Liked Songs", Some(liked_count), NavPage::Liked, active);
            compact_nav_item(ui, "History", None, NavPage::History, active);
            compact_nav_item(ui, "Queue", Some(queue_count), NavPage::Queue, active);
            compact_nav_item(ui, "Audio Settings", None, NavPage::Settings, active);

            ui.add_space(12.0);
            ui.separator();
            ui.add_space(8.0);

            ScrollArea::vertical()
                .id_salt("sidebar_playlists_scroll")
                .max_height((ui.available_height() - 24.0).max(80.0))
                .show(ui, |ui| {
                    // User playlists header + quick create
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("PLAYLISTS")
                                .size(11.0)
                                .strong()
                                .color(TEXT_MUTED),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let plus_btn = Button::new(
                                RichText::new("+ New").size(11.0).strong().color(ACCENT),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE);
                            if ui.add(plus_btn).clicked() {
                                *creating_playlist = !*creating_playlist;
                                new_playlist_draft.clear();
                            }
                        });
                    });

                    if *creating_playlist {
                        ui.add_space(4.0);
                        Frame::NONE
                            .fill(BG_INPUT)
                            .corner_radius(CornerRadius::same(6))
                            .stroke(Stroke::new(1.0_f32, ACCENT))
                            .inner_margin(Margin::symmetric(8, 4))
                            .show(ui, |ui| {
                                let resp = ui.add(
                                    TextEdit::singleline(new_playlist_draft)
                                        .frame(false)
                                        .hint_text("Playlist name...")
                                        .desired_width(f32::INFINITY),
                                );
                                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                    let trimmed = new_playlist_draft.trim().to_string();
                                    if !trimmed.is_empty() {
                                        create_playlist_name = Some(trimmed);
                                        *creating_playlist = false;
                                        new_playlist_draft.clear();
                                    }
                                }
                            });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    Button::new(RichText::new("Create").size(11.5).color(Color32::BLACK).strong())
                                        .fill(ACCENT)
                                        .corner_radius(CornerRadius::same(6)),
                                )
                                .clicked()
                            {
                                let trimmed = new_playlist_draft.trim().to_string();
                                if !trimmed.is_empty() {
                                    create_playlist_name = Some(trimmed);
                                    *creating_playlist = false;
                                    new_playlist_draft.clear();
                                }
                            }
                            if ui
                                .add(Button::new(RichText::new("Cancel").size(11.5)))
                                .clicked()
                            {
                                *creating_playlist = false;
                                new_playlist_draft.clear();
                            }
                        });
                    }

                    ui.add_space(4.0);
                    if user_playlists.is_empty() && !*creating_playlist {
                        ui.label(
                            RichText::new("No custom playlists yet")
                                .size(12.0)
                                .color(TEXT_MUTED),
                        );
                    } else {
                        for pl in user_playlists {
                            compact_nav_item(
                                ui,
                                &pl.name,
                                Some(pl.track_paths.len()),
                                NavPage::UserPlaylist(pl.id),
                                active,
                            );
                        }
                    }

                    ui.add_space(14.0);
                    ui.label(
                        RichText::new("FOLDER PLAYLISTS")
                            .size(11.0)
                            .strong()
                            .color(TEXT_MUTED),
                    );
                    ui.add_space(4.0);
                    if folder_playlists.is_empty() {
                        ui.label(
                            RichText::new("Subfolders with music appear here")
                                .size(12.0)
                                .color(TEXT_MUTED),
                        );
                    } else {
                        for pl in folder_playlists {
                            compact_nav_item(
                                ui,
                                &pl.name,
                                Some(pl.track_paths.len()),
                                NavPage::FolderPlaylist(pl.name.clone()),
                                active,
                            );
                        }
                    }
                });

            ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                ui.label(
                    RichText::new("Ember 1.0")
                        .size(11.0)
                        .color(TEXT_MUTED),
                );
            });
        });

    SidebarAction {
        create_playlist_name,
    }
}

fn nav_item(
    ui: &mut egui::Ui,
    label: &str,
    page: NavPage,
    active: &mut NavPage,
    paint_icon: fn(&egui::Painter, egui::Rect, Color32),
) {
    let is_selected = *active == page;
    let desired = Vec2::new(ui.available_width(), 32.0);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());

    let fill = if is_selected {
        ACCENT_SOFT
    } else if response.hovered() {
        BG_CARD_HOVER
    } else {
        Color32::TRANSPARENT
    };

    ui.painter().rect_filled(rect, CornerRadius::same(8), fill);

    if is_selected {
        let indicator = egui::Rect::from_min_size(
            egui::pos2(rect.left() + 2.0, rect.top() + 8.0),
            Vec2::new(3.0, rect.height() - 16.0),
        );
        ui.painter().rect_filled(indicator, CornerRadius::same(2), ACCENT);
    }

    let icon_color = if is_selected { ACCENT } else { TEXT_SECONDARY };
    let text_color = if is_selected { TEXT_PRIMARY } else { TEXT_SECONDARY };

    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.left() + 24.0, rect.center().y),
        Vec2::splat(17.0),
    );
    paint_icon(ui.painter(), icon_rect, icon_color);

    ui.painter().text(
        egui::pos2(rect.left() + 44.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(14.0),
        text_color,
    );

    if response.clicked() {
        *active = page;
    }
}

fn compact_nav_item(
    ui: &mut egui::Ui,
    label: &str,
    badge: Option<usize>,
    target: NavPage,
    active: &mut NavPage,
) {
    let selected = *active == target;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), Sense::click());
    let fill = if selected {
        ACCENT_SOFT
    } else if resp.hovered() {
        BG_CARD_HOVER
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, CornerRadius::same(6), fill);
    if selected {
        let bar = egui::Rect::from_min_size(
            egui::pos2(rect.left() + 2.0, rect.top() + 6.0),
            Vec2::new(3.0, rect.height() - 12.0),
        );
        ui.painter().rect_filled(bar, CornerRadius::same(2), ACCENT);
    }

    ui.painter().text(
        egui::pos2(rect.left() + 12.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(13.0),
        if selected { TEXT_PRIMARY } else { TEXT_SECONDARY },
    );

    if let Some(n) = badge {
        ui.painter().text(
            egui::pos2(rect.right() - 10.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            format!("{n}"),
            egui::FontId::proportional(11.0),
            TEXT_MUTED,
        );
    }

    if resp.clicked() {
        *active = target;
    }
}
