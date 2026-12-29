use egui::{
    Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea, Sense, Stroke, Vec2,
};
use shadcn_egui::components::button::{Button, ButtonSize, ButtonVariant};
use shadcn_egui::components::input::Input;
use shadcn_egui::components::separator::Separator;
use shadcn_egui::icons::phosphor;

use crate::db::UserPlaylist;
use crate::library::FolderPlaylist;
use crate::ui::theme::{
    draw_ember_logo, icon, ACCENT, ACCENT_SOFT, BG_CARD_HOVER, BG_SIDEBAR, BORDER_SUBTLE,
    FONT_BODY, FONT_CAPTION, RADIUS_DEFAULT, SPACE_MD, SPACE_SM, SPACE_XS, TEXT_MUTED,
    TEXT_PRIMARY, TEXT_SECONDARY,
};
use crate::ui::NavPage;

pub struct SidebarAction {
    pub create_playlist_name: Option<String>,
}

pub fn show_sidebar(
    ui: &mut egui::Ui,
    active: &mut NavPage,
    folder_playlists: &[FolderPlaylist],
    user_playlists: &[UserPlaylist],
    liked_count: usize,
    queue_count: usize,
    creating_playlist: &mut bool,
    new_playlist_draft: &mut String,
) -> SidebarAction {
    let mut create_playlist_name = None;

    egui::Panel::left("ember_sidebar")
        .resizable(true)
        .default_size(216.0)
        .size_range(180.0..=300.0)
        .frame(
            Frame::NONE
                .fill(BG_SIDEBAR)
                .inner_margin(Margin::symmetric(12, 12))
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE)),
        )
        .show(ui, |ui| {
            // Brand header with approved Ember Mega Charizard Y logo
            ui.horizontal(|ui| {
                let (logo_rect, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                draw_ember_logo(ui, logo_rect);
                ui.add_space(SPACE_SM);
                ui.label(
                    RichText::new("Ember")
                        .size(18.0)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
            });

            ui.add_space(SPACE_MD);

            sidebar_nav_row(ui, phosphor::HOUSE, "Home", None, NavPage::Home, active);
            ui.add_space(2.0);
            sidebar_nav_row(ui, phosphor::COMPASS, "Explore", None, NavPage::Explore, active);
            ui.add_space(2.0);
            sidebar_nav_row(ui, phosphor::BOOKS, "Library", None, NavPage::Library, active);

            ui.add_space(SPACE_XS);
            ui.add(Separator::new());
            ui.add_space(SPACE_XS);

            sidebar_nav_row(
                ui,
                phosphor::HEART,
                "Liked Songs",
                Some(liked_count),
                NavPage::Liked,
                active,
            );
            ui.add_space(2.0);
            sidebar_nav_row(
                ui,
                phosphor::CLOCK_COUNTER_CLOCKWISE,
                "History",
                None,
                NavPage::History,
                active,
            );
            ui.add_space(2.0);
            sidebar_nav_row(
                ui,
                phosphor::QUEUE,
                "Queue",
                Some(queue_count),
                NavPage::Queue,
                active,
            );
            ui.add_space(2.0);
            sidebar_nav_row(
                ui,
                phosphor::SLIDERS_HORIZONTAL,
                "Audio Settings",
                None,
                NavPage::Settings,
                active,
            );

            ui.add_space(SPACE_SM);
            ui.add(Separator::new());
            ui.add_space(SPACE_SM);

            // Reserve dedicated footer space so the scroll area NEVER overlaps the version label.
            let footer_h = 38.0;
            let scroll_h = (ui.available_height() - footer_h).max(60.0);

            ScrollArea::vertical()
                .id_salt("sidebar_playlists_scroll")
                .max_height(scroll_h)
                .auto_shrink([false, false])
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
                            if ui
                                .add(
                                    Button::new("New")
                                        .icon(phosphor::PLUS)
                                        .variant(ButtonVariant::Ghost)
                                        .size(ButtonSize::Xs),
                                )
                                .clicked()
                            {
                                *creating_playlist = !*creating_playlist;
                                new_playlist_draft.clear();
                            }
                        });
                    });

                    if *creating_playlist {
                        ui.add_space(SPACE_XS);
                        let resp = ui.add(
                            Input::new(new_playlist_draft)
                                .hint("Playlist name...")
                                .id_salt("new_playlist_input"),
                        );
                        if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            let trimmed = new_playlist_draft.trim().to_string();
                            if !trimmed.is_empty() {
                                create_playlist_name = Some(trimmed);
                                *creating_playlist = false;
                                new_playlist_draft.clear();
                            }
                        }
                        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                            *creating_playlist = false;
                            new_playlist_draft.clear();
                        }
                        ui.add_space(SPACE_XS);
                    }

                    ui.add_space(SPACE_XS);
                    if user_playlists.is_empty() {
                        ui.label(
                            RichText::new("No custom playlists yet")
                                .size(FONT_CAPTION)
                                .color(TEXT_MUTED),
                        );
                    } else {
                        for pl in user_playlists {
                            let target = NavPage::UserPlaylist(pl.id);
                            sidebar_nav_row(
                                ui,
                                phosphor::PLAYLIST,
                                &pl.name,
                                Some(pl.track_paths.len()),
                                target,
                                active,
                            );
                            ui.add_space(2.0);
                        }
                    }

                    if !folder_playlists.is_empty() {
                        ui.add_space(SPACE_MD);
                        ui.label(
                            RichText::new("FOLDER PLAYLISTS")
                                .size(11.0)
                                .strong()
                                .color(TEXT_MUTED),
                        );
                        ui.add_space(SPACE_XS);
                        for fp in folder_playlists {
                            let target = NavPage::FolderPlaylist(fp.name.clone());
                            sidebar_nav_row(
                                ui,
                                phosphor::FOLDER,
                                &fp.name,
                                Some(fp.track_paths.len()),
                                target,
                                active,
                            );
                            ui.add_space(2.0);
                        }
                    }
                });

            // Clean, non-overlapping footer with real package version
            ui.add_space(SPACE_XS);
            ui.add(Separator::new());
            ui.add_space(SPACE_XS);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(concat!("Ember ", env!("CARGO_PKG_VERSION")))
                        .size(FONT_CAPTION)
                        .color(TEXT_MUTED),
                );
            });
        });

    SidebarAction {
        create_playlist_name,
    }
}

