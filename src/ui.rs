use eframe::egui::epaint::{EllipseShape, Mesh};
use eframe::egui::style::HandleShape;
use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame, Galley,
    Margin, Painter, Pos2, Rect, Response, RichText, Role, Sense, Shape, Stroke, StrokeKind, TextStyle, Theme, Ui, Vec2,
    WidgetInfo,
};
use std::ops::RangeInclusive;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Arc;

pub struct Palette {
    pub bg: Color32,
    pub side: Color32,
    pub band: Color32,
    pub card: Color32,
    pub well: Color32,
    pub raised: Color32,
    pub hover: Color32,
    pub line: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub pick: Color32,
    pub strong: Color32,
    pub ink: Color32,
    pub bad: Color32,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

static DARK: Palette = Palette {
    bg: rgb(24, 26, 29),
    side: rgb(18, 20, 22),
    band: rgb(37, 47, 60),
    card: rgb(32, 35, 39),
    well: rgb(20, 22, 25),
    raised: rgb(48, 52, 58),
    hover: rgb(60, 65, 72),
    line: rgb(47, 51, 57),
    text: rgb(232, 235, 238),
    muted: rgb(163, 171, 180),
    accent: rgb(126, 200, 40),
    pick: rgb(47, 74, 18),
    strong: rgb(196, 240, 138),
    ink: rgb(16, 26, 4),
    bad: rgb(244, 128, 108),
};

static LIGHT: Palette = Palette {
    bg: rgb(246, 247, 249),
    side: rgb(255, 255, 255),
    band: rgb(207, 222, 240),
    card: rgb(255, 255, 255),
    well: rgb(238, 241, 244),
    raised: rgb(228, 232, 237),
    hover: rgb(215, 221, 228),
    line: rgb(221, 225, 230),
    text: rgb(27, 31, 36),
    muted: rgb(88, 96, 105),
    accent: rgb(98, 158, 20),
    pick: rgb(222, 241, 196),
    strong: rgb(48, 88, 2),
    ink: rgb(255, 255, 255),
    bad: rgb(186, 45, 26),
};

static IS_LIGHT: AtomicBool = AtomicBool::new(false);

pub fn p() -> &'static Palette {
    if IS_LIGHT.load(Relaxed) { &LIGHT } else { &DARK }
}

pub fn sync(ctx: &egui::Context) {
    IS_LIGHT.store(ctx.theme() == Theme::Light, Relaxed);
}

pub const COLOR: &str = "\u{E790}";
pub const SCREEN: &str = "\u{E7F4}";
pub const CUBE: &str = "\u{F158}";
pub const BACK: &str = "\u{E72B}";
pub const FORWARD: &str = "\u{E72A}";
pub const UNDO: &str = "\u{E7A7}";
pub const CHECK: &str = "\u{E73E}";
pub const WARN: &str = "\u{E783}";
pub const INFO: &str = "\u{E946}";
pub const SEARCH: &str = "\u{E721}";
const DOWN: &str = "\u{E70D}";
const RIGHT: &str = "\u{E76C}";
const OUTSIDE: &str = "\u{E8A7}";

const RADIUS: u8 = 5;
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
    ctx.set_theme(egui::ThemePreference::System);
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
    ctx.style_mut_of(Theme::Dark, |s| paint_style(s, &DARK));
    ctx.style_mut_of(Theme::Light, |s| paint_style(s, &LIGHT));
}

