use crate::app::{App, Change, Page};
use crate::custom::{self, Custom};
use crate::desktop::{self, Layout, Mode, Place, Setup};
use crate::display::{self, Output};
use crate::lang::{t, tr, Text};
use crate::nvapi::{Res, Source};
use crate::film::Film;
use crate::logo::{self, Logo};
use crate::scene::{self, Stage};
use crate::settings::{self, Target, AA_LEVEL, AA_MODE, DEFS, GSYNC, PHYSX_SHOWN};
use crate::signal::{self, Signal, Sync, DEPTHS, FORMATS, RANGES};
use crate::sizes::Maker;
use crate::ui::{self, p};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Image, Rect, Sense, Stroke, StrokeKind, TextureHandle};
use std::time::Duration;

pub struct Shown {
    pub out: Output,
    pub id: u32,
    pub setup: Setup,
    pub signal: Option<Signal>,
    pub sync: Sync,
    pub modes: Vec<Mode>,
    pub own: Vec<Custom>,
}

impl Shown {
    pub fn about(&self) -> String {
        let Mode { width, height, hz } = self.setup.mode;
        tr!("{width} x {height}, {hz} Гц", "{width} x {height}, {hz} Hz")
    }

    pub fn aspect(&self) -> f32 {
        self.setup.mode.width as f32 / self.setup.mode.height.max(1) as f32
    }
}

struct Edit {
    setup: Setup,
    signal: Option<Signal>,
    allowed: Vec<Signal>,
}

struct Plan {
    layout: Layout,
    old: Vec<Place>,
    new: Vec<Place>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Taste {
    App,
    Advanced,
    Mine(usize),
}

#[derive(Default)]
struct Look {
    now: Option<Taste>,
    pick: Option<Taste>,
    level: usize,
    angle: f32,
    paused: bool,
    logo: Option<Option<Logo>>,
    stage: Option<(usize, Stage)>,
    big: Option<TextureHandle>,
    small: Vec<TextureHandle>,
}

#[derive(Default)]
pub struct Desk {
    pub shown: Vec<Shown>,
    pick: usize,
    pub maker: Option<Maker>,
    pub film: Option<Film>,
    edit: Option<Edit>,
    plan: Option<Plan>,
    place: usize,
    gsync: Option<(u32, u32)>,
    hdcp: Option<bool>,
    audio: Vec<String>,
    look: Look,
}

const TASTES: [(u32, [u32; 3]); 6] = [
    (0x00CE2691, [20, 0, 0xFFFF_FFF6]),
    (0x10D2BB16, [0, 4, 16]),
    (0x00E73211, [1, 0, 0]),
    (0x002ECAF2, [0, 0, 1]),
    (AA_MODE, [0, 2, 2]),
    (AA_LEVEL, [0, 0x0E, 0x10]),
];
const MAIN: Text = ("(основной)", "(primary)");
const LEVELS: [Text; 3] = [("Производительность", "Performance"), ("Баланс", "Balanced"), ("Качество", "Quality")];

fn modes_of(out: &Output, id: u32) -> Vec<Mode> {
    desktop::merged(desktop::modes(&out.gdi), |a, b| {
        let real = |m: Mode| custom::native_rate(id, (m.width, m.height), m.hz);
        match (real(a), real(b)) {
            (Some(a), Some(b)) => a == b && a % 1000 != 0,
            _ => !matches!(a.hz, 24 | 30 | 48 | 60 | 120 | 240),
        }
    })
}

fn taste_now() -> Res<Taste> {
    let s = crate::nvapi::Session::open()?;
    let all = settings::read_all(&s, Target::Global.find(&s)?)?;
    let own = TASTES.map(|(id, _)| all[settings::index(id)].filter(|v| v.source == Source::Own).map(|v| v.value));
    if own.iter().all(Option::is_none) {
        return Ok(Taste::App);
    }
    let level = (0..3).find(|i| own.iter().zip(TASTES).all(|(v, (_, want))| *v == Some(want[*i])));
    Ok(level.map_or(Taste::Advanced, Taste::Mine))
}

impl Desk {
    pub fn look(&mut self) {
        let shown = |out: Output| {
            let id = display::display_id(&out.gdi).ok()?;
            let setup = desktop::setup(&out.gdi).ok()?;
            let modes = modes_of(&out, id);
            let setup = Setup { mode: desktop::listed(setup.mode, &modes), ..setup };
            let own = custom::list(id).unwrap_or_default();
            Some(Shown { id, setup, signal: signal::read(id).ok(), sync: signal::sync(id), modes, own, out })
        };
        self.shown = display::outputs().into_iter().filter_map(shown).collect();
        self.select(self.pick.min(self.shown.len().saturating_sub(1)));
        self.plan = desktop::layout().ok().map(|(layout, old)| Plan { layout, new: old.clone(), old });
        self.place = 0;
    }

