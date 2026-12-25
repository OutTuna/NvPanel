use crate::app::{App, Page};
use crate::color::{self, Color, NEUTRAL};
use crate::lang::{t, tr, Text};
use crate::nvapi::Source;
use crate::settings::{Kind, Target, DEFS, FPS_MAX, FPS_MIN};
use crate::ui::{self, p, Feature, Fit};
use eframe::egui::epaint::Hsva;
use eframe::egui::{self, vec2, Color32, Popup, PopupCloseBehavior, RichText};
use std::ops::RangeInclusive;

const FITS: [(Fit, Text); 4] = [
    (Fit::Aspect, ("Формат изображения", "Aspect ratio")),
    (Fit::Full, ("Во весь экран", "Full-screen")),
    (Fit::Center, ("Не выполнять масштабирование", "No scaling")),
    (Fit::Integer, ("Целочисленное масштабирование", "Integer scaling")),
];
const ON_GPU: Text = ("ГП", "GPU");
const ON_ANY: Text = ("На выбор драйвера", "Driver's choice");
const PICK_DISPLAY: Text =
    ("1. Выберите дисплей, параметры которого требуется изменить.", "1. Select the display you would like to change.");
const SAME: Text = ("Использовать глобальный параметр", "Use global setting");

impl Page {
    pub fn title(self) -> &'static str {
        t(match self {
            Page::Settings3d => ("Управление параметрами 3D", "Manage 3D settings"),
            Page::Color => ("Регулировка параметров цвета рабочего стола", "Adjust desktop color settings"),
            Page::Screen => ("Регулировка размера и положения рабочего стола", "Adjust desktop size and position"),
        })
    }

    pub fn icon(self) -> &'static str {
        match self {
            Page::Settings3d => ui::CUBE,
            Page::Color => ui::COLOR,
            Page::Screen => ui::SCREEN,
        }
    }

    fn about(self) -> &'static str {
        t(match self {
            Page::Settings3d => (
                "Глобальные параметры действуют во всех играх. Для отдельной программы их можно заменить своими.",
                "Global settings apply to every game. Any program can have its own settings instead.",
            ),
            Page::Color => (
                "Меняется сразу на экране. Если не нажать «Применить», вернётся прежний цвет.",
                "Changes show on screen at once. Without “Apply” the previous color comes back.",
            ),
            Page::Screen => (
                "Как растянуть картинку, если разрешение игры меньше разрешения монитора.",
                "How to stretch the picture when a game runs below the monitor's resolution.",
            ),
        })
    }
}

pub fn fit_of(mode: u32) -> Option<Fit> {
    match mode {
        1 | 2 => Some(Fit::Full),
        5 | 6 => Some(Fit::Aspect),
        3 | 7 => Some(Fit::Center),
        8 => Some(Fit::Integer),
        _ => None,
    }
}

fn forced(mode: u32) -> bool {
    !matches!(mode, 0 | 1 | 6 | 7)
}

pub fn mode_of(fit: Fit, gpu: bool) -> u32 {
    match (fit, gpu) {
        (Fit::Full, true) => 2,
        (Fit::Full, false) => 1,
        (Fit::Aspect, true) => 5,
        (Fit::Aspect, false) => 6,
        (Fit::Center, true) => 3,
        (Fit::Center, false) => 7,
        (Fit::Integer, _) => 8,
    }
}

