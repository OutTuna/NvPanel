use eframe::egui::epaint::text::{FontTweak, VariationCoords};
use eframe::egui::epaint::{Mesh, Shadow};
use eframe::egui::style::ScrollStyle;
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
    pub chrome: Color32,
    pub bg: Color32,
    pub card: Color32,
    pub control: Color32,
    pub hover: Color32,
    pub edge: Color32,
    pub rim: Color32,
    pub line: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub glow: Color32,
    pub ink: Color32,
    pub wait: Color32,
    pub bad: Color32,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

static DARK: Palette = Palette {
    chrome: rgb(37, 37, 37),
    bg: rgb(53, 53, 53),
    card: rgb(57, 57, 57),
    control: rgb(76, 76, 76),
    hover: rgb(92, 92, 92),
    edge: rgb(99, 99, 99),
    rim: rgb(124, 124, 124),
    line: rgb(72, 72, 72),
    text: rgb(255, 255, 255),
    muted: rgb(208, 208, 208),
    accent: rgb(118, 185, 0),
    glow: rgb(156, 212, 54),
    ink: rgb(0, 0, 0),
    wait: rgb(74, 62, 30),
    bad: rgb(255, 153, 164),
};

static LIGHT: Palette = Palette {
    chrome: rgb(232, 232, 232),
    bg: rgb(250, 250, 250),
    card: rgb(255, 255, 255),
    control: rgb(255, 255, 255),
    hover: rgb(240, 240, 240),
    edge: rgb(206, 206, 206),
    rim: rgb(160, 160, 160),
    line: rgb(226, 226, 226),
    text: rgb(27, 27, 27),
    muted: rgb(84, 84, 84),
    accent: rgb(118, 185, 0),
    glow: rgb(62, 106, 0),
    ink: rgb(0, 0, 0),
    wait: rgb(255, 244, 206),
    bad: rgb(196, 43, 28),
};

static IS_LIGHT: AtomicBool = AtomicBool::new(false);

pub fn light() -> bool {
    IS_LIGHT.load(Relaxed)
}

pub fn p() -> &'static Palette {
    if light() { &LIGHT } else { &DARK }
}

pub fn sync(ctx: &egui::Context) -> bool {
    let now = ctx.theme() == Theme::Light;
    IS_LIGHT.swap(now, Relaxed) != now
}

pub fn wash(alpha: f32) -> Color32 {
    p().text.gamma_multiply(alpha)
}

pub const DISPLAY: &str = "\u{E7F4}";
pub const CUBE: &str = "\u{F158}";
pub const VIDEO: &str = "\u{E714}";
pub const BACK: &str = "\u{E72B}";
pub const FORWARD: &str = "\u{E72A}";
pub const UNDO: &str = "\u{E7A7}";
pub const CHECK: &str = "\u{E73E}";
pub const WARN: &str = "\u{E783}";
pub const INFO: &str = "\u{E946}";
pub const SEARCH: &str = "\u{E721}";
pub const SOUND: &str = "\u{E767}";
pub const LOCK: &str = "\u{E72E}";

const RADIUS: u8 = 4;
const HEIGHT: f32 = 32.0;

fn family(name: &str) -> FontFamily {
    FontFamily::Name(name.into())
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, family("semibold"))
}

pub fn title(size: f32) -> FontId {
    FontId::new(size, family("title"))
}

pub fn glyph(size: f32) -> FontId {
    FontId::new(size, family("icons"))
}

pub fn regular(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn style(ctx: &egui::Context) {
    ctx.set_theme(egui::ThemePreference::System);
    let mut fonts = FontDefinitions::default();
    let base = fonts.families.entry(FontFamily::Proportional).or_default().clone();
    let read = |f: &str| std::fs::read(format!(r"C:\Windows\Fonts\{f}")).ok();
    let variable = read("SegUIVar.ttf");
    for (name, weight, optical, files) in [
        ("regular", 400.0, 12.0, &["segoeui.ttf"][..]),
        ("semibold", 600.0, 12.0, &["seguisb.ttf", "segoeuib.ttf"]),
        ("title", 600.0, 28.0, &["seguisb.ttf", "segoeuib.ttf"]),
        ("icons", 0.0, 0.0, &["SegoeIcons.ttf", "segmdl2.ttf"]),
    ] {
        let mut list = base.clone();
        let data = match &variable {
            Some(v) if weight > 0.0 => {
                let coords = VariationCoords::new([(b"wght", weight), (b"opsz", optical)]);
                Some(FontData::from_owned(v.clone()).tweak(FontTweak { coords, ..Default::default() }))
            }
            _ => files.iter().find_map(|f| read(f)).map(FontData::from_owned),
        };
        if let Some(data) = data {
            fonts.font_data.insert(name.into(), data.into());
            list.insert(0, name.into());
        }
        let family = if name == "regular" { FontFamily::Proportional } else { family(name) };
        fonts.families.insert(family, list);
    }
    ctx.set_fonts(fonts);
    ctx.style_mut_of(Theme::Dark, |s| paint_style(s, &DARK, false));
    ctx.style_mut_of(Theme::Light, |s| paint_style(s, &LIGHT, true));
}

fn paint_style(s: &mut egui::Style, p: &Palette, light: bool) {
    s.text_styles.insert(TextStyle::Heading, title(20.0));
    s.text_styles.insert(TextStyle::Body, regular(14.0));
    s.text_styles.insert(TextStyle::Button, regular(14.0));
    s.text_styles.insert(TextStyle::Small, regular(13.0));
    s.interaction.selectable_labels = false;
    s.spacing.item_spacing = vec2(8.0, 8.0);
    s.spacing.button_padding = vec2(12.0, 5.0);
    s.spacing.interact_size.y = HEIGHT;
    s.spacing.menu_margin = Margin::same(4);
    s.spacing.scroll = ScrollStyle {
        bar_width: 6.0,
        foreground_color: true,
        dormant_handle_opacity: 0.45,
        active_handle_opacity: 0.45,
        interact_handle_opacity: 0.6,
        floating: true,
        bar_inner_margin: 6.0,
        bar_outer_margin: 0.0,
        floating_allocated_width: 16.0,
        floating_width: 3.0,
        dormant_background_opacity: 0.0,
        active_background_opacity: 0.0,
        interact_background_opacity: 0.0,
        ..ScrollStyle::thin()
    };
    let v = &mut s.visuals;
    v.panel_fill = p.bg;
    v.window_fill = p.card;
    v.window_stroke = Stroke::new(1.0, p.edge);
    v.window_corner_radius = CornerRadius::same(8);
    v.menu_corner_radius = CornerRadius::same(8);
    let shade = Color32::from_black_alpha(if light { 36 } else { 90 });
    v.popup_shadow = Shadow { offset: [0, 8], blur: 16, spread: 0, color: shade };
    v.window_shadow = Shadow { offset: [0, 8], blur: 28, spread: 0, color: shade };
    v.extreme_bg_color = p.card;
    v.weak_text_color = Some(p.muted);
    v.selection.bg_fill = p.edge.gamma_multiply(0.6);
    v.selection.stroke = Stroke::new(1.0, p.text);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.line);
    v.widgets.noninteractive.fg_stroke.color = p.text;
    v.widgets.noninteractive.corner_radius = CornerRadius::same(RADIUS);
    for (w, fill) in [
        (&mut v.widgets.inactive, p.card),
        (&mut v.widgets.hovered, p.hover),
        (&mut v.widgets.active, p.hover),
        (&mut v.widgets.open, p.hover),
    ] {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.bg_stroke = Stroke::new(1.0, p.edge);
        w.fg_stroke = Stroke::new(1.0, p.text);
        w.expansion = 0.0;
        w.corner_radius = CornerRadius::same(RADIUS);
    }
}

