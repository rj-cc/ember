use egui::{
    Align, Color32, CornerRadius, Frame, Layout, Margin, Pos2, Rect, RichText, Sense, Stroke,
    TextureHandle, Vec2,
};
use shadcn_egui::components::button::{Button, ButtonSize, ButtonVariant};
use shadcn_egui::icons::phosphor;

use crate::audio::{AudioEngine, PlaybackSnapshot};
use crate::db::{AppSettings, RepeatMode};
use crate::ui::theme::{
    format_time, paint_fallback_artwork, visible_slider, ACCENT, ACCENT_HOVER, BG_PLAYER,
    BORDER_SUBTLE, FONT_BODY, FONT_CAPTION, RADIUS_DEFAULT, SPACE_SM, TEXT_MUTED, TEXT_PRIMARY,
    TEXT_SECONDARY,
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
    ui: &mut egui::Ui,
    engine: &AudioEngine,
    snap: &PlaybackSnapshot,
    settings: &AppSettings,
    is_liked: bool,
    cover_texture: Option<&TextureHandle>,
) -> PlayerBarAction {
    let mut action = PlayerBarAction::default();

    egui::Panel::bottom("ember_player_bar")
        .exact_size(88.0)
        .frame(
            Frame::NONE
                .fill(BG_PLAYER)
                .inner_margin(Margin::ZERO)
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE)),
        )
        .show(ui, |ui| {
            // 1. Custom-painted full-width interactive seek slider along the top edge
            let seek_height = 16.0;
            ui.spacing_mut().item_spacing.y = 0.0;
            let (seek_rect, seek_resp) = ui.allocate_exact_size(
                Vec2::new(ui.available_width(), seek_height),
                Sense::click_and_drag(),
            );

            let handle_r = 6.0;
            let rail_left = seek_rect.left() + handle_r + 2.0;
            let rail_right = seek_rect.right() - handle_r - 2.0;
            let cy = seek_rect.center().y;
            let rail_h = 5.0;
            let bar_rect = Rect::from_min_max(
                Pos2::new(rail_left, cy - rail_h * 0.5),
                Pos2::new(rail_right, cy + rail_h * 0.5),
            );
            ui.painter()
                .rect_filled(bar_rect, CornerRadius::same(3), Color32::from_rgb(56, 56, 56));

            let frac = if snap.duration_secs > 0.0 {
                (snap.position_secs / snap.duration_secs).clamp(0.0, 1.0) as f32
            } else {
                0.0
            };

            let fill_w = bar_rect.width() * frac;
            if fill_w > 0.5 {
                let filled = Rect::from_min_size(bar_rect.min, Vec2::new(fill_w, bar_rect.height()));
                ui.painter().rect_filled(
                    filled,
                    CornerRadius::same(3),
                    if seek_resp.hovered() || seek_resp.dragged() {
                        ACCENT_HOVER
                    } else {
                        ACCENT
                    },
                );
            }

            let knob_x = (bar_rect.left() + fill_w).clamp(bar_rect.left(), bar_rect.right());
            let knob_center = Pos2::new(knob_x, cy);
            let knob_r = if seek_resp.hovered() || seek_resp.dragged() {
                handle_r + 1.0
            } else {
                handle_r
            };
            ui.painter().circle_filled(knob_center, knob_r, ACCENT);
            ui.painter()
                .circle_stroke(knob_center, knob_r, Stroke::new(1.5, Color32::WHITE));

            if (seek_resp.clicked() || seek_resp.dragged()) && snap.duration_secs > 0.0 {
                if let Some(pos) = seek_resp.interact_pointer_pos() {
                    let t = ((pos.x - bar_rect.left()) / bar_rect.width().max(1.0)).clamp(0.0, 1.0);
                    engine.seek(t as f64 * snap.duration_secs);
                }
            }
            if seek_resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }

            // 2. Main controls row
            Frame::NONE
                .inner_margin(Margin {
                    left: 16,
                    right: 16,
                    top: 6,
                    bottom: 8,
                })
                .show(ui, |ui| {
                    let total_w = ui.available_width();
                    let center_w = 240.0_f32.min(total_w * 0.34);
                    let side_w = ((total_w - center_w) * 0.5).max(160.0);
                    let row_h = 56.0;

                    ui.horizontal(|ui| {
                        // LEFT: Album art + Track info + Like button
                        ui.allocate_ui_with_layout(
                            Vec2::new(side_w, row_h),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                let (art_rect, _) =
                                    ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                                if let Some(tex) = cover_texture {
                                    ui.painter().image(
                                        tex.id(),
                                        art_rect,
                                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                        Color32::WHITE,
                                    );
                                } else {
                                    paint_fallback_artwork(
                                        ui.painter(),
                                        art_rect,
                                        RADIUS_DEFAULT as u8,
                                    );
                                }
                                ui.add_space(SPACE_SM);

                                if let Some(track) = &snap.track {
                                    ui.vertical(|ui| {
                                        let max_chars = ((side_w - 116.0) / 7.2).max(12.0) as usize;
                                        ui.label(
                                            RichText::new(truncate(&track.title, max_chars))
                                                .size(FONT_BODY)
                                                .strong()
                                                .color(TEXT_PRIMARY),
                                        );
                                        ui.label(
                                            RichText::new(truncate(&track.artist, max_chars + 4))
                                                .size(FONT_CAPTION)
                                                .color(TEXT_SECONDARY),
                                        );
                                    });
                                    ui.add_space(SPACE_SM);
                                    let like_variant = if is_liked {
                                        ButtonVariant::Secondary
                                    } else {
                                        ButtonVariant::Ghost
                                    };
                                    if ui
                                        .add(
                                            Button::new(if is_liked { "Unlike" } else { "Like" })
                                                .icon(phosphor::HEART)
                                                .variant(like_variant)
                                                .size(ButtonSize::IconSm),
                                        )
                                        .on_hover_text(if is_liked {
                                            "Remove from Liked Songs"
                                        } else {
                                            "Add to Liked Songs"
                                        })
                                        .clicked()
                                    {
                                        action.toggle_like = true;
                                    }
                                } else {
                                    ui.vertical(|ui| {
                                        ui.label(
                                            RichText::new("No track playing")
                                                .size(FONT_BODY)
                                                .color(TEXT_SECONDARY),
                                        );
                                        ui.label(
                                            RichText::new("Select a song from your library")
                                                .size(FONT_CAPTION)
                                                .color(TEXT_MUTED),
                                        );
                                    });
                                }
                            },
                        );

                        // CENTER: Transport controls + Time caption
                        ui.allocate_ui_with_layout(
                            Vec2::new(center_w, row_h),
                            Layout::top_down(Align::Center),
                            |ui| {
                                let has_track = snap.track.is_some();
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    let controls_w = 28.0 * 4.0 + 36.0 + 6.0 * 4.0;
                                    let pad = ((center_w - controls_w) * 0.5).max(0.0);
                                    if pad > 0.0 {
                                        ui.add_space(pad);
                                    }

                                    // Shuffle
                                    if ui
                                        .add(
                                            Button::new("Shuffle")
                                                .icon(phosphor::SHUFFLE)
                                                .variant(if settings.shuffle {
                                                    ButtonVariant::Secondary
                                                } else {
                                                    ButtonVariant::Ghost
                                                })
                                                .size(ButtonSize::IconSm),
                                        )
                                        .on_hover_text(if settings.shuffle {
                                            "Shuffle: on"
                                        } else {
                                            "Shuffle: off"
                                        })
                                        .clicked()
                                    {
                                        action.toggle_shuffle = true;
                                    }

                                    // Previous
                                    if ui
                                        .add_enabled(
                                            has_track,
                                            Button::new("Previous")
                                                .icon(phosphor::SKIP_BACK)
                                                .variant(ButtonVariant::Ghost)
                                                .size(ButtonSize::IconSm),
                                        )
                                        .on_hover_text("Previous track")
                                        .clicked()
                                    {
                                        action.prev_clicked = true;
                                    }

                                    // Play / Pause
                                    if ui
                                        .add_enabled(
                                            has_track,
                                            Button::new(if snap.is_playing {
                                                "Pause"
                                            } else {
                                                "Play"
                                            })
                                            .icon(if snap.is_playing {
                                                phosphor::PAUSE
                                            } else {
                                                phosphor::PLAY
                                            })
                                            .variant(ButtonVariant::Default)
                                            .size(ButtonSize::Icon),
                                        )
                                        .on_hover_text(if snap.is_playing {
                                            "Pause (Space)"
                                        } else {
                                            "Play (Space)"
                                        })
                                        .clicked()
                                    {
                                        engine.toggle_play_pause();
                                    }

                                    // Next
                                    if ui
                                        .add_enabled(
                                            has_track,
                                            Button::new("Next")
                                                .icon(phosphor::SKIP_FORWARD)
                                                .variant(ButtonVariant::Ghost)
                                                .size(ButtonSize::IconSm),
                                        )
                                        .on_hover_text("Next track")
                                        .clicked()
                                    {
                                        action.next_clicked = true;
                                    }

                                    // Repeat
                                    let rep_on = settings.repeat_mode != RepeatMode::Off;
                                    let rep_icon = if settings.repeat_mode == RepeatMode::One {
                                        phosphor::REPEAT_ONCE
                                    } else {
                                        phosphor::REPEAT
                                    };
                                    let rep_tip = match settings.repeat_mode {
                                        RepeatMode::Off => "Repeat: off",
                                        RepeatMode::All => "Repeat: all",
                                        RepeatMode::One => "Repeat: one",
                                    };
                                    if ui
                                        .add(
                                            Button::new("Repeat")
                                                .icon(rep_icon)
                                                .variant(if rep_on {
                                                    ButtonVariant::Secondary
                                                } else {
                                                    ButtonVariant::Ghost
                                                })
                                                .size(ButtonSize::IconSm),
                                        )
                                        .on_hover_text(rep_tip)
                                        .clicked()
                                    {
                                        action.cycle_repeat = true;
                                    }
                                });

                                ui.add_space(2.0);
                                ui.label(
                                    RichText::new(format!(
                                        "{} / {}",
                                        format_time(snap.position_secs),
                                        format_time(snap.duration_secs)
                                    ))
                                    .size(FONT_CAPTION)
                                    .color(TEXT_MUTED),
                                );
                            },
                        );

                        // RIGHT: Volume slider, Mute, Queue, DJ Mode, Crossfade
                        ui.allocate_ui_with_layout(
                            Vec2::new(side_w, row_h),
                            Layout::right_to_left(Align::Center),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;

                                let mut vol = if snap.muted { 0.0 } else { snap.volume };
                                if visible_slider(ui, &mut vol, 0.0..=1.0, 96.0) {
                                    engine.set_volume(vol);
                                    if snap.muted {
                                        engine.set_muted(false);
                                    }
                                }

                                let muted = snap.muted || snap.volume == 0.0;
                                if ui
                                    .add(
                                        Button::new("Mute")
                                            .icon(if muted {
                                                phosphor::SPEAKER_SLASH
                                            } else {
                                                phosphor::SPEAKER_HIGH
                                            })
                                            .variant(ButtonVariant::Ghost)
                                            .size(ButtonSize::IconSm),
                                    )
                                    .on_hover_text("Mute / Unmute (M)")
                                    .clicked()
                                {
                                    engine.toggle_mute();
                                }

                                if ui
                                    .add(
                                        Button::new("Queue")
                                            .icon(phosphor::QUEUE)
                                            .variant(ButtonVariant::Ghost)
                                            .size(ButtonSize::IconSm),
                                    )
                                    .on_hover_text("Open queue")
                                    .clicked()
                                {
                                    action.open_queue = true;
                                }

                                if ui
                                    .add(
                                        Button::new("DJ Mode")
                                            .icon(phosphor::HEADPHONES)
                                            .variant(if settings.dj_mode {
                                                ButtonVariant::Secondary
                                            } else {
                                                ButtonVariant::Ghost
                                            })
                                            .size(ButtonSize::IconSm),
                                    )
                                    .on_hover_text(
                                        "Toggle DJ Mode (LPF/HPF filter sweep during crossfade)",
                                    )
                                    .clicked()
                                {
                                    action.toggle_dj = true;
                                }

                                if ui
                                    .add(
                                        Button::new("Crossfade")
                                            .icon(phosphor::WAVEFORM)
                                            .variant(if settings.crossfade_enabled {
                                                ButtonVariant::Secondary
                                            } else {
                                                ButtonVariant::Ghost
                                            })
                                            .size(ButtonSize::IconSm),
                                    )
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

fn truncate(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}