impl App {
    pub fn help(&self) -> (&'static str, &'static str) {
        let (a, b) = match self.page {
            Page::Settings3d => match self.row {
                Some(i) => (DEFS[i].hint, DEFS[i].usage),
                None => (
                    (
                        "Список настроек видеокарты. Щёлкните параметр справа, чтобы его изменить.",
                        "The list of graphics card settings. Click a value on the right to change it.",
                    ),
                    (
                        "Жирным выделено то, что задано вручную.",
                        "Values that were set by hand are shown in bold.",
                    ),
                ),
            },
            Page::Color => self.tip,
            Page::Screen => match self.screen.and_then(|s| fit_of(s.1)) {
                Some(Fit::Aspect) => (
                    (
                        "Увеличивает картинку до края экрана и сохраняет её пропорции. По бокам остаются чёрные полосы.",
                        "Enlarges the picture to the screen edge and keeps its shape. Black bars stay at the sides.",
                    ),
                    ("Игра в 4:3 без искажений.", "Playing in 4:3 without distortion."),
                ),
                Some(Fit::Full) => (
                    (
                        "Растягивает картинку на весь экран. Пропорции меняются.",
                        "Stretches the picture over the whole screen. Its shape changes.",
                    ),
                    (
                        "Растянутые 4:3 в шутерах: модели выглядят шире.",
                        "Stretched 4:3 in shooters: player models look wider.",
                    ),
                ),
                Some(Fit::Center) => (
                    (
                        "Показывает картинку пиксель в пиксель по центру экрана.",
                        "Shows the picture pixel for pixel in the middle of the screen.",
                    ),
                    ("Нужна самая чёткая картинка, размер не важен.", "Sharpness matters more than size."),
                ),
                Some(Fit::Integer) => (
                    (
                        "Увеличивает каждый пиксель в целое число раз, без размытия.",
                        "Enlarges every pixel by a whole number, without blur.",
                    ),
                    ("Старые игры и пиксельная графика.", "Old games and pixel art."),
                ),
                None => (("", ""), ("", "")),
            },
        };
        (t(a), t(b))
    }

    pub fn page(&mut self, ui: &mut egui::Ui) {
        ui::note(ui, self.page.about());
        ui.add_space(6.0);
        match self.page {
            Page::Settings3d => self.page_3d(ui),
            Page::Color => self.page_color(ui),
            Page::Screen => self.page_screen(ui),
        }
    }

