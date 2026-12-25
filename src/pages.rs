use crate::app::{App, Page};
use crate::color::{self, Color, Tone, EVEN, NEUTRAL};
use crate::lang::{t, Text};
use crate::nvapi::Source;
use crate::scene;
use crate::settings::{Kind, Target, AA_LEVEL, DEFS, FIXED, GSYNC, MONITOR_TECH, SHADER_CACHE};
use crate::ui::{self, p, Feature, Fit};
use eframe::egui::epaint::Hsva;
use eframe::egui::{self, vec2, Color32, Image, Popup, PopupCloseBehavior, RichText};
use std::ops::RangeInclusive;

const FITS: [(Fit, Text); 4] = [
    (Fit::Aspect, ("Формат изображения", "Aspect ratio")),
    (Fit::Full, ("Во весь экран", "Full-screen")),
    (Fit::Center, ("Не выполнять масштабирование", "No scaling")),
    (Fit::Integer, ("Целочисленное масштабирование", "Integer scaling")),
];
const ON_GPU: Text = ("ГП", "GPU");
const ON_ANY: Text = ("На выбор драйвера", "Driver's choice");
pub const PICK_DISPLAY: Text =
    ("1. Выберите дисплей, параметры которого требуется изменить.", "1. Select the display you would like to change.");
const SAME: Text = ("Использовать глобальный параметр", "Use global setting");
const CHANNELS: [Text; 4] =
    [("Все каналы", "All channels"), ("Красный", "Red"), ("Зеленый", "Green"), ("Синий", "Blue")];

