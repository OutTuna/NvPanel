use eframe::egui::epaint::{EllipseShape, Mesh};
use eframe::egui::style::HandleShape;
use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame,
    Layout, Margin, Pos2, Rect, Response, RichText, Role, Sense, Shape, Stroke, StrokeKind, TextStyle, Ui, Vec2,
    WidgetInfo,
};
use std::ops::RangeInclusive;

pub const BG: Color32 = Color32::from_rgb(21, 23, 26);
pub const SIDE: Color32 = Color32::from_rgb(15, 17, 19);
pub const CARD: Color32 = Color32::from_rgb(30, 33, 37);
pub const WELL: Color32 = Color32::from_rgb(18, 20, 22);
pub const RAISED: Color32 = Color32::from_rgb(46, 50, 56);
pub const HOVER: Color32 = Color32::from_rgb(58, 63, 70);
pub const LINE: Color32 = Color32::from_rgb(43, 47, 52);
pub const TEXT: Color32 = Color32::from_rgb(232, 235, 238);
pub const MUTED: Color32 = Color32::from_rgb(157, 165, 174);
pub const ACCENT: Color32 = Color32::from_rgb(126, 200, 40);
pub const ACCENT_DEEP: Color32 = Color32::from_rgb(47, 74, 18);
pub const ACCENT_TEXT: Color32 = Color32::from_rgb(196, 240, 138);
pub const ACCENT_INK: Color32 = Color32::from_rgb(16, 26, 4);
pub const BAD: Color32 = Color32::from_rgb(244, 128, 108);

pub const GLOBE: &str = "\u{E774}";
pub const SEARCH: &str = "\u{E721}";
pub const ADD: &str = "\u{E710}";
pub const COLOR: &str = "\u{E790}";
pub const SCREEN: &str = "\u{E7F4}";
pub const GEAR: &str = "\u{E713}";
pub const UNDO: &str = "\u{E7A7}";
pub const CHECK: &str = "\u{E73E}";
pub const WARN: &str = "\u{E783}";

const RADIUS: u8 = 6;
const HEIGHT: f32 = 30.0;

fn family(name: &str) -> FontFamily {
    FontFamily::Name(name.into())
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, family("semibold"))
}

pub fn glyph(size: f32) -> FontId {
    FontId::new(size, family("icons"))
}

fn regular(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    let mut fonts = FontDefinitions::default();
    let base = fonts.families.entry(FontFamily::Proportional).or_default().clone();
    for (name, files) in [
        ("regular", &["segoeui.ttf"][..]),
        ("semibold", &["seguisb.ttf", "segoeuib.ttf"]),
        ("icons", &["SegoeIcons.ttf", "segmdl2.ttf"]),
    ] {
        let mut list = base.clone();
        let found = files.iter().find_map(|f| std::fs::read(format!(r"C:\Windows\Fonts\{f}")).ok());
        if let Some(data) = found {
            fonts.font_data.insert(name.into(), FontData::from_owned(data).into());
            list.insert(0, name.into());
        }
        let family = if name == "regular" { FontFamily::Proportional } else { family(name) };
        fonts.families.insert(family, list);
    }
    ctx.set_fonts(fonts);
    ctx.all_styles_mut(|s| {
        s.text_styles.insert(TextStyle::Heading, semibold(23.0));
        s.text_styles.insert(TextStyle::Body, regular(14.5));
        s.text_styles.insert(TextStyle::Button, regular(14.0));
        s.text_styles.insert(TextStyle::Small, regular(12.5));
        s.interaction.selectable_labels = false;
        s.spacing.item_spacing = vec2(8.0, 6.0);
        s.spacing.button_padding = vec2(12.0, 6.0);
        s.spacing.interact_size.y = HEIGHT;
        s.spacing.menu_margin = Margin::same(6);
        let v = &mut s.visuals;
        v.panel_fill = BG;
        v.window_fill = CARD;
        v.window_stroke = Stroke::new(1.0, HOVER);
        v.window_corner_radius = CornerRadius::same(10);
        v.menu_corner_radius = CornerRadius::same(8);
        v.extreme_bg_color = WELL;
        v.weak_text_color = Some(MUTED);
        v.selection.bg_fill = ACCENT_DEEP;
        v.selection.stroke = Stroke::new(1.0, ACCENT_TEXT);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
        v.widgets.noninteractive.fg_stroke.color = TEXT;
        for (w, fill) in [
            (&mut v.widgets.inactive, RAISED),
            (&mut v.widgets.hovered, HOVER),
            (&mut v.widgets.active, HOVER),
            (&mut v.widgets.open, HOVER),
        ] {
            w.bg_fill = fill;
            w.weak_bg_fill = fill;
            w.bg_stroke = Stroke::NONE;
            w.fg_stroke.color = TEXT;
            w.expansion = 0.0;
            w.corner_radius = CornerRadius::same(RADIUS);
        }
    });
}

fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}

fn focus(ui: &Ui, r: &Response, rect: Rect, radius: u8) {
    if r.has_focus() {
        ui.painter().rect_stroke(rect, radius, Stroke::new(1.5, ACCENT), StrokeKind::Outside);
    }
}

pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(CARD)
        .corner_radius(10)
        .inner_margin(Margin::symmetric(18, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

pub fn section(ui: &mut Ui, text: &str) {
    ui.add_space(12.0);
    ui.label(RichText::new(text).font(semibold(14.5)).color(TEXT));
    ui.add_space(2.0);
}

pub fn note(ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).small().color(MUTED)).wrap());
}

pub fn divider(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
    ui.painter().hline(rect.x_range(), rect.center().y, Stroke::new(1.0, LINE));
}

pub fn row(ui: &mut Ui, control: f32, name: &str, changed: bool, hint: &str, add: impl FnOnce(&mut Ui)) {
    let full = ui.available_rect_before_wrap();
    let w = (full.width() - control - 12.0).max(120.0);
    let left = ui.allocate_ui_with_layout(vec2(w, HEIGHT), Layout::top_down(Align::Min), |ui| {
        ui.set_width(w);
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.add(egui::Label::new(RichText::new(name).color(if changed { ACCENT_TEXT } else { TEXT })).wrap());
        if !hint.is_empty() {
            note(ui, hint);
        }
    });
    let y = left.response.rect.y_range();
    let rect = Rect::from_x_y_ranges(full.left() + w + 12.0..=full.right(), y);
    let layout = Layout::right_to_left(Align::Center);
    add(&mut ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(layout)));
}

pub fn primary(ui: &mut Ui, enabled: bool, text: &str) -> Response {
    let label = RichText::new(text).font(semibold(14.0)).color(ACCENT_INK);
    ui.add_enabled(enabled, egui::Button::new(label).fill(ACCENT))
}

pub fn icon_button(ui: &mut Ui, visible: bool, icon: &str, hint: &str) -> bool {
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(28.0), if visible { Sense::click() } else { Sense::hover() });
    if !visible {
        return false;
    }
    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, hint));
    if r.hovered() {
        ui.painter().rect_filled(rect, RADIUS, RAISED);
    }
    let color = if r.hovered() { TEXT } else { MUTED };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, icon, glyph(13.0), color);
    focus(ui, &r, rect, RADIUS);
    r.on_hover_text(hint).clicked()
}

