use egui::{
    Align, Button, Color32, CornerRadius, Frame, Layout, Margin, Pos2, Rect, RichText, Sense,
    Stroke, TextureHandle, Vec2,
};

use crate::audio::{AudioEngine, PlaybackSnapshot};
use crate::db::{AppSettings, RepeatMode};
use crate::ui::theme::{
    format_time, paint_fallback_artwork, paint_heart_icon, paint_next_icon, paint_pause_icon,
    paint_play_icon, paint_prev_icon, paint_volume_icon, visible_slider, ACCENT, ACCENT_HOVER, ACCENT_SOFT, BG_CARD, BG_PLAYER,
    BORDER_SUBTLE, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};

#[derive(Default)]
pub struct PlayerBarAction {
    pub prev_clicked: bool,
    pub next_clicked: bool,
    pub toggle_like: bool,
    pub toggle_shuffle: bool,
    pub cycle_repeat: bool,
    pub toggle_crossfade: bool,
    pub toggle_dj: bool,
    pub open_queue: bool,
}

pub fn show_player_bar(
    ctx: &egui::Context,
    engine: &AudioEngine,
    snap: &PlaybackSnapshot,
    settings: &AppSettings,
    is_liked: bool,
    cover_texture: Option<&TextureHandle>,
) -> PlayerBarAction {
    let mut action = PlayerBarAction::default();

    egui::TopBottomPanel::bottom("ember_player_bar")
        .exact_height(72.0)
        .frame(
            Frame::NONE
                .fill(BG_PLAYER)
                .inner_margin(Margin::ZERO)
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE)),
        )
        .show(ctx, |ui| {
            // 1. Full-width interactive seek slider along the top edge.
            //    The rail is light gray, the played part orange, and the round handle is always shown.
            let seek_height = 16.0;
            let (seek_rect, seek_resp) = ui.allocate_exact_size(
                Vec2::new(ui.available_width(), seek_height),
                Sense::click_and_drag(),
            );

            let handle_r = 6.5;
            let rail_left = seek_rect.left() + handle_r + 2.0;
            let rail_right = seek_rect.right() - handle_r - 2.0;
            let cy = seek_rect.center().y;
            let rail_h = 6.0;
            let bar_rect = Rect::from_min_max(
                Pos2::new(rail_left, cy - rail_h / 2.0),
                Pos2::new(rail_right, cy + rail_h / 2.0),
            );
            ui.painter().rect_filled(
                bar_rect,
                CornerRadius::same(3),
                Color32::from_rgb(96, 96, 96),
            );

            let progress = if snap.duration_secs > 0.0 {
                (snap.position_secs / snap.duration_secs).clamp(0.0, 1.0) as f32
            } else {
                0.0
            };

            let fill_x = bar_rect.left() + bar_rect.width() * progress;
            if fill_x > bar_rect.left() {
                let fill_rect = Rect::from_min_max(bar_rect.min, Pos2::new(fill_x, bar_rect.max.y));
                ui.painter().rect_filled(fill_rect, CornerRadius::same(3), ACCENT);
            }

            let seek_active = seek_resp.hovered() || seek_resp.dragged();
            let handle_center = Pos2::new(fill_x, cy);
            ui.painter().circle_filled(
                handle_center,
                if seek_active { handle_r + 1.0 } else { handle_r },
                if snap.track.is_some() {
                    Color32::from_rgb(245, 245, 245)
                } else {
                    Color32::from_rgb(150, 150, 150)
                },
            );
            ui.painter()
                .circle_stroke(handle_center, handle_r, Stroke::new(2.0_f32, ACCENT));
            if seek_active && snap.track.is_some() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }

            if snap.track.is_some() && (seek_resp.clicked() || seek_resp.dragged()) {
                if let Some(pos) = seek_resp.interact_pointer_pos() {
                    let frac = ((pos.x - bar_rect.left()) / bar_rect.width()).clamp(0.0, 1.0) as f64;
                    if snap.duration_secs > 0.0 {
                        engine.seek(frac * snap.duration_secs);
                    }
                }
            }

            // 2. Three-column playback bar: Left (artwork & song info), Center (transport), Right (DJ/CF/Queue/Volume)
            Frame::NONE
                .inner_margin(Margin::symmetric(14, 4))
                .show(ui, |ui| {
                    let total_w = ui.available_width();
                    let side_w = (total_w * 0.31).clamp(220.0, 360.0);
                    let center_w = (total_w - side_w * 2.0).max(240.0);

                    ui.horizontal_centered(|ui| {
                        // LEFT: Artwork, title, artist, like button, active crossfade badge
                        ui.allocate_ui_with_layout(
                            Vec2::new(side_w, 58.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                let (art_rect, _) =
                                    ui.allocate_exact_size(Vec2::splat(48.0), Sense::hover());
                                if let Some(tex) = cover_texture {
                                    ui.painter().image(
                                        tex.id(),
                                        art_rect,
                                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                        Color32::WHITE,
                                    );
                                } else {
                                    paint_fallback_artwork(ui.painter(), art_rect, 6);
                                }

                                ui.add_space(10.0);

                                ui.vertical(|ui| {
                                    if let Some(track) = &snap.track {
                                        ui.horizontal(|ui| {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&track.title)
                                                        .size(13.5)
                                                        .strong()
                                                        .color(TEXT_PRIMARY),
                                                )
                                                .truncate(),
                                            );
                                            let (heart_rect, heart_resp) =
                                                ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                                            let heart_color = if is_liked {
                                                ACCENT
                                            } else if heart_resp.hovered() {
                                                TEXT_PRIMARY
                                            } else {
                                                TEXT_SECONDARY
                                            };
                                            paint_heart_icon(ui.painter(), heart_rect, is_liked, heart_color);
                                            if heart_resp.on_hover_text("Like song").clicked() {

                                                action.toggle_like = true;
                                            }
                                        });
                                        ui.horizontal(|ui| {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(format!(
                                                        "{} · {}",
                                                        track.artist, track.format_label
                                                    ))
                                                    .size(11.5)
                                                    .color(TEXT_SECONDARY),
                                                )
                                                .truncate(),
                                            );
                                            if snap.is_crossfading {
                                                let badge = if snap.dj_mode { "DJ MIX" } else { "FADING" };
                                                ui.label(
                                                    RichText::new(badge)
                                                        .size(10.0)
                                                        .strong()
                                                        .color(ACCENT),
                                                );
                                            }
                                        });
                                    } else {
                                        ui.label(
                                            RichText::new("No track playing")
                                                .size(13.5)
                                                .color(TEXT_SECONDARY),
                                        );
                                        ui.label(
                                            RichText::new("Select a song from your library")
                                                .size(11.5)
                                                .color(TEXT_MUTED),
                                        );
                                    }
                                });
                            },
                        );

                        // CENTER: Shuffle, Previous, Play/Pause, Next, Repeat + timestamp
                        ui.allocate_ui_with_layout(
                            Vec2::new(center_w, 58.0),
                            Layout::top_down(Align::Center),
                            |ui| {
                                let controls_w = 236.0;
                                let pad = ((center_w - controls_w) * 0.5).max(0.0);
                                ui.horizontal(|ui| {
                                    ui.add_space(pad);
                                    let has_track = snap.track.is_some();

                                    // Shuffle
                                    let shuf_btn = Button::new(
                                        RichText::new("SHUF")
                                            .size(10.5)
                                            .strong()
                                            .color(if settings.shuffle { ACCENT } else { TEXT_MUTED }),
                                    )
                                    .fill(if settings.shuffle { ACCENT_SOFT } else { Color32::TRANSPARENT })
                                    .stroke(Stroke::NONE)
                                    .corner_radius(CornerRadius::same(6))
                                    .min_size(Vec2::new(42.0, 26.0));
                                    if ui.add(shuf_btn).on_hover_text("Toggle shuffle").clicked() {
                                        action.toggle_shuffle = true;
                                    }

                                    // Previous
                                    let (prev_rect, prev_resp) =
                                        ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
                                    let prev_color = if !has_track {
                                        TEXT_MUTED
                                    } else if prev_resp.hovered() {
                                        TEXT_PRIMARY
                                    } else {
                                        TEXT_SECONDARY
                                    };
                                    paint_prev_icon(ui.painter(), prev_rect, prev_color);
                                    if has_track && prev_resp.on_hover_text("Previous / Restart").clicked() {
                                        action.prev_clicked = true;
                                    }

                                    // Play / Pause
                                    let (play_rect, play_resp) =
                                        ui.allocate_exact_size(Vec2::splat(38.0), Sense::click());
                                    let bg = if !has_track {
                                        Color32::from_rgb(55, 55, 55)
                                    } else if play_resp.hovered() {
                                        ACCENT_HOVER
                                    } else {
                                        ACCENT
                                    };
                                    ui.painter().circle_filled(play_rect.center(), 19.0, bg);
                                    let icon_color = if has_track { Color32::BLACK } else { TEXT_MUTED };
                                    if snap.is_playing {
                                        paint_pause_icon(ui.painter(), play_rect, icon_color);
                                    } else {
                                        paint_play_icon(ui.painter(), play_rect, icon_color);
                                    }
                                    if has_track && play_resp.clicked() {
                                        engine.toggle_play_pause();
                                    }

                                    // Next
                                    let (next_rect, next_resp) =
                                        ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
                                    let next_color = if !has_track {
                                        TEXT_MUTED
                                    } else if next_resp.hovered() {
                                        TEXT_PRIMARY
                                    } else {
                                        TEXT_SECONDARY
                                    };
                                    paint_next_icon(ui.painter(), next_rect, next_color);
                                    if has_track && next_resp.on_hover_text("Next track").clicked() {
                                        action.next_clicked = true;
                                    }

                                    // Repeat
                                    let rep_label = match settings.repeat_mode {
                                        RepeatMode::Off => "RPT",
                                        RepeatMode::All => "ALL",
                                        RepeatMode::One => "1x",
                                    };
                                    let rep_on = settings.repeat_mode != RepeatMode::Off;
                                    let rep_btn = Button::new(
                                        RichText::new(rep_label)
                                            .size(10.5)
                                            .strong()
                                            .color(if rep_on { ACCENT } else { TEXT_MUTED }),
                                    )
                                    .fill(if rep_on { ACCENT_SOFT } else { Color32::TRANSPARENT })
                                    .stroke(Stroke::NONE)
                                    .corner_radius(CornerRadius::same(6))
                                    .min_size(Vec2::new(38.0, 26.0));
                                    if ui.add(rep_btn).on_hover_text("Cycle repeat mode").clicked() {
                                        action.cycle_repeat = true;
                                    }
                                });

                                ui.label(
                                    RichText::new(format!(
                                        "{} / {}",
                                        format_time(snap.position_secs),
                                        format_time(snap.duration_secs)
                                    ))
                                    .size(11.0)
                                    .color(TEXT_MUTED),
                                );
                            },
                        );

                        // RIGHT: CF / DJ quick toggles, Queue, Mute + Volume slider
                        ui.allocate_ui_with_layout(
                            Vec2::new(side_w, 58.0),
                            Layout::right_to_left(Align::Center),
                            |ui| {
                                let mut vol = if snap.muted { 0.0 } else { snap.volume };
                                if visible_slider(ui, &mut vol, 0.0..=1.0, 96.0) {
                                    engine.set_volume(vol);
                                    if snap.muted {
                                        engine.set_muted(false);
                                    }
                                }

                                let (vol_rect, vol_resp) =
                                    ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                                let vol_color = if vol_resp.hovered() { ACCENT } else { TEXT_SECONDARY };
                                paint_volume_icon(
                                    ui.painter(),
                                    vol_rect,
                                    snap.muted || snap.volume == 0.0,
                                    vol_color,
                                );
                                if vol_resp.on_hover_text("Mute / Unmute").clicked() {
                                    engine.toggle_mute();
                                }

                                // Queue button
                                let q_btn = Button::new(
                                    RichText::new("Queue").size(11.0).color(TEXT_SECONDARY),
                                )
                                .fill(BG_CARD)
                                .corner_radius(CornerRadius::same(6))
                                .min_size(Vec2::new(48.0, 26.0));
                                if ui.add(q_btn).clicked() {
                                    action.open_queue = true;
                                }

                                // DJ mode quick toggle
                                let dj_btn = Button::new(
                                    RichText::new("DJ")
                                        .size(11.0)
                                        .strong()
                                        .color(if settings.dj_mode { Color32::BLACK } else { TEXT_MUTED }),
                                )
                                .fill(if settings.dj_mode { ACCENT } else { BG_CARD })
                                .corner_radius(CornerRadius::same(6))
                                .min_size(Vec2::new(32.0, 26.0));
                                if ui
                                    .add(dj_btn)
                                    .on_hover_text("Toggle DJ Mode (LPF/HPF filter sweep during crossfade)")
                                    .clicked()
                                {
                                    action.toggle_dj = true;
                                }

                                // Crossfade quick toggle
                                let cf_btn = Button::new(
                                    RichText::new("CF")
                                        .size(11.0)
                                        .strong()
                                        .color(if settings.crossfade_enabled { ACCENT } else { TEXT_MUTED }),
                                )
                                .fill(if settings.crossfade_enabled { ACCENT_SOFT } else { BG_CARD })
                                .corner_radius(CornerRadius::same(6))
                                .min_size(Vec2::new(32.0, 26.0));
                                if ui
                                    .add(cf_btn)
                                    .on_hover_text("Toggle overlapping crossfade")
                                    .clicked()
                                {
                                    action.toggle_crossfade = true;
                                }
                            },
                        );
                    });
                });
        });

    action
}
