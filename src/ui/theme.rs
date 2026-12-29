use egui::{Color32, CornerRadius, Pos2, Rect, Stroke, Vec2};

pub const BG_MAIN: Color32 = Color32::from_rgb(10, 10, 10);
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(14, 14, 14);
pub const BG_TOPBAR: Color32 = Color32::from_rgb(14, 14, 14);
pub const BG_PLAYER: Color32 = Color32::from_rgb(18, 18, 18);
pub const BG_CARD: Color32 = Color32::from_rgb(20, 20, 20);
pub const BG_CARD_HOVER: Color32 = Color32::from_rgb(33, 33, 33);
pub const BG_INPUT: Color32 = Color32::from_rgb(26, 26, 26);

pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(42, 42, 42);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(245, 245, 245);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(163, 163, 163);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(110, 110, 110);

pub const ACCENT: Color32 = Color32::from_rgb(255, 107, 0);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(255, 133, 43);
pub const ACCENT_ACTIVE: Color32 = Color32::from_rgb(217, 88, 0);
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(42, 24, 12);

pub const FONT_CAPTION: f32 = 12.0;
pub const FONT_BODY: f32 = 14.0;
pub const FONT_SECTION: f32 = 16.0;
pub const FONT_TITLE: f32 = 24.0;

pub const SPACE_XS: f32 = 4.0;
pub const SPACE_SM: f32 = 8.0;
pub const SPACE_MD: f32 = 12.0;
pub const SPACE_LG: f32 = 16.0;
pub const SPACE_XL: f32 = 24.0;

pub const RADIUS_DEFAULT: f32 = 8.0;

pub fn shadcn_theme() -> shadcn_egui::Theme {
    let mut dark = shadcn_egui::Palette::dark();
    dark.background = BG_MAIN;
    dark.foreground = Color32::from_rgb(244, 244, 244);
    dark.card = BG_CARD;
    dark.card_foreground = Color32::from_rgb(244, 244, 244);
    dark.popover = Color32::from_rgb(24, 24, 24);
    dark.popover_foreground = Color32::from_rgb(244, 244, 244);
    dark.primary = ACCENT;
    dark.primary_foreground = Color32::from_rgb(16, 10, 4);
    dark.secondary = Color32::from_rgb(28, 28, 28);
    dark.secondary_foreground = Color32::from_rgb(236, 236, 236);
    dark.muted = Color32::from_rgb(26, 26, 26);
    dark.muted_foreground = Color32::from_rgb(158, 158, 158);
    dark.accent = Color32::from_rgb(42, 26, 14);
    dark.accent_foreground = Color32::from_rgb(255, 176, 112);
    dark.border = BORDER_SUBTLE;
    dark.input = Color32::from_rgb(48, 48, 48);
    dark.ring = ACCENT;

    let mut theme = shadcn_egui::Theme::new(
        shadcn_egui::style::Style::nova(),
        shadcn_egui::Palette::light(),
        dark,
        RADIUS_DEFAULT,
    );
    theme.icons = shadcn_egui::icons::phosphor::SLOTS;
    theme
}

pub fn icon(ui: &mut egui::Ui, ic: shadcn_egui::Icon, size: f32, color: Color32) {
    ui.add(shadcn_egui::components::icon::IconView::new(&ic).size(size).color(color));
}

pub fn apply_ember_theme(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    shadcn_theme().apply(ctx);
    ctx.all_styles_mut(|style| {
        style.interaction.selectable_labels = false;
        style.visuals.interact_cursor = Some(egui::CursorIcon::PointingHand);
    });
}