pub enum Lead {
    Icon(&'static str),
    Letter(char),
}

pub fn nav(ui: &mut Ui, on: bool, lead: Lead, text: &str) -> bool {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    r.widget_info(|| WidgetInfo::selected(Role::Button, true, on, text));
    if !ui.is_rect_visible(rect) {
        return r.clicked();
    }
    let t = ui.ctx().animate_bool_with_time(r.id, on || r.hovered(), 0.1);
    let fill = if on { RAISED } else { CARD };
    ui.painter().rect_filled(rect, RADIUS, blend(SIDE, fill, t));
    let at = pos2(rect.left() + 20.0, rect.center().y);
    match lead {
        Lead::Icon(i) => {
            ui.painter().text(at, Align2::CENTER_CENTER, i, glyph(15.0), if on { ACCENT } else { MUTED });
        }
        Lead::Letter(c) => {
            let tile = Rect::from_center_size(at, Vec2::splat(20.0));
            ui.painter().rect_filled(tile, 5, if on { ACCENT_DEEP } else { RAISED });
            let color = if on { ACCENT_TEXT } else { MUTED };
            ui.painter().text(at, Align2::CENTER_CENTER, c, semibold(11.5), color);
        }
    }
    let mut job = LayoutJob::simple_singleline(text.into(), regular(14.0), if on { TEXT } else { MUTED });
    job.wrap = TextWrapping::truncate_at_width(rect.width() - 48.0);
    let galley = ui.painter().layout_job(job);
    let cut = galley.elided;
    ui.painter().galley(pos2(rect.left() + 38.0, rect.center().y - galley.size().y / 2.0), galley, TEXT);
    focus(ui, &r, rect, RADIUS);
    let clicked = r.clicked();
    if cut {
        r.on_hover_text(text);
    }
    clicked
}

pub fn segmented_width(ui: &Ui, items: &[(u32, String)]) -> f32 {
    items.iter().map(|(_, s)| text_width(ui, s) + 24.0).sum::<f32>() + 6.0
}

fn text_width(ui: &Ui, s: &str) -> f32 {
    ui.painter().layout_no_wrap(s.into(), regular(13.5), TEXT).size().x
}

pub fn segmented(ui: &mut Ui, items: &[(u32, String)], value: Option<u32>, own: bool) -> Option<u32> {
    let enabled = ui.is_enabled();
    let (rect, _) = ui.allocate_exact_size(vec2(segmented_width(ui, items), HEIGHT + 2.0), Sense::hover());
    ui.painter().rect_filled(rect, RADIUS + 2, WELL);
    let id = ui.next_auto_id();
    let mut x = rect.left() + 3.0;
    let mut pick = None;
    for (i, (v, s)) in items.iter().enumerate() {
        let w = text_width(ui, s) + 24.0;
        let part = Rect::from_min_size(pos2(x, rect.top() + 3.0), vec2(w, rect.height() - 6.0));
        x += w;
        let r = ui.interact(part, id.with(i), if enabled { Sense::click() } else { Sense::hover() });
        let on = value == Some(*v);
        r.widget_info(|| WidgetInfo::selected(Role::RadioButton, enabled, on, s));
        let (fill, color) = match (on, own) {
            (true, true) => (ACCENT_DEEP, ACCENT_TEXT),
            (true, false) => (RAISED, TEXT),
            _ => (if r.hovered() && enabled { CARD } else { WELL }, if r.hovered() { TEXT } else { MUTED }),
        };
        ui.painter().rect_filled(part, RADIUS, fill);
        ui.painter().text(part.center(), Align2::CENTER_CENTER, s, regular(13.5), color);
        focus(ui, &r, part, RADIUS);
        if r.clicked() {
            pick = Some(*v);
        }
    }
    pick
}

pub fn toggle(ui: &mut Ui, on: &mut bool, label: &str) -> bool {
    let (rect, r) = ui.allocate_exact_size(vec2(42.0, 24.0), Sense::click());
    if r.clicked() {
        *on = !*on;
    }
    r.widget_info(|| WidgetInfo::selected(Role::Switch, true, *on, label));
    let t = ui.ctx().animate_bool_with_time(r.id, *on, 0.12);
    ui.painter().rect_filled(rect, 12, blend(if r.hovered() { HOVER } else { RAISED }, ACCENT, t));
    let x = egui::lerp(rect.left() + 12.0..=rect.right() - 12.0, t);
    ui.painter().circle_filled(pos2(x, rect.center().y), 8.0, blend(TEXT, ACCENT_INK, t));
    focus(ui, &r, rect, 12);
    r.clicked()
}

pub fn slider(
    ui: &mut Ui,
    width: f32,
    v: &mut i32,
    range: RangeInclusive<i32>,
    neutral: i32,
    label: &str,
    track: impl Fn(f32) -> Color32,
) -> bool {
    let (min, max) = (*range.start() as f32, *range.end() as f32);
    let (rect, _) = ui.allocate_exact_size(vec2(width, HEIGHT), Sense::hover());
    let changed = ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.spacing_mut().slider_width = width;
        let s = egui::Slider::new(v, range).show_value(false).handle_shape(HandleShape::Circle);
        let r = ui.add(s);
        r.widget_info(|| WidgetInfo::slider(true, 0.0, label));
        let inset = r.rect.height() / 2.5;
        ui.painter().rect_filled(r.rect.expand(3.0), 0, CARD);
        let rail = Rect::from_center_size(r.rect.center(), vec2(r.rect.width() - inset * 2.0, 8.0));
        gradient(ui, rail, &track);
        let at = |v: f32| egui::lerp(rail.x_range(), (v - min) / (max - min));
        ui.painter().circle_filled(pos2(at(neutral as f32), rail.bottom() + 6.0), 1.5, MUTED);
        let t = (*v as f32 - min) / (max - min);
        let knob = pos2(at(*v as f32), rail.center().y);
        let size = if r.hovered() || r.dragged() || r.has_focus() { 9.0 } else { 8.0 };
        ui.painter().circle_filled(knob, size + 2.0, CARD);
        ui.painter().circle_filled(knob, size, if r.has_focus() { ACCENT } else { TEXT });
        ui.painter().circle_filled(knob, size - 3.0, track(t));
        r.changed()
    });
    changed.inner
}

fn gradient(ui: &Ui, rail: Rect, track: &impl Fn(f32) -> Color32) {
    const STEPS: u32 = 48;
    let cap = rail.height() / 2.0;
    ui.painter().circle_filled(rail.left_center(), cap, track(0.0));
    ui.painter().circle_filled(rail.right_center(), cap, track(1.0));
    let mut m = Mesh::default();
    for i in 0..=STEPS {
        let t = i as f32 / STEPS as f32;
        let x = egui::lerp(rail.x_range(), t);
        m.colored_vertex(pos2(x, rail.top()), track(t));
        m.colored_vertex(pos2(x, rail.bottom()), track(t));
        if i > 0 {
            let k = i * 2;
            m.add_triangle(k - 2, k - 1, k);
            m.add_triangle(k - 1, k, k + 1);
        }
    }
    ui.painter().add(Shape::mesh(m));
}