    fn select(&mut self, i: usize) {
        self.pick = i;
        self.edit = self.shown.get(i).map(|s| Edit {
            setup: s.setup,
            signal: s.signal,

            allowed: signal::supported(s.id),
        });
    }

    pub fn chosen(&self) -> Option<&Shown> {
        self.shown.get(self.pick)
    }

    pub fn prefer(&mut self, (width, height): (u32, u32), hz: u32) {
        let Some(s) = self.shown.get(self.pick) else { return };
        let same = s.modes.iter().filter(|m| (m.width, m.height) == (width, height));
        if let (Some(m), Some(e)) = (same.min_by_key(|m| m.hz.abs_diff(hz)), &mut self.edit) {
            e.setup.mode = *m;
        }
    }

    pub fn can_sync(&self) -> bool {
        self.shown.iter().any(|s| s.sync.possible)
    }

    pub fn enter(&mut self, page: Page) {
        match page {
            Page::Resolution | Page::Rotate | Page::Multi => self.look(),
            Page::Gsync => {
                self.look();
                self.gsync = settings::read_global(&GSYNC).ok().map(|v| (v, v));
            }
            Page::Hdcp => {
                self.look();
                self.hdcp = signal::hdcp().ok();
            }
            Page::Audio => self.audio = signal::audio(),
            Page::VideoColor | Page::VideoImage => {
                self.look();
                self.open_film(self.film.as_ref().map_or(0, |f| f.pick));
            }
            Page::Preview => {
                self.look.now = taste_now().ok();
                self.look.pick = self.look.now;
                self.look.level = if let Some(Taste::Mine(i)) = self.look.now { i } else { 1 };
            }
            _ => {}
        }
    }

    pub fn dirty(&self, page: Page) -> bool {
        match page {
            Page::Preview => self.look.pick != self.look.now && self.look.pick != Some(Taste::Advanced),
            Page::Gsync => self.gsync.is_some_and(|(a, b)| a != b),
            Page::Resolution | Page::Rotate => !self.changes().is_empty(),
            Page::Multi => self.plan.as_ref().is_some_and(|p| p.old != p.new),
            Page::VideoColor | Page::VideoImage => self.film.as_ref().is_some_and(Film::dirty),
            _ => false,
        }
    }

    fn changes(&self) -> Vec<Change> {
        let (Some(s), Some(e)) = (self.shown.get(self.pick), &self.edit) else { return Vec::new() };
        let mut out = Vec::new();
        if e.setup != s.setup {
            out.push(Change::Setup { gdi: s.out.gdi.clone(), old: s.setup, new: e.setup });
        }
        if let (Some(old), Some(new)) = (s.signal, e.signal)
            && old != new
        {
            out.push(Change::Signal { id: s.id, old, new });
        }
        out
    }

    pub fn apply(&mut self, page: Page) -> Res<Vec<Change>> {
        match page {
            Page::Preview => {
                let list: Vec<_> = TASTES
                    .iter()
                    .map(|(id, v)| {
                        let v = if let Some(Taste::Mine(i)) = self.look.pick { Some(v[i]) } else { None };
                        (settings::index(*id), v)
                    })
                    .collect();
                settings::apply(&Target::Global, &list)?;
                self.enter(page);
            }
            Page::Gsync => {
                if let Some((_, v)) = self.gsync {
                    settings::write_global(&GSYNC, v)?;
                    self.enter(page);
                }
            }
            Page::Resolution | Page::Rotate => return Ok(self.changes()),
            Page::VideoColor | Page::VideoImage => self.film.iter_mut().for_each(Film::keep),
            Page::Multi => {
                if let Some(p) = &self.plan {
                    let new = p.layout.arranged(&p.new);
                    new.apply(desktop::How::Check)?;
                    return Ok(vec![Change::Layout { old: p.layout.clone(), new }]);
                }
            }
            _ => {}
        }
        Ok(Vec::new())
    }
}

pub fn row<R>(ui: &mut egui::Ui, name: Text, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(vec2(210.0, 32.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(210.0);
            ui.label(t(name));
        });
        add(ui)
    })
    .inner
}