fn paint_style(s: &mut egui::Style, p: &Palette) {
    s.text_styles.insert(TextStyle::Heading, semibold(20.0));
    s.text_styles.insert(TextStyle::Body, regular(14.0));
    s.text_styles.insert(TextStyle::Button, regular(14.0));
    s.text_styles.insert(TextStyle::Small, regular(12.5));
    s.interaction.selectable_labels = false;
    s.spacing.item_spacing = vec2(8.0, 6.0);
    s.spacing.button_padding = vec2(12.0, 6.0);
    s.spacing.interact_size.y = HEIGHT;
    s.spacing.menu_margin = Margin::same(5);
    s.spacing.icon_width = 18.0;
    s.spacing.scroll = egui::style::ScrollStyle { bar_width: 8.0, ..egui::style::ScrollStyle::solid() };
    s.spacing.icon_width_inner = 11.0;
    let v = &mut s.visuals;
    v.panel_fill = p.bg;
    v.window_fill = p.card;
    v.window_stroke = Stroke::new(1.0, p.hover);
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(7);
    v.extreme_bg_color = p.well;
    v.weak_text_color = Some(p.muted);
    v.selection.bg_fill = p.pick;
    v.selection.stroke = Stroke::new(1.0, p.strong);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.line);
    v.widgets.noninteractive.fg_stroke.color = p.text;
    for (w, fill) in [
        (&mut v.widgets.inactive, p.raised),
        (&mut v.widgets.hovered, p.hover),
        (&mut v.widgets.active, p.hover),
        (&mut v.widgets.open, p.hover),
    ] {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.bg_stroke = Stroke::NONE;
        w.fg_stroke = Stroke::new(1.5, p.text);
        w.expansion = 0.0;
        w.corner_radius = CornerRadius::same(RADIUS);
    }
    v.widgets.inactive.bg_fill = p.hover;
}

fn focus(ui: &Ui, r: &Response, rect: Rect) {
    if r.has_focus() {
        ui.painter().rect_stroke(rect, RADIUS, Stroke::new(1.5, p().accent), StrokeKind::Inside);
    }
}

fn line(ui: &Ui, text: &str, font: FontId, color: Color32, width: f32) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(text.into(), font, color);
    job.wrap = TextWrapping::truncate_at_width(width);
    ui.painter().layout_job(job)
}

fn put(painter: &Painter, x: f32, y: f32, galley: Arc<Galley>) {
    painter.galley(pos2(x, y - galley.size().y / 2.0), galley, p().text);
}

pub fn note(ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).small().color(p().muted)).wrap());
}

pub fn step(ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).font(semibold(14.0))).wrap());
}

pub fn card<R>(ui: &mut Ui, below_tabs: bool, add: impl FnOnce(&mut Ui) -> R) -> R {
    let top = if below_tabs { 0 } else { 8 };
    Frame::new()
        .fill(p().card)
        .stroke(Stroke::new(1.0, p().line))
        .corner_radius(CornerRadius { nw: top, ne: 8, sw: 8, se: 8 })
        .inner_margin(Margin::symmetric(18, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

pub fn primary(ui: &mut Ui, enabled: bool, text: &str) -> Response {
    let label = RichText::new(text).font(semibold(14.0)).color(p().ink);
    ui.add_enabled(enabled, egui::Button::new(label).fill(p().accent))
}

pub fn icon_button(ui: &mut Ui, visible: bool, icon: &str, hint: &str) -> bool {
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(28.0), if visible { Sense::click() } else { Sense::hover() });
    if !visible {
        return false;
    }
    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, hint));
    if r.hovered() {
        ui.painter().rect_filled(rect, RADIUS, p().raised);
    }
    let color = if r.hovered() { p().text } else { p().muted };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, icon, glyph(13.0), color);
    focus(ui, &r, rect);
    r.on_hover_text(hint).clicked()
}

pub fn flat(ui: &mut Ui, enabled: bool, icon: &str, text: &str) -> Response {
    let color = if enabled { p().text } else { p().muted.gamma_multiply(0.55) };
    let galley = line(ui, text, regular(13.5), color, 400.0);
    let gap = if text.is_empty() { 0.0 } else { 6.0 };
    let size = vec2(16.0 + 14.0 + gap + galley.size().x, 28.0);
    let (rect, r) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    r.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, text));
    if enabled && r.hovered() {
        ui.painter().rect_filled(rect, RADIUS, p().text.gamma_multiply(0.09));
    }
    let at = pos2(rect.left() + 15.0, rect.center().y);
    ui.painter().text(at, Align2::CENTER_CENTER, icon, glyph(13.0), color);
    put(ui.painter(), rect.left() + 22.0 + gap, rect.center().y, galley);
    focus(ui, &r, rect);
    r
}