fn focus(ui: &Ui, r: &Response, rect: Rect) {
    if r.has_focus() && ui.input(|i| i.focused) && !r.is_pointer_button_down_on() {
        ui.painter().rect_stroke(rect, RADIUS, Stroke::new(2.0, p().text), StrokeKind::Inside);
    }
}

fn soft(ui: &Ui, r: &Response, on: bool) -> f32 {
    ui.ctx().animate_bool_with_time(r.id.with("soft"), on, 0.07)
}

fn line(ui: &Ui, text: &str, font: FontId, color: Color32, width: f32) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(text.into(), font, color);
    job.wrap = TextWrapping::truncate_at_width(width);
    ui.painter().layout_job(job)
}

fn put(painter: &Painter, x: f32, y: f32, galley: Arc<Galley>) {
    painter.galley(pos2(x, (y - galley.size().y / 2.0).round()), galley, p().text);
}

fn icon(ui: &Ui, at: Pos2, code: &str, size: f32, color: Color32) {
    ui.painter().text(at, Align2::CENTER_CENTER, code, glyph(size), color);
}

fn arrow(ui: &Ui, at: Pos2, down: bool, color: Color32) {
    icon(ui, at, if down { "\u{E70D}" } else { "\u{E76C}" }, 10.0, color);
}

fn press(ui: &Ui, r: &Response) -> f32 {
    let id = r.id.with("press");
    let now = ui.input(|i| i.time);
    if r.is_pointer_button_down_on() {
        ui.data_mut(|d| d.insert_temp(id, now));
        return 1.0;
    }
    let Some(then) = ui.data(|d| d.get_temp::<f64>(id)) else { return 0.0 };
    let left = 1.0 - ((now - then) / 0.3) as f32;
    if left > 0.0 {
        ui.ctx().request_repaint();
    }
    left.max(0.0)
}

fn tint(k: f32) -> Color32 {
    p().accent.gamma_multiply(k * if light() { 0.2 } else { 0.36 })
}

fn pick(ui: &Ui, r: &Response, rect: Rect, on: bool, force: f32) {
    let hot = soft(ui, r, r.hovered());
    let full = ui.ctx().animate_bool_with_time(r.id.with("pick"), on, 0.12);
    ui.painter().rect_filled(rect, RADIUS, wash(0.08 * hot * (1.0 - full)));
    ui.painter().rect_filled(rect, RADIUS, tint((full * force).max(press(ui, r))));
    if full > 0.0 {
        let tall = (rect.height() - 14.0).max(14.0) * full * (1.0 - 0.35 * press(ui, r));
        let mark = Rect::from_center_size(pos2(rect.left() + 2.0, rect.center().y), vec2(4.0, tall));
        ui.painter().rect_filled(mark, 2, p().accent);
    }
}

fn underline(ui: &Ui, rect: Rect) {
    let mark = Rect::from_min_max(pos2(rect.left() + 1.0, rect.bottom() - 2.0), rect.max - vec2(1.0, 0.0));
    ui.painter().rect_filled(mark, CornerRadius { sw: 3, se: 3, nw: 0, ne: 0 }, p().accent);
}

fn face(ui: &Ui, rect: Rect, hot: f32, down: bool) {
    let fill = p().control.lerp_to_gamma(p().hover, hot);
    ui.painter().rect_filled(rect, RADIUS, if down { p().bg.lerp_to_gamma(fill, 0.4) } else { fill });
    ui.painter().rect_stroke(rect, RADIUS, Stroke::new(1.0, p().edge), StrokeKind::Inside);
    let y = if light() { rect.bottom() - 0.5 } else { rect.top() + 0.5 };
    if !down {
        ui.painter().hline(rect.x_range().shrink(3.0), y, Stroke::new(1.0, p().rim));
    }
}

pub fn note(ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).font(regular(13.0)).color(p().muted)).wrap());
}

pub fn step(ui: &mut Ui, text: &str) {
    let cut = text.find(". ").filter(|n| text[..*n].bytes().all(|c| c.is_ascii_digit())).map_or(0, |n| n + 1);
    let mut job = LayoutJob::default();
    for (part, color) in [(&text[..cut], p().glow), (&text[cut..], p().text)] {
        job.append(part, 0.0, egui::TextFormat::simple(semibold(14.0), color));
    }
    ui.add(egui::Label::new(job).wrap());
}

pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .inner_margin(Margin { left: 0, right: 0, top: 0, bottom: 14 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

pub fn fact(ui: &mut Ui, icon: &str, color: Color32, title: &str, text: &str) {
    let frame = Frame::new().fill(wash(0.055)).corner_radius(RADIUS).inner_margin(Margin { left: 14, right: 16, top: 11, bottom: 12 });
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(28.0, 36.0), Sense::hover());
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, icon, glyph(22.0), color);
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                step(ui, title);
                note(ui, text);
            });
        });
    });
}

fn button(ui: &mut Ui, text: &str, main: bool, width: f32) -> Response {
    let on = ui.is_enabled();
    let galley = line(ui, text, regular(14.0), if main { p().ink } else { p().text }, 460.0);
    let size = vec2((galley.size().x + 24.0).max(width), HEIGHT);
    let (rect, r) = ui.allocate_exact_size(size, Sense::click());
    r.widget_info(|| WidgetInfo::labeled(Role::Button, on, text));
    let hot = soft(ui, &r, r.hovered());
    let down = r.is_pointer_button_down_on();
    if main {
        let fill = p().accent.lerp_to_gamma(p().bg, if down { 0.2 } else { 0.1 * hot });
        ui.painter().rect_filled(rect, RADIUS, fill);
        let rim = Stroke::new(1.0, Color32::from_black_alpha(60));
        ui.painter().hline(rect.x_range().shrink(3.0), rect.bottom() - 0.5, rim);
    } else {
        face(ui, rect, hot, down);
        ui.painter().rect_filled(rect, RADIUS, tint(press(ui, &r)));
    }
    put(ui.painter(), rect.center().x - galley.size().x / 2.0, rect.center().y, galley);
    focus(ui, &r, rect);
    r
}

pub fn primary(ui: &mut Ui, text: &str) -> Response {
    button(ui, text, true, 116.0)
}

pub fn plain(ui: &mut Ui, text: &str) -> Response {
    button(ui, text, false, 88.0)
}

pub fn wide(ui: &mut Ui, text: &str, width: f32) -> Response {
    button(ui, text, false, width)
}

pub fn icon_button(ui: &mut Ui, enabled: bool, code: &str, hint: &str) -> Response {
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(HEIGHT), if enabled { Sense::click() } else { Sense::hover() });
    r.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, hint));
    ui.painter().rect_filled(rect, RADIUS, wash(0.12 * soft(ui, &r, r.hovered() && enabled)));
    let color = if !enabled { p().muted.gamma_multiply(0.35) } else { p().text };
    icon(ui, rect.center(), code, 14.0, color);
    focus(ui, &r, rect);
    r.on_hover_text(hint)
}

pub fn ghost(ui: &mut Ui, enabled: bool, code: &str, text: &str) -> Response {
    let color = if enabled { p().text } else { p().muted.gamma_multiply(0.5) };
    let galley = line(ui, text, regular(14.0), color, 400.0);
    let size = vec2(galley.size().x + 44.0, HEIGHT);
    let (rect, r) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    r.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, text));
    ui.painter().rect_filled(rect, RADIUS, wash(0.06 * soft(ui, &r, r.hovered() && enabled)));
    icon(ui, pos2(rect.left() + 18.0, rect.center().y), code, 15.0, color);
    put(ui.painter(), rect.left() + 34.0, rect.center().y, galley);
    focus(ui, &r, rect);
    r
}

pub fn link(ui: &mut Ui, text: &str) -> Response {
    let galley = line(ui, text, regular(14.0), p().glow, 500.0);
    let (rect, r) = ui.allocate_exact_size(vec2(galley.size().x + 22.0, HEIGHT), Sense::click());
    r.widget_info(|| WidgetInfo::labeled(Role::Link, true, text));
    ui.painter().rect_filled(rect, RADIUS, wash(0.06 * soft(ui, &r, r.hovered())));
    put(ui.painter(), rect.left() + 11.0, rect.center().y, galley);
    focus(ui, &r, rect);
    r
}

pub fn group(ui: &mut Ui, code: &str, text: &str, open: &mut bool) {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
    r.widget_info(|| WidgetInfo::selected(Role::Button, true, *open, text));
    if r.clicked() {
        *open = !*open;
    }
    let y = rect.center().y;
    ui.painter().rect_filled(rect, RADIUS, wash(0.08 * soft(ui, &r, r.hovered())));
    ui.painter().rect_filled(rect, RADIUS, tint(press(ui, &r)));
    icon(ui, pos2(rect.left() + 20.0, y), code, 16.0, p().glow);
    arrow(ui, pos2(rect.right() - 16.0, y), *open, p().muted);
    let galley = line(ui, text, semibold(14.0), p().text, rect.width() - 72.0);
    put(ui.painter(), rect.left() + 40.0, y, galley);
    focus(ui, &r, rect);
}

pub fn task(ui: &mut Ui, on: bool, text: &str) -> Response {
    let width = ui.available_width();
    let font = if on { semibold(14.0) } else { regular(14.0) };
    let galley = ui.painter().layout(text.into(), font, p().text, width - 50.0);
    let (rect, r) = ui.allocate_exact_size(vec2(width, galley.size().y + 13.0), Sense::click());
    r.widget_info(|| WidgetInfo::selected(Role::Button, true, on, text));
    pick(ui, &r, rect, on, 1.0);
    put(ui.painter(), rect.left() + 40.0, rect.center().y, galley);
    focus(ui, &r, rect);
    r
}