    fn page_3d(&mut self, ui: &mut egui::Ui) {
        ui::step(ui, t(("Использовать следующие настройки 3D:", "I would like to use the following 3D settings:")));
        let program = self.target != Target::Global;
        let names = [
            t(("Глобальные параметры", "Global Settings")),
            t(("Программные настройки", "Program Settings")),
        ];
        ui.spacing_mut().item_spacing.y = 0.0;
        let tab = ui::tabs(ui, &names, program.into());
        ui::card(ui, true, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            if program {
                ui::step(ui, t(("1. Выберите программу для настройки:", "1. Select a program to customize:")));
                self.program_row(ui);
                let text = t((
                    "Показывать только программы, найденные на этом компьютере",
                    "Show only programs found on this computer",
                ));
                if ui.checkbox(&mut self.only_found, text).changed() {
                    self.search();
                }
                ui::step(ui, t(("2. Укажите настройки для этой программы:", "2. Specify the settings for this program:")));
            } else {
                ui::step(ui, t(("Параметры:", "Settings:")));
            }
            ui.spacing_mut().item_spacing.y = 0.0;
            let middle = ui::table_head(ui, t(("Функция", "Feature")), t(("Параметр", "Setting")));
            let mut order: Vec<usize> = (0..DEFS.len()).collect();
            order.sort_by_key(|i| t(DEFS[*i].name).to_lowercase());
            let table = egui::ScrollArea::vertical().auto_shrink([false, true]).min_scrolled_height(120.0);
            table.max_height(ui.available_height() - 16.0).show(ui, |ui| {
                order.into_iter().for_each(|i| self.feature(ui, middle, i));
            });
        });
        match tab {
            Some(0) if program => self.open(Target::Global),
            Some(1) if !program => self.open_program(),
            _ => {}
        }
    }

    fn program_row(&mut self, ui: &mut egui::Ui) {
        let Target::Profile(name) = self.target.clone() else { return };
        let (mut picked, mut add, mut remove, mut restore) = (None, false, false, false);
        ui.horizontal(|ui| {
            let labels = [("Добавить", "Add"), ("Удалить", "Remove"), ("Восстановить", "Restore")];
            let width = (ui.available_width() - 352.0).clamp(200.0, 460.0);
            let drop = ui::drop_button(ui, true, width, &self.label_of(&name));
            let opened = drop.clicked();
            if opened {
                self.query.clear();
                self.search();
            }
            let popup = Popup::menu(&drop).width(width.max(340.0)).close_behavior(PopupCloseBehavior::CloseOnClickOutside);
            popup.show(|ui| {
                ui.set_width(width.max(340.0));
                let edit = egui::TextEdit::singleline(&mut self.query)
                    .prefix(RichText::new(ui::SEARCH).font(ui::glyph(12.0)).color(p().muted))
                    .hint_text(t(("Найти программу или cs2.exe", "Find a program or cs2.exe")))
                    .margin(egui::Margin::symmetric(9, 6))
                    .desired_width(f32::INFINITY);
                let edit = ui.add(edit);
                if opened {
                    edit.request_focus();
                }
                if edit.changed() {
                    self.search();
                }
                if self.hits.is_empty() {
                    ui::note(ui, t(("Ничего не найдено", "Nothing found")));
                }
                ui.spacing_mut().item_spacing.y = 0.0;
                let n = self.hits.len();
                egui::ScrollArea::vertical().max_height(300.0).auto_shrink([false, true]).show_rows(ui, 30.0, n, |ui, r| {
                    for x in &self.hits[r] {
                        if ui::item(ui, x.profile == name, &x.label()) {
                            picked = Some(x.profile.clone());
                            ui.close();
                        }
                    }
                });
            });
            add = ui.button(t(labels[0])).clicked();
            let hint = t((
                "Удалить можно только программу, которую добавили вы",
                "Only programs you have added can be removed",
            ));
            let r = ui.add_enabled(!self.predefined, egui::Button::new(t(labels[1]))).on_disabled_hover_text(hint);
            remove = r.clicked();
            restore = ui.add_enabled(self.any_own(), egui::Button::new(t(labels[2]))).clicked();
        });
        if let Some(n) = picked {
            self.open(Target::Profile(n));
        }
        if add {
            self.choose_exe();
        }
        if remove {
            self.removing = Some(name);
        }
        if restore {
            self.clear_own();
        }
    }

    fn feature(&mut self, ui: &mut egui::Ui, middle: f32, i: usize) {
        let d = &DEFS[i];
        let cur = self.now[i];
        let edited = self.edits.get(&i).copied();
        let global = self.target == Target::Global;
        let inherit = match cur {
            Some(c) if c.source == Source::Nvidia => {
                format!("{} ({})", t(("Значение NVIDIA", "NVIDIA's value")), d.label(c.value))
            }
            Some(c) if c.source == Source::Global => format!("{} ({})", t(SAME), d.label(c.value)),
            Some(_) if !global => t(SAME).to_string(),
            _ => match (self.defaults[i], global) {
                (Some(v), true) => d.label(v),
                (Some(v), false) => format!("{} ({})", t(SAME), d.label(v)),
                (None, true) => t(("По умолчанию", "Default")).to_string(),
                (None, false) => t(SAME).to_string(),
            },
        };
        let own = match edited {
            Some(v) => v,
            None => cur.filter(|c| c.source == Source::Own).map(|c| c.value),
        };
        let value = own.map_or_else(|| inherit.clone(), |v| d.label(v));
        let (row, cell) = ui::feature(ui, &Feature {
            middle,
            name: t(d.name),
            value: &value,
            own: own.is_some(),
            changed: edited.is_some(),
            selected: self.row == Some(i),
        });
        if row.clicked() || cell.clicked() || cell.gained_focus() {
            self.row = Some(i);
        }
        let fps = matches!(d.kind, Kind::Fps);
        let close = if fps { PopupCloseBehavior::CloseOnClickOutside } else { PopupCloseBehavior::CloseOnClick };
        let mut pick = None;
        let width = cell.rect.width().max(if global { 260.0 } else { 330.0 });
        Popup::menu(&cell).width(width).close_behavior(close).show(|ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 0.0;
            let first = if global {
                format!("{}: {inherit}", t(("По умолчанию", "Default")))
            } else {
                inherit.clone()
            };
            if ui::item(ui, own.is_none(), &first) {
                pick = Some(None);
                ui.close();
            }
            let items: Vec<(u32, String)> = match &d.kind {
                Kind::Choice(c) => c.iter().map(|(v, x)| (*v, t(*x).to_string())).collect(),
                Kind::Aniso => [0, 2, 4, 8, 16].map(|v| (v, d.label(v))).to_vec(),
                Kind::Latency => (0..3).map(|v| (v, d.label(v))).collect(),
                Kind::Fps => vec![(0, d.label(0))],
            };
            for (v, x) in &items {
                if ui::item(ui, own == Some(*v), x) {
                    pick = Some(Some(*v));
                    ui.close();
                }
            }
            if fps {
                let limit = own.filter(|v| *v > 0);
                if ui::item(ui, limit.is_some(), t(("Вкл", "On"))) && limit.is_none() {
                    pick = Some(Some(144));
                }
                if let Some(mut v) = limit {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().slider_width = width - 110.0;
                        let slider = egui::Slider::new(&mut v, FPS_MIN..=FPS_MAX).logarithmic(true).show_value(false);
                        let a = ui.add(slider).changed();
                        let b = ui.add(egui::DragValue::new(&mut v).range(FPS_MIN..=FPS_MAX).suffix(" FPS")).changed();
                        if a || b {
                            pick = Some(Some(v));
                        }
                    });
                }
            }
        });
        if let Some(v) = pick {
            self.edit(i, v);
        }
    }

    fn page_color(&mut self, ui: &mut egui::Ui) {
        let dirty = self.color_dirty();
        let (mut open, mut to) = (None, None);
        let Some(c) = &self.color else { return };
        let mut tip = self.tip;
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui::card(ui, false, |ui| {
                ui::step(ui, t(PICK_DISPLAY));
                ui.horizontal(|ui| {
                    for (i, o) in self.outputs.iter().enumerate() {
                        let on = o.path == c.out.path;
                        if ui::monitor(ui, on, on || !dirty, &o.name) && !on {
                            open = Some(i);
                        }
                    }
                });
                ui.add_space(6.0);
                let mut v = c.cur;
                let gray = |x: f32| Color32::from_gray((x.clamp(0.0, 1.0) * 255.0) as u8);
                ui.horizontal_top(|ui| {
                    let side = (ui.available_width() - 440.0).clamp(140.0, 236.0);
                    let left = ui.available_width() - side - 24.0;
                    ui.allocate_ui_with_layout(vec2(left, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(left);
                        let text = ("2. Отрегулируйте яркость, контрастность и гамму.", "2. Adjust brightness, contrast and gamma.");
                        ui::step(ui, t(text));
                        for (row, value) in COLORS[..3].iter().zip([&mut v.brightness, &mut v.contrast, &mut v.gamma]) {
                            let name = row.name.1;
                            row.show(ui, &mut tip, value, |x| match name {
                                "Brightness:" => gray(0.08 + x * 0.88),
                                "Contrast:" => gray(0.5 + if (x * 24.0) as u32 % 2 == 0 { x * 0.45 } else { x * -0.45 }),
                                _ => gray(0.4f32.powf(1.0 / (0.3 + x * 2.5))),
                            });
                        }
                        ui.add_space(6.0);
                        ui::step(ui, t(("3. Применить следующие расширения:", "3. Apply the following enhancements:")));
                        let vivid = Color32::from_rgb(255, 72, 40);
                        COLORS[3].show(ui, &mut tip, &mut v.vibrance, |x| gray(0.47).lerp_to_gamma(vivid, x));
                        COLORS[4].show(ui, &mut tip, &mut v.hue, |x| Hsva::new(x, 0.72, 0.92, 1.0).into());
                        ui.add_space(4.0);
                        let text = t(("Возвращать этот цвет при входе в Windows", "Re-apply this color at Windows sign-in"));
                        let hint = t((
                            "Иначе яркость, контрастность и гамма сбросятся после перезагрузки",
                            "Otherwise brightness, contrast and gamma are lost after a restart",
                        ));
                        let mut on = color::autostart();
                        if ui.checkbox(&mut on, text).on_hover_text(hint).changed()
                            && let Err(e) = color::set_autostart(on)
                        {
                            self.status = Some((false, e.to_string()));
                        }
                    });
                    ui.add_space(16.0);
                    ui.vertical(|ui| {
                        ui.set_width(side);
                        ui.spacing_mut().item_spacing.y = 5.0;
                        ui::step(ui, t(("Эталонное изображение:", "Reference image:")));
                        ui::patches(ui, 34.0, &(0..12).map(|i| gray(i as f32 / 11.0)).collect::<Vec<_>>());
                        ui::patches(ui, 34.0, &(0..12).map(|i| Color32::from_gray(i * 5)).collect::<Vec<_>>());
                        let hues: Vec<_> = (0..12).map(|i| Hsva::new(i as f32 / 12.0, 0.6, 0.85, 1.0).into()).collect();
                        ui::patches(ui, 34.0, &hues);
                        ui::note(ui, t((
                            "Все ступени должны различаться, и светлые, и тёмные.",
                            "Every step should be visible, both light and dark.",
                        )));
                        ui::curve(ui, vec2(side, 108.0), &c.cur.ramp()[0]);
                    });
                });
                if v != c.cur {
                    to = Some(v);
                }
            });
            ui.add_space(12.0);
        });
        self.tip = tip;
        if let Some(path) = open.and_then(|i| self.outputs.get(i)).map(|o| o.path.clone()) {
            self.load_color(Some(&path));
        }
        if let Some(v) = to {
            self.color_move(v);
        }
    }

    fn page_screen(&mut self, ui: &mut egui::Ui) {
        let Some((id, mut mode)) = self.screen else { return };
        let Some(m) = self.monitors.iter().find(|m| m.id == id) else { return };
        let dirty = self.screen_dirty();
        let mut open = None;
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui::card(ui, false, |ui| {
                ui::step(ui, t(PICK_DISPLAY));
                ui.horizontal(|ui| {
                    for x in &self.monitors {
                        if ui::monitor(ui, x.id == id, x.id == id || !dirty, &x.name) && x.id != id {
                            open = Some((x.id, x.scaling));
                        }
                    }
                });
                ui.add_space(6.0);
                ui::step(ui, t(("2. Применить следующие настройки:", "2. Apply the following settings:")));
                ui.horizontal_top(|ui| {
                    let left = (ui.available_width() - 24.0) * 0.5;
                    ui.allocate_ui_with_layout(vec2(left, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(left);
                        ui.label(t(("Выберите режим масштабирования:", "Select a scaling mode:")));
                        ui.spacing_mut().item_spacing.y = 0.0;
                        for (fit, name) in FITS {
                            if ui::fit_choice(ui, fit_of(mode) == Some(fit), fit, t(name)).clicked() {
                                mode = mode_of(fit, mode == 0 || forced(mode));
                            }
                        }
                        ui.spacing_mut().item_spacing.y = 6.0;
                        ui.add_space(12.0);
                        ui.label(t(("Выполнить масштабирование на:", "Perform scaling on:")));
                        let fit = fit_of(mode);
                        let fixed = matches!(fit, None | Some(Fit::Integer));
                        let now = if mode == 0 { "" } else { t(if forced(mode) { ON_GPU } else { ON_ANY }) };
                        let drop = ui::drop_button(ui, !fixed, 220.0, now);
                        Popup::menu(&drop).width(220.0).show(|ui| {
                            ui.set_width(220.0);
                            for (gpu, name) in [(true, ON_GPU), (false, ON_ANY)] {
                                if ui::item(ui, forced(mode) == gpu, t(name))
                                    && let Some(fit) = fit
                                {
                                    mode = mode_of(fit, gpu);
                                }
                            }
                        });
                    });
                    ui.add_space(16.0);
                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width().min(380.0));
                        ui.label(t(("Просмотр", "Preview")));
                        let aspect = m.width as f32 / m.height.max(1) as f32;
                        ui::fit_preview(ui, aspect, fit_of(mode).unwrap_or(Fit::Full));
                        let hz = m.refresh_mhz as f32 / 1000.0;
                        ui::note(ui, t(("Игра 4:3 на этом дисплее", "A 4:3 game on this display")));
                        let (w, h) = (m.width, m.height);
                        ui.label(tr!("Разрешение: {w} x {h}", "Resolution: {w} x {h}"));
                        ui.label(tr!("Частота обновления: {hz:.0} Гц", "Refresh rate: {hz:.0} Hz"));
                    });
                });
            });
            ui.add_space(12.0);
        });
        self.screen = Some(open.unwrap_or((id, mode)));
    }
}

