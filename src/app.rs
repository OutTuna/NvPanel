use crate::color::{self, Color};
use crate::display::{self, Monitor, Output};
use crate::lang::{self, t, tr, Text};
use crate::menu;
use crate::nvapi::{setting_values, Res, Session, Source};
use crate::pages::COLOR_TIP;
use crate::programs::{self, Program};
use crate::settings::{self, Snapshot, Target, DEFS};
use crate::ui::{self, p};
use eframe::egui::{self, Frame, Margin, RichText};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const CONFIRM: Duration = Duration::from_secs(15);
const APPLY: Text = ("Применить", "Apply");
const CANCEL: Text = ("Отмена", "Cancel");
const YES: Text = ("Да", "Yes");
const NO: Text = ("Нет", "No");

#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Page {
    Settings3d,
    Color,
    Screen,
}

pub struct ColorPage {
    pub out: Output,
    base: color::State,
    start: Color,
    pub cur: Color,
}

struct Trial {
    id: u32,
    old: u32,
    new: u32,
    until: Instant,
}

pub struct App {
    pub page: Page,
    back: Vec<Page>,
    forward: Vec<Page>,
    groups: [bool; 2],
    pub status: Option<(bool, String)>,
    status_since: Option<(String, f64)>,
    profiles: Vec<String>,
    recent: Vec<String>,
    found: Vec<Program>,
    pub only_found: bool,
    pub query: String,
    pub hits: Vec<Program>,
    pub target: Target,
    apps: Vec<String>,
    pub predefined: bool,
    pub now: Snapshot,
    pub defaults: Vec<Option<u32>>,
    pub edits: BTreeMap<usize, Option<u32>>,
    pub row: Option<usize>,
    pub tip: (Text, Text),
    pub monitors: Vec<Monitor>,
    pub screen: Option<(u32, u32)>,
    pub outputs: Vec<Output>,
    pub color: Option<ColorPage>,
    trial: Option<Trial>,
    restore: Option<PathBuf>,
    pub removing: Option<String>,
    info: Option<Vec<(Text, String)>>,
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
            back: Vec::new(),
            forward: Vec::new(),
            groups: [true; 2],
            status: None,
            status_since: None,
            profiles: Vec::new(),
            recent,
            found: Vec::new(),
            only_found: true,
            query: String::new(),
            hits: Vec::new(),
            target: Target::Global,
            apps: Vec::new(),
            predefined: true,
            now: vec![None; DEFS.len()],
            defaults: vec![None; DEFS.len()],
            edits: BTreeMap::new(),
            row: None,
            tip: COLOR_TIP,
            monitors: Vec::new(),
            screen: None,
            outputs: Vec::new(),
            color: None,
            trial: None,
            restore: None,
            removing: None,
            info: None,
        };
        a.reload_profiles();
        a.found = a.report(programs::found()).unwrap_or_default();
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

    fn save_recent(&self) {
        let _ = std::fs::create_dir_all(settings::data_dir());
        let _ = std::fs::write(recent_file(), self.recent.join("\n"));
    }

    pub fn open(&mut self, t: Target) {
        if t == self.target && !self.edits.is_empty() {
            return;
        }
        if !self.edits.is_empty() {
            self.status = Some((false, tr!("Сначала примените или отмените изменения", "Apply or cancel your changes first")));
            return;
        }
        let r = (|| {
            let s = Session::open()?;
            let p = t.find(&s)?;
            let apps = if t == Target::Global { Vec::new() } else { s.apps(p)? };
            Ok((settings::read_all(&s, p)?, apps, s.info(p)?.predefined))
        })();
        if let Some((now, apps, predefined)) = self.report(r) {
            if let Target::Profile(n) = &t {
                self.recent.retain(|x| x != n);
                self.recent.insert(0, n.clone());
                self.recent.truncate(12);
                self.save_recent();
            }
            (self.now, self.apps, self.predefined, self.target) = (now, apps, predefined, t);
            self.row = None;
        }
    }

    pub fn open_program(&mut self) {
        let first = self.recent.iter().find(|n| self.profiles.contains(n)).cloned();
        match first.or_else(|| self.found.first().map(|p| p.profile.clone())) {
            Some(n) => self.open(Target::Profile(n)),
            None => self.choose_exe(),
        }
    }

    fn program(&self, profile: &str) -> Program {
        match self.found.iter().find(|p| p.profile == profile) {
            Some(p) => p.clone(),
            None => Program { profile: profile.into(), exe: String::new() },
        }
    }

    pub fn label_of(&self, profile: &str) -> String {
        let mut p = self.program(profile);
        if p.exe.is_empty() && self.apps.len() == 1 {
            p.exe = self.apps[0].clone();
        }
        p.label()
    }

    pub fn search(&mut self) {
        let q = self.query.trim().to_lowercase();
        let mut hits: Vec<Program> = if self.only_found {
            let known = self.recent.iter().filter(|n| self.profiles.contains(n));
            let mut list: Vec<_> = known.map(|n| self.program(n)).collect();
            list.extend(self.found.iter().filter(|p| !self.recent.contains(&p.profile)).cloned());
            list.sort_by_key(|p| p.profile.to_lowercase());
            list
        } else {
            self.profiles.iter().map(|n| self.program(n)).collect()
        };
        hits.retain(|p| p.label().to_lowercase().contains(&q));
        if q.ends_with(".exe") {
            let named = Session::open().and_then(|s| match s.by_exe(&q)? {
                Some(p) => Ok(Some(s.info(p)?.name)),
                None => Ok(None),
            });
            if let Ok(Some(profile)) = named
                && !hits.iter().any(|p| p.profile == profile)
            {
                hits.insert(0, Program { profile, exe: q });
            }
        }
        self.hits = hits;
    }

    fn apply(&mut self) {
        let list: Vec<_> = self.edits.iter().map(|(i, v)| (*i, *v)).collect();
        let r = settings::apply(&self.target, &list);
        if let Some(now) = self.report(r) {
            self.now = now;
            self.edits.clear();
            self.say(tr!(
                "Применено и проверено. Если игра открыта, перезапустите её.",
                "Applied and verified. Restart the game if it is running."
            ));
        }
    }

    pub fn edit(&mut self, i: usize, v: Option<u32>) {
        let own = self.now[i].filter(|c| c.source == Source::Own).map(|c| c.value);
        if v == own {
            self.edits.remove(&i);
        } else {
            self.edits.insert(i, v);
        }
        self.status = None;
    }

    pub fn any_own(&self) -> bool {
        self.now.iter().flatten().any(|v| v.source == Source::Own)
    }

    pub fn clear_own(&mut self) {
        self.edits.clear();
        (0..DEFS.len()).for_each(|i| self.edit(i, None));
    }

    fn load_monitors(&mut self) {
        let r = display::monitors();
        if let Some(m) = self.report(r) {
            self.monitors = m;
        }
        let id = self.screen.map(|s| s.0);
        let now = self.monitors.iter().find(|m| Some(m.id) == id).or(self.monitors.first());
        self.screen = now.map(|m| (m.id, m.scaling));
    }

    pub fn screen_dirty(&self) -> bool {
        self.screen.is_some_and(|(id, mode)| self.monitors.iter().any(|m| m.id == id && m.scaling != mode))
    }

    fn start_trial(&mut self) {
        let Some((id, new)) = self.screen else { return };
        let Some(old) = self.monitors.iter().find(|m| m.id == id).map(|m| m.scaling) else { return };
        let r = display::set_scaling(id, new, display::TEMPORARY);
        if self.report(r).is_some() {
            self.trial = Some(Trial { id, old, new, until: Instant::now() + CONFIRM });
        }
        self.load_monitors();
    }

    fn end_trial(&mut self, keep: bool) {
        if let Some(x) = self.trial.take() {
            let r = display::set_scaling(x.id, if keep { x.new } else { x.old }, display::PERSIST);
            if self.report(r).is_some() {
                self.say(t(if keep {
                    ("Масштабирование сохранено", "Scaling saved")
                } else {
                    ("Возвращено прежнее масштабирование", "Previous scaling restored")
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

    pub fn color_dirty(&self) -> bool {
        self.color.as_ref().is_some_and(|c| c.cur != c.start)
    }

    pub fn load_color(&mut self, path: Option<&str>) {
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

    pub fn color_move(&mut self, to: Color) {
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

    fn dirty(&self) -> bool {
        match self.page {
            Page::Settings3d => !self.edits.is_empty(),
            Page::Color => self.color_dirty(),
            Page::Screen => self.screen_dirty(),
        }
    }

    fn show_page(&mut self, page: Page) {
        self.page = page;
        self.tip = COLOR_TIP;
        match page {
            Page::Screen if !self.screen_dirty() => self.load_monitors(),
            Page::Color if !self.color_dirty() => self.load_color(None),
            _ => {}
        }
    }

    fn go(&mut self, page: Page) {
        if self.page != page {
            self.back.push(self.page);
            self.forward.clear();
            self.show_page(page);
        }
    }

    fn step_back(&mut self) {
        if let Some(page) = self.back.pop() {
            self.forward.push(self.page);
            self.show_page(page);
        }
    }

    fn step_forward(&mut self) {
        if let Some(page) = self.forward.pop() {
            self.back.push(self.page);
            self.show_page(page);
        }
    }

    pub fn choose_exe(&mut self) {
        let Some(f) = rfd::FileDialog::new().add_filter(t(("Программы", "Programs")), &["exe"]).pick_file() else {
            return;
        };
        let r = settings::profile_for_exe(&f);
        if let Some(n) = self.report(r) {
            if !self.profiles.contains(&n) {
                self.reload_profiles();
            }
            self.open(Target::Profile(n));
        }
    }

    fn remove(&mut self, name: &str) {
        let r = settings::remove(name);
        if self.report(r).is_some() {
            self.edits.clear();
            self.recent.retain(|n| n != name);
            self.found.retain(|p| p.profile != name);
            self.save_recent();
            self.reload_profiles();
            self.open(Target::Global);
            self.say(tr!("Программа «{name}» удалена из списка", "“{name}” was removed from the list"));
        }
    }

    fn menu_bar(&mut self, ui: &mut egui::Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.spacing_mut().button_padding = egui::vec2(10.0, 4.0);
            let dir = settings::data_dir().join("backups");
            ui.menu_button(t(("Файл", "File")), |ui| {
                ui.set_width(270.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                if ui::item(ui, false, t(("Открыть папку с бэкапами", "Open the backup folder"))) {
                    ui.close();
                    let _ = std::fs::create_dir_all(&dir);
                    let _ = std::process::Command::new("explorer").arg(&dir).spawn();
                }
                if ui::item(ui, false, t(("Восстановить профили из файла…", "Restore profiles from a file…"))) {
                    ui.close();
                    self.restore = rfd::FileDialog::new()
                        .add_filter(t(("Профили NVIDIA", "NVIDIA profiles")), &["nvdrs"])
                        .set_directory(&dir)
                        .pick_file();
                }
                if ui::item(ui, false, t(("Выход", "Exit"))) {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.menu_button(t(("Рабочий стол", "Desktop")), |ui| {
                ui.set_width(350.0);
                let mut on = menu::installed();
                let text = t(("Добавить контекстное меню рабочего стола", "Add Desktop Context Menu"));
                if ui.checkbox(&mut on, text).changed() {
                    match if on { menu::install() } else { menu::uninstall() } {
                        Ok(()) => self.say(t(if on {
                            ("Пункт добавлен в меню рабочего стола", "Added to the desktop menu")
                        } else {
                            ("Пункт убран из меню рабочего стола", "Removed from the desktop menu")
                        })),
                        Err(e) => self.status = Some((false, tr!("Меню: {e}", "Menu: {e}"))),
                    }
                }
            });
            ui.menu_button(t(("Справка", "Help")), |ui| {
                ui.set_width(200.0);
                if ui::item(ui, false, t(("Сведения о системе", "System Information"))) {
                    ui.close();
                    self.info = Some(programs::system());
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let now = usize::from(lang::en());
                if let Some(i) = ui::segmented(ui, &["RU", "EN"], now).filter(|i| *i != now) {
                    self.set_language(i == 1);
                }
            });
        });
    }

    fn tool_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if ui::flat(ui, !self.back.is_empty(), ui::BACK, t(("Назад", "Back"))).clicked() {
                self.step_back();
            }
            let r = ui::flat(ui, !self.forward.is_empty(), ui::FORWARD, "");
            if r.on_hover_text(t(("Вперёд", "Forward"))).clicked() {
                self.step_forward();
            }
        });
    }

    fn tasks(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("system").frame(Frame::new()).show_separator_line(false).show(ui, |ui| {
            if ui::flat(ui, true, ui::INFO, t(("Сведения о системе", "System Information"))).clicked() {
                self.info = Some(programs::system());
            }
        });
        egui::CentralPanel::no_frame().show(ui, |ui| {
            ui::note(ui, t(("Выберите задание…", "Select a Task…")));
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui::group(ui, t(("Параметры 3D", "3D Settings")), &mut self.groups[0]);
                if self.groups[0] {
                    self.task(ui, Page::Settings3d);
                }
                ui.add_space(4.0);
                ui::group(ui, t(("Дисплей", "Display")), &mut self.groups[1]);
                if self.groups[1] {
                    windows_task(ui, ("Изменение разрешения", "Change resolution"), "ms-settings:display");
                    self.task(ui, Page::Color);
                    windows_task(ui, ("Поворот дисплея", "Rotate display"), "ms-settings:display");
                    windows_task(ui, ("Настройка цифрового аудио", "Set up digital audio"), "ms-settings:sound");
                    self.task(ui, Page::Screen);
                    windows_task(ui, ("Установка нескольких дисплеев", "Set up multiple displays"), "ms-settings:display");
                }
            });
        });
    }

    fn task(&mut self, ui: &mut egui::Ui, page: Page) {
        if ui::task(ui, self.page == page, false, page.title()).clicked() {
            self.go(page);
        }
    }

    fn title_band(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.set_min_height(30.0);
            ui.label(RichText::new(self.page.icon()).font(ui::glyph(20.0)).color(p().accent));
            ui.add_space(4.0);
            ui.label(RichText::new(self.page.title()).heading());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.page != Page::Screen {
                    let text = t(if ui.available_width() < 280.0 {
                        ("Восстановить", "Restore")
                    } else {
                        ("Восстановить значения по умолчанию", "Restore Defaults")
                    });
                    let r = ui::flat(ui, self.can_restore(), ui::UNDO, text);
                    let hint = t((
                        "Вернёт стандартные значения. Нужно ещё нажать «Применить».",
                        "Brings the default values back. You still need to press “Apply”.",
                    ));
                    if r.on_hover_text(hint).clicked() {
                        self.restore_page();
                    }
                }
            });
        });
    }

    fn help_panel(&self, ui: &mut egui::Ui) {
        let (about, usage) = self.help();
        ui.set_min_height(84.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        for (name, text) in [
            (("Описание:", "Description:"), about),
            (("Типичные ситуации применения:", "Typical usage scenarios:"), usage),
        ] {
            ui.label(RichText::new(t(name)).font(ui::semibold(12.5)));
            ui::note(ui, text);
            ui.add_space(5.0);
        }
    }

    fn action_bar(&mut self, ui: &mut egui::Ui) {
        let dirty = self.dirty();
        let mut answer = None;
        ui.horizontal(|ui| {
            ui.set_min_height(32.0);
            let w = ui.available_width() - 230.0;
            ui.allocate_ui_with_layout(egui::vec2(w, 32.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.set_width(w);
                self.status_text(ui, dirty);
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add_enabled(dirty, egui::Button::new(t(CANCEL))).clicked() {
                    answer = Some(false);
                }
                if ui::primary(ui, dirty, t(APPLY)).clicked() {
                    answer = Some(true);
                }
            });
        });
        match (self.page, answer) {
            (Page::Settings3d, Some(true)) => self.apply(),
            (Page::Settings3d, Some(false)) => {
                self.edits.clear();
                self.status = None;
            }
            (Page::Color, Some(true)) => self.color_save(),
            (Page::Color, Some(false)) => self.color_cancel(),
            (Page::Screen, Some(true)) => self.start_trial(),
            (Page::Screen, Some(false)) => self.load_monitors(),
            _ => {}
        }
    }

    fn status_text(&mut self, ui: &mut egui::Ui, dirty: bool) {
        const SHOW: f64 = 6.0;
        let now = ui.input(|i| i.time);
        if let Some((ok, text)) = self.status.clone() {
            let since = match &self.status_since {
                Some((old, at)) if *old == text => *at,
                _ => now,
            };
            self.status_since = Some((text.clone(), since));
            if ok && now - since > SHOW {
                self.status = None;
            } else {
                if ok {
                    ui.ctx().request_repaint_after(Duration::from_secs_f64(SHOW - (now - since) + 0.1));
                }
                let (icon, color) = if ok { (ui::CHECK, p().accent) } else { (ui::WARN, p().bad) };
                ui.label(RichText::new(icon).font(ui::glyph(14.0)).color(color));
                ui.add(egui::Label::new(RichText::new(text).color(if ok { p().text } else { p().bad })).wrap());
                return;
            }
        }
        self.status_since = None;
        if dirty {
            let n = self.edits.len();
            ui.label(RichText::new(match self.page {
                Page::Settings3d => tr!("Изменено параметров: {n}", "Settings changed: {n}"),
                Page::Color => tr!("Цвет изменён", "Color changed"),
                Page::Screen => tr!("Масштабирование изменено", "Scaling changed"),
            }).color(p().muted));
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        if let Some(x) = &self.trial {
            let left = x.until.saturating_duration_since(Instant::now());
            let mut answer = left.is_zero().then_some(false);
            dialog("trial").show(ctx, |ui| {
                ui.set_width(400.0);
                ui.heading(t(("Применить изменения", "Apply Changes")));
                ui.label(t((
                    "Конфигурация вашего рабочего стола изменилась. Сохранить эти изменения?",
                    "Your desktop configuration has changed. Would you like to keep these changes?",
                )));
                let secs = left.as_secs() + 1;
                ui::note(ui, &tr!("Восстановление через {secs} сек.", "Reverting in {secs} seconds."));
                answer = answer.or(answers(ui, t(YES), t(NO)));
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
                    "Глобальные и программные настройки заменятся на сохранённые в файле:",
                    "Global and program settings will be replaced with the ones in this file:",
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
        if let Some(name) = self.removing.clone() {
            let mut answer = None;
            dialog("remove").show(ctx, |ui| {
                ui.set_width(420.0);
                ui.heading(tr!("Удалить «{name}» из списка программ?", "Remove “{name}” from the program list?"));
                ui::note(ui, t((
                    "Её настройки 3D пропадут. Сама программа останется на компьютере.",
                    "Its 3D settings will be lost. The program itself stays on the computer.",
                )));
                answer = answers(ui, t(("Удалить", "Remove")), t(CANCEL));
            });
            if let Some(yes) = answer {
                self.removing = None;
                if yes {
                    self.remove(&name);
                }
            }
        }
        if let Some(info) = &self.info {
            let mut close = false;
            let modal = dialog("info").show(ctx, |ui| {
                ui.set_width(460.0);
                ui.heading(t(("Сведения о системе", "System Information")));
                ui.add_space(6.0);
                egui::Grid::new("info").num_columns(2).spacing([22.0, 2.0]).show(ui, |ui| {
                    for (name, value) in info {
                        ui.label(RichText::new(t(*name)).color(p().muted));
                        ui.label(value);
                        ui.end_row();
                    }
                });
                ui.add_space(4.0);
                let version = env!("CARGO_PKG_VERSION");
                ui::note(ui, &tr!(
                    "NvPanel {version}. Неофициальная программа, не связана с NVIDIA.",
                    "NvPanel {version}. Unofficial, not affiliated with NVIDIA."
                ));
                ui.add_space(8.0);
                close = ui.button(t(("Закрыть", "Close"))).clicked();
            });
            if close || modal.should_close() {
                self.info = None;
            }
        }
    }

    fn draw(&mut self, ui: &mut egui::Ui) {
        ui::sync(ui.ctx());
        let bar = |fill, x, y| Frame::new().fill(fill).inner_margin(Margin::symmetric(x, y));
        egui::Panel::top("menu").frame(bar(p().side, 6, 3)).show_separator_line(false).show(ui, |ui| self.menu_bar(ui));
        egui::Panel::top("tools").frame(bar(p().side, 8, 3)).show(ui, |ui| self.tool_bar(ui));
        let side = egui::Panel::left("tasks").exact_size(264.0).resizable(false);
        side.frame(bar(p().side, 10, 12)).show(ui, |ui| self.tasks(ui));
        egui::Panel::bottom("actions").frame(bar(p().bg, 24, 9)).show(ui, |ui| self.action_bar(ui));
        if ui.available_height() > 560.0 {
            egui::Panel::bottom("help").frame(bar(p().bg, 24, 10)).show(ui, |ui| self.help_panel(ui));
        }
        let title = egui::Panel::top("title").frame(bar(p().band, 24, 9)).show_separator_line(false);
        title.show(ui, |ui| self.title_band(ui));
        let margin = Margin { left: 24, right: 24, top: 12, bottom: 0 };
        let content = egui::CentralPanel::default().frame(Frame::new().fill(p().bg).inner_margin(margin));
        content.show(ui, |ui| self.page(ui));
        let ctx = ui.ctx().clone();
        self.dialogs(&ctx);
    }
}

fn windows_task(ui: &mut egui::Ui, name: Text, uri: &str) {
    let hint = t(("Откроется в параметрах Windows", "Opens in Windows Settings"));
    if ui::task(ui, false, true, t(name)).on_hover_text(hint).clicked() {
        let _ = std::process::Command::new("explorer").arg(uri).spawn();
    }
}

fn dialog(id: &str) -> egui::Modal {
    let frame = Frame::new()
        .fill(p().card)
        .stroke(egui::Stroke::new(1.0, p().hover))
        .corner_radius(10)
        .inner_margin(Margin::same(22));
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

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.end_trial(false);
        self.color_cancel();
    }
}
