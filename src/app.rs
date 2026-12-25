use crate::color::{self, Color};
use crate::custom::{self, Custom};
use crate::desk::Desk;
use crate::desktop::{How, Layout, Setup};
use crate::display::{self, Monitor, Output};
use crate::lang::{self, t, tr, Text};
use crate::menu;
use crate::nvapi::{Res, Session, Source};
use crate::pages::COLOR_TIP;
use crate::programs::{self, Program};
use crate::settings::{self, Def, Snapshot, Target, AA_LEVEL, AA_MODE, DEFS, GSYNC_SHOWN, PHYSX_SHOWN};
use crate::signal::{self, Signal};
use crate::ui::{self, p};
use eframe::egui::{self, Frame, Margin, RichText, Stroke};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const CONFIRM: Duration = Duration::from_secs(15);
const APPLY: Text = ("Применить", "Apply");
pub const CANCEL: Text = ("Отмена", "Cancel");
const YES: Text = ("Да", "Yes");
const NO: Text = ("Нет", "No");

#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Page {
    Preview,
    Settings3d,
    Physx,
    Resolution,
    Color,
    Rotate,
    Hdcp,
    Audio,
    Screen,
    Gsync,
    Multi,
    VideoColor,
    VideoImage,
}

const TREE: [(Text, &[Page]); 3] = [
    (("Параметры 3D", "3D Settings"), &[Page::Preview, Page::Settings3d, Page::Physx]),
    (
        ("Дисплей", "Display"),
        &[
            Page::Resolution,
            Page::Color,
            Page::Rotate,
            Page::Hdcp,
            Page::Audio,
            Page::Screen,
            Page::Gsync,
            Page::Multi,
        ],
    ),
    (("Видео", "Video"), &[Page::VideoColor, Page::VideoImage]),
];

pub struct ColorPage {
    pub out: Output,
    base: color::State,
    start: Color,
    pub cur: Color,
}

pub enum Change {
    Scaling { id: u32, old: u32, new: u32 },
    Setup { gdi: String, old: Setup, new: Setup },
    Signal { id: u32, old: Signal, new: Signal },
    Layout { old: Layout, new: Layout },
    Custom { id: u32, old: Option<Custom>, new: Custom },
}

impl Change {
    fn run(&self, forward: bool, how: How) -> Res<()> {
        match self {
            Change::Scaling { id, old, new } => {
                let flags = if how == How::Save { display::PERSIST } else { display::TEMPORARY };
                display::set_scaling(*id, if forward { *new } else { *old }, flags)
            }
            Change::Setup { gdi, old, new } => {
                crate::desktop::change(gdi, if forward { *new } else { *old }, how)
            }
            Change::Signal { id, old, new } => signal::write(*id, if forward { *new } else { *old }),
            Change::Layout { old, new } => (if forward { new } else { old }).apply(how),
            Change::Custom { id, new, .. } if forward && how == How::Try => custom::attempt(*id, new),
            Change::Custom { id, old, new } if forward => {
                let kept = custom::keep(*id);
                custom::undo(*id)?;
                kept?;
                match old {
                    Some(old) if !old.same(new) => custom::delete(*id, old),
                    _ => Ok(()),
                }
            }
            Change::Custom { id, .. } => custom::undo(*id),
        }
    }
}

struct Trial {
    list: Vec<Change>,
    until: Instant,
}

pub struct App {
    pub page: Page,
    back: Vec<Page>,
    forward: Vec<Page>,
    groups: [bool; 3],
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
    pub channel: usize,
    pub reference: Option<egui::TextureHandle>,
    pub desk: Desk,
    pub marks: [bool; 2],
    trial: Option<Trial>,
    restore: Option<PathBuf>,
    pub removing: Option<String>,
    info: Option<Vec<(Text, String)>>,
    painted: bool,
}

fn recent_file() -> PathBuf {
    settings::data_dir().join("recent.txt")
}

const MARKS: [&Def; 2] = [&PHYSX_SHOWN, &GSYNC_SHOWN];

