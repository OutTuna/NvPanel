use crate::color::{self, Color, NEUTRAL};
use crate::display::{self, Monitor, Output};
use crate::lang::{self, t, tr};
use crate::menu;
use crate::nvapi::{setting_values, Res, Session, Source};
use crate::settings::{self, Kind, Snapshot, Target, DEFS, FPS_MAX, FPS_MIN};
use crate::ui::{self, Fit, Lead};
use eframe::egui::epaint::Hsva;
use eframe::egui::{self, Color32, Frame, RichText};
use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const CONFIRM: Duration = Duration::from_secs(15);
const MAX_HITS: usize = 200;
const CANCEL: lang::Text = ("Отменить", "Cancel");
const DEFAULTS: lang::Text = ("Вернуть стандартные", "Restore defaults");
const REFRESH: lang::Text = ("Обновить", "Refresh");
const GROUPS: &[(lang::Text, &[usize])] = &[
    (("Отклик и частота кадров", "Latency and frame rate"), &[5, 4, 6, 7]),
    (("Производительность", "Performance"), &[8, 9]),
    (("Сглаживание", "Antialiasing"), &[1, 2, 3]),
    (("Текстуры", "Textures"), &[0, 10, 11, 12, 13]),
];

#[derive(PartialEq, Clone, Copy)]
enum Page {
    Settings3d,
    Color,
    Screen,
    More,
}

struct ColorPage {
    out: Output,
    base: color::State,
    start: Color,
    cur: Color,
}

struct Trial {
    id: u32,
    old: u32,
    new: u32,
    until: Instant,
}

pub struct App {
    page: Page,
    status: Option<(bool, String)>,
    status_since: Option<(String, f64)>,
    profiles: Vec<String>,
    recent: Vec<String>,
    query: String,
    hits: Vec<String>,
    target: Target,
    apps: Vec<String>,
    now: Snapshot,
    defaults: Vec<Option<u32>>,
    edits: BTreeMap<usize, Option<u32>>,
    monitors: Vec<Monitor>,
    outputs: Vec<Output>,
    color: Option<ColorPage>,
    trial: Option<Trial>,
    restore: Option<PathBuf>,
}

fn recent_file() -> PathBuf {
    settings::data_dir().join("recent.txt")
}

impl App {
    pub fn new(ctx: &egui::Context) -> Self {
        ui::style(ctx);
        let recent = std::fs::read_to_string(recent_file())
            .map(|t| t.lines().filter(|l| !l.is_empty()).map(String::from).collect())
            .unwrap_or_default();
        let mut a = App {
            page: Page::Settings3d,
            status: None,
            status_since: None,
            profiles: Vec::new(),
            recent,
            query: String::new(),
            hits: Vec::new(),
            target: Target::Global,
            apps: Vec::new(),
            now: vec![None; DEFS.len()],
            defaults: vec![None; DEFS.len()],
            edits: BTreeMap::new(),
            monitors: Vec::new(),
            outputs: Vec::new(),
            color: None,
            trial: None,
            restore: None,
        };
        a.reload_profiles();
        a.defaults = DEFS.iter().map(|d| setting_values(d.id).ok().map(|v| v.0)).collect();
        a.open(Target::Global);
        a
    }

    fn report<T>(&mut self, r: Res<T>) -> Option<T> {
        match r {
            Ok(v) => Some(v),
            Err(e) => {
                self.status = Some((false, e.to_string()));
                None
            }
        }
    }

    fn say(&mut self, text: impl Into<String>) {
        self.status = Some((true, text.into()));
    }

    fn reload_profiles(&mut self) {
        let r = Session::open().and_then(|s| s.profiles());
        if let Some(p) = self.report(r) {
            self.profiles = p.into_iter().map(|p| p.name).collect();
            self.profiles.sort_by_key(|n| n.to_lowercase());
        }
    }

    fn open(&mut self, t: Target) {
        if !self.edits.is_empty() {
            self.status = Some((false, tr!("Сначала примени или отмени изменения", "Apply or cancel your changes first")));
            return;
        }
        let r = (|| {
            let s = Session::open()?;
            let p = t.find(&s)?;
            let apps = if t == Target::Global { Vec::new() } else { s.apps(p)? };
            Ok((settings::read_all(&s, p)?, apps))
        })();
        if let Some((now, apps)) = self.report(r) {
            if let Target::Profile(n) = &t {
                self.recent.retain(|x| x != n);
                self.recent.insert(0, n.clone());
                self.recent.truncate(12);
                let _ = std::fs::create_dir_all(settings::data_dir());
                let _ = std::fs::write(recent_file(), self.recent.join("\n"));
            }
            (self.now, self.apps, self.target) = (now, apps, t);
        }
    }