pub fn sheets(ui: &mut Ui, names: &[&str], active: usize) -> Option<usize> {
    let mut pick = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (i, name) in names.iter().enumerate() {
            let on = i == active;
            let galley = line(ui, name, if on { semibold(14.0) } else { regular(14.0) }, if on { p().text } else { p().muted }, 400.0);
            let (rect, r) = ui.allocate_exact_size(vec2(galley.size().x + 40.0, 36.0), Sense::click());
            r.widget_info(|| WidgetInfo::selected(Role::Tab, true, on, *name));
            if on {
                let top = CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 };
                ui.painter().rect_filled(rect, top, p().bg);
                for (x, way) in [(rect.left(), -1.0), (rect.right(), 1.0)] {
                    let mut foot = vec![pos2(x, rect.bottom()), pos2(x, rect.bottom() - 6.0)];
                    foot.extend((1..=8).map(|k| {
                        let (s, c) = (k as f32 / 8.0 * std::f32::consts::FRAC_PI_2).sin_cos();
                        pos2(x + way * 6.0 * (1.0 - c), rect.bottom() - 6.0 + 6.0 * s)
                    }));
                    let mut m = Mesh::default();
                    foot.iter().for_each(|q| m.colored_vertex(*q, p().bg));
                    (1..foot.len() as u32 - 1).for_each(|k| m.add_triangle(0, k, k + 1));
                    ui.painter().add(Shape::mesh(m));
                }
            } else {
                let back = rect.shrink2(vec2(2.0, 4.0));
                ui.painter().rect_filled(back, RADIUS, wash(0.05 * soft(ui, &r, r.hovered())));
            }
            if on {
                let mark = Rect::from_center_size(pos2(rect.center().x, rect.bottom() - 4.5), vec2(galley.size().x, 3.0));
                ui.painter().rect_filled(mark, 1, p().accent);
            } else {
                ui.painter().rect_filled(rect.shrink2(vec2(2.0, 4.0)), RADIUS, tint(press(ui, &r)));
            }
            put(ui.painter(), rect.left() + 20.0, rect.center().y, galley);
            focus(ui, &r, rect.shrink(4.0));
            if r.clicked() {
                pick = Some(i);
            }
        }
    });
    pick
}

pub fn tabs(ui: &mut Ui, names: &[&str], active: usize) -> Option<usize> {
    let mut pick = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (i, name) in names.iter().enumerate() {
            let on = i == active;
            let galley = line(ui, name, regular(14.0), if on { p().text } else { p().muted }, 400.0);
            let (rect, r) = ui.allocate_exact_size(vec2(galley.size().x + 24.0, 38.0), Sense::click());
            r.widget_info(|| WidgetInfo::selected(Role::Tab, true, on, *name));
            ui.painter().rect_filled(rect.shrink2(vec2(2.0, 4.0)), RADIUS, wash(0.05 * soft(ui, &r, r.hovered())));
            if on {
                let mark = Rect::from_center_size(pos2(rect.center().x, rect.bottom() - 3.5), vec2(16.0, 3.0));
                ui.painter().rect_filled(mark, 1, p().accent);
            }
            put(ui.painter(), rect.left() + 12.0, rect.center().y - 1.0, galley);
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
    if egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&r)) {
        underline(ui, rect);
    }
    let color = if enabled { p().text } else { p().muted.gamma_multiply(0.7) };
    let galley = line(ui, text, regular(14.0), color, width - 44.0);
    put(ui.painter(), rect.left() + 10.0, rect.center().y, galley);
    arrow(ui, pos2(rect.right() - 16.0, rect.center().y), true, if enabled { p().text } else { p().muted.gamma_multiply(0.5) });
    focus(ui, &r, rect);
    r
}

fn drop_face(ui: &Ui, rect: Rect, hovered: bool) {
    face(ui, rect, if hovered { 1.0 } else { 0.0 }, false);
}

pub fn choose<T: Copy + PartialEq>(ui: &mut Ui, width: f32, now: T, items: &[(T, String)]) -> Option<T> {
    let mut pick = None;
    let text = items.iter().find(|x| x.0 == now).map_or("", |x| &x.1);
    let drop = drop_button(ui, items.len() > 1, width, text);
    egui::Popup::menu(&drop).width(width).show(|ui| {
        ui.set_width(width - 8.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().max_height(330.0).show(ui, |ui| {
            for (v, name) in items {
                if item(ui, *v == now, name) {
                    pick = Some(*v);
                    ui.close();
                }
            }
        });
    });
    pick.filter(|v| *v != now)
}

pub fn item(ui: &mut Ui, on: bool, text: &str) -> bool {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), HEIGHT), Sense::click());
    r.widget_info(|| WidgetInfo::selected(Role::Button, true, on, text));
    pick(ui, &r, rect.shrink2(vec2(0.0, 1.0)), on, 1.0);
    let galley = line(ui, text, if on { semibold(14.0) } else { regular(14.0) }, p().text, rect.width() - 24.0);
    let cut = galley.elided;
    put(ui.painter(), rect.left() + 14.0, rect.center().y, galley);
    focus(ui, &r, rect);
    let clicked = r.clicked();
    if cut {
        r.on_hover_text(text);
    }
    clicked
}

pub fn check(ui: &mut Ui, on: &mut bool, text: &str) -> Response {
    let galley = ui.painter().layout(text.into(), regular(14.0), p().text, ui.available_width() - 30.0);
    let size = vec2(galley.size().x + 30.0, galley.size().y.max(20.0) + 6.0);
    let (rect, mut r) = ui.allocate_exact_size(size, Sense::click());
    if r.clicked() {
        *on = !*on;
        r.mark_changed();
    }
    r.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, *on, text));
    let square = Rect::from_center_size(pos2(rect.left() + 10.0, rect.center().y.round()), Vec2::splat(20.0));
    if *on {
        ui.painter().rect_filled(square, RADIUS, p().accent);
        icon(ui, square.center(), CHECK, 12.0, p().ink);
    } else {
        ui.painter().rect_filled(square, RADIUS, wash(if r.hovered() { 0.06 } else { 0.0 }));
        ui.painter().rect_stroke(square, RADIUS, Stroke::new(1.0, wash(0.52)), StrokeKind::Inside);
    }
    put(ui.painter(), rect.left() + 28.0, rect.center().y, galley);
    focus(ui, &r, rect.expand2(vec2(2.0, 0.0)));
    r
}