pub fn scroll<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            let r = add(ui);
            ui.add_space(20.0);
            r
        })
        .inner
}

impl App {
    fn displays(&mut self, ui: &mut egui::Ui, text: Text) {
        ui::step(ui, t(text));
        let dirty = !self.desk.changes().is_empty();
        let mut open = None;
        ui.horizontal(|ui| {
            for (i, s) in self.desk.shown.iter().enumerate() {
                let on = i == self.desk.pick;
                if ui::monitor(ui, on, on || !dirty, &s.out.name, &s.about(), s.aspect()) && !on {
                    open = Some(i);
                }
            }
        });
        if let Some(i) = open {
            self.desk.select(i);
        }
        ui.add_space(8.0);
    }

    pub fn page_resolution(&mut self, ui: &mut egui::Ui) {
        let mut customize = false;
        scroll(ui, |ui| {
            self.displays(ui, crate::pages::PICK_DISPLAY);
            let (Some(s), Some(e)) = (self.desk.shown.get(self.desk.pick), &mut self.desk.edit) else { return };
            ui::step(ui, t(("2. Применить следующие настройки:", "2. Apply the following settings:")));
            ui::card(ui, |ui| {
                let w = (ui.available_width() - 218.0).clamp(200.0, 340.0);
                row(ui, ("Разъем:", "Connector:"), |ui| ui.label(desktop::link(&s.out)));
                let own = |size: (u32, u32)| s.own.iter().any(|c| c.size() == size);
                let real = s.modes.iter().filter(|m| !own((m.width, m.height)));
                let best = real.max_by_key(|m| (m.width * m.height, m.hz)).copied();
                let mut sizes: Vec<(u32, u32)> = s.modes.iter().map(|m| (m.width, m.height)).collect();
                sizes.dedup();
                sizes.sort_by_key(|&size| !own(size));
                let sizes: Vec<_> = sizes
                    .into_iter()
                    .map(|(w, h)| {
                        let mark = if best.is_some_and(|b| (b.width, b.height) == (w, h)) {
                            t((" (собственное)", " (native)"))
                        } else if own((w, h)) {
                            t((" (пользовательское)", " (custom)"))
                        } else {
                            ""
                        };
                        ((w, h), format!("{w} x {h}{mark}"))
                    })
                    .collect();
                let now = e.setup.mode;
                let picked = row(ui, ("Разрешение:", "Resolution:"), |ui| {
                    ui::choose(ui, w, (now.width, now.height), &sizes)
                });
                if let Some((width, height)) = picked {
                    let same = s.modes.iter().filter(|m| (m.width, m.height) == (width, height));
                    if let Some(m) = same.min_by_key(|m| (m.hz.abs_diff(now.hz), u32::MAX - m.hz)) {
                        e.setup.mode = *m;
                    }
                }
                let now = e.setup.mode;
                let rates: Vec<_> = s
                    .modes
                    .iter()
                    .filter(|m| (m.width, m.height) == (now.width, now.height))
                    .map(|m| (m.hz, format!("{} {}", m.hz, t(("Гц", "Hz")))))
                    .collect();
                if let Some(hz) = row(ui, ("Частота обновления:", "Refresh rate:"), |ui| ui::choose(ui, w, now.hz, &rates)) {
                    e.setup.mode.hz = hz;
                }
                row(ui, ("", ""), |ui| customize = ui::plain(ui, t(("Настройка...", "Customize..."))).clicked());
            });
            ui.add_space(8.0);
            ui::step(ui, t(("3. Применить следующие параметры цвета:", "3. Apply the following color settings:")));
            ui::card(ui, |ui| {
                let Some(x) = &mut e.signal else {
                    ui::note(ui, t(("Драйвер не сообщил формат сигнала этого дисплея.", "The driver did not report this display's signal format.")));
                    return;
                };
                if ui::radio(ui, !x.own, t(("Использовать настройки цвета по умолчанию", "Use default color settings"))).clicked() {
                    *x = Signal { own: false, ..s.signal.unwrap_or(*x) };
                }
                if ui::radio(ui, x.own, t(("Использовать настройки цвета NVIDIA", "Use NVIDIA color settings"))).clicked() {
                    x.own = true;
                }
                ui.add_space(4.0);
                ui.add_enabled_ui(x.own, |ui| {
                    let w = (ui.available_width() - 218.0).clamp(200.0, 340.0);
                    let can = &e.allowed;
                    let formats: Vec<_> =
                        FORMATS.iter().filter(|f| can.iter().any(|c| c.format == f.0)).map(|f| (f.0, t(f.1).into())).collect();
                    let depths: Vec<_> = DEPTHS
                        .iter()
                        .filter(|d| can.iter().any(|c| c.format == x.format && c.depth == d.0))
                        .map(|d| (d.0, t(d.1).into()))
                        .collect();
                    let ranges: Vec<_> = RANGES
                        .iter()
                        .filter(|r| can.iter().any(|c| c.format == x.format && c.depth == x.depth && c.range == r.0))
                        .map(|r| (r.0, t(r.1).into()))
                        .collect();
                    let fit = |x: &mut Signal| {
                        let same = can.iter().filter(|c| c.format == x.format);
                        let near = same.min_by_key(|c| (c.depth != x.depth, c.depth.abs_diff(2), c.range != x.range));
                        if let Some(c) = near {
                            *x = *c;
                        }
                    };
                    row(ui, ("Глубина цвета рабочего стола:", "Desktop color depth:"), |ui| {
                        ui.label(t(("Наивысшее (32-битное)", "Highest (32-bit)")))
                    });
                    if let Some(v) = row(ui, ("Глубина цвета на выходе:", "Output color depth:"), |ui| {
                        if x.own { ui::choose(ui, w, x.depth, &depths) } else { still(ui, w, signal::name(&DEPTHS, x.depth)) }
                    }) {
                        x.depth = v;
                        fit(x);
                    }
                    if let Some(v) = row(ui, ("Цифровой формат цвета:", "Output color format:"), |ui| {
                        if x.own { ui::choose(ui, w, x.format, &formats) } else { still(ui, w, signal::name(&FORMATS, x.format)) }
                    }) {
                        x.format = v;
                        fit(x);
                    }
                    if let Some(v) = row(ui, ("Динамический диапазон:", "Output dynamic range:"), |ui| {
                        if x.own { ui::choose(ui, w, x.range, &ranges) } else { still(ui, w, signal::name(&RANGES, x.range)) }
                    }) {
                        x.range = v;
                    }
                });
            });
        });
        if customize {
            self.desk.maker = self.desk.chosen().map(|s| Maker::new(s.id));
        }
    }