fn mark_value(d: &Def, on: bool) -> u32 {
    d.items()[usize::from(on)].0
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
            groups: [true; 3],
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
            channel: 0,
            reference: None,
            desk: Desk::default(),
            marks: [false; 2],
            trial: None,
            restore: None,
            removing: None,
            info: None,
            painted: false,
        };
        a.reload_profiles();
        a.found = a.report(programs::found()).unwrap_or_default();
        a.defaults = DEFS.iter().map(Def::default).collect();
        a.marks = MARKS.map(|d| settings::read_global(d).is_ok_and(|v| v == mark_value(d, true)));
        a.desk.look();
        a.open(Target::Global);
        a
    }

    pub fn report<T>(&mut self, r: Res<T>) -> Option<T> {
        match r {
            Ok(v) => Some(v),
            Err(e) => {
                self.status = Some((false, e.to_string()));
                None
            }
        }
    }

    pub fn say(&mut self, text: impl Into<String>) {
        self.status = Some((true, text.into()));
    }

    pub fn say_applied(&mut self) {
        self.say(tr!(
            "Применено и проверено. Если игра открыта, перезапустите её.",
            "Applied and verified. Restart the game if it is running."
        ));
    }

    pub fn set_mark(&mut self, i: usize, on: bool) {
        let r = settings::write_global(MARKS[i], mark_value(MARKS[i], on));
        if self.report(r).is_some() {
            self.marks[i] = on;
            self.say_applied();
        }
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
            self.say_applied();
        }
    }

    pub fn edit(&mut self, i: usize, v: Option<u32>) {
        let own = self.now[i].filter(|c| c.source == Source::Own).map(|c| c.value);
        if v == own {
            self.edits.remove(&i);
        } else {
            self.edits.insert(i, v);
        }
        if DEFS[i].id == AA_MODE && !matches!(v, Some(1 | 2)) {
            self.edits.remove(&settings::index(AA_LEVEL));
        }
        self.status = None;
    }

    pub fn level_open(&self) -> bool {
        let i = settings::index(AA_MODE);
        let mode = match self.edits.get(&i) {
            Some(v) => *v,
            None => self.now[i].map(|v| v.value),
        };
        matches!(mode, Some(1 | 2))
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

    fn scaling_change(&self) -> Vec<Change> {
        let Some((id, new)) = self.screen else { return Vec::new() };
        let old = self.monitors.iter().find(|m| m.id == id).map(|m| m.scaling);
        old.map(|old| Change::Scaling { id, old, new }).into_iter().collect()
    }

    pub fn start_trial(&mut self, list: Vec<Change>) {
        for (i, c) in list.iter().enumerate() {
            if let Err(e) = c.run(true, How::Try) {
                list[..i].iter().rev().for_each(|c| drop(c.run(false, How::Save)));
                self.status = Some((false, e.to_string()));
                self.reload_page();
                return;
            }
        }
        if !list.is_empty() {
            self.trial = Some(Trial { list, until: Instant::now() + CONFIRM });
        }
        self.reload_page();
    }

    fn end_trial(&mut self, keep: bool) {
        let Some(x) = self.trial.take() else { return };
        let mut r = Ok(());
        let order: Vec<_> = if keep { x.list.iter().collect() } else { x.list.iter().rev().collect() };
        for c in order {
            r = r.and(c.run(keep, How::Save));
        }
        if self.report(r).is_some() {
            self.say(t(if keep {
                ("Изменения сохранены", "Changes saved")
            } else {
                ("Прежние настройки возвращены", "Previous settings restored")
            }));
        }
        self.reload_page();
        let added = x.list.iter().find_map(|c| if let Change::Custom { new, .. } = c { Some(*new) } else { None });
        if let Some(new) = added.filter(|_| keep && self.status.as_ref().is_some_and(|s| s.0)) {
            self.desk.maker = None;
            self.desk.prefer(new.size(), new.hz());
            self.say(t((
                "Разрешение добавлено. Нажмите «Применить», чтобы включить его.",
                "The resolution was added. Press “Apply” to switch to it.",
            )));
        }
    }

    fn reload_page(&mut self) {
        match self.page {
            Page::Screen => self.load_monitors(),
            Page::Resolution | Page::Rotate | Page::Multi => self.desk.look(),
            _ => {}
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
            _ => self.desk.dirty(self.page),
        }
    }

    fn show_page(&mut self, page: Page) {
        self.page = page;
        self.tip = COLOR_TIP;
        self.status = None;
        match page {
            Page::Screen if !self.screen_dirty() => self.load_monitors(),
            Page::Color if !self.color_dirty() => self.load_color(None),
            Page::Settings3d if self.edits.is_empty() => self.open(self.target.clone()),
            _ if !self.desk.dirty(page) => self.desk.enter(page),
            _ => {}
        }
    }

    pub fn go(&mut self, page: Page) {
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

    fn menus(&mut self, ui: &mut egui::Ui) {
        let dir = settings::data_dir().join("backups");
        ui.menu_button(t(("Файл", "File")), |ui| {
            ui.set_width(290.0);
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
            ui.set_width(370.0);
            let on = menu::installed();
            if ui::item(ui, on, t(("Добавить контекстное меню рабочего стола", "Add Desktop Context Menu"))) {
                match if on { menu::uninstall() } else { menu::install() } {
                    Ok(()) => self.say(t(if on {
                        ("Пункт убран из меню рабочего стола", "Removed from the desktop menu")
                    } else {
                        ("Пункт добавлен в меню рабочего стола", "Added to the desktop menu")
                    })),
                    Err(e) => self.status = Some((false, tr!("Меню: {e}", "Menu: {e}"))),
                }
            }
        });
        for (i, name) in [(0, TREE[0].0), (1, TREE[1].0)] {
            ui.menu_button(t(name), |ui| {
                ui.set_width(290.0);
                if ui::item(ui, self.marks[i], t(MARKS[i].name)) {
                    self.set_mark(i, !self.marks[i]);
                }
            });
        }
        ui.menu_button(t(("Справка", "Help")), |ui| {
            ui.set_width(230.0);
            if ui::item(ui, false, t(("Сведения о системе", "System Information"))) {
                ui.close();
                self.info = Some(programs::system());
            }
        });
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.set_min_height(36.0);
            ui.spacing_mut().item_spacing.x = 2.0;
            if ui::icon_button(ui, !self.back.is_empty(), ui::BACK, t(("Назад", "Back"))).clicked() {
                self.step_back();
            }
            if ui::icon_button(ui, !self.forward.is_empty(), ui::FORWARD, t(("Вперёд", "Forward"))).clicked() {
                self.step_forward();
            }
            ui.add_space(10.0);
            ui.scope(|ui| {
                ui.spacing_mut().button_padding = egui::vec2(11.0, 5.0);
                let v = &mut ui.visuals_mut().widgets;
                for (w, alpha) in [(&mut v.inactive, 0.0), (&mut v.hovered, 0.08), (&mut v.active, 0.08), (&mut v.open, 0.1)] {
                    w.weak_bg_fill = ui::wash(alpha);
                    w.bg_stroke = Stroke::NONE;
                }
                self.menus(ui);
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let now = usize::from(lang::en());
                if let Some(i) = ui::segmented(ui, &["RU", "EN"], now).filter(|i| *i != now) {
                    self.set_language(i == 1);
                }
            });
        });
    }

    fn tasks(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("system").frame(Frame::new()).show_separator_line(false).show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui::ghost(ui, true, ui::INFO, t(("Сведения о системе", "System Information"))).clicked() {
                    self.info = Some(programs::system());
                }
            });
            ui.add_space(2.0);
        });
        egui::CentralPanel::no_frame().show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                for (i, (name, pages)) in TREE.iter().enumerate() {
                    ui::group(ui, [ui::CUBE, ui::DISPLAY, ui::VIDEO][i], t(*name), &mut self.groups[i]);
                    if self.groups[i] {
                        for page in *pages {
                            if ui::task(ui, self.page == *page, page.title()).clicked() {
                                self.go(*page);
                            }
                        }
                    }
                    ui.add_space(8.0);
                }
            });
        });
    }

    fn heading(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.set_min_height(30.0);
            let restores =
                matches!(self.page, Page::Settings3d | Page::Color | Page::VideoColor | Page::VideoImage);
            ui.label(RichText::new(self.page.title()).font(ui::title(26.0)));
            if !restores {
                return;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let long = t(("Восстановить значения по умолчанию", "Restore Defaults"));
                let short = t(("Восстановить", "Restore"));
                let (room, can) = (ui.available_width(), self.can_restore());
                let hint = t((
                    "Вернёт стандартные значения. Нужно ещё нажать «Применить».",
                    "Brings the default values back. You still need to press “Apply”.",
                ));
                let r = if room > 150.0 {
                    ui::ghost(ui, can, ui::UNDO, if room > 320.0 { long } else { short }).on_hover_text(hint)
                } else {
                    ui::icon_button(ui, can, ui::UNDO, hint)
                };
                if r.clicked() {
                    self.restore_page();
                }
            });
        });
        ui.label(RichText::new(self.page.about()).color(p().muted));
    }

    fn footer(&mut self, ui: &mut egui::Ui) {
        let dirty = self.dirty();
        let mut answer = None;
        let (about, usage) = self.help();
        let columns = [
            (("Описание", "Description"), about),
            (("Типичные ситуации применения", "Typical usage scenarios"), usage),
        ];
        ui.horizontal_top(|ui| {
            let narrow = ui.available_width() < 770.0;
            ui.spacing_mut().item_spacing.x = 8.0;
            let room = ui.available_width() - if narrow { 116.0 } else { 250.0 };
            let show = |ui: &mut egui::Ui, w: f32, (name, text): (Text, &str)| {
                if text.is_empty() {
                    return;
                }
                ui.allocate_ui_with_layout(egui::vec2(w, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(w);
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.label(RichText::new(t(name)).font(ui::semibold(14.0)));
                    ui::note(ui, text);
                });
            };
            let w = (room - 28.0) / 2.0;
            show(ui, w, columns[0]);
            ui.add_space(20.0);
            show(ui, w, columns[1]);
            if !dirty {
                return;
            }
            let side = if narrow {
                egui::Layout::top_down(egui::Align::Max)
            } else {
                egui::Layout::right_to_left(egui::Align::Min)
            };
            ui.with_layout(side, |ui| {
                let mut buttons = [(APPLY, true), (CANCEL, false)];
                if !narrow {
                    buttons.reverse();
                }
                for (name, yes) in buttons {
                    if (if yes { ui::primary } else { ui::plain })(ui, t(name)).clicked() {
                        answer = Some(yes);
                    }
                }
            });
        });
        match (self.page, answer) {
            (_, None) => {}
            (Page::Settings3d, Some(true)) => self.apply(),
            (Page::Settings3d, Some(false)) => {
                self.edits.clear();
                self.status = None;
            }
            (Page::Color, Some(true)) => self.color_save(),
            (Page::Color, Some(false)) => self.color_cancel(),
            (Page::Screen, Some(true)) => self.start_trial(self.scaling_change()),
            (Page::Screen, Some(false)) => self.load_monitors(),
            (page, Some(true)) => {
                let r = self.desk.apply(page);
                match self.report(r) {
                    Some(list) if !list.is_empty() => self.start_trial(list),
                    Some(_) if matches!(page, Page::VideoColor | Page::VideoImage) => {
                        self.say(t(("Настройки видео сохранены", "Video settings saved")));
                    }
                    Some(_) => self.say_applied(),
                    None => {}
                }
            }
            (page, Some(false)) => self.desk.enter(page),
        }
    }

    fn status(&mut self, ctx: &egui::Context, area: egui::Rect) {
        const SHOW: f64 = 6.0;
        let now = ctx.input(|i| i.time);
        let Some((ok, text)) = self.status.clone() else {
            self.status_since = None;
            return;
        };
        let since = match &self.status_since {
            Some((old, at)) if *old == text => *at,
            _ => now,
        };
        self.status_since = Some((text.clone(), since));
        if now - since > SHOW * if ok { 1.0 } else { 2.0 } {
            self.status = None;
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(500));
        ui::toast(ctx, area, ok, &text);
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        if let Some(x) = &self.trial {
            let left = x.until.saturating_duration_since(Instant::now());
            let mut answer = left.is_zero().then_some(false);
            let custom = x.list.iter().any(|c| matches!(c, Change::Custom { .. }));
            dialog("trial").show(ctx, |ui| {
                ui.set_width(400.0);
                if custom {
                    ui.heading(t(("Проверка разрешения", "Custom Resolution Test")));
                    ui.label(t((
                        "Картинка в порядке? Сохранить это пользовательское разрешение?",
                        "Does the picture look right? Save this custom resolution?",
                    )));
                } else {
                    ui.heading(t(("Применить изменения", "Apply Changes")));
                    ui.label(t((
                        "Конфигурация вашего рабочего стола изменилась. Сохранить эти изменения?",
                        "Your desktop configuration has changed. Would you like to keep these changes?",
                    )));
                }
                let secs = left.as_secs() + 1;
                ui::note(ui, &tr!("Восстановление через {secs} сек.", "Reverting in {secs} seconds."));
                answer = answer.or(answers(ui, t(YES), t(NO)));
            });
            ctx.request_repaint_after(Duration::from_millis(200));
            if let Some(keep) = answer {
                self.end_trial(keep);
            }
        } else {
            self.maker_dialog(ctx);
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
                ui.set_width(480.0);
                ui.heading(t(("Сведения о системе", "System Information")));
                ui.add_space(8.0);
                egui::Grid::new("info").num_columns(2).spacing([28.0, 4.0]).show(ui, |ui| {
                    for (name, value) in info {
                        ui.label(RichText::new(t(*name)).color(p().muted));
                        ui.label(value);
                        ui.end_row();
                    }
                });
                ui.add_space(6.0);
                let version = env!("CARGO_PKG_VERSION");
                ui::note(ui, &tr!(
                    "NvPanel {version}. Неофициальная программа, не связана с NVIDIA.",
                    "NvPanel {version}. Unofficial, not affiliated with NVIDIA."
                ));
                ui.add_space(8.0);
                close = ui::plain(ui, t(("Закрыть", "Close"))).clicked();
            });
            if close || modal.should_close() {
                self.info = None;
            }
        }
    }

    fn draw(&mut self, ui: &mut egui::Ui) {
        if ui::sync(ui.ctx()) || !self.painted {
            self.painted = true;
            ui::paint_caption();
        }
        ui.painter().rect_filled(ui.max_rect(), 0, p().chrome);
        let bar = |x, y| Frame::new().inner_margin(Margin::symmetric(x, y));
        egui::Panel::top("top").frame(bar(8, 2)).show_separator_line(false).show(ui, |ui| self.top_bar(ui));
        let side = egui::Panel::left("tasks").exact_size(296.0).resizable(false).show_separator_line(false);
        side.frame(Frame::new().inner_margin(Margin { left: 8, right: 12, top: 8, bottom: 8 })).show(ui, |ui| self.tasks(ui));
        let area = ui.available_rect_before_wrap();
        let sheets = self.page == Page::Settings3d;
        let band = Frame::new().inner_margin(Margin { left: 24, right: 20, top: 6, bottom: if sheets { 0 } else { 14 } });
        let band = egui::Panel::top("title").frame(band).show_separator_line(false);
        let low = band.show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            self.heading(ui);
            if sheets {
                ui.add_space(12.0);
                self.sheets(ui);
            }
        });
        let layer = ui.painter().add(egui::Shape::Noop);
        let mut sheet = egui::Rect::from_min_max(egui::pos2(area.left(), low.response.rect.bottom()), area.max - egui::vec2(8.0, 8.0));
        let silent = self.help().0.is_empty();
        let foot = egui::Panel::bottom("help").frame(bar(24, 14)).show_separator_line(false);
        let foot = if !silent && ui.available_height() > 440.0 {
            Some(foot.exact_size(if ui.available_width() < 770.0 { 124.0 } else { 108.0 }))
        } else if !silent && self.dirty() {
            Some(foot)
        } else {
            None
        };
        if let Some(foot) = foot {
            let r = foot.show(ui, |ui| self.footer(ui)).response.rect;
            sheet.max.y = r.top();
        }
        ui.painter().set(layer, egui::epaint::RectShape::filled(sheet, 8, p().bg));
        let content = egui::CentralPanel::default().frame(Frame::new().inner_margin(Margin {
            left: 24,
            right: 24,
            top: 14,
            bottom: 4,
        }));
        let r = content.show(ui, |ui| self.page(ui));
        let ctx = ui.ctx().clone();
        self.status(&ctx, r.response.rect);
        self.dialogs(&ctx);
    }
}

pub fn dialog(id: &str) -> egui::Modal {
    let frame = Frame::new()
        .fill(p().card)
        .stroke(Stroke::new(1.0, p().edge))
        .corner_radius(8)
        .shadow(egui::epaint::Shadow {
            offset: [0, 16],
            blur: 48,
            spread: 0,
            color: egui::Color32::from_black_alpha(90),
        })
        .inner_margin(Margin::same(26));
    egui::Modal::new(egui::Id::unique(id)).frame(frame)
}

pub fn answers(ui: &mut egui::Ui, yes: &str, no: &str) -> Option<bool> {
    let mut answer = None;
    ui.add_space(14.0);
    ui.horizontal(|ui| {
        if ui::primary(ui, yes).clicked() {
            answer = Some(true);
        }
        if ui::plain(ui, no).clicked() {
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
        self.desk.film = None;
    }
}
