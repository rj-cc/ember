use egui::{Color32, CornerRadius, FontId, Pos2, Rect, Stroke, Style, TextStyle, Vec2, Visuals};

pub const BG_MAIN: Color32 = Color32::from_rgb(10, 10, 10);
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(14, 14, 14);
pub const BG_TOPBAR: Color32 = Color32::from_rgb(14, 14, 14);
pub const BG_PLAYER: Color32 = Color32::from_rgb(18, 18, 18);
pub const BG_CARD: Color32 = Color32::from_rgb(24, 24, 24);
pub const BG_CARD_HOVER: Color32 = Color32::from_rgb(33, 33, 33);
pub const BG_INPUT: Color32 = Color32::from_rgb(26, 26, 26);

pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(38, 38, 38);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(245, 245, 245);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(163, 163, 163);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(110, 110, 110);

pub const ACCENT: Color32 = Color32::from_rgb(255, 107, 0);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(255, 133, 43);
pub const ACCENT_ACTIVE: Color32 = Color32::from_rgb(217, 88, 0);
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(42, 24, 12);

pub fn apply_ember_theme(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();
    visuals.dark_mode = true;
    visuals.override_text_color = Some(TEXT_PRIMARY);
    visuals.panel_fill = BG_MAIN;
    visuals.window_fill = BG_CARD;
    visuals.extreme_bg_color = BG_INPUT;
    visuals.faint_bg_color = BG_CARD;
    visuals.code_bg_color = BG_INPUT;

    visuals.selection.bg_fill = ACCENT;
    visuals.selection.stroke = Stroke::new(1.0_f32, Color32::BLACK);

    visuals.widgets.noninteractive.bg_fill = BG_CARD;
    visuals.widgets.noninteractive.weak_bg_fill = BG_CARD;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    visuals.widgets.inactive.bg_fill = BG_CARD;
    visuals.widgets.inactive.weak_bg_fill = BG_CARD;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

    visuals.widgets.hovered.bg_fill = BG_CARD_HOVER;
    visuals.widgets.hovered.weak_bg_fill = BG_CARD_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.5_f32, TEXT_PRIMARY);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);

    visuals.widgets.active.bg_fill = ACCENT_ACTIVE;
    visuals.widgets.active.weak_bg_fill = ACCENT_ACTIVE;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT_HOVER);
    visuals.widgets.active.fg_stroke = Stroke::new(1.5_f32, Color32::BLACK);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);

    let mut style = Style::default();
    style.visuals = visuals;
    style.spacing.item_spacing = Vec2::new(10.0, 8.0);
    style.spacing.button_padding = Vec2::new(14.0, 8.0);
    style.spacing.scroll.bar_width = 6.0;

    style.text_styles.insert(TextStyle::Heading, FontId::proportional(24.0));
    style.text_styles.insert(TextStyle::Body, FontId::proportional(14.0));
    style.text_styles.insert(TextStyle::Button, FontId::proportional(14.0));
    style.text_styles.insert(TextStyle::Small, FontId::proportional(12.0));

    ctx.set_style(style);
}

/// Flame outline in a 0..100 box (same silhouette as the Windows exe icon).
const FLAME_OUTER: [(f32, f32); 25] = [
    (50.0, 2.0), (56.0, 14.0), (60.0, 24.0), (66.0, 18.0), (70.0, 12.0),
    (72.0, 24.0), (78.0, 34.0), (84.0, 46.0), (86.0, 58.0), (84.0, 70.0),
    (78.0, 82.0), (68.0, 91.0), (56.0, 96.0), (44.0, 96.0), (32.0, 91.0),
    (22.0, 82.0), (16.0, 70.0), (14.0, 58.0), (17.0, 46.0), (23.0, 36.0),
    (30.0, 28.0), (34.0, 20.0), (36.0, 30.0), (42.0, 22.0), (46.0, 12.0),
];
const FLAME_INNER: [(f32, f32); 13] = [
    (51.0, 40.0), (56.0, 50.0), (62.0, 56.0), (66.0, 66.0), (64.0, 76.0),
    (58.0, 84.0), (50.0, 87.0), (42.0, 84.0), (36.0, 76.0), (35.0, 67.0),
    (38.0, 58.0), (44.0, 52.0), (47.0, 44.0),
];

pub const FLAME_YELLOW: Color32 = Color32::from_rgb(255, 196, 64);