pub fn dot(ui: &Ui, at: Pos2, on: bool, hovered: bool) {
    let at = at.round();
    if on {
        ui.painter().circle_filled(at, 10.0, p().accent);
        ui.painter().circle_filled(at, if hovered { 6.0 } else { 5.0 }, p().ink);
    } else {
        ui.painter().circle_filled(at, 9.5, wash(if hovered { 0.06 } else { 0.0 }));
        ui.painter().circle_stroke(at, 9.5, Stroke::new(1.0, wash(0.52)));
    }
}

pub fn radio(ui: &mut Ui, on: bool, text: &str) -> Response {
    let galley = ui.painter().layout(text.into(), regular(14.0), p().text, ui.available_width() - 30.0);
    let size = vec2(galley.size().x + 30.0, galley.size().y + 13.0);
    let (rect, r) = ui.allocate_exact_size(size, Sense::click());
    r.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, text));
    dot(ui, pos2(rect.left() + 10.0, rect.center().y), on, r.hovered());
    put(ui.painter(), rect.left() + 28.0, rect.center().y, galley);
    focus(ui, &r, rect.expand2(vec2(2.0, 0.0)));
    r
}

pub fn table<R>(ui: &mut Ui, left: &str, right: &str, add: impl FnOnce(&mut Ui, f32) -> R) -> R {
    ui.spacing_mut().item_spacing.y = 0.0;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
    let middle = (rect.left() + rect.width() * 0.5).round();
    for (x, text) in [(rect.left(), left), (middle + 12.0, right)] {
        let galley = line(ui, text, regular(13.0), p().muted, rect.width() / 2.0 - 20.0);
        put(ui.painter(), x, rect.center().y, galley);
    }
    ui.painter().vline(middle + 0.5, rect.y_range().shrink(7.0), Stroke::new(1.0, p().rim));
    ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, p().line));
    add(ui, middle)
}

pub struct Feature<'a> {
    pub middle: f32,
    pub name: &'a str,
    pub value: &'a str,
    pub was: Option<&'a str>,
    pub own: bool,
    pub changed: bool,
    pub selected: bool,
    pub enabled: bool,
}

pub fn feature(ui: &mut Ui, f: &Feature) -> (Response, Response) {
    let (rect, row) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    let cell = Rect::from_x_y_ranges(f.middle..=rect.right() - 12.0, rect.y_range()).shrink2(vec2(0.0, 2.0));
    let sense = if f.enabled { Sense::click() } else { Sense::hover() };
    let value = ui.interact(cell, row.id.with("value"), sense);
    value.widget_info(|| WidgetInfo::labeled(Role::ComboBox, f.enabled, format!("{}: {}", f.name, f.value)));
    if !ui.is_rect_visible(rect) {
        return (row, value);
    }
    let hovered = row.hovered() || value.hovered();
    let back = Rect::from_min_max(rect.min - vec2(12.0, 0.0), rect.max - vec2(8.0, 0.0));
    pick(ui, &row, back, f.selected, 0.55);
    if f.changed {
        ui.painter().rect_filled(cell, RADIUS, p().wait);
    } else if f.enabled {
        ui.painter().rect_filled(cell, RADIUS, wash(0.055));
        if hovered || f.selected {
            drop_face(ui, cell, value.hovered());
        }
        ui.painter().rect_filled(cell, RADIUS, tint(press(ui, &value)));
    }
    if f.selected && f.enabled {
        underline(ui, cell);
    }
    let y = rect.center().y;
    let faint = if f.enabled { 1.0 } else { 0.5 };
    let name = line(ui, f.name, regular(14.0), p().text.gamma_multiply(faint), cell.left() - rect.left() - 16.0);
    let name_cut = name.elided;
    put(ui.painter(), rect.left(), y, name);
    let (font, color) = if f.own { (semibold(14.0), if f.changed { p().text } else { p().glow }) } else { (regular(14.0), p().muted.gamma_multiply(faint)) };
    let text = line(ui, f.value, font, color, cell.width() - 48.0);
    let value_cut = text.elided;
    let end = cell.left() + 12.0 + text.size().x;
    put(ui.painter(), cell.left() + 12.0, y, text);
    if let Some(was) = f.was.filter(|_| f.changed) {
        let old = line(ui, was, regular(13.0), p().muted, (cell.right() - end - 56.0).max(0.0));
        if !old.elided {
            put(ui.painter(), cell.right() - 34.0 - old.size().x, y, old);
        }
    }
    if f.enabled {
        let shade = if hovered || f.selected || f.changed { p().text } else { p().muted };
        arrow(ui, pos2(cell.right() - 16.0, y), true, shade);
    }
    focus(ui, &value, cell);
    let row = if name_cut { row.on_hover_text(f.name) } else { row };
    let value = if value_cut { value.on_hover_text(f.value) } else { value };
    (row, value)
}

pub fn segmented(ui: &mut Ui, items: &[&str], active: usize) -> Option<usize> {
    let widths: Vec<f32> = items.iter().map(|s| line(ui, s, regular(14.0), p().text, 200.0).size().x.round() + 22.0).collect();
    let (rect, _) = ui.allocate_exact_size(vec2(widths.iter().sum::<f32>(), 30.0), Sense::hover());
    let id = ui.next_auto_id();
    ui.painter().rect_filled(rect, RADIUS, wash(0.055));
    let mut x = rect.left();
    let mut pick = None;
    for (i, (s, w)) in items.iter().zip(widths).enumerate() {
        let part = Rect::from_min_size(pos2(x, rect.top()), vec2(w, rect.height()));
        x += w;
        let r = ui.interact(part, id.with(i), Sense::click());
        let on = i == active;
        r.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, *s));
        if on {
            face(ui, part, 0.0, false);
            underline(ui, part);
        } else {
            ui.painter().rect_filled(part, RADIUS, wash(0.05 * soft(ui, &r, r.hovered())));
            ui.painter().rect_filled(part, RADIUS, tint(press(ui, &r)));
        }
        let color = if on { p().text } else { p().muted };
        ui.painter().text(part.center(), Align2::CENTER_CENTER, s, regular(14.0), color);
        focus(ui, &r, part);
        if r.clicked() {
            pick = Some(i);
        }
    }
    pick
}

