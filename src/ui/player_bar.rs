use egui::{
    Align, Color32, CornerRadius, Frame, Layout, Margin, Pos2, Rect, RichText, Sense,
    Stroke, TextureHandle, Vec2,
};

use crate::audio::{AudioEngine, PlaybackSnapshot};
use crate::db::{AppSettings, RepeatMode};
use crate::ui::theme::{
    format_time, paint_crossfade_icon, paint_dj_icon, paint_fallback_artwork, paint_heart_icon,
    paint_next_icon, paint_pause_icon, paint_play_icon, paint_prev_icon, paint_queue_icon,
    paint_repeat_icon, paint_shuffle_icon, paint_volume_icon, visible_slider, ACCENT, ACCENT_HOVER,
    ACCENT_SOFT, BG_CARD, BG_CARD_HOVER, BG_PLAYER,
    BORDER_SUBTLE, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};


/// Square player-bar button that paints a vector icon instead of a text label.
/// Active toggles get a soft orange background and an orange icon.
/// Same as bar_icon_button, but drawn at an explicit rect (used to align the control row).
fn bar_icon_button_at(
    ui: &mut egui::Ui,
    rect: Rect,
    active: bool,
    idle_bg: Color32,
    paint: impl FnOnce(&egui::Painter, Rect, Color32),
) -> egui::Response {
    let resp = ui.interact(rect, ui.next_auto_id(), Sense::click());
    ui.skip_ahead_auto_ids(1);
    let bg = if active {
        ACCENT_SOFT
    } else if resp.hovered() {
        BG_CARD_HOVER
    } else {
        idle_bg
    };
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, CornerRadius::same(6), bg);
    }
    let color = if active {
        ACCENT
    } else if resp.hovered() {
        TEXT_PRIMARY
    } else {
        TEXT_SECONDARY
    };
    paint(ui.painter(), rect.shrink(3.0), color);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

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
        .exact_height(84.0)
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
            // Drop the default vertical item spacing under the seek rail so the controls
            // sit higher and leave clear padding below them.
            ui.spacing_mut().item_spacing.y = 0.0;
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

            // No extra gap between the seek rail and the controls, so the controls sit
            // higher and leave a clear padding below them at the bottom of the bar.
            // 2. Three-column playback bar: Left (artwork & song info), Center (transport), Right (DJ/CF/Queue/Volume)
            Frame::NONE
                .inner_margin(Margin::symmetric(14, 4))
                .show(ui, |ui| {
                    let total_w = ui.available_width();
                    let side_w = (total_w * 0.31).clamp(220.0, 360.0);
                    let center_w = (total_w - side_w * 2.0).max(240.0);

                    // Fixed-height, top-aligned row: extra panel height stays as padding below.
                    ui.allocate_ui_with_layout(
                        Vec2::new(total_w, 58.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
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
                                // Lay the whole control row out by hand so shuffle, previous,
                                // play/pause, next and repeat share one vertical center.
                                let (row_rect, _) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 40.0),
                                    Sense::hover(),
                                );
                                let controls_total = controls_w;
                                let row_left = row_rect.center().x - controls_total * 0.5;
                                let cy = row_rect.center().y;
                                let mut cursor_x = row_left.max(row_rect.left());
                                let _ = pad;
                                let mut place = |w: f32, h: f32, gap_after: f32| -> Rect {
                                    let r = Rect::from_center_size(
                                        Pos2::new(cursor_x + w * 0.5, cy),
                                        Vec2::new(w, h),
                                    );
                                    cursor_x += w + gap_after;
                                    r
                                };
                                let gap = ui.spacing().item_spacing.x;
                                ui.horizontal(|ui| {
                                    let has_track = snap.track.is_some();

                                    // Shuffle
                                    let shuf_rect = place(32.0, 28.0, gap);
                                    if bar_icon_button_at(ui, shuf_rect, settings.shuffle, Color32::TRANSPARENT, |p, r, c| {
                                        paint_shuffle_icon(p, r, c)
                                    })
                                    .on_hover_text("Toggle shuffle")
                                    .clicked()
                                    {
                                        action.toggle_shuffle = true;
                                    }

                                    // Previous
                                    let prev_rect = place(30.0, 30.0, gap);
                                    let prev_resp = ui.interact(prev_rect, ui.id().with("ember_prev"), Sense::click());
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
                                    let play_rect = place(38.0, 38.0, gap);
                                    let play_resp = ui.interact(play_rect, ui.id().with("ember_play"), Sense::click());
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
                                    let next_rect = place(30.0, 30.0, gap);
                                    let next_resp = ui.interact(next_rect, ui.id().with("ember_next"), Sense::click());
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
                                    let rep_tip = match settings.repeat_mode {
                                        RepeatMode::Off => "Repeat: off",
                                        RepeatMode::All => "Repeat: all",
                                        RepeatMode::One => "Repeat: one",
                                    };
                                    let rep_on = settings.repeat_mode != RepeatMode::Off;
                                    let rep_one = settings.repeat_mode == RepeatMode::One;
                                    let rep_rect = place(32.0, 28.0, 0.0);
                                    if bar_icon_button_at(ui, rep_rect, rep_on, Color32::TRANSPARENT, |p, r, c| {
                                        paint_repeat_icon(p, r, rep_one, c)
                                    })
                                    .on_hover_text(rep_tip)
                                    .clicked()
                                    {
                                        action.cycle_repeat = true;
                                    }
                                });

                                // Draw the time just under the control row so it does not drop
                                // toward the bottom edge of the bar.
                                ui.painter().text(
                                    Pos2::new(row_rect.center().x, row_rect.bottom() + 1.0),
                                    egui::Align2::CENTER_TOP,
                                    format!(
                                        "{} / {}",
                                        format_time(snap.position_secs),
                                        format_time(snap.duration_secs)
                                    ),
                                    egui::FontId::proportional(11.0),
                                    TEXT_MUTED,
                                );
                            },
                        );

                        // RIGHT: CF / DJ quick toggles, Queue, Mute + Volume slider
                        ui.allocate_ui_with_layout(
                            Vec2::new(side_w, 58.0),
                            Layout::right_to_left(Align::Center),
                            |ui| {
                                // Place these controls on the same vertical center as the transport row
                                // (the transport row is 40 px tall at the top of its 58 px column).
                                let area = ui.max_rect();
                                let cy = area.top() + 10.0;
                                let gap = ui.spacing().item_spacing.x;
                                let mut right = area.right();
                                let mut slot = |w: f32, h: f32| -> Rect {
                                    let r = Rect::from_center_size(Pos2::new(right - w * 0.5, cy), Vec2::new(w, h));
                                    right -= w + gap;
                                    r
                                };
                                let slider_rect = slot(96.0, 20.0);
                                let vol_rect = slot(26.0, 26.0);
                                let queue_rect = slot(32.0, 28.0);
                                let dj_rect = slot(32.0, 28.0);
                                let cf_rect = slot(32.0, 28.0);

                                let mut vol = if snap.muted { 0.0 } else { snap.volume };
                                let slider_changed = ui
                                    .scope_builder(egui::UiBuilder::new().max_rect(slider_rect), |ui| {
                                        visible_slider(ui, &mut vol, 0.0..=1.0, 96.0)
                                    })
                                    .inner;
                                if slider_changed {
                                    engine.set_volume(vol);
                                    if snap.muted {
                                        engine.set_muted(false);
                                    }
                                }

                                let vol_resp = ui.interact(vol_rect, ui.id().with("ember_volume"), Sense::click());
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
                                if bar_icon_button_at(ui, queue_rect, false, BG_CARD, |p, r, c| paint_queue_icon(p, r, c))
                                    .on_hover_text("Open queue")
                                    .clicked()
                                {
                                    action.open_queue = true;
                                }

                                // DJ mode quick toggle
                                if bar_icon_button_at(ui, dj_rect, settings.dj_mode, BG_CARD, |p, r, c| {
                                    paint_dj_icon(p, r, c)
                                })
                                .on_hover_text("Toggle DJ Mode (LPF/HPF filter sweep during crossfade)")
                                .clicked()
                                {
                                    action.toggle_dj = true;
                                }

                                // Crossfade quick toggle
                                if bar_icon_button_at(ui, cf_rect, settings.crossfade_enabled, BG_CARD, |p, r, c| {
                                    paint_crossfade_icon(p, r, c)
                                })
                                .on_hover_text("Toggle overlapping crossfade")
                                .clicked()
                                {
                                    action.toggle_crossfade = true;
                                }
                            },
                        );
                        },
                    );
                });
        });

    action
}