struct ColorRow {
    name: Text,
    range: RangeInclusive<i32>,
    neutral: i32,
    unit: &'static str,
    about: Text,
    usage: Text,
}

const COLORS: &[ColorRow] = &[
    ColorRow {
        name: ("Яркость:", "Brightness:"),
        range: 0..=100,
        neutral: NEUTRAL.brightness,
        unit: "%",
        about: ("Делает всю картинку светлее или темнее.", "Makes the whole picture lighter or darker."),
        usage: ("Рабочий стол слишком тёмный или слишком светлый.", "The desktop looks too dark or too bright."),
    },
    ColorRow {
        name: ("Контрастность:", "Contrast:"),
        range: 0..=100,
        neutral: NEUTRAL.contrast,
        unit: "%",
        about: ("Разница между светлым и тёмным.", "The difference between light and dark."),
        usage: ("Картинка выглядит блёклой.", "The picture looks washed out."),
    },
    ColorRow {
        name: ("Гамма:", "Gamma:"),
        range: 30..=280,
        neutral: NEUTRAL.gamma,
        unit: "",
        about: (
            "Меняет средние тона. Чёрный и белый остаются на месте.",
            "Changes the middle tones. Black and white stay where they are.",
        ),
        usage: ("В играх плохо видно тёмные углы.", "Dark corners are hard to see in games."),
    },
    ColorRow {
        name: ("Цифровая интенсивность:", "Digital vibrance:"),
        range: 0..=100,
        neutral: NEUTRAL.vibrance,
        unit: "%",
        about: (
            "Насыщенность цветов. При 0 % картинка почти чёрно-белая.",
            "How rich the colors are. At 0% the picture is almost black and white.",
        ),
        usage: ("Нужно, чтобы противники сильнее выделялись на фоне.", "Making opponents stand out from the background."),
    },
    ColorRow {
        name: ("Оттенок:", "Hue:"),
        range: 0..=359,
        neutral: NEUTRAL.hue,
        unit: "°",
        about: ("Сдвигает все цвета по кругу.", "Shifts all colors around the color wheel."),
        usage: ("Цвета выглядят неестественно.", "Colors look unnatural."),
    },
];

