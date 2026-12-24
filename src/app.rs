use crate::color::{self, Color, NEUTRAL};
use crate::display::{self, Monitor, Output};
use crate::lang::{self, t, tr};
use crate::menu;
use crate::nvapi::{setting_values, Res, Session, Source};
use crate::settings::{self, Kind, Snapshot, Target, DEFS, FPS_MAX, FPS_MIN};
use eframe::egui::{self, Color32, RichText};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const ACCENT: Color32 = Color32::from_rgb(126, 200, 40);
const BAD: Color32 = Color32::from_rgb(240, 110, 90);
const CONFIRM: Duration = Duration::from_secs(15);
const MAX_HITS: usize = 200;
const CANCEL: lang::Text = ("Отменить", "Cancel");
const DEFAULTS: lang::Text = ("Вернуть стандартные", "Restore defaults");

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

fn style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    if let Ok(font) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
        let mut f = egui::FontDefinitions::default();
        f.font_data.insert("segoe".into(), egui::FontData::from_owned(font).into());
        f.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "segoe".into());
        ctx.set_fonts(f);
    }
    ctx.all_styles_mut(|s| {
        for f in s.text_styles.values_mut() {
            f.size *= 1.12;
        }
        s.spacing.item_spacing = egui::vec2(8.0, 7.0);
        s.spacing.button_padding = egui::vec2(10.0, 5.0);
        s.visuals.selection.bg_fill = Color32::from_rgb(62, 104, 16);
        s.visuals.selection.stroke.color = Color32::WHITE;
        s.visuals.hyperlink_color = ACCENT;
        s.visuals.widgets.noninteractive.fg_stroke.color = Color32::from_gray(210);
        s.visuals.widgets.inactive.fg_stroke.color = Color32::from_gray(225);
    });
}

impl App {
    pub fn new(ctx: &egui::Context) -> Self {
        style(ctx);
        let recent = std::fs::read_to_string(recent_file())
            .map(|t| t.lines().filter(|l| !l.is_empty()).map(String::from).collect())
            .unwrap_or_default();
        let mut a = App {
            page: Page::Settings3d,
            status: None,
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

    fn programs(&mut self, ui: &mut egui::Ui) {
        let mut go = None;
        if ui.selectable_label(self.target == Target::Global, t(("Общие настройки", "Global settings"))).clicked() {
            go = Some(Target::Global);
        }
        ui.separator();
        let edit = egui::TextEdit::singleline(&mut self.query)
            .hint_text(t(("Найти игру или cs2.exe", "Find a game or cs2.exe")))
            .desired_width(f32::INFINITY);
        if ui.add(edit).changed() {
            self.search();
        }
        if ui.button(t(("Выбрать .exe…", "Choose .exe…"))).clicked()
            && let Some(f) = rfd::FileDialog::new().add_filter(t(("Программы", "Programs")), &["exe"]).pick_file()
        {
            let r = settings::profile_for_exe(&f);
            if let Some(n) = self.report(r) {
                if !self.profiles.contains(&n) {
                    self.reload_profiles();
                }
                go = Some(Target::Profile(n));
            }
        }
        let searching = !self.query.trim().is_empty();
        let list = if searching { &self.hits } else { &self.recent };
        ui.weak(match (searching, list.len()) {
            (true, 0) => tr!("Ничего не найдено", "Nothing found"),
            (true, MAX_HITS..) => tr!("Первые {MAX_HITS}, уточни запрос", "First {MAX_HITS}, refine the search"),
            (true, n) => tr!("Найдено: {n}", "Found: {n}"),
            (false, 0) => tr!("Здесь появятся недавние игры", "Recent games will appear here"),
            (false, _) => tr!("Недавние", "Recent"),
        });
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for n in list {
                let on = matches!(&self.target, Target::Profile(t) if t == n);
                if ui.add(egui::Button::selectable(on, n).truncate()).clicked() {
                    go = Some(Target::Profile(n.clone()));
                }
            }
        });
        if let Some(t) = go {
            self.open(t);
        }
    }