/// Give enabled clickable widgets a hand cursor while preserving text-entry,
/// dragging, and resizing cursors chosen by the widgets themselves.
pub fn apply_click_cursor(ctx: &egui::Context) {
    if ctx.output(|o| o.cursor_icon) != egui::CursorIcon::Default {
        return;
    }
    let Some(pointer) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let hit = ctx.viewport(|v| v.hits.click);
    if let Some(hit) = hit {
        // Prefer the widget's state in the current frame, for example after a
        // button becomes disabled or disappears.
        let current = ctx.viewport(|v| v.this_pass.widgets.get(hit.id).copied());
        if let Some(widget) = current {
            if widget.enabled
                && widget.visible
                && widget.sense.senses_click()
                && widget.interact_rect.contains(pointer)
            {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
        }
    }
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

/// Strokes a polyline as separate segments with round joints, so sharp corners
/// (like the heart's cleft and tip) never grow miter spikes.
fn stroke_round_polyline(painter: &egui::Painter, pts: &[Pos2], closed: bool, stroke: Stroke) {
    if pts.len() < 2 {
        return;
    }
    for w in pts.windows(2) {
        painter.line_segment([w[0], w[1]], stroke);
    }
    if closed {
        painter.line_segment([pts[pts.len() - 1], pts[0]], stroke);
    }
    let r = stroke.width * 0.5;
    let range = if closed { 0..pts.len() } else { 1..pts.len() - 1 };
    for p in &pts[range] {
        painter.circle_filled(*p, r, stroke.color);
    }
}

/// Maps a point from a 0..24 design box into the icon rect.
fn icon_pt(rect: Rect, x: f32, y: f32) -> Pos2 {
    let size = rect.width().min(rect.height());
    let c = rect.center();
    Pos2::new(c.x + (x - 12.0) / 24.0 * size, c.y + (y - 12.0) / 24.0 * size)
}

fn icon_scale(rect: Rect) -> f32 {
    rect.width().min(rect.height()) / 24.0
}

fn arrow_head(painter: &egui::Painter, tip: Pos2, dir: Vec2, len: f32, half_w: f32, color: Color32) {
    let d = dir.normalized();
    let n = Vec2::new(-d.y, d.x);
    let base = tip - d * len;
    painter.add(egui::Shape::convex_polygon(
        vec![tip, base + n * half_w, base - n * half_w],
        color,
        Stroke::NONE,
    ));
}

/// Heart icon, filled when liked. The outline is stroked segment by segment with
/// round joints so no line runs through the middle of the heart.
pub fn paint_heart_icon(painter: &egui::Painter, rect: Rect, filled: bool, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.5;
    // Parametric heart curve, sampled densely.
    const N: usize = 72;
    let mut pts = Vec::with_capacity(N);
    for i in 0..N {
        let t = i as f32 / N as f32 * std::f32::consts::TAU;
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
        stroke_round_polyline(painter, &pts, true, Stroke::new(1.6_f32, color));
    }
}

/// Shuffle: two crossing arrows pointing right.
pub fn paint_shuffle_icon(painter: &egui::Painter, rect: Rect, color: Color32) {
    let k = icon_scale(rect);
    let stroke = Stroke::new((1.7 * k).max(1.3), color);
    let p = |x: f32, y: f32| icon_pt(rect, x, y);

    // Each arrow runs horizontally, crosses the other in a wide diagonal, then runs
    // horizontally again into its arrowhead.
    let mut a = vec![p(2.5, 6.5), p(6.0, 6.5)];
    let mut b = vec![p(2.5, 17.5), p(6.0, 17.5)];
    for i in 0..=12 {
        let t = i as f32 / 12.0;
        let e = t * t * (3.0 - 2.0 * t);
        let x = 6.0 + 9.0 * t;
        a.push(p(x, 6.5 + 11.0 * e));
        b.push(p(x, 17.5 - 11.0 * e));
    }
    a.push(p(17.0, 17.5));
    b.push(p(17.0, 6.5));
    stroke_round_polyline(painter, &a, false, stroke);
    stroke_round_polyline(painter, &b, false, stroke);

    arrow_head(painter, p(21.5, 17.5), Vec2::new(1.0, 0.0), 4.6 * k, 3.2 * k, color);
    arrow_head(painter, p(21.5, 6.5), Vec2::new(1.0, 0.0), 4.6 * k, 3.2 * k, color);
}

/// Repeat: a circular arrow. When one is true, a small "1" is drawn in the middle.
pub fn paint_repeat_icon(painter: &egui::Painter, rect: Rect, one: bool, color: Color32) {
    let k = icon_scale(rect);
    let stroke = Stroke::new((1.7 * k).max(1.3), color);
    let c = icon_pt(rect, 12.0, 12.5);
    let r = 7.0 * k;
    // Arc clockwise from the upper right, almost all the way round, ending near the top.
    let start = (-50.0_f32).to_radians();
    let end = 245.0_f32.to_radians();
    let mut pts = Vec::new();
    for i in 0..=30 {
        let a = start + (end - start) * i as f32 / 30.0;
        pts.push(Pos2::new(c.x + r * a.cos(), c.y + r * a.sin()));
    }
    stroke_round_polyline(painter, &pts, false, stroke);
    let tip_dir = Vec2::new(-end.sin(), end.cos());
    let end_pt = *pts.last().unwrap();
    arrow_head(painter, end_pt + tip_dir * 3.2 * k, tip_dir, 4.4 * k, 3.0 * k, color);

    if one {
        let one_stroke = Stroke::new((1.6 * k).max(1.2), color);
        painter.line_segment([icon_pt(rect, 12.4, 9.8), icon_pt(rect, 12.4, 15.6)], one_stroke);
        painter.line_segment([icon_pt(rect, 10.7, 11.2), icon_pt(rect, 12.4, 9.8)], one_stroke);
    }
}

/// Crossfade: two opposing triangles that overlap, like one track fading into the next.
pub fn paint_crossfade_icon(painter: &egui::Painter, rect: Rect, color: Color32) {
    let k = icon_scale(rect);
    let p = |x: f32, y: f32| icon_pt(rect, x, y);
    let stroke = Stroke::new((1.6 * k).max(1.2), color);
    let left = vec![p(2.5, 5.5), p(13.5, 12.0), p(2.5, 18.5)];
    stroke_round_polyline(painter, &left, true, stroke);
    let right = vec![p(21.5, 5.5), p(10.5, 12.0), p(21.5, 18.5)];
    painter.add(egui::Shape::convex_polygon(right, color, Stroke::NONE));
}

/// DJ: headphones.
pub fn paint_dj_icon(painter: &egui::Painter, rect: Rect, color: Color32) {
    let k = icon_scale(rect);
    let stroke = Stroke::new((1.8 * k).max(1.3), color);
    let c = icon_pt(rect, 12.0, 13.2);
    let r = 8.0 * k;
    let mut pts = Vec::new();
    for i in 0..=24 {
        let a = std::f32::consts::PI + std::f32::consts::PI * i as f32 / 24.0;
        pts.push(Pos2::new(c.x + r * a.cos(), c.y + r * a.sin()));
    }
    stroke_round_polyline(painter, &pts, false, stroke);
    for x in [4.0_f32, 20.0] {
        let cup = Rect::from_center_size(icon_pt(rect, x, 15.8), Vec2::new(4.0 * k, 6.8 * k));
        painter.rect_filled(cup, CornerRadius::same((1.6 * k).round().max(1.0) as u8), color);
    }
}

/// Queue: a play triangle beside a list of lines.
pub fn paint_queue_icon(painter: &egui::Painter, rect: Rect, color: Color32) {
    let k = icon_scale(rect);
    let p = |x: f32, y: f32| icon_pt(rect, x, y);
    let stroke = Stroke::new((1.8 * k).max(1.3), color);
    painter.add(egui::Shape::convex_polygon(
        vec![p(3.0, 4.4), p(9.0, 7.8), p(3.0, 11.2)],
        color,
        Stroke::NONE,
    ));
    painter.line_segment([p(12.0, 7.8), p(21.0, 7.8)], stroke);
    for y in [12.8_f32, 17.8] {
        painter.line_segment([p(3.5, y), p(21.0, y)], stroke);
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

/// Fills a thick circular arc (from a0 to a1, radians, 0 = right) as a strip of
/// convex quads, with round caps at both ends. Convex pieces tessellate cleanly,
/// so the arc stays smooth at small sizes.
fn fill_arc_band(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    half_w: f32,
    a0: f32,
    a1: f32,
    color: Color32,
) {
    let steps = 28;
    let at = |a: f32, r: f32| Pos2::new(center.x + r * a.cos(), center.y + r * a.sin());
    for i in 0..steps {
        let t0 = a0 + (a1 - a0) * i as f32 / steps as f32;
        let t1 = a0 + (a1 - a0) * (i + 1) as f32 / steps as f32;
        painter.add(egui::Shape::convex_polygon(
            vec![
                at(t0, radius + half_w),
                at(t1, radius + half_w),
                at(t1, radius - half_w),
                at(t0, radius - half_w),
            ],
            color,
            Stroke::NONE,
        ));
    }
    painter.circle_filled(at(a0, radius), half_w, color);
    painter.circle_filled(at(a1, radius), half_w, color);
}

/// Volume: a filled speaker with two smooth curved sound waves.
/// Muted: the same speaker with a clear X beside it.
///
/// The speaker is drawn as two convex pieces (the rear box and the cone) because
/// egui only fills convex paths correctly; one combined outline is concave and
/// renders with a broken right edge.
pub fn paint_volume_icon(painter: &egui::Painter, rect: Rect, muted: bool, color: Color32) {
    let k = icon_scale(rect);
    let p = |x: f32, y: f32| icon_pt(rect, x, y);

    // Shift the speaker left when waves are shown so the whole icon stays centered.
    let dx = if muted { -0.6 } else { -1.6 };
    let q = |x: f32, y: f32| p(x + dx, y);

    // Rear box of the speaker.
    let rear = Rect::from_min_max(q(1.8, 8.8), q(7.2, 15.2));
    painter.rect_filled(rear, CornerRadius::same((0.8 * k).round().max(1.0) as u8), color);
    // Flared cone, a convex trapezoid overlapping the rear box.
    painter.add(egui::Shape::convex_polygon(
        vec![q(6.4, 9.6), q(12.0, 4.2), q(12.0, 19.8), q(6.4, 14.4)],
        color,
        Stroke::NONE,
    ));

    if muted {
        // Clear X to the right of the speaker, with round ends.
        let x = Stroke::new((2.0 * k).max(1.5), color);
        let (a, b) = (p(15.2, 8.6), p(21.2, 15.4));
        let (c, d) = (p(21.2, 8.6), p(15.2, 15.4));
        painter.line_segment([a, b], x);
        painter.line_segment([c, d], x);
        for pt in [a, b, c, d] {
            painter.circle_filled(pt, x.width * 0.5, color);
        }
    } else {
        // Two curved sound-wave arcs opening to the right.
        let center = q(12.2, 12.0);
        let half = 50.0_f32.to_radians();
        let half_w = (0.95 * k).max(0.8);
        fill_arc_band(painter, center, 4.0 * k, half_w, -half, half, color);
        fill_arc_band(painter, center, 7.6 * k, half_w, -half, half, color);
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

/// Draws the approved Ember Mega Charizard Y logo texture, cached in egui context memory.
pub fn draw_ember_logo(ui: &mut egui::Ui, rect: Rect) {
    let logo_id = ui.scope_id().with("ember-brand-logo-tex");
    let tex = ui
        .ctx()
        .data(|d| d.get_temp::<egui::TextureHandle>(logo_id))
        .unwrap_or_else(|| {
            let bytes = include_bytes!("../../assets/ember-fire-256.png");
            let handle = match image::load_from_memory(bytes) {
                Ok(img) => {
                    let rgba = img.to_rgba8();
                    let size = [rgba.width() as usize, rgba.height() as usize];
                    let color = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                    ui.ctx()
                        .load_texture("ember-brand-logo", color, egui::TextureOptions::LINEAR)
                }
                Err(_) => ui.ctx().load_texture(
                    "ember-brand-logo",
                    egui::ColorImage::new([1, 1], vec![Color32::TRANSPARENT]),
                    egui::TextureOptions::LINEAR,
                ),
            };
            ui.ctx().data_mut(|d| d.insert_temp(logo_id, handle.clone()));
            handle
        });
    ui.painter().image(
        tex.id(),
        rect,
        Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
}