fn sidebar_nav_row(
    ui: &mut egui::Ui,
    ic: shadcn_egui::Icon,
    label: &str,
    count: Option<usize>,
    target: NavPage,
    active: &mut NavPage,
) {
    let is_active = *active == target;
    let width = ui.available_width();
    let row_h = 29.0;

    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, row_h), Sense::click());
    let bg = if is_active {
        ACCENT_SOFT
    } else if resp.hovered() {
        BG_CARD_HOVER
    } else {
        Color32::TRANSPARENT
    };

    if bg != Color32::TRANSPARENT {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(RADIUS_DEFAULT as u8), bg);
    }
    if resp.has_focus() {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(RADIUS_DEFAULT as u8),
            Stroke::new(1.5, ACCENT),
            egui::StrokeKind::Inside,
        );
    }

    let icon_color = if is_active {
        ACCENT
    } else if resp.hovered() {
        TEXT_PRIMARY
    } else {
        TEXT_SECONDARY
    };
    let text_color = if is_active || resp.hovered() {
        TEXT_PRIMARY
    } else {
        TEXT_SECONDARY
    };

    let inner = rect.shrink2(Vec2::new(10.0, 0.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
        ui.style_mut().interaction.selectable_labels = false;
        ui.horizontal_centered(|ui| {
            icon(ui, ic, 16.0, icon_color);
            ui.add_space(SPACE_SM);
            let mut rt = RichText::new(truncate(label, 18))
                .size(FONT_BODY)
                .color(text_color);
            if is_active {
                rt = rt.strong();
            }
            ui.add(egui::Label::new(rt).selectable(false));
            if let Some(c) = count {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(c.to_string())
                                .size(FONT_CAPTION)
                                .color(if is_active { ACCENT } else { TEXT_MUTED }),
                        )
                        .selectable(false),
                    );
                });
            }
        });
    });

    let row = ui.interact(rect, resp.id, Sense::click());
    resp.clone().widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), is_active, label)
    });
    if row.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if row.clicked() || resp.clicked() {
        *active = target;
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}