    fn search(&mut self) {
        let q = self.query.trim().to_lowercase();
        self.hits.clear();
        if q.is_empty() {
            return;
        }
        if q.ends_with(".exe") {
            let found = Session::open().and_then(|s| match s.by_exe(&q)? {
                Some(p) => Ok(Some(s.info(p)?.name)),
                None => Ok(None),
            });
            self.hits.extend(found.ok().flatten());
        }
        let hits: Vec<_> =
            self.profiles.iter().filter(|n| n.to_lowercase().contains(&q)).take(MAX_HITS).cloned().collect();
        self.hits.extend(hits);
        self.hits.dedup();
    }

    fn apply(&mut self) {
        let list: Vec<_> = self.edits.iter().map(|(i, v)| (*i, *v)).collect();
        let r = settings::apply(&self.target, &list);
        if let Some(now) = self.report(r) {
            self.now = now;
            self.edits.clear();
            self.say(tr!("Применено и проверено. Если игра открыта, перезапусти её.", "Applied and verified. Restart the game if it is running."));
        }
    }

    fn edit(&mut self, i: usize, v: Option<u32>) {
        let cur = self.now[i];
        let own = cur.filter(|c| c.source == Source::Own).map(|c| c.value);
        if v == own {
            self.edits.remove(&i);
        } else {
            self.edits.insert(i, v);
        }
    }

    fn load_monitors(&mut self) {
        let r = display::monitors();
        if let Some(m) = self.report(r) {
            self.monitors = m;
        }
    }

    fn end_trial(&mut self, keep: bool) {
        if let Some(t) = self.trial.take() {
            let r = display::set_scaling(t.id, if keep { t.new } else { t.old }, display::PERSIST);
            if self.report(r).is_some() {
                self.say(crate::lang::t(if keep {
                    ("Масштабирование сохранено", "Scaling saved")
                } else {
                    ("Вернул прежнее масштабирование", "Previous scaling restored")
                }));
            }
            self.load_monitors();
        }
    }

    fn set_language(&mut self, en: bool) {
        lang::set(en);
        self.status = None;
        let menu = if menu::installed() { menu::install() } else { Ok(()) };
        if let Err(e) = lang::save().and(menu) {
            self.status = Some((false, e.to_string()));
        }
    }

    fn color_dirty(&self) -> bool {
        self.color.as_ref().is_some_and(|c| c.cur != c.start)
    }

    fn load_color(&mut self, path: Option<&str>) {
        self.outputs = display::outputs();
        self.color = None;
        let pos = path.and_then(|p| self.outputs.iter().position(|o| o.path == p)).unwrap_or(0);
        let Some(out) = self.outputs.get(pos).cloned() else { return };
        let r = color::read(&out.gdi);
        if let Some(base) = self.report(r) {
            let start = color::positions(&base, color::saved().get(&out.path));
            self.color = Some(ColorPage { out, base, start, cur: start });
        }
    }

    fn color_move(&mut self, to: Color) {
        let Some(c) = &mut self.color else { return };
        match color::change(&c.out.gdi, &c.cur, &to) {
            Ok(()) => {
                c.cur = to;
                self.status = None;
            }
            Err(e) => self.status = Some((false, e.to_string())),
        }
    }

    fn color_cancel(&mut self) {
        if !self.color_dirty() {
            return;
        }
        if let Some(c) = &mut self.color {
            c.cur = c.start;
            let r = color::restore(&c.out.gdi, &c.base);
            self.report(r);
        }
    }

    fn color_save(&mut self) {
        let Some(c) = &self.color else { return };
        let (out, cur) = (c.out.clone(), c.cur);
        if let Err(e) = color::save(&out, cur) {
            self.status = Some((false, e.to_string()));
            return;
        }
        self.load_color(Some(&out.path));
        self.say(tr!("Цвет сохранён", "Color saved"));
    }

    fn go(&mut self, page: Page) {
        if self.page == page {
            return;
        }
        self.page = page;
        match page {
            Page::Screen => self.load_monitors(),
            Page::Color if !self.color_dirty() => self.load_color(None),
            _ => {}
        }
    }

