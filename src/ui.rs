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
    pub line: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub glow: Color32,
    pub ink: Color32,
    pub bad: Color32,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

static DARK: Palette = Palette {
    chrome: rgb(17, 17, 18),
    bg: rgb(24, 24, 26),
    card: rgb(32, 32, 35),
    control: rgb(44, 44, 48),
    hover: rgb(54, 54, 59),
    edge: rgb(58, 58, 63),
    line: rgb(41, 41, 45),
    text: rgb(240, 240, 242),
    muted: rgb(158, 158, 166),
    accent: rgb(124, 196, 22),
    glow: rgb(164, 222, 82),
    ink: rgb(14, 22, 2),
    bad: rgb(255, 138, 120),
};

static LIGHT: Palette = Palette {
    chrome: rgb(239, 240, 242),
    bg: rgb(249, 249, 251),
    card: rgb(255, 255, 255),
    control: rgb(255, 255, 255),
    hover: rgb(243, 244, 246),
    edge: rgb(213, 215, 220),
    line: rgb(232, 233, 236),
    text: rgb(26, 26, 30),
    muted: rgb(98, 99, 107),
    accent: rgb(92, 150, 12),
    glow: rgb(62, 108, 4),
    ink: rgb(255, 255, 255),
    bad: rgb(186, 45, 26),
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
const DOWN: &str = "\u{E70D}";
const RIGHT: &str = "\u{E76C}";

const RADIUS: u8 = 6;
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
    s.spacing.button_padding = vec2(14.0, 6.0);
    s.spacing.interact_size.y = HEIGHT;
    s.spacing.menu_margin = Margin::same(6);
    s.spacing.scroll = ScrollStyle {
        bar_width: 8.0,
        foreground_color: true,
        dormant_handle_opacity: 0.18,
        active_handle_opacity: 0.28,
        interact_handle_opacity: 0.45,
        ..ScrollStyle::thin()
    };
    let v = &mut s.visuals;
    v.panel_fill = p.bg;
    v.window_fill = p.card;
    v.window_stroke = Stroke::new(1.0, p.edge);
    v.window_corner_radius = CornerRadius::same(12);
    v.menu_corner_radius = CornerRadius::same(10);
    let shade = Color32::from_black_alpha(if light { 36 } else { 130 });
    v.popup_shadow = Shadow { offset: [0, 8], blur: 24, spread: 0, color: shade };
    v.window_shadow = Shadow { offset: [0, 16], blur: 48, spread: 0, color: shade };
    v.extreme_bg_color = if light { p.hover } else { p.chrome };
    v.weak_text_color = Some(p.muted);
    v.selection.bg_fill = p.accent.gamma_multiply(0.3);
    v.selection.stroke = Stroke::new(1.0, p.accent);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.line);
    v.widgets.noninteractive.fg_stroke.color = p.text;
    for (w, fill) in [
        (&mut v.widgets.inactive, p.control),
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
        ui.painter().rect_stroke(rect, RADIUS, Stroke::new(1.5, p().accent), StrokeKind::Inside);
    }
}

fn soft(ui: &Ui, r: &Response, on: bool) -> f32 {
    ui.ctx().animate_bool_with_time(r.id.with("soft"), on, 0.09)
}

fn line(ui: &Ui, text: &str, font: FontId, color: Color32, width: f32) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(text.into(), font, color);
    job.wrap = TextWrapping::truncate_at_width(width);
    ui.painter().layout_job(job)
}

fn put(painter: &Painter, x: f32, y: f32, galley: Arc<Galley>) {
    painter.galley(pos2(x, y - galley.size().y / 2.0), galley, p().text);
}

fn icon(ui: &Ui, at: Pos2, code: &str, size: f32, color: Color32) {
    ui.painter().text(at, Align2::CENTER_CENTER, code, glyph(size), color);
}

pub fn note(ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).font(regular(13.0)).color(p().muted)).wrap());
}

pub fn step(ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).font(semibold(14.0))).wrap());
}

pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(p().card)
        .stroke(Stroke::new(1.0, p().line))
        .corner_radius(10)
        .inner_margin(Margin::symmetric(20, 18))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

pub fn fact(ui: &mut Ui, icon: &str, color: Color32, title: &str, text: &str) {
    card(ui, |ui| {
        ui.horizontal_top(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
            ui.painter().rect_filled(rect, 8, color.gamma_multiply(0.16));
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, icon, glyph(17.0), color);
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                step(ui, title);
                note(ui, text);
            });
        });
    });
}