const BARS: [Color32; 6] = [
    rgb(204, 196, 20),
    rgb(28, 186, 196),
    rgb(40, 172, 44),
    rgb(188, 48, 172),
    rgb(196, 36, 32),
    rgb(34, 48, 190),
];

pub struct Chart {
    pub shape: f32,
    pub turn: u32,
}

pub fn chart(painter: &Painter, rect: Rect, c: &Chart) {
    let painter = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    let side = c.turn % 2 == 1;
    let room = if side { vec2(rect.height(), rect.width()) } else { rect.size() };
    let (w, h) = if c.shape > 1.0 { (9.0 * c.shape, 9.0) } else { (9.0, 9.0 / c.shape) };
    let unit = vec2(room.x / w, room.y / h);
    let at = |x: f32, y: f32| {
        let v = vec2(x * unit.x, y * unit.y);
        rect.center()
            + match c.turn {
                1 => vec2(v.y, -v.x),
                2 => -v,
                3 => vec2(-v.y, v.x),
                _ => v,
            }
    };
    let (gray, white, black) = (rgb(96, 102, 110), rgb(238, 238, 238), rgb(14, 14, 14));
    painter.rect_filled(rect, 0, gray);
    let (hw, hh) = (w / 2.0, h / 2.0);
    let thin = Stroke::new(if unit.y > 22.0 { 1.5 } else { 1.0 }, white.gamma_multiply(0.4));
    let (cols, rows) = (w.round() as i32, h.round() as i32);
    for i in 1..cols {
        let x = i as f32 - cols as f32 / 2.0;
        painter.line_segment([at(x, -hh), at(x, hh)], thin);
    }
    for i in 0..=rows {
        let y = i as f32 - rows as f32 / 2.0;
        painter.line_segment([at(-hw, y), at(hw, y)], thin);
    }
    const R: f32 = 3.72;
    const N: usize = 96;
    let mut m = Mesh::default();
    let half = |x: f32| (R * R - x * x).max(0.0).sqrt();
    let mut band = |i: usize, y0: f32, y1: f32, k: Color32| {
        let (x0, x1) = (-R + 2.0 * R * i as f32 / N as f32, -R + 2.0 * R * (i + 1) as f32 / N as f32);
        let (h0, h1) = (half(x0), half(x1));
        let n = m.vertices.len() as u32;
        for (x, y) in [(x0, y0.clamp(-h0, h0)), (x1, y0.clamp(-h1, h1)), (x0, y1.clamp(-h0, h0)), (x1, y1.clamp(-h1, h1))] {
            m.colored_vertex(at(x, y), k);
        }
        m.add_triangle(n, n + 1, n + 2);
        m.add_triangle(n + 1, n + 2, n + 3);
    };
    let level = |i: usize| Color32::from_gray((i * 255 / 5) as u8);
    for i in 0..N {
        band(i, -R, -2.0, white);
        band(i, -2.0, 0.0, BARS[i * 6 / N]);
        band(i, 0.0, 1.0, black);
        band(i, 1.0, 2.2, level(i * 6 / N));
        let fine = [12, 6, 4, 3, 2, 1][i * 6 / N];
        band(i, 2.2, R, if (i / fine) % 2 == 0 { black } else { white });
    }
    painter.add(Shape::mesh(m));
    let up = [at(-0.62, -2.4), at(0.62, -2.4), at(0.0, -3.3)];
    painter.add(Shape::convex_polygon(up.to_vec(), black, Stroke::NONE));
    painter.line_segment([at(-R, 0.5), at(R, 0.5)], thin);
    painter.line_segment([at(0.0, 0.0), at(0.0, 1.0)], thin);
    let round = (0..=72).map(|i| {
        let (s, c) = (i as f32 / 72.0 * std::f32::consts::TAU).sin_cos();
        at(R * c, R * s)
    });
    painter.line(round.collect(), Stroke::new(if unit.y > 22.0 { 2.5 } else { 1.5 }, white));
}

fn screen(painter: &Painter, center: Pos2, room: Vec2, aspect: f32) -> Rect {
    let size = if room.x / room.y > aspect { vec2(room.y * aspect, room.y) } else { vec2(room.x, room.x / aspect) };
    let rect = Rect::from_center_size(center, size.round());
    let rect = Rect::from_min_size(rect.min.round(), rect.size());
    frame(painter, rect);
    rect
}

pub fn turned(ui: &mut Ui, size: Vec2, aspect: f32, turn: u32) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let body = if turn % 2 == 1 { 1.0 / aspect } else { aspect };
    let at = rect.center() - vec2(0.0, 6.0);
    let rect = screen(ui.painter(), at, rect.size() - vec2(8.0, 24.0), body);
    chart(ui.painter(), rect, &Chart { shape: aspect, turn });
}

fn frame(painter: &Painter, screen: Rect) {
    let (body, rim) = (rgb(22, 22, 23), if light() { rgb(90, 90, 92) } else { rgb(96, 96, 98) });
    let (neck, foot) = if light() { (rgb(168, 168, 171), rgb(190, 190, 193)) } else { (rgb(92, 92, 94), rgb(120, 120, 123)) };
    let (c, low) = (screen.center().x.round(), screen.bottom() + 3.0);
    painter.rect_filled(Rect::from_min_max(pos2(c - 6.0, low), pos2(c + 6.0, low + 9.0)), 0, neck);
    painter.rect_filled(Rect::from_min_max(pos2(c - 20.0, low + 8.0), pos2(c + 20.0, low + 10.0)), 1, foot);
    painter.rect_filled(screen.expand(3.0), 4, body);
    painter.rect_stroke(screen.expand(3.0), 4, Stroke::new(1.0, rim), StrokeKind::Inside);
}