    pub fn page_rotate(&mut self, ui: &mut egui::Ui) {
        const TURNS: [(u32, Text); 4] = [
            (0, ("Без поворота (альбомная ориентация)", "No rotation (landscape)")),
            (1, ("90 градусов влево (книжная ориентация)", "90 degrees to the left (portrait)")),
            (3, ("90 градусов вправо (обращенная книжная ориентация)", "90 degrees to the right (portrait flipped)")),
            (2, ("180 градусов (обращенная альбомная ориентация)", "180 degrees (landscape flipped)")),
        ];
        scroll(ui, |ui| {
            self.displays(ui, ("1. Выберите дисплей, изображение на котором требуется повернуть.", "1. Select the display you would like to rotate."));
            let Some(e) = &mut self.desk.edit else { return };
            ui::step(ui, t(("2. Необходимо повернуть изображение на...", "2. Select the orientation.")));
            ui::card(ui, |ui| {
                ui.horizontal_top(|ui| {
                    let left = ui.available_width() - 230.0;
                    ui.vertical(|ui| {
                        ui.set_width(left);
                        for (turn, name) in TURNS {
                            if ui::radio(ui, e.setup.turn == turn, t(name)).clicked() {
                                e.setup = e.setup.turned(turn);
                            }
                        }
                    });
                    let (rect, _) = ui.allocate_exact_size(vec2(214.0, 178.0), Sense::hover());
                    let Mode { width, height, .. } = e.setup.mode;
                    let at = rect.center() - vec2(0.0, 6.0);
                    let aspect = width as f32 / height.max(1) as f32;
                    let screen = ui::monitor_shape(ui.painter(), at, vec2(200.0, 150.0), aspect, true, true);
                    let arrow = ["\u{E74A}", "\u{E72B}", "\u{E74B}", "\u{E72A}"][e.setup.turn as usize % 4];
                    ui.painter().circle_filled(screen.center(), 22.0, Color32::from_black_alpha(150));
                    ui.painter().text(screen.center(), Align2::CENTER_CENTER, arrow, ui::glyph(20.0), Color32::WHITE);
                });
            });
        });
    }