fn button(ui: &mut Ui, text: &str, main: bool) -> Response {
    let on = ui.is_enabled();
    let color = if main { p().ink } else { p().text };
    let galley = line(ui, text, semibold(13.5), color, 460.0);
    let size = vec2((galley.size().x + 32.0).max(92.0), HEIGHT);
    let (rect, r) = ui.allocate_exact_size(size, Sense::click());
    r.widget_info(|| WidgetInfo::labeled(Role::Button, on, text));
    let hot = soft(ui, &r, r.hovered());
    let fill = if main { p().accent.lerp_to_gamma(p().glow, hot * 0.5) } else { p().control.lerp_to_gamma(p().hover, hot) };
    ui.painter().rect_filled(rect, RADIUS, fill);
    if !main {
        ui.painter().rect_stroke(rect, RADIUS, Stroke::new(1.0, p().edge), StrokeKind::Inside);
    }
    put(ui.painter(), rect.center().x - galley.size().x / 2.0, rect.center().y, galley);
    focus(ui, &r, rect);
    r
}

pub fn primary(ui: &mut Ui, text: &str) -> Response {
    button(ui, text, true)
}

pub fn plain(ui: &mut Ui, text: &str) -> Response {
    button(ui, text, false)
}
pub fn icon_button(ui: &mut Ui, enabled: bool, code: &str, hint: &str) -> Response {
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(HEIGHT), if enabled { Sense::click() } else { Sense::hover() });
    r.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, hint));
    ui.painter().rect_filled(rect, RADIUS, wash(0.08 * soft(ui, &r, r.hovered() && enabled)));
    let color = if !enabled { p().muted.gamma_multiply(0.4) } else { p().text };
    icon(ui, rect.center(), code, 14.0, color);
    focus(ui, &r, rect);
    r.on_hover_text(hint)
}

pub fn ghost(ui: &mut Ui, enabled: bool, code: &str, text: &str) -> Response {
    let color = if enabled { p().text } else { p().muted.gamma_multiply(0.5) };
    let galley = line(ui, text, regular(13.5), color, 400.0);
    let size = vec2(galley.size().x + 46.0, HEIGHT);
    let (rect, r) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    r.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, text));
    ui.painter().rect_filled(rect, RADIUS, wash(0.08 * soft(ui, &r, r.hovered() && enabled)));
    let shade = if enabled { p().muted } else { color };
    icon(ui, pos2(rect.left() + 18.0, rect.center().y), code, 14.0, shade);
    put(ui.painter(), rect.left() + 34.0, rect.center().y, galley);
    focus(ui, &r, rect);
    r
}

pub fn link(ui: &mut Ui, text: &str) -> Response {
    let r = ui.add(egui::Label::new(RichText::new(text).color(p().glow)).sense(Sense::click()));
    if r.hovered() {
        let y = r.rect.bottom() - 2.0;
        ui.painter().hline(r.rect.x_range(), y, Stroke::new(1.0, p().glow));
    }
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn group(ui: &mut Ui, code: &str, text: &str, open: &mut bool) {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    r.widget_info(|| WidgetInfo::selected(Role::Button, true, *open, text));
    if r.clicked() {
        *open = !*open;
    }
    let hot = soft(ui, &r, r.hovered());
    ui.painter().rect_filled(rect, RADIUS, wash(0.05 * hot));
    let y = rect.center().y;
    icon(ui, pos2(rect.left() + 18.0, y), code, 15.0, p().muted);
    let galley = line(ui, text, semibold(13.5), p().text, rect.width() - 70.0);
    put(ui.painter(), rect.left() + 38.0, y, galley);
    let mark = if *open { DOWN } else { RIGHT };
    icon(ui, pos2(rect.right() - 16.0, y), mark, 9.0, p().muted.gamma_multiply(0.5 + 0.5 * hot));
    focus(ui, &r, rect);
}

pub fn task(ui: &mut Ui, on: bool, text: &str) -> Response {
    let width = ui.available_width();
    let color = if on { p().text } else { p().text.gamma_multiply(0.78) };
    let font = if on { semibold(13.5) } else { regular(13.5) };
    let galley = ui.painter().layout(text.into(), font, color, width - 50.0);
    let (rect, r) = ui.allocate_exact_size(vec2(width, galley.size().y + 13.0), Sense::click());
    r.widget_info(|| WidgetInfo::selected(Role::Button, true, on, text));
    let hot = soft(ui, &r, r.hovered() || on);
    ui.painter().rect_filled(rect, RADIUS, wash(if on { 0.09 } else { 0.05 } * hot));
    if on {
        let mark = Rect::from_center_size(pos2(rect.left() + 1.5, rect.center().y), vec2(3.0, 16.0));
        ui.painter().rect_filled(mark, 2, p().accent);
    }
    put(ui.painter(), rect.left() + 38.0, rect.center().y, galley);
    focus(ui, &r, rect);
    r
}

pub fn tabs(ui: &mut Ui, names: &[&str], active: usize) -> Option<usize> {
    let mut pick = None;
    let top = ui.cursor().top();
    let full = ui.available_rect_before_wrap().x_range();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 24.0;
        for (i, name) in names.iter().enumerate() {
            let on = i == active;
            let color = if on { p().text } else { p().muted };
            let galley = line(ui, name, semibold(14.0), color, 400.0);
            let (rect, r) = ui.allocate_exact_size(vec2(galley.size().x, 38.0), Sense::click());
            r.widget_info(|| WidgetInfo::selected(Role::Tab, true, on, *name));
            let hot = soft(ui, &r, on || r.hovered());
            let mark = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 2.5), rect.right_bottom());
            ui.painter().rect_filled(mark, 1, if on { p().accent } else { wash(0.25 * hot) });
            put(ui.painter(), rect.left(), rect.center().y - 1.0, galley);
            focus(ui, &r, rect.expand2(vec2(6.0, 0.0)));
            if r.clicked() {
                pick = Some(i);
            }
        }
    });
    ui.painter().hline(full, top + 38.0, Stroke::new(1.0, p().line));
    pick
}