fn map_flame(pts: &[(f32, f32)], rect: Rect) -> Vec<Pos2> {
    pts.iter()
        .map(|(x, y)| {
            Pos2::new(
                rect.left() + rect.width() * x / 100.0,
                rect.top() + rect.height() * y / 100.0,
            )
        })
        .collect()
}

/// Paints a fire/flame glyph (orange flame, yellow core) inside `rect`, no background.
pub fn paint_flame(painter: &egui::Painter, rect: Rect) {
    // The outer flame is concave (licks), so draw it as a filled path instead.
    painter.add(egui::Shape::Path(egui::epaint::PathShape {
        points: map_flame(&FLAME_OUTER, rect),
        closed: true,
        fill: ACCENT,
        stroke: egui::epaint::PathStroke::NONE,
    }));
    painter.add(egui::Shape::convex_polygon(
        map_flame(&FLAME_INNER, rect),
        FLAME_YELLOW,
        Stroke::NONE,
    ));
}

/// Paints the Ember fire badge: a flame on a dark rounded square.
pub fn paint_ember_logo(painter: &egui::Painter, rect: Rect) {
    let r = rect.width().min(rect.height()) * 0.5;
    painter.rect_filled(
        rect,
        CornerRadius::same((r * 0.45) as u8),
        Color32::from_rgb(18, 18, 18),
    );
    painter.rect_stroke(
        rect,
        CornerRadius::same((r * 0.45) as u8),
        Stroke::new(1.0_f32, Color32::from_rgb(70, 36, 10)),
        egui::StrokeKind::Inside,
    );
    let flame_rect = rect.shrink(rect.width() * 0.10);
    paint_flame(painter, flame_rect);
}

/// Heart icon, filled when liked.
pub fn paint_heart_icon(painter: &egui::Painter, rect: Rect, filled: bool, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.5;
    // Parametric heart curve.
    let mut pts = Vec::with_capacity(40);
    for i in 0..40 {
        let t = i as f32 / 40.0 * std::f32::consts::TAU;
        let x = 16.0 * t.sin().powi(3);
        let y = 13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos();
        pts.push(Pos2::new(c.x + x / 17.0 * s * 0.9, c.y - (y - 1.0) / 17.0 * s * 0.9));
    }
    if filled {
        painter.add(egui::Shape::Path(egui::epaint::PathShape {
            points: pts,
            closed: true,
            fill: color,
            stroke: egui::epaint::PathStroke::NONE,
        }));
    } else {
        painter.add(egui::Shape::closed_line(pts, Stroke::new(1.6_f32, color)));
    }
}

/// Small "x" icon.
pub fn paint_close_icon(painter: &egui::Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.26;
    let stroke = Stroke::new(1.8_f32, color);
    painter.line_segment([Pos2::new(c.x - s, c.y - s), Pos2::new(c.x + s, c.y + s)], stroke);
    painter.line_segment([Pos2::new(c.x + s, c.y - s), Pos2::new(c.x - s, c.y + s)], stroke);
}

/// Chevron icon pointing up or down.
pub fn paint_chevron_icon(painter: &egui::Painter, rect: Rect, up: bool, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.28;
    let dir = if up { -1.0 } else { 1.0 };
    let stroke = Stroke::new(1.8_f32, color);
    painter.line_segment(
        [Pos2::new(c.x - s, c.y - dir * s * 0.5), Pos2::new(c.x, c.y + dir * s * 0.5)],
        stroke,
    );
    painter.line_segment(
        [Pos2::new(c.x, c.y + dir * s * 0.5), Pos2::new(c.x + s, c.y - dir * s * 0.5)],
        stroke,
    );
}

/// Small square icon button that paints its own vector icon. Returns the response.
pub fn icon_button(
    ui: &mut egui::Ui,
    size: f32,
    paint: impl FnOnce(&egui::Painter, Rect, Color32),
    base_color: Color32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(4), Color32::from_rgb(40, 40, 40));
    }
    let color = if resp.hovered() { TEXT_PRIMARY } else { base_color };
    paint(ui.painter(), rect, color);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Horizontal slider with a clearly visible rail, orange fill and a round handle.