    pub fn page_multi(&mut self, ui: &mut egui::Ui) {
        scroll(ui, |ui| {
            let desk = &mut self.desk;
            let Some(plan) = &mut desk.plan else { return };
            ui::step(ui, t(("1. Выберите дисплеи, которые будут использоваться.", "1. Select the displays you want to use.")));
            ui::card(ui, |ui| {
                for i in 0..plan.new.len() {
                    let (mut on, name) = (plan.new[i].on, plan.new[i].name.clone());
                    let main = desktop::is_primary(&plan.new[i]);
                    let text = if main { format!("{name} {}", t(MAIN)) } else { name };
                    if ui::check(ui, &mut on, &text).changed() {
                        let others = plan.new.iter().enumerate().any(|(k, p)| k != i && p.on);
                        if on || others {
                            plan.new[i].on = on;
                            if main && let Some(next) = plan.new.iter().position(|p| p.on) {
                                desktop::make_primary(&mut plan.new, next);
                            }
                        }
                    }
                }
            });
            ui.add_space(8.0);
            ui::step(ui, t(("2. Проверьте конфигурацию дисплеев.", "2. Verify the display configuration.")));
            ui::card(ui, |ui| {
                ui::note(ui, t((
                    "Перетащите дисплеи так, как они стоят на столе.",
                    "Drag the displays to match how they stand on your desk.",
                )));
                arrange(ui, &mut plan.new, &mut desk.place);
                ui.horizontal(|ui| {
                    let chosen = plan.new.get(desk.place).filter(|p| p.on && !desktop::is_primary(p));
                    let name = t(("Сделать основным", "Make this the primary display"));
                    if ui.add_enabled_ui(chosen.is_some(), |ui| ui::plain(ui, name)).inner.clicked() {
                        desktop::make_primary(&mut plan.new, desk.place);
                    }
                    let name = t(("Дублирование экранов в параметрах Windows", "Duplicate displays in Windows Settings"));
                    if ui::link(ui, name).clicked() {
                        open_uri("ms-settings:display");
                    }
                });
            });
        });
    }

    pub fn page_hdcp(&mut self, ui: &mut egui::Ui) {
        scroll(ui, |ui| {
            let (color, title, text) = match self.desk.hdcp {
                Some(true) => (
                    p().accent,
                    ("Видеоплата поддерживает HDCP.", "The graphics card supports HDCP."),
                    (
                        "Фильмы с защитой пойдут, если защиту понимает и сам дисплей.",
                        "Protected movies will play as long as the display supports it too.",
                    ),
                ),
                Some(false) => (
                    p().bad,
                    ("Видеоплата не поддерживает HDCP.", "The graphics card does not support HDCP."),
                    ("Фильмы с защитой могут не воспроизводиться.", "Protected movies may not play."),
                ),
                None => (
                    p().muted,
                    ("Состояние HDCP неизвестно.", "The HDCP state is unknown."),
                    ("Драйвер не ответил на запрос.", "The driver did not answer."),
                ),
            };
            ui::fact(ui, ui::LOCK, color, t(title), t(text));
            ui.add_space(8.0);
            ui::step(ui, t(("Подключённые дисплеи:", "Connected displays:")));
            for s in &self.desk.shown {
                let link = desktop::link(&s.out);
                let digital = link != "VGA";
                let text = if digital {
                    tr!(
                        "{link}: этот разъем передаёт HDCP. Поддержку в самом дисплее драйвер не сообщает.",
                        "{link}: this connector carries HDCP. The driver does not report support in the display itself."
                    )
                } else {
                    tr!("{link}: этот разъем не передаёт HDCP.", "{link}: this connector does not carry HDCP.")
                };
                ui::fact(ui, ui::DISPLAY, if digital { p().muted } else { p().bad }, &s.out.name, &text);
            }
        });
    }