impl Page {
    pub fn title(self) -> &'static str {
        t(match self {
            Page::Preview => ("Регулировка настроек изображения с просмотром", "Adjust image settings with preview"),
            Page::Settings3d => ("Управление параметрами 3D", "Manage 3D settings"),
            Page::Physx => ("Настройка Surround, PhysX", "Configure Surround, PhysX"),
            Page::Resolution => ("Изменение разрешения", "Change resolution"),
            Page::Color => ("Регулировка параметров цвета рабочего стола", "Adjust desktop color settings"),
            Page::Rotate => ("Поворот дисплея", "Rotate display"),
            Page::Hdcp => ("Просмотр состояния HDCP", "View HDCP status"),
            Page::Audio => ("Настройка цифрового аудио", "Set up digital audio"),
            Page::Screen => ("Регулировка размера и положения рабочего стола", "Adjust desktop size and position"),
            Page::Gsync => ("Настройка G-SYNC", "Set up G-SYNC"),
            Page::Multi => ("Установка нескольких дисплеев", "Set up multiple displays"),
            Page::VideoColor => ("Регулировка параметров цвета для видео", "Adjust video color settings"),
            Page::VideoImage => ("Регулировка параметров изображения для видео", "Adjust video image settings"),
        })
    }

    pub fn about(self) -> &'static str {
        t(match self {
            Page::Preview => (
                "Быстрый выбор между скоростью и качеством. Действует во всех играх без своих настроек.",
                "A quick choice between speed and quality for every game without its own settings.",
            ),
            Page::Settings3d => (
                "Глобальные параметры действуют во всех играх. Для отдельной программы их можно заменить своими.",
                "Global settings apply to every game. Any program can have its own settings instead.",
            ),
            Page::Physx => (
                "Несколько мониторов как один экран и расчёт физики в играх.",
                "Several monitors as one screen, and physics in games.",
            ),
            Page::Resolution => (
                "Разрешение, частота обновления и формат сигнала для каждого дисплея.",
                "Resolution, refresh rate and signal format for each display.",
            ),
            Page::Color => (
                "Меняется сразу на экране. Если не нажать «Применить», вернётся прежний цвет.",
                "Changes show on screen at once. Without “Apply” the previous color comes back.",
            ),
            Page::Rotate => (
                "Поворачивает рабочий стол, если монитор стоит вертикально.",
                "Turns the desktop when the monitor stands on its side.",
            ),
            Page::Hdcp => (
                "HDCP защищает фильмы от копирования при передаче на экран.",
                "HDCP protects movies from copying on the way to the screen.",
            ),
            Page::Audio => (
                "Звук через HDMI и DisplayPort на колонки монитора или телевизора.",
                "Sound over HDMI and DisplayPort to the speakers of a monitor or TV.",
            ),
            Page::Screen => (
                "Как растянуть картинку, если разрешение игры меньше разрешения монитора.",
                "How to stretch the picture when a game runs below the monitor's resolution.",
            ),
            Page::Gsync => (
                "Монитор обновляется в такт игре, без разрывов и лишней задержки.",
                "The monitor refreshes in step with the game, without tearing or extra delay.",
            ),
            Page::Multi => (
                "Какие дисплеи включены, как они стоят и какой из них основной.",
                "Which displays are on, how they are arranged and which one is primary.",
            ),
            Page::VideoColor => (
                "Меняет только видео в плеере и браузере. Рабочий стол и игры остаются прежними.",
                "Changes only video in players and browsers. The desktop and games stay as they are.",
            ),
            Page::VideoImage => (
                "Резкость, подавление шума и увеличение видео в плеере и браузере.",
                "Sharpness, noise reduction and upscaling of video in players and browsers.",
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

const TABLE_HELP: (Text, Text) = (
    (
        "Список настроек видеокарты. Щёлкните параметр справа, чтобы его изменить.",
        "The list of graphics card settings. Click a value on the right to change it.",
    ),
    ("Зелёным выделено то, что задано вручную.", "Values that were set by hand are green."),
);
const VIDEO_HELP: (Text, Text) = (
    (
        "Включите видео и меняйте настройки, результат виден сразу. Без «Применить» всё вернётся.",
        "Play a video while you adjust, the result shows at once. Without “Apply” everything goes back.",
    ),
    (
        "Видео слишком тёмное, блёклое или шумное. Работает, если видео обрабатывает видеокарта NVIDIA.",
        "Video is too dark, pale or noisy. It works when the NVIDIA card processes the video.",
    ),
);
const NOTHING: (Text, Text) = (("", ""), ("", ""));

impl App {
    pub fn help(&self) -> (&'static str, &'static str) {
        let (a, b) = match self.page {
            Page::Settings3d => match self.row {
                Some(i) if i >= DEFS.len() => (FIXED[i - DEFS.len()].hint, FIXED[i - DEFS.len()].usage),
                Some(i) => (DEFS[i].hint, DEFS[i].usage),
                None => TABLE_HELP,
            },
            Page::Color => self.tip,
            Page::VideoColor | Page::VideoImage if self.tip != COLOR_TIP => self.tip,
            Page::VideoColor | Page::VideoImage => VIDEO_HELP,
            Page::Gsync => (GSYNC.hint, GSYNC.usage),
            Page::Preview => (
                (
                    "Производительность повышает частоту кадров, но кривые линии выглядят ступенчатыми. Качество делает их плавными.",
                    "Performance raises the frame rate, but curved lines look jagged. Quality makes them smooth.",
                ),
                (
                    "Не хочется разбираться в каждом параметре отдельно.",
                    "You do not want to deal with every setting one by one.",
                ),
            ),
            Page::Physx => (
                (
                    "PhysX считает в играх обломки, ткань и дым.",
                    "PhysX calculates debris, cloth and smoke in games.",
                ),
                ("Игры с поддержкой PhysX.", "Games that support PhysX."),
            ),
            Page::Resolution => (
                (
                    "После нажатия «Применить» есть 15 секунд, чтобы подтвердить режим. Иначе вернётся прежний.",
                    "After “Apply” you have 15 seconds to confirm the mode. Otherwise the previous one comes back.",
                ),
                (
                    "Монитор работает не на своей частоте или картинка выглядит размытой.",
                    "The monitor does not run at its full refresh rate or the picture looks blurry.",
                ),
            ),
            Page::Rotate => (
                (
                    "Мышь двигается относительно повёрнутой картинки.",
                    "The mouse follows the rotated picture.",
                ),
                ("Чтение и код на вертикальном мониторе.", "Reading and code on a vertical monitor."),
            ),
            Page::Hdcp => (
                ("Без HDCP фильмы с защитой не показываются или идут в низком качестве.", "Without HDCP protected movies do not play or drop to low quality."),
                ("Netflix или Blu-ray показывают чёрный экран.", "Netflix or Blu-ray shows a black screen."),
            ),
            Page::Audio => (
                ("В списке только дисплеи, которые сейчас принимают звук от видеокарты.", "Only displays that currently take sound from the graphics card are listed."),
                ("Нужно изменить устройство воспроизведения аудио.", "Changing the audio playback device."),
            ),
            Page::Multi => (
                (
                    "Расположение определяет, через какой край курсор переходит на другой дисплей.",
                    "The arrangement decides which edge the cursor crosses to reach the other display.",
                ),
                ("Курсор уходит не в ту сторону.", "The cursor leaves on the wrong side."),
            ),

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
                None => NOTHING,
            },
        };
        (t(a), t(b))
    }

    pub fn page(&mut self, ui: &mut egui::Ui) {
        match self.page {
            Page::Preview => self.page_preview(ui),
            Page::Settings3d => self.page_3d(ui),
            Page::Physx => self.page_physx(ui),
            Page::Resolution => self.page_resolution(ui),
            Page::Color => self.page_color(ui),
            Page::Rotate => self.page_rotate(ui),
            Page::Hdcp => self.page_hdcp(ui),
            Page::Audio => self.page_audio(ui),
            Page::Screen => self.page_screen(ui),
            Page::Gsync => self.page_gsync(ui),
            Page::Multi => self.page_multi(ui),
            Page::VideoColor => self.page_video_color(ui),
            Page::VideoImage => self.page_video_image(ui),
        }
    }

    pub fn sheets(&mut self, ui: &mut egui::Ui) {
        let program = self.target != Target::Global;
        let names = [
            t(("Глобальные параметры", "Global Settings")),
            t(("Программные настройки", "Program Settings")),
        ];
        match ui::sheets(ui, &names, program.into()) {
            Some(0) if program => self.open(Target::Global),
            Some(1) if !program => self.open_program(),
            _ => {}
        }
    }

    fn page_3d(&mut self, ui: &mut egui::Ui) {
        let program = self.target != Target::Global;
        if program {
            ui::step(ui, t(("1. Выберите программу для настройки:", "1. Select a program to customize:")));
            self.program_row(ui);
            let text = t((
                "Показывать только программы, найденные на этом компьютере",
                "Show only programs found on this computer",
            ));
            if ui::check(ui, &mut self.only_found, text).changed() {
                self.search();
            }
            ui.add_space(4.0);
            ui::step(ui, t(("2. Укажите настройки для этой программы:", "2. Specify the settings for this program:")));
        }
        let height = ui.available_height() - 34.0;
        ui::table(ui, t(("Функция", "Feature")), t(("Параметр", "Setting")), |ui, middle| {
            let sync = self.desk.can_sync();
            let hidden = |id: u32| (id == MONITOR_TECH && !sync) || (id == SHADER_CACHE && program);
            let mut rows: Vec<usize> = (0..DEFS.len()).filter(|i| !hidden(DEFS[*i].id)).collect();
            rows.extend(DEFS.len()..DEFS.len() + FIXED.len());
            let name = |i: usize| t(DEFS.get(i).map_or_else(|| FIXED[i - DEFS.len()].name, |d| d.name));
            rows.sort_by_key(|i| name(*i).to_lowercase());
            let list = egui::ScrollArea::vertical().auto_shrink([false, true]).min_scrolled_height(120.0);
            list.max_height(height).show(ui, |ui| {
                for i in rows {
                    if i < DEFS.len() { self.feature(ui, middle, i) } else { self.fixed(ui, middle, i) }
                }
            });
        });
    }

    fn program_row(&mut self, ui: &mut egui::Ui) {
        let Target::Profile(name) = self.target.clone() else { return };
        let (mut picked, mut add, mut remove, mut restore) = (None, false, false, false);
        ui.horizontal(|ui| {
            let labels = [("Добавить", "Add"), ("Удалить", "Remove"), ("Сбросить", "Reset")];
            let width = (ui.available_width() - 330.0).clamp(200.0, 440.0);
            let drop = ui::drop_button(ui, true, width, &self.label_of(&name));
            let opened = drop.clicked();
            if opened {
                self.query.clear();
                self.search();
            }
            let wide = width.max(360.0);
            let popup = Popup::menu(&drop).width(wide).close_behavior(PopupCloseBehavior::CloseOnClickOutside);
            popup.show(|ui| {
                ui.set_width(wide);
                let edit = egui::TextEdit::singleline(&mut self.query)
                    .prefix(RichText::new(ui::SEARCH).font(ui::glyph(12.0)).color(p().muted))
                    .hint_text(t(("Найти программу или cs2.exe", "Find a program or cs2.exe")))
                    .margin(egui::Margin::symmetric(10, 7))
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
                egui::ScrollArea::vertical().max_height(320.0).auto_shrink([false, true]).show_rows(ui, 32.0, n, |ui, r| {
                    for x in &self.hits[r] {
                        if ui::item(ui, x.profile == name, &x.label()) {
                            picked = Some(x.profile.clone());
                            ui.close();
                        }
                    }
                });
            });
            add = ui::plain(ui, t(labels[0])).clicked();
            let hint = t((
                "Удалить можно только программу, которую добавили вы",
                "Only programs you have added can be removed",
            ));
            let r = ui.add_enabled_ui(!self.predefined, |ui| ui::plain(ui, t(labels[1]))).inner;
            remove = r.on_disabled_hover_text(hint).clicked();
            restore = ui.add_enabled_ui(self.any_own(), |ui| ui::plain(ui, t(labels[2]))).inner.clicked();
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

    fn fixed(&mut self, ui: &mut egui::Ui, middle: f32, i: usize) {
        let x = &FIXED[i - DEFS.len()];
        let (row, _) = ui::feature(ui, &Feature {
            middle,
            name: t(x.name),
            value: t(x.value),
            was: None,
            own: false,
            changed: false,
            selected: self.row == Some(i),
            enabled: false,
        });
        if row.clicked() {
            self.row = Some(i);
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
        let was = cur.filter(|c| c.source == Source::Own).map_or_else(|| inherit.clone(), |c| d.label(c.value));
        let was = format!("{} {was}", t(("было:", "was:")));
        let level = d.id == AA_LEVEL;
        let (row, cell) = ui::feature(ui, &Feature {
            middle,
            name: t(d.name),
            value: &value,
            was: Some(&was),
            own: own.is_some(),
            changed: edited.is_some(),
            selected: self.row == Some(i),
            enabled: !level || self.level_open(),
        });
        if row.clicked() || cell.clicked() || cell.gained_focus() {
            self.row = Some(i);
        }
        let slider = if let Kind::Slider(s) = d.kind { Some(s) } else { None };
        let close = if slider.is_some() { PopupCloseBehavior::CloseOnClickOutside } else { PopupCloseBehavior::CloseOnClick };
        let mut pick = None;
        let width = cell.rect.width().max(if global { 260.0 } else { 330.0 });
        Popup::menu(&cell).width(width).close_behavior(close).show(|ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 1.0;
            let first = if global && self.defaults[i].is_some() {
                format!("{}: {inherit}", t(("По умолчанию", "Default")))
            } else {
                inherit.clone()
            };
            if !level && ui::item(ui, own.is_none(), &first) {
                pick = Some(None);
                ui.close();
            }
            for (v, x) in d.items().into_iter().filter(|x| !level || x.0 != 0) {
                if ui::item(ui, own == Some(v), &x) {
                    pick = Some(Some(v));
                    ui.close();
                }
            }
            if let Some(s) = slider {
                let limit = own.filter(|v| *v > 0);
                if ui::item(ui, limit.is_some(), t(("Вкл", "On"))) && limit.is_none() {
                    pick = Some(Some(s.start));
                }
                if let Some(v) = limit {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        let mut n = (v - s.shift) as i32;
                        let range = (s.min - s.shift) as i32..=(s.max - s.shift) as i32;
                        let a = ui::slider(ui, width - 100.0, &mut n, range.clone(), t(d.name), None);
                        let b = ui.add(egui::DragValue::new(&mut n).range(range).suffix(s.unit)).changed();
                        if a || b {
                            pick = Some(Some(n as u32 + s.shift));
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
        let picture = self.reference.get_or_insert_with(|| {
            ui.ctx().load_texture("reference", scene::reference(), egui::TextureOptions::NEAREST)
        });
        let picture = picture.id();
        let mut tip = self.tip;
        let mut channel = self.channel;
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui::step(ui, t(PICK_DISPLAY));
            ui.horizontal(|ui| {
                for (i, o) in self.outputs.iter().enumerate() {
                    let on = o.path == c.out.path;
                    let shown = self.desk.shown.iter().find(|s| s.out.path == o.path);
                    let (about, size) = shown.map_or((String::new(), (1920, 1080)), |s| (s.about(), s.size()));
                    if ui::monitor(ui, on, on || !dirty, &o.name, &about, size) && !on {
                        open = Some(i);
                    }
                }
            });
            ui.add_space(8.0);
            let mut v = c.cur;
            let wide = ui.available_width() > 680.0;
            ui.horizontal_top(|ui| {
                let left = ui.available_width() - if wide { SIDE + 20.0 } else { 0.0 };
                ui.vertical(|ui| {
                    ui.set_width(left);
                    ui::card(ui, |ui| {
                        ui::step(ui, t(("2. Отрегулируйте яркость, контрастность и гамму.", "2. Adjust brightness, contrast and gamma.")));
                        ui.horizontal(|ui| {
                            ui.allocate_ui_with_layout(vec2(NAME, 32.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                ui.set_min_width(NAME);
                                ui.label(t(("Цветовой канал:", "Color channel:")));
                            });
                            let names: Vec<_> = CHANNELS.iter().enumerate().map(|(i, n)| (i, t(*n).to_string())).collect();
                            let w = ui.available_width().min(220.0);
                            channel = ui::choose(ui, w, channel, &names).unwrap_or(channel);
                        });
                        let first = channel.saturating_sub(1);
                        let before = v.tone[first];
                        let mut now = before;
                        for (row, value) in COLORS[..3].iter().zip([&mut now.brightness, &mut now.contrast, &mut now.gamma]) {
                            row.show(ui, &mut tip, value, None);
                        }
                        if now != before {
                            let all = channel == 0;
                            let put = |t: &mut Tone| *t = now;
                            v.tone.iter_mut().enumerate().filter(|(i, _)| all || *i == first).for_each(|x| put(x.1));
                        }
                    });
                    ui::card(ui, |ui| {
                        ui::step(ui, t(("3. Применить следующие расширения:", "3. Apply the following enhancements:")));
                        let (gray, vivid) = (Color32::from_gray(120), Color32::from_rgb(255, 72, 40));
                        COLORS[3].show(ui, &mut tip, &mut v.vibrance, Some(&|x| gray.lerp_to_gamma(vivid, x)));
                        COLORS[4].show(ui, &mut tip, &mut v.hue, Some(&|x| Hsva::new(x, 0.72, 0.92, 1.0).into()));
                    });
                    let text = t(("Возвращать этот цвет при входе в Windows", "Re-apply this color at Windows sign-in"));
                    let hint = t((
                        "Иначе яркость, контрастность и гамма сбросятся после перезагрузки",
                        "Otherwise brightness, contrast and gamma are lost after a restart",
                    ));
                    let mut on = color::autostart();
                    if ui::check(ui, &mut on, text).on_hover_text(hint).changed()
                        && let Err(e) = color::set_autostart(on)
                    {
                        self.status = Some((false, e.to_string()));
                    }
                });
                if wide {
                    ui.add_space(12.0);
                    ui.vertical(|ui| {
                        ui.set_width(SIDE);
                        sample(ui, picture);
                        ui::curve(ui, CURVE, &c.cur.ramp());
                    });
                }
            });
            if !wide {
                ui.add_space(12.0);
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(SIDE);
                        sample(ui, picture);
                    });
                    ui.add_space(12.0);
                    ui.vertical(|ui| {
                        ui.add_space(26.0);
                        ui::curve(ui, CURVE, &c.cur.ramp());
                    });
                });
            }
            if v != c.cur {
                to = Some(v);
            }
            ui.add_space(20.0);
        });
        self.tip = tip;
        self.channel = channel;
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
            ui::step(ui, t(PICK_DISPLAY));
            ui.horizontal(|ui| {
                for x in &self.monitors {
                    let shown = self.desk.shown.iter().find(|s| x.name == s.out.name);
                    let about = shown.map_or_else(|| format!("{} x {}", x.width, x.height), |s| s.about());
                    if ui::monitor(ui, x.id == id, x.id == id || !dirty, &x.name, &about, (x.width, x.height)) && x.id != id {
                        open = Some((x.id, x.scaling));
                    }
                }
            });
            ui.add_space(8.0);
            ui::step(ui, t(("2. Применить следующие настройки:", "2. Apply the following settings:")));
            ui::card(ui, |ui| {
                ui.horizontal_top(|ui| {
                    let left = (ui.available_width() - 24.0) * 0.52;
                    ui.vertical(|ui| {
                        ui.set_width(left);
                        ui.label(t(("Выберите режим масштабирования:", "Select a scaling mode:")));
                        ui.spacing_mut().item_spacing.y = 2.0;
                        for (fit, name) in FITS {
                            if ui::fit_choice(ui, fit_of(mode) == Some(fit), fit, t(name)).clicked() {
                                mode = mode_of(fit, mode == 0 || forced(mode));
                            }
                        }
                        ui.spacing_mut().item_spacing.y = 8.0;
                        ui.add_space(10.0);
                        ui.label(t(("Выполнить масштабирование на:", "Perform scaling on:")));
                        match fit_of(mode) {
                            Some(fit) if fit != Fit::Integer => {
                                let items = [(true, t(ON_GPU).into()), (false, t(ON_ANY).into())];
                                if let Some(gpu) = ui::choose(ui, 240.0, forced(mode), &items) {
                                    mode = mode_of(fit, gpu);
                                }
                            }
                            _ => {
                                ui::drop_button(ui, false, 240.0, t(ON_GPU));
                            }
                        }
                    });
                    ui.add_space(12.0);
                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width().min(380.0));
                        ui.label(t(("Просмотр", "Preview")));
                        let aspect = m.width as f32 / m.height.max(1) as f32;
                        ui::fit_preview(ui, aspect, fit_of(mode).unwrap_or(Fit::Full));
                        ui::note(ui, t(("Игра 4:3 на этом дисплее", "A 4:3 game on this display")));
                    });
                });
            });
            ui.add_space(20.0);
        });
        self.screen = Some(open.unwrap_or((id, mode)));
    }
}