    fn row(&mut self, ui: &mut egui::Ui, i: usize) {
        let d = &DEFS[i];
        let cur = self.now[i];
        let edited = self.edits.get(&i).copied();
        let global = self.target == Target::Global;
        let as_global = t(("Как в общих", "Same as global"));
        let inherit = match cur {
            Some(c) if c.source == Source::Nvidia => format!("{}: {}", t(("От NVIDIA", "NVIDIA's choice")), d.label(c.value)),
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
        let name = RichText::new(t(d.name));
        ui.label(if edited.is_some() { name.color(ACCENT) } else { name }).on_hover_text(t(d.hint));

        let mut pick = None;
        ui.horizontal(|ui| {
            let text = own.map_or_else(|| RichText::new(&inherit).weak(), |v| RichText::new(d.label(v)).strong());
            egui::ComboBox::from_id_salt(("row", i)).width(290.0).selected_text(text).show_ui(ui, |ui| {
                let mut item = |ui: &mut egui::Ui, v: Option<u32>, t: &str| {
                    if ui.selectable_label(own == v, t).clicked() {
                        pick = Some(v);
                    }
                };
                item(ui, None, &inherit);
                match &d.kind {
                    Kind::Choice(c) => c.iter().for_each(|(v, x)| item(ui, Some(*v), t(*x))),
                    Kind::Aniso => [0, 2, 4, 8, 16].iter().for_each(|v| item(ui, Some(*v), &d.label(*v))),
                    Kind::Latency => (0..3).for_each(|v| item(ui, Some(v), &d.label(v))),
                    Kind::Fps => {
                        item(ui, Some(0), &d.label(0));
                        let v = own.filter(|v| *v > 0).unwrap_or(144);
                        item(ui, Some(v), t(("Задать число", "Set a number")));
                    }
                }
            });
            if let (Kind::Fps, Some(mut v)) = (&d.kind, own.filter(|v| *v > 0))
                && ui.add(egui::DragValue::new(&mut v).range(FPS_MIN..=FPS_MAX).suffix(" FPS")).changed()
            {
                pick = Some(Some(v));
            }
        });
        ui.end_row();
        if let Some(v) = pick {
            self.edit(i, v);
        }
    }

    fn page_3d(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("programs").resizable(true).default_size(250.0).show(ui, |ui| {
            ui.add_space(6.0);
            self.programs(ui);
        });
        egui::Panel::bottom("actions").show(ui, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let n = self.edits.len();
                let label = if n == 0 { tr!("Применить", "Apply") } else { tr!("Применить ({n})", "Apply ({n})") };
                if ui.add_enabled(n > 0, egui::Button::new(label)).clicked() {
                    self.apply();
                }
                if ui.add_enabled(n > 0, egui::Button::new(t(CANCEL))).clicked() {
                    self.edits.clear();
                    self.status = None;
                }
                let any_own = self.now.iter().flatten().any(|v| v.source == Source::Own);
                if ui
                    .add_enabled(any_own, egui::Button::new(t(DEFAULTS)))
                    .on_hover_text(t((
                        "Уберёт все свои значения из этого списка. Нужно ещё нажать «Применить».",
                        "Removes all your values from this list. You still need to press “Apply”.",
                    )))
                    .clicked()
                {
                    self.edits.clear();
                    (0..DEFS.len()).for_each(|i| self.edit(i, None));
                }
            });
            ui.add_space(4.0);
        });
        egui::CentralPanel::default().show(ui, |ui| {
            match &self.target {
                Target::Global => {
                    ui.heading(t(("Общие настройки", "Global settings")));
                    ui.weak(t((
                        "Действуют на все игры, если у игры нет своего значения.",
                        "Used by every game that has no value of its own.",
                    )));
                }
                Target::Profile(n) => {
                    ui.heading(n);
                    ui.add(egui::Label::new(RichText::new(self.apps.join(", ")).weak()).truncate());
                }
            }
            ui.add_space(6.0);
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                egui::Grid::new("rows").num_columns(2).striped(true).spacing([18.0, 9.0]).show(ui, |ui| {
                    (0..DEFS.len()).for_each(|i| self.row(ui, i));
                });
            });
        });
    }

    fn page_screen(&mut self, ui: &mut egui::Ui) {
        let mut pick = None;
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading(t(("Масштабирование", "Scaling")));
            ui.weak(t((
                "Как видеокарта растягивает картинку, если разрешение игры меньше разрешения монитора.",
                "How the GPU stretches the picture when a game runs below the monitor's resolution.",
            )));
            ui.add_space(8.0);
            for m in &self.monitors {
                ui.group(|ui| {
                    ui.set_width(ui.available_width());
                    ui.strong(&m.name);
                    ui.weak(format!("{}x{}, {:.0} {}", m.width, m.height, m.refresh_mhz as f32 / 1000.0, t(("Гц", "Hz"))));
                    egui::ComboBox::from_id_salt(("scaling", m.id))
                        .width(330.0)
                        .selected_text(display::mode_name(m.scaling))
                        .show_ui(ui, |ui| {
                            for (v, x) in display::MODES {
                                if ui.selectable_label(*v == m.scaling, t(*x)).clicked() && *v != m.scaling {
                                    pick = Some((m.id, m.scaling, *v));
                                }
                            }
                        });
                });
            }
            if ui.button(t(("Обновить", "Refresh"))).clicked() {
                self.load_monitors();
            }
        });
        if let Some((id, old, new)) = pick {
            let r = display::set_scaling(id, new, display::TEMPORARY);
            if self.report(r).is_some() {
                self.trial = Some(Trial { id, old, new, until: Instant::now() + CONFIRM });
            }
            self.load_monitors();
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

    fn page_color(&mut self, ui: &mut egui::Ui) {
        let dirty = self.color_dirty();
        let (mut open, mut to) = (None, None);
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading(t(("Цвет", "Color")));
            ui.weak(t((
                "Меняется сразу на экране. Без сохранения вернётся прежний цвет.",
                "Changes show on screen at once. Without saving, the previous color comes back.",
            )));
            ui.add_space(8.0);
            let Some(c) = &self.color else {
                if ui.button(t(("Обновить", "Refresh"))).clicked() {
                    self.load_color(None);
                }
                return;
            };
            ui.add_enabled_ui(!dirty, |ui| {
                egui::ComboBox::from_id_salt("color-monitor").width(330.0).selected_text(&c.out.name).show_ui(ui, |ui| {
                    for o in &self.outputs {
                        if ui.selectable_label(o.path == c.out.path, &o.name).clicked() {
                            open = Some(o.path.clone());
                        }
                    }
                });
            });
            ui.add_space(8.0);
            let mut v = c.cur;
            ui.spacing_mut().slider_width = 380.0;
            egui::Grid::new("color").num_columns(2).spacing([18.0, 14.0]).show(ui, |ui| {
                let row = |ui: &mut egui::Ui, name: lang::Text, x: &mut i32, max: i32, unit: &str| {
                    ui.label(t(name));
                    ui.add(egui::Slider::new(x, 0..=max).suffix(unit));
                    ui.end_row();
                };
                row(ui, ("Цифровая интенсивность (Digital Vibrance)", "Digital vibrance"), &mut v.vibrance, 100, "%");
                row(ui, ("Оттенок", "Hue"), &mut v.hue, 359, "°");
                row(ui, ("Яркость", "Brightness"), &mut v.brightness, 100, "%");
                row(ui, ("Контрастность", "Contrast"), &mut v.contrast, 100, "%");
                ui.label(t(("Гамма", "Gamma")));
                let mut g = v.gamma as f32 / 100.0;
                if ui.add(egui::Slider::new(&mut g, 0.30..=2.80).fixed_decimals(2)).changed() {
                    v.gamma = (g * 100.0).round() as i32;
                }
                ui.end_row();
            });
            if v != c.cur {
                to = Some(v);
            }
            let neutral = c.cur == NEUTRAL;
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.add_enabled(dirty, egui::Button::new(t(("Сохранить", "Save")))).clicked() {
                    self.color_save();
                }
                if ui.add_enabled(dirty, egui::Button::new(t(CANCEL))).clicked() {
                    self.color_cancel();
                }
                if ui.add_enabled(!neutral, egui::Button::new(t(DEFAULTS))).clicked() {
                    to = Some(NEUTRAL);
                }
            });
            ui.add_space(14.0);
            let mut on = color::autostart();
            let text = t(("Возвращать сохранённый цвет при входе в Windows", "Re-apply the saved color at Windows sign-in"));
            if ui.checkbox(&mut on, text).changed()
                && let Err(e) = color::set_autostart(on)
            {
                self.status = Some((false, e.to_string()));
            }
            ui.weak(t((
                "Без этого яркость, контрастность и гамма сбросятся после перезагрузки.",
                "Without it brightness, contrast and gamma are lost after a restart.",
            )));
        });
        if let Some(p) = open {
            self.load_color(Some(&p));
        }
        if let Some(v) = to {
            self.color_move(v);
        }
    }

    fn page_more(&mut self, ui: &mut egui::Ui) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading(t(("Меню рабочего стола", "Desktop menu")));
            let mut on = menu::installed();
            if ui
                .checkbox(
                    &mut on,
                    t((
                        "Открывать панель правой кнопкой мыши по рабочему столу",
                        "Open the panel from the desktop right-click menu",
                    )),
                )
                .changed() {
                match if on { menu::install() } else { menu::uninstall() } {
                    Ok(()) => self.say(t(if on { ("Пункт добавлен", "Menu entry added") } else { ("Пункт убран", "Menu entry removed") })),
                    Err(e) => self.status = Some((false, tr!("Меню: {e}", "Menu: {e}"))),
                }
            }
            ui.add_space(14.0);
            ui.heading(t(("Бэкапы", "Backups")));
            ui.label(t((
                "Перед первым изменением панель сохраняет все профили драйвера в файл.",
                "Before the first change the panel saves all driver profiles to a file.",
            )));
            let dir = settings::data_dir().join("backups");
            ui.horizontal(|ui| {
                if ui.button(t(("Открыть папку", "Open folder"))).clicked() {
                    let _ = std::fs::create_dir_all(&dir);
                    let _ = std::process::Command::new("explorer").arg(&dir).spawn();
                }
                if ui.button(t(("Восстановить из файла…", "Restore from file…"))).clicked() {
                    self.restore = rfd::FileDialog::new()
                        .add_filter(t(("Профили NVIDIA", "NVIDIA profiles")), &["nvdrs"])
                        .set_directory(&dir)
                        .pick_file();
                }
            });
            ui.add_space(14.0);
            let version = env!("CARGO_PKG_VERSION");
            ui.weak(tr!(
                "NvPanel {version}. Неофициальная программа, не связана с NVIDIA.",
                "NvPanel {version}. Unofficial, not affiliated with NVIDIA."
            ));
        });
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        if let Some(t) = &self.trial {
            let left = t.until.saturating_duration_since(Instant::now());
            let mut answer = left.is_zero().then_some(false);
            egui::Modal::new(egui::Id::unique("trial")).show(ctx, |ui| {
                ui.heading(crate::lang::t(("Оставить такое масштабирование?", "Keep this scaling?")));
                let secs = left.as_secs() + 1;
                ui.label(tr!("Верну прежнее через {secs} с", "Reverting in {secs} s"));
                ui.horizontal(|ui| {
                    if ui.button(crate::lang::t(("Оставить", "Keep"))).clicked() {
                        answer = Some(true);
                    }
                    if ui.button(crate::lang::t(("Вернуть", "Revert"))).clicked() {
                        answer = Some(false);
                    }
                });
            });
            ctx.request_repaint_after(Duration::from_millis(200));
            if let Some(keep) = answer {
                self.end_trial(keep);
            }
        }
        if let Some(f) = self.restore.clone() {
            let mut answer = None;
            egui::Modal::new(egui::Id::unique("restore")).show(ctx, |ui| {
                ui.heading(t(("Восстановить профили?", "Restore the profiles?")));
                ui.label(t((
                    "Настройки всех игр и общие заменятся на сохранённые в файле:",
                    "Global and per-game settings will be replaced with the ones in this file:",
                )));
                ui.weak(f.display().to_string());
                ui.horizontal(|ui| {
                    if ui.button(t(("Восстановить", "Restore"))).clicked() {
                        answer = Some(true);
                    }
                    if ui.button(t(CANCEL)).clicked() {
                        answer = Some(false);
                    }
                });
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
}

impl App {
    fn draw(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("tabs").show(ui, |ui| {
            ui.add_space(5.0);
            ui.horizontal(|ui| {
                for (p, x) in [
                    (Page::Settings3d, ("3D-настройки", "3D settings")),
                    (Page::Color, ("Цвет", "Color")),
                    (Page::Screen, ("Масштабирование", "Scaling")),
                    (Page::More, ("Ещё", "More")),
                ] {
                    if ui.selectable_label(self.page == p, t(x)).clicked() && self.page != p {
                        self.page = p;
                        match p {
                            Page::Screen => self.load_monitors(),
                            Page::Color if !self.color_dirty() => self.load_color(None),
                            _ => {}
                        }
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    for (en, name) in [(true, "EN"), (false, "RU")] {
                        if ui.selectable_label(lang::en() == en, name).clicked() && lang::en() != en {
                            self.set_language(en);
                        }
                    }
                });
            });
            ui.add_space(3.0);
        });
        if let Some((ok, text)) = self.status.clone() {
            egui::Panel::bottom("status").show(ui, |ui| {
                ui.colored_label(if ok { ACCENT } else { BAD }, text);
            });
        }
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

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.end_trial(false);
        self.color_cancel();
    }
}