pub fn drop_button(ui: &mut Ui, enabled: bool, width: f32, text: &str) -> Response {
    let (rect, r) = ui.allocate_exact_size(vec2(width, HEIGHT), if enabled { Sense::click() } else { Sense::hover() });
    r.widget_info(|| WidgetInfo::labeled(Role::ComboBox, enabled, text));
    drop_face(ui, rect, r.hovered() && enabled);
    let color = if enabled { p().text } else { p().muted.gamma_multiply(0.7) };
    let galley = line(ui, text, regular(14.0), color, width - 44.0);
    put(ui.painter(), rect.left() + 12.0, rect.center().y, galley);
    icon(ui, pos2(rect.right() - 17.0, rect.center().y), DOWN, 10.0, p().muted);
    focus(ui, &r, rect);
    r
}

fn drop_face(ui: &Ui, rect: Rect, hovered: bool) {
    ui.painter().rect_filled(rect, RADIUS, if hovered { p().hover } else { p().control });
    ui.painter().rect_stroke(rect, RADIUS, Stroke::new(1.0, p().edge), StrokeKind::Inside);
}

pub fn choose<T: Copy + PartialEq>(ui: &mut Ui, width: f32, now: T, items: &[(T, String)]) -> Option<T> {
    let mut pick = None;
    let text = items.iter().find(|x| x.0 == now).map_or("", |x| &x.1);
    let drop = drop_button(ui, items.len() > 1, width, text);
    egui::Popup::menu(&drop).width(width).show(|ui| {
        ui.set_width(width);
        ui.spacing_mut().item_spacing.y = 1.0;
        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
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
    if r.hovered() {
        ui.painter().rect_filled(rect, RADIUS, wash(0.08));
    }
    if on {
        icon(ui, pos2(rect.left() + 15.0, rect.center().y), CHECK, 12.0, p().accent);
    }
    let font = if on { semibold(13.5) } else { regular(13.5) };
    let galley = line(ui, text, font, p().text, rect.width() - 42.0);
    let cut = galley.elided;
    put(ui.painter(), rect.left() + 32.0, rect.center().y, galley);
    focus(ui, &r, rect);
    let clicked = r.clicked();
    if cut {
        r.on_hover_text(text);
    }
    clicked
}

pub fn check(ui: &mut Ui, on: &mut bool, text: &str) -> Response {
    let galley = ui.painter().layout(text.into(), regular(14.0), p().text, ui.available_width() - 32.0);
    let size = vec2(galley.size().x + 30.0, galley.size().y.max(20.0) + 4.0);
    let (rect, mut r) = ui.allocate_exact_size(size, Sense::click());
    if r.clicked() {
        *on = !*on;
        r.mark_changed();
    }
    r.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, *on, text));
    let square = Rect::from_center_size(pos2(rect.left() + 9.0, rect.center().y), Vec2::splat(18.0));
    if *on {
        ui.painter().rect_filled(square, 5, p().accent);
        icon(ui, square.center(), CHECK, 11.0, p().ink);
    } else {
        ui.painter().rect_filled(square, 5, if r.hovered() { p().hover } else { p().control });
        ui.painter().rect_stroke(square, 5, Stroke::new(1.0, wash(0.42)), StrokeKind::Inside);
    }
    put(ui.painter(), rect.left() + 28.0, rect.center().y, galley);
    focus(ui, &r, square.expand(2.0));
    r
}