/// Returns true when the value changed.
pub fn visible_slider(
    ui: &mut egui::Ui,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    width: f32,
) -> bool {
    let height = 20.0;
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::click_and_drag());
    let handle_r = 7.0;
    let left = rect.left() + handle_r;
    let right = rect.right() - handle_r;
    let (lo, hi) = (*range.start(), *range.end());
    let mut changed = false;
    if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let frac = ((pos.x - left) / (right - left).max(1.0)).clamp(0.0, 1.0);
            let new = lo + frac * (hi - lo);
            if (new - *value).abs() > f32::EPSILON {
                *value = new;
                changed = true;
                resp.mark_changed();
            }
        }
    }
    let frac = if hi > lo { ((*value - lo) / (hi - lo)).clamp(0.0, 1.0) } else { 0.0 };
    let cy = rect.center().y;
    let rail_h = 6.0;
    let rail = Rect::from_min_max(
        Pos2::new(left, cy - rail_h / 2.0),
        Pos2::new(right, cy + rail_h / 2.0),
    );
    let painter = ui.painter();
    painter.rect_filled(rail, CornerRadius::same(3), Color32::from_rgb(96, 96, 96));
    let hx = left + (right - left) * frac;
    if hx > left {
        let fill = Rect::from_min_max(rail.min, Pos2::new(hx, rail.max.y));
        painter.rect_filled(fill, CornerRadius::same(3), ACCENT);
    }
    let active = resp.hovered() || resp.dragged();
    painter.circle_filled(
        Pos2::new(hx, cy),
        if active { handle_r + 1.0 } else { handle_r },
        if active { Color32::WHITE } else { Color32::from_rgb(240, 240, 240) },
    );
    painter.circle_stroke(Pos2::new(hx, cy), handle_r, Stroke::new(2.0_f32, ACCENT));
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    changed
}

/// Paints fallback dark-and-orange artwork when a track has no embedded cover image.
pub fn paint_fallback_artwork(painter: &egui::Painter, rect: Rect, rounding: u8) {
    painter.rect_filled(rect, CornerRadius::same(rounding), Color32::from_rgb(28, 20, 14));
    painter.rect_stroke(
        rect,
        CornerRadius::same(rounding),
        Stroke::new(1.0_f32, Color32::from_rgb(64, 38, 18)),
        egui::StrokeKind::Inside,
    );

    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.36;
    painter.circle_stroke(c, r, Stroke::new(2.0_f32, Color32::from_rgb(90, 48, 18)));
    painter.circle_stroke(c, r * 0.62, Stroke::new(1.5_f32, ACCENT));
    painter.circle_filled(c, r * 0.22, ACCENT);
}

pub fn paint_home_icon(painter: &egui::Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.42;
    let roof = vec![
        Pos2::new(c.x - s, c.y - s * 0.05),
        Pos2::new(c.x, c.y - s * 0.9),
        Pos2::new(c.x + s, c.y - s * 0.05),
    ];
    painter.add(egui::Shape::line(roof, Stroke::new(1.8_f32, color)));
    let body = Rect::from_min_max(
        Pos2::new(c.x - s * 0.68, c.y - s * 0.05),
        Pos2::new(c.x + s * 0.68, c.y + s * 0.85),
    );
    painter.rect_stroke(body, CornerRadius::same(2), Stroke::new(1.8_f32, color), egui::StrokeKind::Inside);
}

pub fn paint_explore_icon(painter: &egui::Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.42;
    painter.circle_stroke(c, r, Stroke::new(1.8_f32, color));
    let needle = vec![
        Pos2::new(c.x + r * 0.45, c.y - r * 0.45),
        Pos2::new(c.x + r * 0.12, c.y + r * 0.12),
        Pos2::new(c.x - r * 0.45, c.y + r * 0.45),
        Pos2::new(c.x - r * 0.12, c.y - r * 0.12),
    ];
    painter.add(egui::Shape::convex_polygon(needle, color, Stroke::NONE));
}

pub fn paint_library_icon(painter: &egui::Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.4;
    let stroke = Stroke::new(1.8_f32, color);
    painter.line_segment(
        [Pos2::new(c.x - s * 0.75, c.y - s * 0.8), Pos2::new(c.x - s * 0.75, c.y + s * 0.8)],
        stroke,
    );
    painter.line_segment(
        [Pos2::new(c.x - s * 0.15, c.y - s * 0.8), Pos2::new(c.x - s * 0.15, c.y + s * 0.8)],
        stroke,
    );
    painter.line_segment(
        [Pos2::new(c.x + s * 0.35, c.y - s * 0.75), Pos2::new(c.x + s * 0.85, c.y + s * 0.8)],
        stroke,
    );
}