    pub fn page_audio(&mut self, ui: &mut egui::Ui) {
        scroll(ui, |ui| {
            ui::step(ui, t((
                "1. Проверьте дисплеи, которые отображаются в настройках звука Windows как аудиоустройства:",
                "1. Verify the displays that appear as audio devices in the Windows sound settings:",
            )));
            if self.desk.audio.is_empty() {
                ui::note(ui, t(("Дисплеев со звуком сейчас нет.", "No displays with audio right now.")));
            }
            for name in &self.desk.audio {
                ui::fact(ui, ui::SOUND, p().accent, name, "NVIDIA High Definition Audio");
            }
            ui.add_space(8.0);
            ui::step(ui, t((
                "2. Сконфигурируйте устройства воспроизведения с помощью настроек звука Windows.",
                "2. Configure the playback devices in the Windows sound settings.",
            )));
            if ui::plain(ui, t(("Открыть панель настроек звука Windows...", "Open Windows Sound settings panel..."))).clicked() {
                let _ = std::process::Command::new("control").arg("mmsys.cpl").spawn();
            }
        });
    }

    pub fn page_gsync(&mut self, ui: &mut egui::Ui) {
        scroll(ui, |ui| {
            let can = self.desk.can_sync();
            if !can {
                ui::fact(
                    ui,
                    ui::INFO,
                    p().muted,
                    t(("Подключённые дисплеи не предлагают G-SYNC.", "The connected displays do not offer G-SYNC.")),
                    t((
                        "Если в мониторе есть FreeSync или Adaptive-Sync, включите его в меню самого монитора и откройте эту страницу снова.",
                        "If your monitor has FreeSync or Adaptive-Sync, turn it on in the monitor's own menu and open this page again.",
                    )),
                );
                ui.add_space(8.0);
            }
            ui::step(ui, t(("1. Применить следующие изменения:", "1. Apply the following changes:")));
            let Some((_, v)) = &mut self.desk.gsync else { return };
            ui::card(ui, |ui| {
                ui.add_enabled_ui(can, |ui| {
                    let mut on = *v != 0;
                    let text = t(("Включить G-SYNC, поддержка G-SYNC", "Enable G-SYNC, G-SYNC Compatible"));
                    if ui::check(ui, &mut on, text).changed() {
                        *v = u32::from(on);
                    }
                    ui.visuals_mut().indent_has_left_vline = false;
                    ui.spacing_mut().indent = 28.0;
                    ui.indent("modes", |ui| {
                        for (mode, name) in GSYNC.items().into_iter().skip(1) {
                            if ui.add_enabled_ui(*v != 0, |ui| ui::radio(ui, *v == mode, &name)).inner.clicked() {
                                *v = mode;
                            }
                        }
                    });
                });
            });
            ui.add_space(8.0);
            ui::step(ui, t(("Дисплеи:", "Displays:")));
            for s in &self.desk.shown {
                let (color, text) = match (s.sync.possible, s.sync.active) {
                    (_, true) => (p().accent, ("G-SYNC включён", "G-SYNC is on")),
                    (true, _) => (p().accent, ("Поддерживает G-SYNC", "Supports G-SYNC")),
                    _ => (p().muted, ("G-SYNC недоступен", "G-SYNC is not available")),
                };
                ui::fact(ui, ui::DISPLAY, color, &s.out.name, t(text));
            }
        });
    }

    pub fn page_physx(&mut self, ui: &mut egui::Ui) {
        let mut mark = self.marks[0];
        let mut changed = false;
        scroll(ui, |ui| {
            let n = self.desk.shown.len();
            ui::step(ui, t(("Конфигурация Surround", "Surround configuration")));
            let title = t(("Недостаточно дисплеев для режима Surround", "Not enough displays for Surround"));
            let ready = t(("Surround настраивается в NVIDIA App", "Surround is set up in the NVIDIA App"));
            let text = tr!(
                "Нужны три дисплея с одинаковым разрешением, сейчас подключено: {n}.",
                "It needs three displays with the same resolution, connected now: {n}."
            );
            ui::fact(ui, ui::DISPLAY, p().muted, if n < 3 { title } else { ready }, &text);
            ui.add_space(8.0);
            ui::step(ui, t(("Параметры PhysX", "PhysX settings")));
            ui::card(ui, |ui| {
                row(ui, ("Процессор:", "Processor:"), |ui| {
                    ui.label(t(("Автоматический выбор (рекомендуется)", "Auto-select (recommended)")))
                });
                ui::note(ui, t((
                    "Драйвер не даёт другим программам менять процессор PhysX. Сейчас его выбирает сам драйвер.",
                    "The driver does not let other programs change the PhysX processor, so it picks one itself.",
                )));
                ui.add_space(4.0);
                changed = ui::check(ui, &mut mark, t(PHYSX_SHOWN.name)).changed();
            });
        });
        if changed {
            self.set_mark(0, mark);
        }
    }