pub fn group(ui: &mut Ui, text: &str, open: &mut bool) {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), HEIGHT), Sense::click());
    r.widget_info(|| WidgetInfo::selected(Role::Button, true, *open, text));
    if r.clicked() {
        *open = !*open;
    }
    if r.hovered() {
        ui.painter().rect_filled(rect, RADIUS, p().text.gamma_multiply(0.05));
    }
    let icon = if *open { DOWN } else { RIGHT };
    let at = pos2(rect.left() + 13.0, rect.center().y);
    ui.painter().text(at, Align2::CENTER_CENTER, icon, glyph(9.0), p().muted);
    let galley = line(ui, text, semibold(14.0), p().text, rect.width() - 32.0);
    put(ui.painter(), rect.left() + 27.0, rect.center().y, galley);
    focus(ui, &r, rect);
}

pub fn task(ui: &mut Ui, on: bool, outside: bool, text: &str) -> Response {
    let width = ui.available_width();
    let color = if on { p().strong } else { p().text };
    let room = width - 42.0 - if outside { 24.0 } else { 0.0 };
    let galley = ui.painter().layout(text.into(), regular(13.5), color, room);
    let (rect, r) = ui.allocate_exact_size(vec2(width, galley.size().y + 12.0), Sense::click());
    r.widget_info(|| WidgetInfo::selected(Role::Button, true, on, text));
    ui.painter().vline(rect.left() + 13.0, rect.y_range().expand(1.0), Stroke::new(1.0, p().line));
    let box_rect = rect.with_min_x(rect.left() + 22.0);
    if on {
        ui.painter().rect_filled(box_rect, RADIUS, p().pick);
        let mark = Rect::from_min_size(rect.left_top() + vec2(12.0, 5.0), vec2(3.0, rect.height() - 10.0));
        ui.painter().rect_filled(mark, 1, p().accent);
    } else if r.hovered() {
        ui.painter().rect_filled(box_rect, RADIUS, p().text.gamma_multiply(0.06));
    }
    put(ui.painter(), rect.left() + 32.0, rect.center().y, galley);
    if outside {
        let at = pos2(rect.right() - 13.0, rect.center().y);
        ui.painter().text(at, Align2::CENTER_CENTER, OUTSIDE, glyph(11.0), p().muted);
    }
    focus(ui, &r, box_rect);
    r
}

pub fn tabs(ui: &mut Ui, names: &[&str], active: usize) -> Option<usize> {
    let mut pick = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        for (i, name) in names.iter().enumerate() {
            let on = i == active;
            let font = if on { semibold(13.5) } else { regular(13.5) };
            let galley = line(ui, name, font, if on { p().text } else { p().muted }, 400.0);
            let (rect, r) = ui.allocate_exact_size(vec2(galley.size().x + 32.0, 34.0), Sense::click());
            r.widget_info(|| WidgetInfo::selected(Role::Tab, true, on, *name));
            let radius = CornerRadius { nw: 7, ne: 7, sw: 0, se: 0 };
            if on {
                ui.painter().rect_filled(rect, radius, p().card);
                ui.painter().rect_stroke(rect, radius, Stroke::new(1.0, p().line), StrokeKind::Inside);
                let top = Rect::from_min_size(rect.left_top() + vec2(8.0, 0.0), vec2(rect.width() - 16.0, 2.5));
                ui.painter().rect_filled(top, 1, p().accent);
            } else {
                ui.painter().rect_filled(rect, radius, if r.hovered() { p().raised } else { p().well });
            }
            put(ui.painter(), rect.left() + 16.0, rect.center().y, galley);
            focus(ui, &r, rect);
            if r.clicked() {
                pick = Some(i);
            }
        }
    });
    pick
}

pub fn drop_button(ui: &mut Ui, enabled: bool, width: f32, text: &str) -> Response {
    let (rect, r) = ui.allocate_exact_size(vec2(width, HEIGHT), if enabled { Sense::click() } else { Sense::hover() });
    r.widget_info(|| WidgetInfo::labeled(Role::ComboBox, enabled, text));
    drop_face(ui, rect, r.hovered() && enabled);
    let color = if enabled { p().text } else { p().muted };
    let galley = line(ui, text, regular(14.0), color, width - 40.0);
    put(ui.painter(), rect.left() + 11.0, rect.center().y, galley);
    focus(ui, &r, rect);
    r
}

