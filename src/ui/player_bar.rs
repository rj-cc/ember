use std::path::PathBuf;
use std::sync::Arc;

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
    BORDER_SUBTLE, FONT_BODY, FONT_CAPTION, RADIUS_DEFAULT, TEXT_MUTED, TEXT_PRIMARY,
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
            ui.painter().rect_filled(
                bar_rect,
                CornerRadius::same(3),
                Color32::from_rgb(56, 56, 56),
            );

            let frac = if snap.duration_secs > 0.0 {
                (snap.position_secs / snap.duration_secs).clamp(0.0, 1.0) as f32
            } else {
                0.0
            };

            let fill_w = bar_rect.width() * frac;
            if fill_w > 0.5 {
                let filled =
                    Rect::from_min_size(bar_rect.min, Vec2::new(fill_w, bar_rect.height()));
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

            // Each section has its own fixed rectangle. Track metadata never affects the
            // position of the transport controls, heart, or right-hand controls.
            let content = Rect::from_min_max(
                Pos2::new(seek_rect.left() + 16.0, seek_rect.bottom()),
                Pos2::new(seek_rect.right() - 16.0, ui.max_rect().bottom()),
            );
            let ppp = ui.ctx().pixels_per_point();
            let cy = (content.center().y * ppp).round() / ppp;
            let cx = seek_rect.center().x;
            let left_w = left_info_width(content.width());

            // LEFT: Album art + Track info + Like button
            let art_rect =
                Rect::from_center_size(Pos2::new(content.left() + 22.0, cy), Vec2::splat(44.0));
            if let Some(tex) = cover_texture {
                ui.painter().image(
                    tex.id(),
                    art_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            } else {
                paint_fallback_artwork(ui.painter(), art_rect, RADIUS_DEFAULT as u8);
            }
            let heart_center = Pos2::new(content.left() + left_w - ICON_SIZE * 0.5, cy);
            let text_left = art_rect.right() + 10.0;
            let text_right = if snap.track.is_some() {
                heart_center.x - ICON_SIZE * 0.5 - 8.0
            } else {
                content.left() + left_w
            };
            let text_rect = Rect::from_min_max(
                Pos2::new(text_left, content.top()),
                Pos2::new(text_right.max(text_left), content.bottom()),
            );
            if let Some(track) = &snap.track {
                paint_track_info(
                    ui,
                    text_rect,
                    cy,
                    Some(&track.path),
                    RichText::new(&track.title)
                        .size(FONT_BODY)
                        .strong()
                        .color(TEXT_PRIMARY),
                    RichText::new(&track.artist)
                        .size(FONT_CAPTION)
                        .color(TEXT_SECONDARY),
                );
                let like_variant = if is_liked {
                    ButtonVariant::Secondary
                } else {
                    ButtonVariant::Ghost
                };

                if control(
                    ui,
                    "like",
                    heart_center,
                    Vec2::splat(ICON_SIZE),
                    true,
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
                ui.ctx().data_mut(|d| d.remove::<TickerState>(ticker_id()));
                paint_track_info(
                    ui,
                    text_rect,
                    cy,
                    None,
                    RichText::new("No track playing")
                        .size(FONT_BODY)
                        .color(TEXT_SECONDARY),
                    RichText::new("Select a song from your library")
                        .size(FONT_CAPTION)
                        .color(TEXT_MUTED),
                );
            }

            // CENTER: Transport controls + Time caption
            let has_track = snap.track.is_some();

            if control(
                ui,
                "shuffle",
                Pos2::new(
                    cx - PLAY_SIZE * 0.5 - GAP - ICON_SIZE - GAP - ICON_SIZE * 0.5,
                    cy,
                ),
                Vec2::splat(ICON_SIZE),
                true,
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

            if control(
                ui,
                "previous",
                Pos2::new(cx - PLAY_SIZE * 0.5 - GAP - ICON_SIZE * 0.5, cy),
                Vec2::splat(ICON_SIZE),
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

            if control(
                ui,
                "play",
                Pos2::new(cx, cy),
                Vec2::splat(PLAY_SIZE),
                has_track,
                Button::new(if snap.is_playing { "Pause" } else { "Play" })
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

            if control(
                ui,
                "next",
                Pos2::new(cx + PLAY_SIZE * 0.5 + GAP + ICON_SIZE * 0.5, cy),
                Vec2::splat(ICON_SIZE),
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

            let rep_on = settings.repeat_mode != RepeatMode::Off;
            let rep_icon = match settings.repeat_mode {
                RepeatMode::One => phosphor::REPEAT_ONCE,
                _ => phosphor::REPEAT,
            };
            let rep_tip = match settings.repeat_mode {
                RepeatMode::Off => "Repeat: off",
                RepeatMode::All => "Repeat: all",
                RepeatMode::One => "Repeat: one",
            };

            if control(
                ui,
                "repeat",
                Pos2::new(
                    cx + PLAY_SIZE * 0.5 + GAP + ICON_SIZE + GAP + ICON_SIZE * 0.5,
                    cy,
                ),
                Vec2::splat(ICON_SIZE),
                true,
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

            ui.painter().text(
                Pos2::new(cx, cy + PLAY_SIZE * 0.5 + 2.0),
                egui::Align2::CENTER_TOP,
                format!(
                    "{} / {}",
                    format_time(snap.position_secs),
                    format_time(snap.duration_secs)
                ),
                egui::FontId::proportional(FONT_CAPTION),
                TEXT_MUTED,
            );

            // RIGHT: Volume slider, Mute, Queue, DJ Mode, Crossfade
            let volume_center = Pos2::new(content.right() - VOLUME_WIDTH * 0.5, cy);
            let mut vol = if snap.muted { 0.0 } else { snap.volume };
            {
                let rect = Rect::from_center_size(volume_center, Vec2::new(VOLUME_WIDTH, 20.0));
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt("player_volume")
                        .max_rect(rect)
                        .layout(Layout::left_to_right(Align::Center)),
                );
                if visible_slider(&mut child, &mut vol, 0.0..=1.0, VOLUME_WIDTH) {
                    engine.set_volume(vol);
                    if snap.muted {
                        engine.set_muted(false);
                    }
                }
            }
            let muted = snap.muted || snap.volume == 0.0;

            if control(
                ui,
                "mute",
                Pos2::new(
                    content.right() - VOLUME_WIDTH - 1.0 * (ICON_SIZE + GAP) + ICON_SIZE * 0.5,
                    cy,
                ),
                Vec2::splat(ICON_SIZE),
                true,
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

            if control(
                ui,
                "queue",
                Pos2::new(
                    content.right() - VOLUME_WIDTH - 2.0 * (ICON_SIZE + GAP) + ICON_SIZE * 0.5,
                    cy,
                ),
                Vec2::splat(ICON_SIZE),
                true,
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

            if control(
                ui,
                "dj",
                Pos2::new(
                    content.right() - VOLUME_WIDTH - 3.0 * (ICON_SIZE + GAP) + ICON_SIZE * 0.5,
                    cy,
                ),
                Vec2::splat(ICON_SIZE),
                true,
                Button::new("DJ Mode")
                    .icon(phosphor::HEADPHONES)
                    .variant(if settings.dj_mode {
                        ButtonVariant::Secondary
                    } else {
                        ButtonVariant::Ghost
                    })
                    .size(ButtonSize::IconSm),
            )
            .on_hover_text("Toggle DJ Mode (LPF/HPF filter sweep during crossfade)")
            .clicked()
            {
                action.toggle_dj = true;
            }

            if control(
                ui,
                "crossfade",
                Pos2::new(
                    content.right() - VOLUME_WIDTH - 4.0 * (ICON_SIZE + GAP) + ICON_SIZE * 0.5,
                    cy,
                ),
                Vec2::splat(ICON_SIZE),
                true,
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
        });

    action
}

const ICON_SIZE: f32 = 28.0;
const PLAY_SIZE: f32 = 32.0;
const GAP: f32 = 6.0;
const VOLUME_WIDTH: f32 = 96.0;
const CONTROLS_WIDTH: f32 = ICON_SIZE * 4.0 + PLAY_SIZE + GAP * 4.0;
const TICKER_DELAY: f64 = 1.5;
const TICKER_SPEED: f64 = 35.0;
const TICKER_GAP: f32 = 40.0;

fn left_info_width(total_w: f32) -> f32 {
    let available = ((total_w - CONTROLS_WIDTH) * 0.5 - 16.0).max(0.0);
    (total_w * 0.30).clamp(300.0, 320.0).min(available)
}

fn control(
    ui: &mut egui::Ui,
    id: &str,
    center: Pos2,
    size: Vec2,
    enabled: bool,
    widget: impl egui::Widget,
) -> egui::Response {
    let rect = Rect::from_center_size(center, size);
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(id)
            .max_rect(rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    child.spacing_mut().item_spacing = Vec2::ZERO;
    let response = child.add_enabled(enabled, widget);
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

#[derive(Clone, Default)]
struct TickerState {
    path: PathBuf,
    title: String,
    started: f64,
    distance: f32,
}

fn ticker_id() -> egui::Id {
    egui::Id::unique("ember_player_title_ticker")
}

/// Distance travelled, or None while the title is waiting at the start.
fn ticker_phase(elapsed: f64, distance: f32) -> (f32, f64) {
    if distance <= 0.0 {
        return (0.0, 0.0);
    }
    let cycle = TICKER_DELAY + distance as f64 / TICKER_SPEED;
    let t = elapsed.max(0.0) % cycle;
    if t < TICKER_DELAY {
        (0.0, TICKER_DELAY - t)
    } else {
        (((t - TICKER_DELAY) * TICKER_SPEED) as f32, 0.0)
    }
}

fn ticker_distance(text_w: f32, available_w: f32) -> f32 {
    // Keep a clear gap before the next copy enters the clipped text area.
    text_w.max(available_w) + TICKER_GAP
}

fn single_line_job(ui: &egui::Ui, text: RichText) -> egui::text::LayoutJob {
    let mut job = egui::WidgetText::from(text)
        .into_layout_job(ui.style(), egui::FontSelection::Default, Align::Center)
        .as_ref()
        .clone();
    if job.text.contains(['\n', '\r']) {
        // Metadata is displayed on one line; replace line breaks without changing byte ranges.
        let replaced = job.text.replace("\r\n", "  ").replace(['\n', '\r'], " ");
        job.text = replaced;
    }
    job.break_on_newline = true;
    job.wrap.max_width = f32::INFINITY;
    job
}

fn paint_track_info(
    ui: &mut egui::Ui,
    rect: Rect,
    cy: f32,
    path: Option<&PathBuf>,
    title: RichText,
    artist: RichText,
) {
    let title_job = single_line_job(ui, title);
    let title_galley = ui.painter().layout_job(title_job.clone());
    let mut artist_job = single_line_job(ui, artist);
    let full_artist = ui.painter().layout_job(artist_job.clone());
    artist_job.wrap = egui::text::TextWrapping {
        max_width: rect.width().max(0.0),
        max_rows: 1,
        break_anywhere: true,
        ..Default::default()
    };
    let artist_galley = if full_artist.size().x > rect.width() {
        ui.painter().layout_job(artist_job)
    } else {
        full_artist.clone()
    };

    let gap = 3.0;
    let ppp = ui.ctx().pixels_per_point();
    let block_h = title_galley.size().y + gap + artist_galley.size().y;
    let top = ((cy - block_h * 0.5) * ppp).round() / ppp;
    let title_rect = Rect::from_min_max(
        Pos2::new(rect.left(), top - 1.0),
        Pos2::new(rect.right(), top + title_galley.size().y + 1.0),
    );
    let artist_top = top + title_galley.size().y + gap;
    let artist_rect = Rect::from_min_max(
        Pos2::new(rect.left(), artist_top - 1.0),
        Pos2::new(rect.right(), artist_top + artist_galley.size().y + 1.0),
    );
    let painter = ui.painter_at(title_rect);
    let overflow = title_galley.size().x > rect.width() + 0.5;

    if overflow && path.is_some() && rect.width() > 0.0 {
        let now = ui.ctx().input(|i| i.time);
        let distance = ticker_distance(title_galley.size().x, rect.width());
        let path = path.unwrap();
        let elapsed = ui.ctx().data_mut(|d| {
            let mut state = d.get_temp::<TickerState>(ticker_id()).unwrap_or_default();
            if &state.path != path
                || state.title != title_job.text
                || (state.distance - distance).abs() > 0.5
            {
                state = TickerState {
                    path: path.clone(),
                    title: title_job.text.clone(),
                    started: now,
                    distance,
                };
                d.insert_temp(ticker_id(), state.clone());
            }
            now - state.started
        });
        let (offset, wait) = ticker_phase(elapsed, distance);
        paint_galley(
            &painter,
            Pos2::new(rect.left() - offset, top),
            title_galley.clone(),
        );
        if offset > 0.0 {
            paint_galley(
                &painter,
                Pos2::new(rect.left() - offset + distance, top),
                title_galley.clone(),
            );
        }
        let fade_w = 12.0_f32.min(rect.width() * 0.25);
        if offset > 0.0 {
            paint_fade(&painter, title_rect, fade_w.min(offset), true);
        }
        paint_fade(&painter, title_rect, fade_w, false);

        if ui.is_rect_visible(title_rect) {
            if wait > 0.0 {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs_f64(wait));
            } else {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(16));
            }
        }
    } else {
        ui.ctx().data_mut(|d| d.remove::<TickerState>(ticker_id()));
        paint_galley(&painter, Pos2::new(rect.left(), top), title_galley.clone());
    }

    paint_galley(
        &ui.painter_at(artist_rect),
        Pos2::new(rect.left(), artist_top),
        artist_galley.clone(),
    );

    if overflow {
        ui.interact(
            title_rect,
            ui.scope_id().with("player_title"),
            Sense::hover(),
        )
        .on_hover_text(title_job.text.clone());
    }
    if full_artist.size().x > rect.width() {
        ui.interact(
            artist_rect,
            ui.scope_id().with("player_artist"),
            Sense::hover(),
        )
        .on_hover_text(full_artist.job.text.clone());
    }
}

fn paint_galley(painter: &egui::Painter, pos: Pos2, galley: Arc<egui::Galley>) {
    painter.galley(pos, galley, TEXT_PRIMARY);
}

fn paint_fade(painter: &egui::Painter, rect: Rect, width: f32, left: bool) {
    if width <= 0.0 {
        return;
    }
    let (x0, x1) = if left {
        (rect.left(), rect.left() + width)
    } else {
        (rect.right() - width, rect.right())
    };
    let (c0, c1) = if left {
        (BG_PLAYER, Color32::TRANSPARENT)
    } else {
        (Color32::TRANSPARENT, BG_PLAYER)
    };
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(Pos2::new(x0, rect.top()), c0);
    mesh.colored_vertex(Pos2::new(x1, rect.top()), c1);
    mesh.colored_vertex(Pos2::new(x1, rect.bottom()), c1);
    mesh.colored_vertex(Pos2::new(x0, rect.bottom()), c0);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticker_pauses_scrolls_and_loops() {
        let distance = ticker_distance(500.0, 220.0);
        assert_eq!(distance, 540.0);
        assert_eq!(ticker_phase(0.0, distance).0, 0.0);
        assert_eq!(ticker_phase(1.49, distance).0, 0.0);
        assert!((ticker_phase(3.5, distance).0 - 70.0).abs() < 0.001);
        let cycle = TICKER_DELAY + distance as f64 / TICKER_SPEED;
        assert_eq!(ticker_phase(cycle, distance).0, 0.0);
        assert!((ticker_phase(cycle + 2.5, distance).0 - 35.0).abs() < 0.001);
    }

    #[test]
    fn track_info_width_is_responsive_and_leaves_room_for_transport() {
        assert_eq!(left_info_width(1600.0), 320.0);
        assert_eq!(left_info_width(1068.0), 320.0);
        for width in [728.0, 968.0, 1068.0, 1568.0, 2400.0] {
            let left = left_info_width(width);
            assert!(left > 220.0 && left <= 320.0);
            assert!(left + 16.0 <= width * 0.5 - CONTROLS_WIDTH * 0.5);
            let right = ICON_SIZE * 4.0 + VOLUME_WIDTH + GAP * 4.0;
            assert!(right + 16.0 <= width * 0.5 - CONTROLS_WIDTH * 0.5);
        }
    }
}