    pub fn page_preview(&mut self, ui: &mut egui::Ui) {
        const BIG: (usize, usize) = (640, 300);
        const SMALL: (usize, usize) = (66, 45);
        const ZOOM: f32 = 3.2;
        const AIM: (f32, f32) = (-0.18, 0.02);
        let mut jump = false;
        let look = &mut self.desk.look;
        let fine = match look.pick {
            Some(Taste::Mine(i)) => [1, 2, 3][i],
            Some(Taste::App) => 1,
            _ => 2,
        };
        let logo = look.logo.get_or_insert_with(logo::load).as_ref();
        if look.small.is_empty() {
            let draw = |n: usize| match logo {
                Some(logo) => Stage::new(logo, SMALL, n, ZOOM, AIM).draw(logo, 0.5),
                None => scene::cube(SMALL.0, SMALL.1, 0.62, n, 3.4, (0.42, 0.30)),
            };
            let load = |n: usize| ui.ctx().load_texture(format!("small{n}"), draw(n), egui::TextureOptions::NEAREST);
            look.small = [1, 4].map(load).to_vec();
        }
        let same = look.stage.as_ref().is_some_and(|s| s.0 == fine);
        if !same && let Some(logo) = logo {
            look.stage = Some((fine, Stage::new(logo, BIG, fine, 1.0, (0.0, 0.0))));
        }
        let id = egui::Id::unique("fine");
        let drawn = ui.data(|d| d.get_temp::<usize>(id));
        if !look.paused || look.big.is_none() || drawn != Some(fine) {
            if !look.paused {
                look.angle += ui.input(|i| i.stable_dt).min(0.1) * 0.9;
                ui.ctx().request_repaint_after(Duration::from_millis(16));
            }
            let image = match (logo, &look.stage) {
                (Some(logo), Some((_, stage))) => stage.draw(logo, look.angle),
                _ => scene::cube(BIG.0, BIG.1, look.angle, fine, 1.0, (0.0, 0.0)),
            };
            look.big = Some(ui.ctx().load_texture("big", image, egui::TextureOptions::LINEAR));
            ui.data_mut(|d| d.insert_temp(id, fine));
        }        scroll(ui, |ui| {
            ui::card(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(SMALL.0 as f32 * 2.0);
                        for (i, name) in [("Производительность:", "Performance:"), ("Качество:", "Quality:")].into_iter().enumerate() {
                            ui.add(egui::Label::new(t(name)).extend());
                            let size = vec2(SMALL.0 as f32, SMALL.1 as f32) * 2.0;
                            ui.add(Image::new((look.small[i].id(), size)).corner_radius(8));
                        }
                        ui.add_space(2.0);
                        let text = if look.paused { ("Продолжить", "Resume") } else { ("Пауза", "Pause") };
                        if ui::plain(ui, t(text)).clicked() {
                            look.paused = !look.paused;
                        }
                    });
                    ui.add_space(16.0);
                    ui.vertical(|ui| {
                        ui.label(t(("Просмотр:", "Preview:")));
                        if let Some(big) = &look.big {
                            let w = ui.available_width().min(BIG.0 as f32);
                            ui.add(Image::new((big.id(), vec2(w, w * BIG.1 as f32 / BIG.0 as f32))).corner_radius(10));
                        }
                    });
                });
            });
            ui.add_space(4.0);
            ui::card(ui, |ui| {
                let mine = matches!(look.pick, Some(Taste::Mine(_)));
                let text = t(("Настройки согласно 3D-приложению", "Let the 3D application decide"));
                if ui::radio(ui, look.pick == Some(Taste::App), text).clicked() {
                    look.pick = Some(Taste::App);
                }
                ui.horizontal(|ui| {
                    let text = t(("Расширенные настройки 3D-изображений", "Use the advanced 3D image settings"));
                    if ui::radio(ui, look.pick == Some(Taste::Advanced), text).clicked() {
                        look.pick = Some(Taste::Advanced);
                    }
                    ui.add_space(8.0);
                    jump = ui::link(ui, t(("Перейти", "Take me there"))).clicked();
                });
                let text = t(("Пользовательские настройки с упором на:", "Use my preference emphasizing:"));
                if ui::radio(ui, mine, text).clicked() {
                    look.pick = Some(Taste::Mine(look.level));
                }
                ui.horizontal(|ui| {
                    ui.add_space(28.0);
                    let names = LEVELS.map(t);
                    if let Some(i) = ui::segmented(ui, &names, if mine { look.level } else { usize::MAX }) {
                        look.level = i;
                        look.pick = Some(Taste::Mine(i));
                    }
                });
                if let Some(Taste::Mine(i)) = look.pick {
                    ui.add_space(4.0);
                    let list = TASTES.map(|(id, v)| {
                        let d = &DEFS[settings::index(id)];
                        format!("{}: {}", t(d.name), d.label(v[i]))
                    });
                    ui::note(ui, &list.join(". "));
                }
            });
        });
        if jump {
            self.go(Page::Settings3d);
        }
    }
}