fn wallpaper(ctx: &egui::Context) -> Option<(egui::TextureId, Vec2)> {
    type Paper = Option<egui::TextureHandle>;
    let id = egui::Id::unique("wallpaper");
    let kept = ctx.data(|d| d.get_temp::<Paper>(id));
    let paper = kept.unwrap_or_else(|| {
        let desktop = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).open_subkey(r"Control Panel\Desktop");
        let named = desktop.and_then(|k| k.get_value::<String, _>("WallPaper")).ok();
        let spare = std::env::var("APPDATA").ok().map(|d| format!(r"{d}\Microsoft\Windows\Themes\TranscodedWallpaper"));
        let read = |f: String| image::load_from_memory(&std::fs::read(f).ok()?).ok();
        let paper = spare.and_then(read).or_else(|| named.and_then(read)).map(|i| {
            let small = i.thumbnail(1024, 1024).to_rgb8();
            let size = [small.width() as usize, small.height() as usize];
            let options = egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR };
            ctx.load_texture("wallpaper", egui::ColorImage::from_rgb(size, small.as_raw()), options)
        });
        ctx.data_mut(|d| d.insert_temp(id, paper.clone()));
        paper
    });
    paper.map(|p| (p.id(), p.resolution_vec2()))
}

pub fn desktop(painter: &Painter, rect: Rect) {
    let Some((id, size)) = wallpaper(painter.ctx()) else {
        painter.rect_filled(rect, 1, p().accent.lerp_to_gamma(Color32::BLACK, 0.35));
        return;
    };
    let part = rect.size() / (rect.size() / size).max_elem() / size;
    let uv = Rect::from_center_size(pos2(0.5, 0.5), part);
    painter.add(egui::epaint::RectShape::filled(rect, 1, Color32::WHITE).with_texture(id, uv));
}

pub fn monitor(ui: &mut Ui, on: bool, enabled: bool, name: &str, about: &str, size: (u32, u32)) -> bool {
    const ROOM: f32 = 92.0;
    let aspect = size.0 as f32 / size.1.max(1) as f32;
    let tall = (size.0.min(size.1) as f32 / 1440.0 * 90.0).clamp(66.0, ROOM);
    let shape = if aspect > 1.0 { vec2(tall * aspect, tall) } else { vec2(ROOM * aspect, ROOM) }.round();
    let (a, b) = (line(ui, name, regular(14.0), p().text, 220.0), line(ui, about, regular(12.5), p().muted, 220.0));
    let width = shape.x.max(a.size().x).max(b.size().x).round() + 32.0;
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, r) = ui.allocate_exact_size(vec2(width, ROOM + 80.0), sense);
    r.widget_info(|| WidgetInfo::selected(Role::RadioButton, enabled, on, name));
    let hot = soft(ui, &r, r.hovered() && enabled);
    let down = press(ui, &r);
    ui.painter().rect_filled(rect, 6, wash(if on { 0.0 } else { 0.04 + 0.05 * hot }));
    ui.painter().rect_filled(rect, 6, tint(if on { 0.8 } else { down }));
    if on {
        ui.painter().rect_stroke(rect, 6, Stroke::new(2.0, p().accent), StrokeKind::Inside);
    }
    let floor = rect.top() + ROOM + 16.0;
    let screen = Rect::from_min_size(pos2((rect.center().x - shape.x / 2.0).round(), floor - shape.y), shape);
    frame(ui.painter(), screen);
    desktop(ui.painter(), screen);
    put(ui.painter(), rect.center().x - a.size().x / 2.0, floor + 31.0, a);
    put(ui.painter(), rect.center().x - b.size().x / 2.0, floor + 50.0, b);
    focus(ui, &r, rect);
    let clicked = r.clicked();
    r.on_hover_text(name);
    clicked
}