    fn go_target(&mut self, to: Target) {
        self.page = Page::Settings3d;
        if self.edits.is_empty() || self.target != to {
            self.open(to);
        }
    }

    fn choose_exe(&mut self) {
        let Some(f) = rfd::FileDialog::new().add_filter(t(("Программы", "Programs")), &["exe"]).pick_file() else {
            return;
        };
        let r = settings::profile_for_exe(&f);
        if let Some(n) = self.report(r) {
            if !self.profiles.contains(&n) {
                self.reload_profiles();
            }
            self.go_target(Target::Profile(n));
        }
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        let (mut page, mut target, mut english, mut choose) = (None, None, None, false);
        egui::Panel::bottom("side-pages").frame(Frame::new()).show_separator_line(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui::divider(ui);
            for (p, icon, x) in [
                (Page::Color, ui::COLOR, ("Цвет", "Color")),
                (Page::Screen, ui::SCREEN, ("Масштабирование", "Scaling")),
                (Page::More, ui::GEAR, ("Ещё", "More")),
            ] {
                if ui::nav(ui, self.page == p, Lead::Icon(icon), t(x)) {
                    page = Some(p);
                }
            }
            ui.add_space(10.0);
            let languages = [(0, "RU".to_string()), (1, "EN".to_string())];
            english = ui::segmented(ui, &languages, Some(lang::en().into()), false);
        });
        egui::CentralPanel::no_frame().show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let edit = egui::TextEdit::singleline(&mut self.query)
                .prefix(RichText::new(ui::SEARCH).font(ui::glyph(13.0)).color(ui::MUTED))
                .hint_text(t(("Найти игру или cs2.exe", "Find a game or cs2.exe")))
                .background_color(ui::CARD)
                .margin(egui::Margin::symmetric(10, 7))
                .desired_width(f32::INFINITY);
            if ui.add(edit).changed() {
                self.search();
            }
            ui.add_space(8.0);
            let on_3d = self.page == Page::Settings3d;
            let global = on_3d && self.target == Target::Global;
            if ui::nav(ui, global, Lead::Icon(ui::GLOBE), t(("Общие настройки", "Global settings"))) {
                target = Some(Target::Global);
            }
            choose = ui::nav(ui, false, Lead::Icon(ui::ADD), t(("Выбрать .exe…", "Choose .exe…")));
            let searching = !self.query.trim().is_empty();
            let list = if searching { &self.hits } else { &self.recent };
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                ui::note(ui, &match (searching, list.len()) {
                    (true, 0) => tr!("Ничего не найдено", "Nothing found"),
                    (true, MAX_HITS..) => tr!("Первые {MAX_HITS}, уточни запрос", "First {MAX_HITS}, refine the search"),
                    (true, n) => tr!("Найдено: {n}", "Found: {n}"),
                    (false, 0) => tr!("Здесь появятся недавние игры", "Recent games will appear here"),
                    (false, _) => tr!("Недавние", "Recent"),
                });
            });
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                for n in list {
                    let on = on_3d && matches!(&self.target, Target::Profile(x) if x == n);
                    let letter = n.chars().find(|c| c.is_alphanumeric()).unwrap_or('?').to_ascii_uppercase();
                    if ui::nav(ui, on, Lead::Letter(letter), n) {
                        target = Some(Target::Profile(n.clone()));
                    }
                }
            });
        });
        if let Some(p) = page {
            self.go(p);
        }
        if let Some(x) = target {
            self.go_target(x);
        }
        if let Some(en) = english.map(|v| v == 1).filter(|en| *en != lang::en()) {
            self.set_language(en);
        }
        if choose {
            self.choose_exe();
        }
    }

    fn row(&mut self, ui: &mut egui::Ui, i: usize) {
        const CONTROL: f32 = 372.0;
        let d = &DEFS[i];
        let cur = self.now[i];
        let edited = self.edits.get(&i).copied();
        let global = self.target == Target::Global;
        let as_global = t(("Как в общих", "Same as global"));
        let inherit = match cur {
            Some(c) if c.source == Source::Nvidia => {
                format!("{}: {}", t(("От NVIDIA", "NVIDIA's choice")), d.label(c.value))
            }
            Some(c) if c.source == Source::Global => format!("{as_global}: {}", d.label(c.value)),
            Some(_) if !global => as_global.to_string(),
            _ => {
                let name = if global { t(("По умолчанию", "Default")) } else { as_global };
                self.defaults[i].map_or_else(|| name.to_string(), |v| format!("{name}: {}", d.label(v)))
            }
        };
        let own = match edited {
            Some(v) => v,
            None => cur.filter(|c| c.source == Source::Own).map(|c| c.value),
        };
        let inherited = match cur {
            Some(c) if c.source != Source::Own => Some(c.value),
            Some(_) if !global => None,
            _ => self.defaults[i],
        };
        let shown = own.or(inherited);
        let mut hint = t(d.hint).to_string();
        if own.is_none() && cur.is_some_and(|c| c.source == Source::Nvidia) {
            hint.push_str(t((" Сейчас так решила NVIDIA.", " Currently NVIDIA's choice.")));
        }

        let mut pick = None;
        ui::row(ui, CONTROL, t(d.name), edited.is_some(), &hint, |ui| {
            let items: Vec<(u32, String)> = match &d.kind {
                Kind::Choice(c) => c.iter().map(|(v, x)| (*v, t(*x).to_string())).collect(),
                Kind::Aniso => [0, 2, 4, 8, 16].map(|v| (v, d.label(v))).to_vec(),
                Kind::Latency => (0..3).map(|v| (v, d.label(v))).collect(),
                Kind::Fps => vec![(0, d.label(0)), (1, t(("Лимит", "Limit")).to_string())],
            };
            let fps = matches!(d.kind, Kind::Fps);
            if ui::segmented_width(ui, &items) <= CONTROL - 40.0 {
                let on = if fps { shown.map(|v| v.min(1)) } else { shown };
                pick = ui::segmented(ui, &items, on, own.is_some()).map(Some);
                if fps && pick == Some(Some(1)) {
                    pick = Some(Some(shown.filter(|v| *v > 0).unwrap_or(144)));
                }
            } else {
                let text = match own {
                    Some(v) => RichText::new(d.label(v)).color(ui::ACCENT_TEXT),
                    None => RichText::new(&inherit).color(ui::MUTED),
                };
                egui::ComboBox::from_id_salt(("row", i)).width(290.0).truncate().selected_text(text).show_ui(ui, |ui| {
                    if ui.selectable_label(own.is_none(), &inherit).clicked() {
                        pick = Some(None);
                    }
                    for (v, x) in &items {
                        if ui.selectable_label(own == Some(*v), x).clicked() {
                            pick = Some(Some(*v));
                        }
                    }
                });
            }
            if ui::icon_button(ui, own.is_some(), ui::UNDO, &inherit) {
                pick = Some(None);
            }
            if let (true, Some(mut v)) = (fps, own.filter(|v| *v > 0))
                && ui.add(egui::DragValue::new(&mut v).range(FPS_MIN..=FPS_MAX).suffix(" FPS")).changed()
            {
                pick = Some(Some(v));
            }
            if fps {
                return;
            }
            match shown {
                Some(v) if !items.iter().any(|x| x.0 == v) => ui::note(ui, &d.label(v)),
                None => ui::note(ui, as_global),
                _ => {}
            }
        });
        if let Some(v) = pick {
            self.edit(i, v);
        }
    }

    fn page_3d(&mut self, ui: &mut egui::Ui) {
        let n = self.edits.len();
        if n > 0 {
            let text = tr!("Не применено: {n}", "Not applied: {n}");
            match action_bar(ui, &text, t(("Применить", "Apply"))) {
                Some(true) => self.apply(),
                Some(false) => {
                    self.edits.clear();
                    self.status = None;
                }
                None => {}
            }
        }
        content().show(ui, |ui| {
            let (title, about) = match &self.target {
                Target::Global => (
                    t(("Общие настройки", "Global settings")).to_string(),
                    t((
                        "Действуют на все игры, если у игры нет своего значения.",
                        "Used by every game that has no value of its own.",
                    ))
                    .to_string(),
                ),
                Target::Profile(n) => (n.clone(), self.apps.join(", ")),
            };
            let any_own = self.now.iter().flatten().any(|v| v.source == Source::Own);
            let hint = t((
                "Уберёт все свои значения из этого списка. Нужно ещё нажать «Применить».",
                "Removes all your values from this list. You still need to press “Apply”.",
            ));
            if header(ui, &title, &about, Some((any_own, t(DEFAULTS), hint))) {
                self.edits.clear();
                (0..DEFS.len()).for_each(|i| self.edit(i, None));
            }
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                for (name, rows) in GROUPS {
                    ui::section(ui, t(*name));
                    ui::card(ui, |ui| {
                        for (k, i) in rows.iter().enumerate() {
                            if k > 0 {
                                ui::divider(ui);
                            }
                            self.row(ui, *i);
                        }
                    });
                }
                ui.add_space(24.0);
            });
        });
    }

    fn page_screen(&mut self, ui: &mut egui::Ui) {
        let mut pick = None;
        content().show(ui, |ui| {
            let about = t((
                "Как видеокарта растягивает картинку, если разрешение игры меньше разрешения монитора.",
                "How the GPU stretches the picture when a game runs below the monitor's resolution.",
            ));
            if header(ui, t(("Масштабирование", "Scaling")), about, Some((true, t(REFRESH), ""))) {
                self.load_monitors();
            }
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                for m in &self.monitors {
                    ui::section(ui, &m.name);
                    ui::card(ui, |ui| {
                        ui::note(ui, &format!(
                            "{}×{}, {:.0} {}. {}: {}",
                            m.width,
                            m.height,
                            m.refresh_mhz as f32 / 1000.0,
                            t(("Гц", "Hz")),
                            t(("Сейчас", "Now")),
                            display::mode_name(m.scaling)
                        ));
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            let w = (ui.available_width() - 30.0) / 4.0;
                            for (v, x) in display::MODES {
                                let aspect = m.width as f32 / m.height.max(1) as f32;
                                let size = egui::vec2(w, 150.0);
                                let on = fit(*v).is_some() && fit(*v) == fit(m.scaling);
                                let shape = fit(*v).unwrap_or(Fit::Full);
                                if ui::fit_tile(ui, size, aspect, shape, t(*x), on, *v == m.scaling) && *v != m.scaling {
                                    pick = Some((m.id, m.scaling, *v));
                                }
                            }
                        });
                    });
                }
                ui.add_space(8.0);
                ui::note(ui, t((
                    "На рисунках игра 4:3 с кругом посередине. После выбора будет 15 секунд, чтобы подтвердить режим.",
                    "The pictures show a 4:3 game with a circle in the middle. You get 15 seconds to confirm a new mode.",
                )));
                ui.add_space(24.0);
            });
        });
        if let Some((id, old, new)) = pick {
            let r = display::set_scaling(id, new, display::TEMPORARY);
            if self.report(r).is_some() {
                self.trial = Some(Trial { id, old, new, until: Instant::now() + CONFIRM });
            }
            self.load_monitors();
        }
    }

    fn page_color(&mut self, ui: &mut egui::Ui) {
        let dirty = self.color_dirty();
        if dirty {
            match action_bar(ui, t(("Цвет не сохранён", "Color is not saved")), t(("Сохранить", "Save"))) {
                Some(true) => self.color_save(),
                Some(false) => self.color_cancel(),
                None => {}
            }
        }
        let (mut open, mut to, mut reload) = (None, None, false);
        content().show(ui, |ui| {
            let about = t((
                "Меняется сразу на экране. Без сохранения вернётся прежний цвет.",
                "Changes show on screen at once. Without saving, the previous color comes back.",
            ));
            let title = t(("Цвет", "Color"));
            let Some(c) = &self.color else {
                reload = header(ui, title, about, Some((true, t(REFRESH), "")));
                return;
            };
            if header(ui, title, about, Some((c.cur != NEUTRAL, t(DEFAULTS), ""))) {
                to = Some(NEUTRAL);
            }
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.add_space(12.0);
                let items: Vec<_> = self.outputs.iter().enumerate().map(|(i, o)| (i as u32, o.name.clone())).collect();
                let now = self.outputs.iter().position(|o| o.path == c.out.path).map(|i| i as u32);
                ui.add_enabled_ui(!dirty, |ui| {
                    if ui::segmented_width(ui, &items) <= ui.available_width() {
                        open = ui::segmented(ui, &items, now, false);
                    } else {
                        egui::ComboBox::from_id_salt("monitor").width(330.0).selected_text(&c.out.name).show_ui(ui, |ui| {
                            for (i, name) in &items {
                                if ui.selectable_label(now == Some(*i), name).clicked() {
                                    open = Some(*i);
                                }
                            }
                        });
                    }
                });
                open = open.filter(|i| Some(*i) != now);

                let mut v = c.cur;
                ui::section(ui, t(("Драйвер NVIDIA", "NVIDIA driver")));
                ui::card(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 12.0;
                    let gray = Color32::from_gray(120);
                    let vivid = Color32::from_rgb(255, 72, 40);
                    let name = (("Насыщенность", "Digital vibrance"), ("Digital Vibrance", ""));
                    color_row(ui, name, &mut v.vibrance, 0..=100, 50, "%", |x| gray.lerp_to_gamma(vivid, x));
                    let name = (("Оттенок", "Hue"), ("", ""));
                    color_row(ui, name, &mut v.hue, 0..=359, 0, "°", |x| Hsva::new(x, 0.72, 0.92, 1.0).into());
                });
                ui::section(ui, t(("Яркость и гамма", "Brightness and gamma")));
                ui::card(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 12.0;
                    let gray = |x: f32| Color32::from_gray((x.clamp(0.0, 1.0) * 255.0) as u8);
                    let name = (("Яркость", "Brightness"), ("", ""));
                    color_row(ui, name, &mut v.brightness, 0..=100, 50, "%", |x| gray(0.08 + x * 0.88));
                    let name = (("Контрастность", "Contrast"), ("", ""));
                    color_row(ui, name, &mut v.contrast, 0..=100, 50, "%", |x| {
                        gray(0.5 + if (x * 24.0) as u32 % 2 == 0 { x * 0.45 } else { x * -0.45 })
                    });
                    let name = (("Гамма", "Gamma"), ("", ""));
                    color_row(ui, name, &mut v.gamma, 30..=280, 100, "", |x| gray(0.4f32.powf(1.0 / (0.3 + x * 2.5))));
                    ui::divider(ui);
                    ui.horizontal(|ui| {
                        ui::curve(ui, 132.0, &c.cur.ramp()[0]);
                        ui.add_space(8.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 6.0;
                            ui::note(ui, t((
                                "Проверка: все ступени должны различаться, и светлые, и тёмные.",
                                "Check: every step should be visible, both light and dark.",
                            )));
                            let steps: Vec<_> = (0..12).map(|i| gray(i as f32 / 11.0)).collect();
                            ui::patches(ui, 30.0, &steps);
                            let dark: Vec<_> = (0..12).map(|i| Color32::from_gray(i * 5)).collect();
                            ui::patches(ui, 30.0, &dark);
                            let hues: Vec<_> = (0..12).map(|i| Hsva::new(i as f32 / 12.0, 0.6, 0.85, 1.0).into()).collect();
                            ui::patches(ui, 30.0, &hues);
                        });
                    });
                });
                ui.add_space(12.0);
                ui::card(ui, |ui| {
                    let text = t(("Возвращать сохранённый цвет при входе в Windows", "Re-apply the saved color at Windows sign-in"));
                    let hint = t((
                        "Без этого яркость, контрастность и гамма сбросятся после перезагрузки.",
                        "Without it brightness, contrast and gamma are lost after a restart.",
                    ));
                    ui::row(ui, 60.0, text, false, hint, |ui| {
                        let mut on = color::autostart();
                        if ui::toggle(ui, &mut on, text)
                            && let Err(e) = color::set_autostart(on)
                        {
                            self.status = Some((false, e.to_string()));
                        }
                    });
                });
                ui.add_space(24.0);
                if v != c.cur {
                    to = Some(v);
                }
            });
        });
        if reload {
            self.load_color(None);
        }
        if let Some(path) = open.and_then(|i| self.outputs.get(i as usize)).map(|o| o.path.clone()) {
            self.load_color(Some(&path));
        }
        if let Some(v) = to {
            self.color_move(v);
        }
    }

    fn page_more(&mut self, ui: &mut egui::Ui) {
        content().show(ui, |ui| {
            header(ui, t(("Ещё", "More")), "", None);
            ui.add_space(12.0);
            ui::card(ui, |ui| {
                let name = t(("Меню рабочего стола", "Desktop menu"));
                let hint = t((
                    "Открывать панель правой кнопкой мыши по рабочему столу.",
                    "Open the panel from the desktop right-click menu.",
                ));
                ui::row(ui, 60.0, name, false, hint, |ui| {
                    let mut on = menu::installed();
                    if ui::toggle(ui, &mut on, name) {
                        match if on { menu::install() } else { menu::uninstall() } {
                            Ok(()) => self.say(t(if on {
                                ("Пункт добавлен", "Menu entry added")
                            } else {
                                ("Пункт убран", "Menu entry removed")
                            })),
                            Err(e) => self.status = Some((false, tr!("Меню: {e}", "Menu: {e}"))),
                        }
                    }
                });
                ui::divider(ui);
                let hint = t((
                    "Перед первым изменением панель сохраняет все профили драйвера в файл.",
                    "Before the first change the panel saves all driver profiles to a file.",
                ));
                let dir = settings::data_dir().join("backups");
                ui::row(ui, 350.0, t(("Бэкапы", "Backups")), false, hint, |ui| {
                    if ui.button(t(("Восстановить из файла…", "Restore from file…"))).clicked() {
                        self.restore = rfd::FileDialog::new()
                            .add_filter(t(("Профили NVIDIA", "NVIDIA profiles")), &["nvdrs"])
                            .set_directory(&dir)
                            .pick_file();
                    }
                    if ui.button(t(("Открыть папку", "Open folder"))).clicked() {
                        let _ = std::fs::create_dir_all(&dir);
                        let _ = std::process::Command::new("explorer").arg(&dir).spawn();
                    }
                });
            });
            ui.add_space(12.0);
            let version = env!("CARGO_PKG_VERSION");
            ui::note(ui, &tr!(
                "NvPanel {version}. Неофициальная программа, не связана с NVIDIA.",
                "NvPanel {version}. Unofficial, not affiliated with NVIDIA."
            ));
        });
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        if let Some(x) = &self.trial {
            let left = x.until.saturating_duration_since(Instant::now());
            let mut answer = left.is_zero().then_some(false);
            dialog("trial").show(ctx, |ui| {
                ui.set_width(380.0);
                ui.heading(t(("Оставить такое масштабирование?", "Keep this scaling?")));
                let secs = left.as_secs() + 1;
                ui::note(ui, &tr!("Верну прежнее через {secs} с", "Reverting in {secs} s"));
                answer = answer.or(answers(ui, t(("Оставить", "Keep")), t(("Вернуть", "Revert"))));
            });
            ctx.request_repaint_after(Duration::from_millis(200));
            if let Some(keep) = answer {
                self.end_trial(keep);
            }
        }
        if let Some(f) = self.restore.clone() {
            let mut answer = None;
            dialog("restore").show(ctx, |ui| {
                ui.set_width(440.0);
                ui.heading(t(("Восстановить профили?", "Restore the profiles?")));
                ui.label(t((
                    "Настройки всех игр и общие заменятся на сохранённые в файле:",
                    "Global and per-game settings will be replaced with the ones in this file:",
                )));
                ui::note(ui, &f.display().to_string());
                answer = answers(ui, t(("Восстановить", "Restore")), t(CANCEL));
            });
            if let Some(yes) = answer {
                self.restore = None;
                if yes {
                    let r = settings::restore(&f);
                    if self.report(r).is_some() {
                        self.edits.clear();
                        self.reload_profiles();
                        self.open(Target::Global);
                        self.say(t(("Профили восстановлены", "Profiles restored")));
                    }
                }
            }
        }
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        const SHOW: f64 = 6.0;
        let now = ui.input(|i| i.time);
        let Some((ok, text)) = self.status.clone() else {
            self.status_since = None;
            return;
        };
        let since = match &self.status_since {
            Some((old, at)) if *old == text => *at,
            _ => now,
        };
        self.status_since = Some((text.clone(), since));
        if ok && now - since > SHOW {
            self.status = None;
            return;
        }
        if ok {
            ui.ctx().request_repaint_after(Duration::from_secs_f64(SHOW - (now - since) + 0.1));
        }
        let frame = Frame::new().fill(ui::BG).inner_margin(egui::Margin::symmetric(28, 10));
        egui::Panel::bottom("status").frame(frame).show_separator_line(false).show(ui, |ui| {
            ui.horizontal(|ui| {
                let (icon, color) = if ok { (ui::CHECK, ui::ACCENT) } else { (ui::WARN, ui::BAD) };
                ui.label(RichText::new(icon).font(ui::glyph(14.0)).color(color));
                ui.add(egui::Label::new(RichText::new(text).color(if ok { ui::TEXT } else { ui::BAD })).wrap());
            });
        });
    }

    fn draw(&mut self, ui: &mut egui::Ui) {
        let frame = Frame::new().fill(ui::SIDE).inner_margin(egui::Margin::symmetric(10, 14));
        egui::Panel::left("side").exact_size(240.0).resizable(false).frame(frame).show_separator_line(false).show(ui, |ui| {
            self.sidebar(ui);
        });
        self.status_bar(ui);
        match self.page {
            Page::Settings3d => self.page_3d(ui),
            Page::Color => self.page_color(ui),
            Page::Screen => self.page_screen(ui),
            Page::More => self.page_more(ui),
        }
        let ctx = ui.ctx().clone();
        self.dialogs(&ctx);
    }
}