fn drop_face(ui: &Ui, rect: Rect, hovered: bool) {
    ui.painter().rect_filled(rect, RADIUS, if hovered { p().raised } else { p().well });
    ui.painter().rect_stroke(rect, RADIUS, Stroke::new(1.0, p().hover), StrokeKind::Inside);
    let at = pos2(rect.right() - 15.0, rect.center().y);
    ui.painter().text(at, Align2::CENTER_CENTER, DOWN, glyph(10.0), p().muted);
}

pub fn item(ui: &mut Ui, on: bool, text: &str) -> bool {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), HEIGHT), Sense::click());
    r.widget_info(|| WidgetInfo::selected(Role::Button, true, on, text));
    if on || r.hovered() {
        ui.painter().rect_filled(rect, 4, if on { p().pick } else { p().raised });
    }
    let color = if on { p().strong } else { p().text };
    let galley = line(ui, text, regular(13.5), color, rect.width() - 18.0);
    let cut = galley.elided;
    put(ui.painter(), rect.left() + 9.0, rect.center().y, galley);
    focus(ui, &r, rect);
    let clicked = r.clicked();
    if cut {
        r.on_hover_text(text);
    }
    clicked
}

pub fn table_head(ui: &mut Ui, left: &str, right: &str) -> f32 {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius { nw: 5, ne: 5, sw: 0, se: 0 }, p().raised);
    let middle = rect.left() + rect.width() * 0.5;
    for (x, text) in [(rect.left() + 12.0, left), (middle + 11.0, right)] {
        let galley = line(ui, text, semibold(12.5), p().muted, rect.width() / 2.0 - 20.0);
        put(ui.painter(), x, rect.center().y, galley);
    }
    middle
}

pub struct Feature<'a> {
    pub middle: f32,
    pub name: &'a str,
    pub value: &'a str,
    pub own: bool,
    pub changed: bool,
    pub selected: bool,
}

pub fn feature(ui: &mut Ui, f: &Feature) -> (Response, Response) {
    let (rect, row) = ui.allocate_exact_size(vec2(ui.available_width(), 31.0), Sense::click());
    let cell = Rect::from_x_y_ranges(f.middle..=rect.right(), rect.y_range()).shrink2(vec2(0.0, 1.0));
    let value = ui.interact(cell, row.id.with("value"), Sense::click());
    value.widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, format!("{}: {}", f.name, f.value)));
    if !ui.is_rect_visible(rect) {
        return (row, value);
    }
    let hovered = row.hovered() || value.hovered();
    if f.selected {
        ui.painter().rect_filled(rect, 0, p().pick);
    } else if hovered {
        ui.painter().rect_filled(rect, 0, p().text.gamma_multiply(0.05));
    }
    ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, p().line));
    if f.selected || hovered {
        drop_face(ui, cell, value.hovered());
    }
    if f.changed {
        ui.painter().circle_filled(pos2(rect.left() + 5.5, rect.center().y), 2.5, p().accent);
    }
    let name = line(ui, f.name, regular(13.5), p().text, cell.left() - rect.left() - 22.0);
    let (name_cut, y) = (name.elided, rect.center().y);
    put(ui.painter(), rect.left() + 12.0, y, name);
    let (font, color) = match (f.own, f.changed) {
        (_, true) => (semibold(13.5), if f.selected { p().text } else { p().strong }),
        (true, _) => (semibold(13.5), p().text),
        _ => (regular(13.5), p().muted),
    };
    let text = line(ui, f.value, font, color, cell.width() - 40.0);
    let value_cut = text.elided;
    put(ui.painter(), cell.left() + 11.0, y, text);
    focus(ui, &value, cell);
    let row = if name_cut { row.on_hover_text(f.name) } else { row };
    let value = if value_cut { value.on_hover_text(f.value) } else { value };
    (row, value)
}