pub fn paint_play_icon(painter: &egui::Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.38;
    let pts = vec![
        Pos2::new(c.x - s * 0.65, c.y - s),
        Pos2::new(c.x + s * 0.95, c.y),
        Pos2::new(c.x - s * 0.65, c.y + s),
    ];
    painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
}

pub fn paint_pause_icon(painter: &egui::Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.36;
    let bar_w = s * 0.58;
    let gap = s * 0.32;
    let left = Rect::from_min_max(
        Pos2::new(c.x - gap - bar_w, c.y - s),
        Pos2::new(c.x - gap, c.y + s),
    );
    let right = Rect::from_min_max(
        Pos2::new(c.x + gap, c.y - s),
        Pos2::new(c.x + gap + bar_w, c.y + s),
    );
    painter.rect_filled(left, CornerRadius::same(2), color);
    painter.rect_filled(right, CornerRadius::same(2), color);
}

pub fn paint_prev_icon(painter: &egui::Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.34;
    let bar = Rect::from_min_max(
        Pos2::new(c.x - s * 0.95, c.y - s * 0.85),
        Pos2::new(c.x - s * 0.55, c.y + s * 0.85),
    );
    painter.rect_filled(bar, CornerRadius::same(1), color);
    let tri = vec![
        Pos2::new(c.x + s * 0.85, c.y - s * 0.85),
        Pos2::new(c.x + s * 0.85, c.y + s * 0.85),
        Pos2::new(c.x - s * 0.45, c.y),
    ];
    painter.add(egui::Shape::convex_polygon(tri, color, Stroke::NONE));
}

pub fn paint_next_icon(painter: &egui::Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.34;
    let bar = Rect::from_min_max(
        Pos2::new(c.x + s * 0.55, c.y - s * 0.85),
        Pos2::new(c.x + s * 0.95, c.y + s * 0.85),
    );
    painter.rect_filled(bar, CornerRadius::same(1), color);
    let tri = vec![
        Pos2::new(c.x - s * 0.85, c.y - s * 0.85),
        Pos2::new(c.x + s * 0.45, c.y),
        Pos2::new(c.x - s * 0.85, c.y + s * 0.85),
    ];
    painter.add(egui::Shape::convex_polygon(tri, color, Stroke::NONE));
}

pub fn paint_volume_icon(painter: &egui::Painter, rect: Rect, muted: bool, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.38;
    let cone = vec![
        Pos2::new(c.x - s * 0.9, c.y - s * 0.38),
        Pos2::new(c.x - s * 0.35, c.y - s * 0.38),
        Pos2::new(c.x + s * 0.15, c.y - s * 0.85),
        Pos2::new(c.x + s * 0.15, c.y + s * 0.85),
        Pos2::new(c.x - s * 0.35, c.y + s * 0.38),
        Pos2::new(c.x - s * 0.9, c.y + s * 0.38),
    ];
    painter.add(egui::Shape::convex_polygon(cone, color, Stroke::NONE));

    let stroke = Stroke::new(1.7_f32, color);
    if muted {
        painter.line_segment(
            [Pos2::new(c.x + s * 0.4, c.y - s * 0.42), Pos2::new(c.x + s * 0.95, c.y + s * 0.42)],
            stroke,
        );
        painter.line_segment(
            [Pos2::new(c.x + s * 0.95, c.y - s * 0.42), Pos2::new(c.x + s * 0.4, c.y + s * 0.42)],
            stroke,
        );
    } else {
        painter.line_segment(
            [Pos2::new(c.x + s * 0.48, c.y - s * 0.35), Pos2::new(c.x + s * 0.48, c.y + s * 0.35)],
            stroke,
        );
        painter.line_segment(
            [Pos2::new(c.x + s * 0.82, c.y - s * 0.62), Pos2::new(c.x + s * 0.82, c.y + s * 0.62)],
            stroke,
        );
    }
}

pub fn format_time(secs: f64) -> String {
    let total = secs.max(0.0).floor() as u64;
    let mins = total / 60;
    let rem = total % 60;
    format!("{mins}:{rem:02}")
}

/// Window / taskbar icon: the fire badge rendered from the embedded PNG.
pub fn window_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../../assets/ember-fire-256.png");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}