pub fn dot(ui: &Ui, at: Pos2, on: bool, hovered: bool) {
    if on {
        ui.painter().circle_filled(at, 9.0, p().accent);
        ui.painter().circle_filled(at, if hovered { 4.5 } else { 3.5 }, p().ink);
    } else {
        ui.painter().circle_filled(at, 8.5, if hovered { p().hover } else { p().control });
        ui.painter().circle_stroke(at, 8.5, Stroke::new(1.0, wash(0.42)));
    }
}

pub fn radio(ui: &mut Ui, on: bool, text: &str) -> Response {
    let galley = ui.painter().layout(text.into(), regular(14.0), p().text, ui.available_width() - 32.0);
    let size = vec2(galley.size().x + 30.0, galley.size().y + 12.0);
    let (rect, r) = ui.allocate_exact_size(size, Sense::click());
    r.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, text));
    dot(ui, pos2(rect.left() + 9.0, rect.center().y), on, r.hovered());
    put(ui.painter(), rect.left() + 28.0, rect.center().y, galley);
    focus(ui, &r, rect.expand2(vec2(4.0, 0.0)));
    r
}

pub fn table<R>(ui: &mut Ui, left: &str, right: &str, add: impl FnOnce(&mut Ui, f32) -> R) -> R {
    let frame = Frame::new().fill(p().card).stroke(Stroke::new(1.0, p().line)).corner_radius(10);
    frame
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::hover());
            let middle = rect.left() + rect.width() * 0.5;
            for (x, text) in [(rect.left() + 20.0, left), (middle + 14.0, right)] {
                let galley = line(ui, text, semibold(12.5), p().muted, rect.width() / 2.0 - 20.0);
                put(ui.painter(), x, rect.center().y, galley);
            }
            ui.painter().hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, p().line));
            add(ui, middle)
        })
        .inner
}

pub struct Feature<'a> {
    pub middle: f32,
    pub name: &'a str,
    pub value: &'a str,
    pub own: bool,
    pub changed: bool,
    pub selected: bool,
    pub enabled: bool,
}

pub fn feature(ui: &mut Ui, f: &Feature) -> (Response, Response) {
    let (rect, row) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
    let cell = Rect::from_x_y_ranges(f.middle..=rect.right() - 10.0, rect.y_range()).shrink2(vec2(0.0, 3.0));
    let sense = if f.enabled { Sense::click() } else { Sense::hover() };
    let value = ui.interact(cell, row.id.with("value"), sense);
    value.widget_info(|| WidgetInfo::labeled(Role::ComboBox, f.enabled, format!("{}: {}", f.name, f.value)));
    if !ui.is_rect_visible(rect) {
        return (row, value);
    }
    let hovered = row.hovered() || value.hovered();
    let back = rect.shrink2(vec2(6.0, 1.0));
    ui.painter().rect_filled(back, RADIUS, wash(if f.selected { 0.08 } else { 0.04 * soft(ui, &row, hovered) }));
    let show = f.enabled && (hovered || f.selected);
    if show {
        drop_face(ui, cell, value.hovered());
    }
    let y = rect.center().y;
    if f.own {
        ui.painter().circle_filled(pos2(rect.left() + 12.5, y), 2.5, if f.changed { p().bad } else { p().accent });
    }
    let faint = if f.enabled { 1.0 } else { 0.55 };
    let name = line(ui, f.name, regular(14.0), p().text.gamma_multiply(faint), cell.left() - rect.left() - 34.0);
    let name_cut = name.elided;
    put(ui.painter(), rect.left() + 20.0, y, name);
    let (font, color) = if f.own { (semibold(14.0), p().text) } else { (regular(14.0), p().muted) };
    let text = line(ui, f.value, font, color.gamma_multiply(faint), cell.width() - 48.0);
    let value_cut = text.elided;
    put(ui.painter(), cell.left() + 14.0, y, text);
    if f.enabled {
        let shade = p().muted.gamma_multiply(if show { 1.0 } else { 0.5 });
        icon(ui, pos2(cell.right() - 17.0, y), DOWN, 10.0, shade);
    }
    focus(ui, &value, cell);
    let row = if name_cut { row.on_hover_text(f.name) } else { row };
    let value = if value_cut { value.on_hover_text(f.value) } else { value };
    (row, value)
}