pub const COLOR_TIP: (Text, Text) = (
    ("Настройки цвета выбранного дисплея.", "Color settings of the selected display."),
    ("Наведите курсор на ползунок, чтобы узнать, что он меняет.", "Point at a slider to see what it changes."),
);

impl ColorRow {
    fn show(&self, ui: &mut egui::Ui, tip: &mut (Text, Text), v: &mut i32, track: impl Fn(f32) -> Color32) {
        let r = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let left = egui::Layout::left_to_right(egui::Align::Center);
            ui.allocate_ui_with_layout(vec2(168.0, 30.0), left, |ui| {
                ui.set_min_width(168.0);
                ui.label(t(self.name));
            });
            let w = ui.available_width() - 66.0 - 28.0 - 12.0;
            ui::slider(ui, w, v, self.range.clone(), self.neutral, t(self.name), track);
            let mut number = egui::DragValue::new(v).range(self.range.clone()).suffix(self.unit);
            if self.unit.is_empty() {
                number = number
                    .custom_formatter(|n, _| format!("{:.2}", n / 100.0))
                    .custom_parser(|s| s.replace(',', ".").parse::<f64>().ok().map(|n| n * 100.0));
            }
            ui.add_sized([66.0, 28.0], number);
            if ui::icon_button(ui, *v != self.neutral, ui::UNDO, t(("Вернуть стандартное", "Reset"))) {
                *v = self.neutral;
            }
        });
        if ui.rect_contains_pointer(r.response.rect) {
            *tip = (self.about, self.usage);
        }
    }
}

impl App {
    pub fn can_restore(&self) -> bool {
        match self.page {
            Page::Settings3d => self.any_own(),
            Page::Color => self.color.as_ref().is_some_and(|c| c.cur != NEUTRAL),
            Page::Screen => false,
        }
    }

    pub fn restore_page(&mut self) {
        match self.page {
            Page::Settings3d => self.clear_own(),
            Page::Color => self.color_move(Color { ..NEUTRAL }),
            Page::Screen => {}
        }
    }
}