fn fit(mode: u32) -> Option<Fit> {
    match mode {
        1 | 2 => Some(Fit::Full),
        5 | 6 => Some(Fit::Aspect),
        3 | 7 => Some(Fit::Center),
        8 => Some(Fit::Integer),
        _ => None,
    }
}

fn content() -> egui::CentralPanel {
    let margin = egui::Margin { left: 28, right: 28, top: 22, bottom: 0 };
    egui::CentralPanel::default().frame(Frame::new().fill(ui::BG).inner_margin(margin))
}

fn header(ui: &mut egui::Ui, title: &str, about: &str, button: Option<(bool, &str, &str)>) -> bool {
    let mut clicked = false;
    ui.horizontal_top(|ui| {
        let w = ui.available_width() - if button.is_some() { 190.0 } else { 8.0 };
        ui.allocate_ui_with_layout(egui::vec2(w, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(w);
            ui.add(egui::Label::new(RichText::new(title).heading()).truncate());
            if !about.is_empty() {
                ui::note(ui, about);
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            if let Some((enabled, text, hint)) = button {
                let mut r = ui.add_enabled(enabled, egui::Button::new(text));
                if !hint.is_empty() {
                    r = r.on_hover_text(hint);
                }
                clicked = r.clicked();
            }
        });
    });
    clicked
}

fn action_bar(ui: &mut egui::Ui, text: &str, yes: &str) -> Option<bool> {
    let mut answer = None;
    let frame = Frame::new().fill(ui::CARD).inner_margin(egui::Margin::symmetric(28, 12));
    egui::Panel::bottom("actions").frame(frame).show_separator_line(false).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(text).color(ui::ACCENT_TEXT));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui::primary(ui, true, yes).clicked() {
                    answer = Some(true);
                }
                if ui.button(t(CANCEL)).clicked() {
                    answer = Some(false);
                }
            });
        });
    });
    answer
}