pub fn segmented(ui: &mut Ui, items: &[&str], active: usize) -> Option<usize> {
    let widths: Vec<f32> = items.iter().map(|s| line(ui, s, semibold(12.5), p().text, 200.0).size().x + 20.0).collect();
    let (rect, _) = ui.allocate_exact_size(vec2(widths.iter().sum::<f32>() + 4.0, 28.0), Sense::hover());
    ui.painter().rect_filled(rect, RADIUS, wash(0.07));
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
            ui.painter().rect_filled(part, 5, if light() { p().card } else { p().hover });
        }
        let color = if on || r.hovered() { p().text } else { p().muted };
        ui.painter().text(part.center(), Align2::CENTER_CENTER, s, semibold(12.5), color);
        focus(ui, &r, part);
        if r.clicked() {
            pick = Some(i);
        }
    }
    pick
}

fn strip(painter: &Painter, rect: Rect, top: impl Fn(f32) -> f32, a: Color32, b: Color32) {
    const STEPS: u32 = 32;
    let mut m = Mesh::default();
    for i in 0..=STEPS {
        let t = i as f32 / STEPS as f32;
        let x = egui::lerp(rect.x_range(), t);
        m.colored_vertex(pos2(x, egui::lerp(rect.y_range(), top(t))), a);
        m.colored_vertex(pos2(x, rect.bottom()), b);
        if i > 0 {
            let k = i * 2;
            m.add_triangle(k - 2, k - 1, k);
            m.add_triangle(k - 1, k, k + 1);
        }
    }
    painter.add(Shape::mesh(m));
}

pub fn scene(painter: &Painter, rect: Rect, dim: f32) {
    let painter = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    let c = |r, g, b| Color32::BLACK.lerp_to_gamma(rgb(r, g, b), dim);
    strip(&painter, rect, |_| 0.0, c(38, 44, 92), c(236, 146, 112));
    let sun = pos2(egui::lerp(rect.x_range(), 0.66), egui::lerp(rect.y_range(), 0.42));
    let r = vec2(rect.width() * 0.085, rect.height() * 0.113);
    painter.add(Shape::ellipse_filled(sun, r * 1.5, c(255, 214, 150).gamma_multiply(0.25)));
    painter.add(Shape::ellipse_filled(sun, r, c(255, 226, 168)));
    let hill = |base: f32, size: f32, freq: f32, at: f32| {
        move |t: f32| base - size * ((t * freq + at).sin() * 0.6 + (t * freq * 2.3 + at * 1.7).sin() * 0.4)
    };
    strip(&painter, rect, hill(0.62, 0.10, 5.2, 0.4), c(104, 72, 116), c(70, 54, 98));
    strip(&painter, rect, hill(0.74, 0.08, 4.1, 2.2), c(52, 58, 92), c(32, 42, 74));
    strip(&painter, rect, hill(0.88, 0.06, 6.0, 4.0), c(24, 38, 58), c(14, 24, 42));
}

pub fn monitor_shape(painter: &Painter, center: Pos2, room: Vec2, aspect: f32, on: bool, stand: bool) -> Rect {
    let size = if room.x / room.y > aspect { vec2(room.y * aspect, room.y) } else { vec2(room.x, room.x / aspect) };
    let screen = Rect::from_center_size(center, size);
    let frame = if light() { rgb(58, 60, 66) } else { rgb(10, 10, 11) };
    if stand {
        let foot = if light() { rgb(176, 179, 186) } else { rgb(74, 74, 80) };
        let base = pos2(screen.center().x, screen.bottom() + 11.0);
        painter.rect_filled(Rect::from_center_size(base - vec2(0.0, 5.0), vec2(8.0, 9.0)), 0, foot);
        painter.rect_filled(Rect::from_center_size(base, vec2(34.0, 3.0)), 2, foot);
    }
    painter.rect_filled(screen.expand(3.0), 4, frame);
    if !light() {
        painter.rect_stroke(screen.expand(3.0), 4, Stroke::new(1.0, rgb(74, 74, 80)), StrokeKind::Outside);
    }
    scene(painter, screen, if on { 1.0 } else { 0.55 });
    screen
}