pub fn curve(ui: &mut Ui, size: f32, ramp: &[u16; 256]) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, RADIUS, WELL);
    let inner = rect.shrink(8.0);
    for i in 1..4 {
        let t = i as f32 / 4.0;
        p.vline(egui::lerp(inner.x_range(), t), inner.y_range(), Stroke::new(1.0, LINE));
        p.hline(inner.x_range(), egui::lerp(inner.y_range(), t), Stroke::new(1.0, LINE));
    }
    p.line_segment([inner.left_bottom(), inner.right_top()], Stroke::new(1.0, HOVER));
    let points: Vec<Pos2> = (0..256)
        .step_by(5)
        .map(|i| {
            let (x, y) = (i as f32 / 255.0, ramp[i] as f32 / 65535.0);
            pos2(egui::lerp(inner.x_range(), x), egui::lerp(inner.bottom()..=inner.top(), y))
        })
        .collect();
    p.line(points, Stroke::new(2.0, ACCENT));
}

pub fn patches(ui: &mut Ui, height: f32, colors: &[Color32]) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let w = rect.width() / colors.len() as f32;
    for (i, c) in colors.iter().enumerate() {
        let min = pos2(rect.left() + w * i as f32, rect.top());
        ui.painter().rect_filled(Rect::from_min_size(min, vec2(w + 0.5, height)), 0, *c);
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Fit {
    Full,
    Aspect,
    Center,
    Integer,
}

pub fn fit_tile(ui: &mut Ui, size: Vec2, aspect: f32, fit: Fit, label: &str, on: bool, exact: bool) -> bool {
    let (rect, r) = ui.allocate_exact_size(size, Sense::click());
    r.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, label));
    let p = ui.painter();
    p.rect_filled(rect, 8, if r.hovered() { RAISED } else { WELL });
    if on {
        let color = if exact { ACCENT } else { MUTED };
        p.rect_stroke(rect, 8, Stroke::new(1.5, color), StrokeKind::Inside);
    }
    let h = (size.y - 62.0).min((size.x - 28.0) / aspect);
    let bezel = Rect::from_center_size(pos2(rect.center().x, rect.top() + 14.0 + h / 2.0), vec2(h * aspect, h));
    p.rect_filled(bezel.expand(3.0), 4, HOVER);
    p.rect_filled(bezel, 1, Color32::BLACK);
    let foot = pos2(bezel.center().x, bezel.bottom() + 9.0);
    p.rect_filled(Rect::from_center_size(foot - vec2(0.0, 4.0), vec2(8.0, 6.0)), 0, HOVER);
    p.rect_filled(Rect::from_center_size(foot, vec2(34.0, 3.0)), 1, HOVER);

    let four_three = |k: f32| vec2(h * k * 4.0 / 3.0, h * k);
    let picture = match fit {
        Fit::Full => bezel.size(),
        Fit::Aspect => four_three(1.0),
        Fit::Center => four_three(0.42),
        Fit::Integer => four_three(0.84),
    };
    let image = Rect::from_center_size(bezel.center(), picture);
    p.rect_filled(image, 0, if on { ACCENT_DEEP } else { Color32::from_rgb(56, 66, 76) });
    let line = if on { ACCENT_TEXT } else { MUTED };
    if fit == Fit::Integer {
        for i in 1..8 {
            let t = i as f32 / 8.0;
            let thin = Stroke::new(0.5, line.gamma_multiply(0.3));
            p.vline(egui::lerp(image.x_range(), t), image.y_range(), thin);
            p.hline(image.x_range(), egui::lerp(image.y_range(), t), thin);
        }
    }
    p.add(EllipseShape {
        center: image.center(),
        radius: vec2(picture.x * 0.75 / 2.0 * 0.68, picture.y / 2.0 * 0.68),
        fill: Color32::TRANSPARENT,
        stroke: Stroke::new(1.5, line),
        angle: 0.0,
    });
    let color = if on { TEXT } else { MUTED };
    let mut job = LayoutJob::simple(label.into(), regular(13.0), color, size.x - 12.0);
    job.halign = Align::Center;
    let galley = p.layout_job(job);
    p.galley(pos2(rect.center().x, rect.bottom() - 10.0 - galley.size().y), galley, color);
    focus(ui, &r, rect, 8);
    r.clicked()
}