const NAME: f32 = 172.0;

pub struct ColorRow {
    pub name: Text,
    pub range: RangeInclusive<i32>,
    pub neutral: i32,
    pub unit: &'static str,
    pub about: Text,
    pub usage: Text,
}

pub const COLORS: &[ColorRow] = &[
    ColorRow {
        name: ("Яркость:", "Brightness:"),
        range: 0..=100,
        neutral: EVEN.brightness,
        unit: "%",
        about: ("Делает всю картинку светлее или темнее.", "Makes the whole picture lighter or darker."),
        usage: ("Рабочий стол слишком тёмный или слишком светлый.", "The desktop looks too dark or too bright."),
    },
    ColorRow {
        name: ("Контрастность:", "Contrast:"),
        range: 0..=100,
        neutral: EVEN.contrast,
        unit: "%",
        about: ("Разница между светлым и тёмным.", "The difference between light and dark."),
        usage: ("Картинка выглядит блёклой.", "The picture looks washed out."),
    },
    ColorRow {
        name: ("Гамма:", "Gamma:"),
        range: 30..=280,
        neutral: EVEN.gamma,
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

const SIDE: f32 = 252.0;
const CURVE: egui::Vec2 = vec2(SIDE, 132.0);

fn sample(ui: &mut egui::Ui, picture: egui::TextureId) {
    ui::step(ui, t(("Эталонное изображение:", "Reference image:")));
    ui.add(Image::new((picture, vec2(SIDE, 168.0))).corner_radius(4));
    ui::note(ui, t((
        "Все ступени должны различаться, и светлые, и тёмные.",
        "Every step should be visible, both light and dark.",
    )));
}

pub const COLOR_TIP: (Text, Text) = (
    ("Настройки цвета выбранного дисплея.", "Color settings of the selected display."),
    ("Наведите курсор на ползунок, чтобы узнать, что он меняет.", "Point at a slider to see what it changes."),
);

impl ColorRow {
    pub fn show(&self, ui: &mut egui::Ui, tip: &mut (Text, Text), v: &mut i32, track: Option<&dyn Fn(f32) -> Color32>) {
        let r = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let left = egui::Layout::left_to_right(egui::Align::Center);
            ui.allocate_ui_with_layout(vec2(NAME, 32.0), left, |ui| {
                ui.set_min_width(NAME);
                ui.label(t(self.name));
            });
            let w = ui.available_width() - 66.0 - 32.0 - 12.0;
            ui::slider(ui, w, v, self.range.clone(), t(self.name), track);
            let mut number = egui::DragValue::new(v).range(self.range.clone()).suffix(self.unit);
            if self.unit.is_empty() {
                number = number
                    .custom_formatter(|n, _| format!("{:.2}", n / 100.0))
                    .custom_parser(|s| s.replace(',', ".").parse::<f64>().ok().map(|n| n * 100.0));
            }
            ui.add_sized([66.0, 32.0], number);
            if ui::icon_button(ui, *v != self.neutral, ui::UNDO, t(("Вернуть стандартное", "Reset"))).clicked() {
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
            Page::VideoColor | Page::VideoImage => self.desk.film.as_ref().is_some_and(|f| !f.neutral()),
            _ => false,
        }
    }

    pub fn restore_page(&mut self) {
        match self.page {
            Page::Settings3d => self.clear_own(),
            Page::Color => self.color_move(Color { ..NEUTRAL }),
            Page::VideoColor | Page::VideoImage => self.turn_film(crate::video::NEUTRAL),
            _ => {}
        }
    }
}