pub fn segmented(ui: &mut Ui, items: &[&str], active: usize) -> Option<usize> {
    let widths: Vec<f32> = items.iter().map(|s| line(ui, s, regular(13.0), p().text, 200.0).size().x + 18.0).collect();
    let (rect, _) = ui.allocate_exact_size(vec2(widths.iter().sum::<f32>() + 4.0, 26.0), Sense::hover());
    ui.painter().rect_filled(rect, RADIUS, p().well);
    let id = ui.next_auto_id();
    let mut x = rect.left() + 2.0;
    let mut pick = None;
    for (i, (s, w)) in items.iter().zip(widths).enumerate() {
        let part = Rect::from_min_size(pos2(x, rect.top() + 2.0), vec2(w, rect.height() - 4.0));
        x += w;
        let r = ui.interact(part, id.with(i), Sense::click());
        let on = i == active;
        r.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, *s));
        if on {
            ui.painter().rect_filled(part, 4, p().hover);
        }
        let color = if on || r.hovered() { p().text } else { p().muted };
        ui.painter().text(part.center(), Align2::CENTER_CENTER, s, regular(13.0), color);
        focus(ui, &r, part);
        if r.clicked() {
            pick = Some(i);
        }
    }
    pick
}

pub fn monitor(ui: &mut Ui, on: bool, enabled: bool, name: &str) -> bool {
    let (rect, r) = ui.allocate_exact_size(vec2(148.0, 96.0), if enabled { Sense::click() } else { Sense::hover() });
    r.widget_info(|| WidgetInfo::selected(Role::RadioButton, enabled, on, name));
    if on {
        ui.painter().rect_filled(rect, 7, p().pick);
        ui.painter().rect_stroke(rect, 7, Stroke::new(1.5, p().accent), StrokeKind::Inside);
    } else if r.hovered() && enabled {
        ui.painter().rect_filled(rect, 7, p().raised);
    }
    let screen = Rect::from_center_size(pos2(rect.center().x, rect.top() + 34.0), vec2(64.0, 38.0));
    stand(ui.painter(), screen);
    let mut m = Mesh::default();
    let (a, b) = (rgb(70, 150, 214), rgb(22, 72, 128));
    let (a, b) = if on { (a, b) } else { (a.gamma_multiply(0.6), b.gamma_multiply(0.6)) };
    m.colored_vertex(screen.left_top(), a);
    m.colored_vertex(screen.right_top(), a);
    m.colored_vertex(screen.left_bottom(), b);
    m.colored_vertex(screen.right_bottom(), b);
    m.add_triangle(0, 1, 2);
    m.add_triangle(1, 2, 3);
    ui.painter().add(Shape::mesh(m));
    let color = if on { p().strong } else { p().muted };
    let galley = line(ui, name, regular(12.5), color, rect.width() - 14.0);
    put(ui.painter(), rect.center().x - galley.size().x / 2.0, rect.bottom() - 15.0, galley);
    focus(ui, &r, rect);
    let clicked = r.clicked();
    r.on_hover_text(name);
    clicked
}

fn stand(painter: &Painter, screen: Rect) {
    let frame = if IS_LIGHT.load(Relaxed) { rgb(70, 77, 85) } else { rgb(92, 99, 108) };
    painter.rect_filled(screen.expand(3.0), 3, frame);
    let foot = pos2(screen.center().x, screen.bottom() + 9.0);
    painter.rect_filled(Rect::from_center_size(foot - vec2(0.0, 4.0), vec2(8.0, 6.0)), 0, frame);
    painter.rect_filled(Rect::from_center_size(foot, vec2(28.0, 3.0)), 1, frame);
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
        ui.painter().rect_filled(r.rect.expand(3.0), 0, p().card);
        let rail = Rect::from_center_size(r.rect.center(), vec2(r.rect.width() - inset * 2.0, 8.0));
        gradient(ui, rail, &track);
        ui.painter().rect_stroke(rail.expand2(vec2(4.0, 0.0)), 4, Stroke::new(1.0, p().line), StrokeKind::Outside);
        let at = |v: f32| egui::lerp(rail.x_range(), (v - min) / (max - min));
        ui.painter().circle_filled(pos2(at(neutral as f32), rail.bottom() + 6.0), 1.5, p().muted);
        let t = (*v as f32 - min) / (max - min);
        let knob = pos2(at(*v as f32), rail.center().y);
        let size = if r.hovered() || r.dragged() || r.has_focus() { 9.0 } else { 8.0 };
        ui.painter().circle_filled(knob, size + 2.0, p().card);
        ui.painter().circle_filled(knob, size, if r.has_focus() { p().accent } else { p().text });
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

pub fn curve(ui: &mut Ui, size: Vec2, ramp: &[u16; 256]) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, RADIUS, p().well);
    let inner = rect.shrink(8.0);
    for i in 1..4 {
        let t = i as f32 / 4.0;
        painter.vline(egui::lerp(inner.x_range(), t), inner.y_range(), Stroke::new(1.0, p().line));
        painter.hline(inner.x_range(), egui::lerp(inner.y_range(), t), Stroke::new(1.0, p().line));
    }
    painter.line_segment([inner.left_bottom(), inner.right_top()], Stroke::new(1.0, p().hover));
    let points: Vec<Pos2> = (0..256)
        .step_by(5)
        .map(|i| {
            let (x, y) = (i as f32 / 255.0, ramp[i] as f32 / 65535.0);
            pos2(egui::lerp(inner.x_range(), x), egui::lerp(inner.bottom()..=inner.top(), y))
        })
        .collect();
    painter.line(points, Stroke::new(2.0, p().accent));
}