pub fn slider(
    ui: &mut Ui,
    width: f32,
    v: &mut i32,
    range: RangeInclusive<i32>,
    label: &str,
    track: Option<&dyn Fn(f32) -> Color32>,
) -> bool {
    let (min, max) = (*range.start() as f32, *range.end() as f32);
    let on = ui.is_enabled();
    let sense = if on { Sense::click_and_drag() } else { Sense::hover() };
    let (rect, r) = ui.allocate_exact_size(vec2(width, HEIGHT), sense);
    let rail = Rect::from_center_size(rect.center(), vec2(rect.width() - 22.0, 4.0));
    let before = *v;
    if let Some(at) = r.interact_pointer_pos().filter(|_| r.is_pointer_button_down_on() || r.clicked()) {
        let part = ((at.x - rail.left()) / rail.width()).clamp(0.0, 1.0);
        *v = egui::lerp(min..=max, part).round() as i32;
        r.request_focus();
    }
    if r.has_focus() {
        let filter = egui::EventFilter { horizontal_arrows: true, ..Default::default() };
        ui.memory_mut(|m| m.set_focus_lock_filter(r.id, filter));
        let presses = |key| ui.input(|i| i.num_presses(key)) as i32;
        let steps = presses(egui::Key::ArrowRight) - presses(egui::Key::ArrowLeft);
        *v = (*v + steps).clamp(*range.start(), *range.end());
    }
    r.widget_info(|| WidgetInfo::slider(on, *v as f64, label));
    let faint = |c: Color32| if on { c } else { c.gamma_multiply(0.45) };
    let at = |v: f32| egui::lerp(rail.x_range(), (v - min) / (max - min));
    let knob = pos2(at(*v as f32).round(), rail.center().y);
    match track {
        Some(track) => gradient(ui, rail, &|x| faint(track(x))),
        None => {
            ui.painter().rect_filled(rail.expand2(vec2(2.0, 0.0)), 2, faint(wash(0.4)));
            let part = Rect::from_x_y_ranges(rail.left() - 2.0..=knob.x, rail.y_range());
            ui.painter().rect_filled(part, 2, faint(p().accent));
        }
    }
    let grow = soft(ui, &r, r.hovered() || r.dragged());
    ui.painter().circle_filled(knob, 10.0, p().rim);
    ui.painter().circle_filled(knob, 9.0, if light() { Color32::WHITE } else { rgb(69, 69, 69) });
    ui.painter().circle_filled(knob, 5.0 + 1.5 * grow, if on { p().accent } else { p().muted });
    if r.has_focus() && !r.is_pointer_button_down_on() {
        ui.painter().circle_stroke(knob, 12.0, Stroke::new(2.0, p().text));
    }
    *v != before
}
fn gradient(ui: &Ui, rail: Rect, track: &dyn Fn(f32) -> Color32) {
    const STEPS: u32 = 48;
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

pub fn curve(ui: &mut Ui, size: Vec2, ramp: &[[u16; 256]; 3]) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, RADIUS, wash(0.055));
    let inner = rect.shrink(12.0);
    for i in 0..=4 {
        let t = i as f32 / 4.0;
        painter.vline(egui::lerp(inner.x_range(), t), inner.y_range(), Stroke::new(1.0, wash(0.06)));
        painter.hline(inner.x_range(), egui::lerp(inner.y_range(), t), Stroke::new(1.0, wash(0.06)));
    }
    let points = |row: &[u16; 256]| -> Vec<Pos2> {
        let at = |i: usize| {
            let (x, y) = (i as f32 / 255.0, row[i] as f32 / 65535.0);
            pos2(egui::lerp(inner.x_range(), x), egui::lerp(inner.bottom()..=inner.top(), y))
        };
        (0..256).step_by(5).map(at).collect()
    };
    if ramp[0] == ramp[1] && ramp[1] == ramp[2] {
        painter.line(points(&ramp[0]), Stroke::new(2.0, p().accent));
        return;
    }
    for (row, color) in ramp.iter().zip([rgb(238, 92, 84), rgb(92, 196, 92), rgb(92, 140, 246)]) {
        painter.line(points(row), Stroke::new(1.75, color));
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fit {
    Aspect,
    Full,
    Center,
    Integer,
}

fn picture(painter: &Painter, screen: Rect, fit: Fit) {
    let h = screen.height();
    let four_three = |k: f32| vec2(h * k * 4.0 / 3.0, h * k);
    let size = match fit {
        Fit::Full => screen.size(),
        Fit::Aspect => four_three(1.0),
        Fit::Center => four_three(0.42),
        Fit::Integer => four_three(0.84),
    };
    painter.rect_filled(screen, 1, Color32::BLACK);
    let rect = Rect::from_center_size(screen.center(), size);
    if h > 60.0 {
        return chart(painter, rect, &Chart { shape: 4.0 / 3.0, turn: 0 });
    }
    painter.rect_filled(rect, 0, rgb(120, 134, 150));
    let round = vec2(rect.width() / 4.0 * 3.0, rect.height()) * 0.34;
    painter.add(Shape::ellipse_filled(rect.center(), round, rgb(236, 240, 244)));
}

pub fn fit_choice(ui: &mut Ui, on: bool, fit: Fit, text: &str) -> Response {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
    r.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, text));
    ui.painter().rect_filled(rect, RADIUS, wash(0.05 * soft(ui, &r, r.hovered())));
    let y = rect.center().y;
    dot(ui, pos2(rect.left() + 16.0, y), on, r.hovered());
    let screen = Rect::from_center_size(pos2(rect.left() + 60.0, y), vec2(46.0, 26.0));
    ui.painter().rect_filled(screen.expand(1.5), 3, p().edge);
    picture(ui.painter(), screen, fit);
    let font = if on { semibold(14.0) } else { regular(14.0) };
    let galley = line(ui, text, font, p().text, rect.width() - 104.0);
    put(ui.painter(), rect.left() + 96.0, y, galley);
    focus(ui, &r, rect);
    r
}

pub fn fit_preview(ui: &mut Ui, aspect: f32, fit: Fit) {
    let w = ui.available_width() - 8.0;
    let (rect, _) = ui.allocate_exact_size(vec2(w + 8.0, w / aspect + 22.0), Sense::hover());
    let at = pos2(rect.center().x, rect.top() + 4.0 + w / aspect / 2.0);
    let rect = screen(ui.painter(), at, vec2(w, w / aspect), aspect);
    picture(ui.painter(), rect, fit);
}

pub fn toast(ctx: &egui::Context, area: Rect, ok: bool, text: &str) {
    let at = area.center_bottom() - vec2(0.0, 20.0);
    egui::Area::new(egui::Id::unique("toast")).fixed_pos(at).pivot(Align2::CENTER_BOTTOM).show(ctx, |ui| {
        let frame = Frame::new()
            .fill(if light() { p().card } else { p().control })
            .stroke(Stroke::new(1.0, p().edge))
            .corner_radius(RADIUS)
            .shadow(ui.visuals().popup_shadow)
            .inner_margin(Margin::symmetric(16, 10));
        frame.show(ui, |ui| {
            ui.set_max_width(area.width() - 80.0);
            ui.horizontal(|ui| {
                let (code, color) = if ok { (CHECK, p().accent) } else { (WARN, p().bad) };
                ui.label(RichText::new(code).font(glyph(15.0)).color(color));
                ui.add(egui::Label::new(text).wrap_mode(egui::TextWrapMode::Extend));
            });
        });
    });
}

pub fn paint_caption() {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::WindowsAndMessaging::EnumThreadWindows;
    const DARK_FRAME: u32 = 20;
    const CAPTION: u32 = 35;
    unsafe extern "system" fn paint(window: HWND, color: LPARAM) -> i32 {
        for (name, value) in [(DARK_FRAME, u32::from(!light())), (CAPTION, color as u32)] {
            unsafe { DwmSetWindowAttribute(window, name, (&raw const value).cast(), 4) };
        }
        1
    }
    let [r, g, b, _] = p().chrome.to_array();
    let color = r as isize | (g as isize) << 8 | (b as isize) << 16;
    unsafe { EnumThreadWindows(GetCurrentThreadId(), Some(paint), color) };
}