fn still<T>(ui: &mut egui::Ui, width: f32, text: &str) -> Option<T> {
    ui::drop_button(ui, false, width, text);
    None
}

pub fn open_uri(uri: &str) {
    let _ = std::process::Command::new("explorer").arg(uri).spawn();
}

fn arrange(ui: &mut egui::Ui, places: &mut [Place], chosen: &mut usize) {
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 230.0), Sense::hover());
    ui.painter().rect_filled(area, 8, if ui::light() { p().hover } else { p().bg });
    ui.painter().rect_stroke(area, 8, Stroke::new(1.0, p().line), StrokeKind::Inside);
    let on: Vec<usize> = (0..places.len()).filter(|i| places[*i].on).collect();
    let id = ui.scope_id().with("arrange");
    let frame = |places: &[Place]| {
        let mut all = Rect::NOTHING;
        for i in &on {
            let q = &places[*i];
            all = all.union(Rect::from_min_size(pos2(q.x as f32, q.y as f32), vec2(q.width as f32, q.height as f32)));
        }
        all
    };
    let held = ui.data(|d| d.get_temp::<Option<Rect>>(id)).flatten();
    let all = held.unwrap_or_else(|| frame(places));
    let k = ((area.width() - 80.0) / all.width()).min((area.height() - 56.0) / all.height()).min(0.09);
    let corner = area.center() - all.size() * k / 2.0;
    let mut hold = None;
    for (n, i) in on.iter().enumerate() {
        let q = places[*i].clone();
        let min = corner + (pos2(q.x as f32, q.y as f32) - all.min) * k;
        let rect = Rect::from_min_size(min, vec2(q.width as f32, q.height as f32) * k);
        let r = ui.interact(rect, id.with(i), Sense::click_and_drag());
        if r.clicked() || r.drag_started() {
            *chosen = *i;
        }
        if r.dragged() {
            hold = Some(all);
            let far = r.total_drag_delta().unwrap_or_default() / k;
            let from = ui.data(|d| d.get_temp::<(i32, i32)>(id.with("from"))).unwrap_or((q.x, q.y));
            (places[*i].x, places[*i].y) = (from.0 + far.x as i32, from.1 + far.y as i32);
            ui.data_mut(|d| d.insert_temp(id.with("from"), from));
        }
        if r.drag_stopped() {
            ui.data_mut(|d| d.remove::<(i32, i32)>(id.with("from")));
            let main = places.iter().position(desktop::is_primary).unwrap_or(*i);
            desktop::snap(places, *i);
            desktop::make_primary(places, main);
        }
        let screen = rect.shrink(4.0);
        ui.painter().with_clip_rect(area).rect_filled(rect.shrink(1.0), 5, p().edge);
        ui::scene(&ui.painter().with_clip_rect(area), screen, if *chosen == *i { 1.0 } else { 0.6 });
        if *chosen == *i {
            ui.painter().with_clip_rect(area).rect_stroke(rect.shrink(1.0), 5, Stroke::new(2.0, p().accent), StrokeKind::Inside);
        }
        let label = format!("{}", n + 1);
        ui.painter().with_clip_rect(area).text(screen.center() - vec2(0.0, 8.0), Align2::CENTER_CENTER, label, ui::title(26.0), Color32::WHITE);
        let main = if desktop::is_primary(&places[*i]) { t(MAIN) } else { "" };
        let name = format!("{} {main}", q.name);
        ui.painter().with_clip_rect(area).text(screen.center() + vec2(0.0, 16.0), Align2::CENTER_CENTER, name, ui::regular(12.0), Color32::WHITE);
    }
    ui.data_mut(|d| d.insert_temp(id, hold));
}