pub fn monitor(ui: &mut Ui, on: bool, enabled: bool, name: &str, about: &str, aspect: f32) -> bool {
    let (rect, r) = ui.allocate_exact_size(vec2(184.0, 136.0), if enabled { Sense::click() } else { Sense::hover() });
    r.widget_info(|| WidgetInfo::selected(Role::RadioButton, enabled, on, name));
    let hot = soft(ui, &r, r.hovered() && enabled);
    ui.painter().rect_filled(rect, 10, wash(if on { 0.07 } else { 0.04 * hot }));
    let edge = if on { Stroke::new(1.5, p().accent) } else { Stroke::new(1.0, p().line) };
    ui.painter().rect_stroke(rect, 10, edge, StrokeKind::Inside);
    let at = pos2(rect.center().x, rect.top() + 43.0);
    monitor_shape(ui.painter(), at, vec2(100.0, 54.0), aspect, on, true);
    let color = if on { p().text } else { p().muted };
    for (y, text, font, color) in [
        (rect.bottom() - 34.0, name, semibold(13.0), color),
        (rect.bottom() - 16.0, about, regular(12.0), p().muted),
    ] {
        let galley = line(ui, text, font, color, rect.width() - 16.0);
        put(ui.painter(), rect.center().x - galley.size().x / 2.0, y, galley);
    }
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
    neutral: i32,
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
    let knob = pos2(at(*v as f32), rail.center().y);
    match track {
        Some(track) => gradient(ui, rail, &|x| faint(track(x))),
        None => {
            ui.painter().rect_filled(rail.expand2(vec2(2.0, 0.0)), 2, faint(wash(0.16)));
            let zero = at(neutral as f32);
            let part = Rect::from_x_y_ranges(zero.min(knob.x)..=zero.max(knob.x), rail.y_range());
            ui.painter().rect_filled(part, 2, faint(p().accent));
        }
    }
    let grow = soft(ui, &r, r.hovered() || r.dragged());
    let face = if light() { Color32::WHITE } else { rgb(236, 236, 240) };
    ui.painter().circle_filled(knob + vec2(0.0, 1.0), 9.5, Color32::from_black_alpha(50));
    ui.painter().circle_filled(knob, 9.0, if on { face } else { p().muted });
    ui.painter().circle_stroke(knob, 9.0, Stroke::new(1.0, Color32::from_black_alpha(40)));
    let core = track.map_or(p().accent, |t| t((*v as f32 - min) / (max - min)));
    ui.painter().circle_filled(knob, 4.5 + grow, if on { core } else { p().control });
    if r.has_focus() && !r.is_pointer_button_down_on() {
        ui.painter().circle_stroke(knob, 11.0, Stroke::new(1.5, p().accent));
    }
    *v != before
}
fn gradient(ui: &Ui, rail: Rect, track: &dyn Fn(f32) -> Color32) {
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

pub fn curve(ui: &mut Ui, size: Vec2, ramp: &[[u16; 256]; 3]) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 8, if light() { p().hover } else { p().bg });
    painter.rect_stroke(rect, 8, Stroke::new(1.0, p().line), StrokeKind::Inside);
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
    painter.rect_filled(screen, 0, Color32::BLACK);
    scene(painter, Rect::from_center_size(screen.center(), size), 1.0);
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
    let screen = monitor_shape(ui.painter(), at, vec2(w, w / aspect), aspect, true, true);
    picture(ui.painter(), screen, fit);
}

pub fn toast(ctx: &egui::Context, area: Rect, ok: bool, text: &str) {
    let at = area.center_bottom() - vec2(0.0, 20.0);
    egui::Area::new(egui::Id::unique("toast")).fixed_pos(at).pivot(Align2::CENTER_BOTTOM).show(ctx, |ui| {
        let frame = Frame::new()
            .fill(if light() { p().card } else { p().control })
            .stroke(Stroke::new(1.0, p().edge))
            .corner_radius(10)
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

pub fn paint_caption(ctx: &egui::Context) {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CAPTION_COLOR};
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::WindowsAndMessaging::EnumThreadWindows;
    unsafe extern "system" fn paint(window: HWND, color: LPARAM) -> i32 {
        let color = color as u32;
        unsafe { DwmSetWindowAttribute(window, DWMWA_CAPTION_COLOR as u32, (&raw const color).cast(), 4) };
        1
    }
    let [r, g, b, _] = p().chrome.to_array();
    let color = r as isize | (g as isize) << 8 | (b as isize) << 16;
    unsafe { EnumThreadWindows(GetCurrentThreadId(), Some(paint), color) };
    ctx.request_repaint();
}