pub fn patches(ui: &mut Ui, height: f32, colors: &[Color32]) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let w = rect.width() / colors.len() as f32;
    for (i, c) in colors.iter().enumerate() {
        let min = pos2(rect.left() + w * i as f32, rect.top());
        ui.painter().rect_filled(Rect::from_min_size(min, vec2(w + 0.5, height)), 0, *c);
    }
    ui.painter().rect_stroke(rect, 0, Stroke::new(1.0, p().line), StrokeKind::Outside);
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fit {
    Aspect,
    Full,
    Center,
    Integer,
}

fn picture(painter: &Painter, screen: Rect, fit: Fit, detail: bool) {
    let h = screen.height();
    let four_three = |k: f32| vec2(h * k * 4.0 / 3.0, h * k);
    let size = match fit {
        Fit::Full => screen.size(),
        Fit::Aspect => four_three(1.0),
        Fit::Center => four_three(0.42),
        Fit::Integer => four_three(0.84),
    };
    let image = Rect::from_center_size(screen.center(), size);
    painter.rect_filled(screen, 0, Color32::BLACK);
    painter.rect_filled(image, 0, rgb(84, 132, 34));
    if !detail {
        return;
    }
    let thin = Stroke::new(0.5, rgb(200, 236, 150).gamma_multiply(0.35));
    for i in 1..12 {
        let t = i as f32 / 12.0;
        painter.vline(egui::lerp(image.x_range(), t), image.y_range(), thin);
        painter.hline(image.x_range(), egui::lerp(image.y_range(), t), thin);
    }
    painter.add(EllipseShape {
        center: image.center(),
        radius: vec2(size.x * 0.75 / 2.0 * 0.7, size.y / 2.0 * 0.7),
        fill: rgb(224, 246, 190),
        stroke: Stroke::NONE,
        angle: 0.0,
    });
}

pub fn fit_choice(ui: &mut Ui, on: bool, fit: Fit, text: &str) -> Response {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
    r.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, text));
    if r.hovered() {
        ui.painter().rect_filled(rect, RADIUS, p().text.gamma_multiply(0.05));
    }
    let y = rect.center().y;
    let dot = pos2(rect.left() + 14.0, y);
    ui.painter().circle_stroke(dot, 7.5, Stroke::new(1.5, if on { p().accent } else { p().muted }));
    if on {
        ui.painter().circle_filled(dot, 4.0, p().accent);
    }
    let screen = Rect::from_center_size(pos2(rect.left() + 52.0, y), vec2(39.0, 22.0));
    ui.painter().rect_filled(screen.expand(1.5), 2, p().muted);
    picture(ui.painter(), screen, fit, false);
    let galley = line(ui, text, regular(14.0), p().text, rect.width() - 88.0);
    put(ui.painter(), rect.left() + 84.0, y, galley);
    focus(ui, &r, rect);
    r
}

pub fn fit_preview(ui: &mut Ui, aspect: f32, fit: Fit) {
    let w = ui.available_width() - 8.0;
    let (rect, _) = ui.allocate_exact_size(vec2(w + 8.0, w / aspect + 20.0), Sense::hover());
    let top = pos2(rect.center().x, rect.top() + 4.0 + w / aspect / 2.0);
    let screen = Rect::from_center_size(top, vec2(w, w / aspect));
    stand(ui.painter(), screen);
    picture(ui.painter(), screen, fit, true);
}