fn dialog(id: &str) -> egui::Modal {
    let frame = Frame::new()
        .fill(ui::CARD)
        .stroke(egui::Stroke::new(1.0, ui::HOVER))
        .corner_radius(12)
        .inner_margin(egui::Margin::same(24));
    egui::Modal::new(egui::Id::unique(id)).frame(frame)
}

fn answers(ui: &mut egui::Ui, yes: &str, no: &str) -> Option<bool> {
    let mut answer = None;
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        if ui::primary(ui, true, yes).clicked() {
            answer = Some(true);
        }
        if ui.button(no).clicked() {
            answer = Some(false);
        }
    });
    answer
}

fn color_row(
    ui: &mut egui::Ui,
    (name, about): (lang::Text, lang::Text),
    v: &mut i32,
    range: RangeInclusive<i32>,
    neutral: i32,
    unit: &str,
    track: impl Fn(f32) -> Color32,
) {
    ui.horizontal(|ui| {
        let h = if t(about).is_empty() { 20.0 } else { 38.0 };
        ui.allocate_ui_with_layout(egui::vec2(150.0, h), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(150.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(t(name));
            if !t(about).is_empty() {
                ui::note(ui, t(about));
            }
        });
        let w = ui.available_width() - 72.0 - 28.0 - 16.0;
        ui::slider(ui, w, v, range.clone(), neutral, t(name), track);
        let mut number = egui::DragValue::new(v).range(range).suffix(unit);
        if unit.is_empty() {
            number = number
                .custom_formatter(|n, _| format!("{:.2}", n / 100.0))
                .custom_parser(|s| s.replace(',', ".").parse::<f64>().ok().map(|n| n * 100.0));
        }
        ui.add_sized([72.0, 28.0], number);
        if ui::icon_button(ui, *v != neutral, ui::UNDO, t(("Вернуть стандартное", "Reset"))) {
            *v = neutral;
        }
    });
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.end_trial(false);
        self.color_cancel();
    }
}
