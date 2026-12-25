use crate::app::App;
use crate::desk::{row, scroll, Desk};
use crate::lang::{t, Text};
use crate::pages::{ColorRow, PICK_DISPLAY};
use crate::ui::{self, p};
use crate::video::{self, Video, AUTO, NEUTRAL};
use eframe::egui::epaint::Hsva;
use eframe::egui::{self, Color32};

pub struct Film {
    pub pick: usize,
    at: Option<video::Place>,
    start: Video,
    pub now: Video,
    upscale: bool,
    hdr: bool,
    tab: usize,
    split: bool,
    error: Option<String>,
}

impl Film {
    pub fn dirty(&self) -> bool {
        self.now != self.start
    }

    pub fn keep(&mut self) {
        self.start = self.now;
    }

    pub fn neutral(&self) -> bool {
        self.now == NEUTRAL
    }

    pub fn turn(&mut self, to: Video) -> crate::nvapi::Res<()> {
        let Some(at) = self.at else { return Ok(()) };
        video::change(at, &self.now, &to)?;
        self.now = to;
        Ok(())
    }
}

impl Drop for Film {
    fn drop(&mut self) {
        let _ = self.turn(self.start);
    }
}

const HUE: ColorRow = ColorRow {
    name: ("Оттенок:", "Hue:"),
    range: -180..=180,
    neutral: 0,
    unit: "°",
    about: ("Сдвигает цвета видео по кругу.", "Shifts the colors of video around the color wheel."),
    usage: ("Лица в видео зелёные или красные.", "Faces in video look green or red."),
};
const SATURATION: ColorRow = ColorRow {
    name: ("Насыщенность:", "Saturation:"),
    range: 0..=100,
    neutral: NEUTRAL.saturation,
    unit: "%",
    about: ("Насыщенность цветов видео.", "How rich the colors of video are."),
    usage: ("Видео выглядит блёклым или слишком ярким.", "Video looks pale or too vivid."),
};

const BRIGHTNESS: ColorRow = ColorRow {
    name: ("Яркость:", "Brightness:"),
    range: 0..=100,
    neutral: 50,
    unit: "%",
    about: ("Делает всё видео светлее или темнее.", "Makes the whole video lighter or darker."),
    usage: ("Видео слишком тёмное или слишком светлое.", "Video is too dark or too bright."),
};
const CONTRAST: ColorRow = ColorRow {
    name: ("Контрастность:", "Contrast:"),
    range: 0..=100,
    neutral: 50,
    unit: "%",
    about: ("Разница между светлым и тёмным в видео.", "The difference between light and dark in video."),
    usage: ("Видео выглядит серым или слишком резким.", "Video looks gray or too harsh."),
};

const fn gamma(name: Text) -> ColorRow {
    ColorRow {
        name,
        range: 30..=150,
        neutral: 100,
        unit: "",
        about: ("Меняет средние тона видео.", "Changes the middle tones of video."),
        usage: ("В тёмных сценах ничего не видно.", "Dark scenes are hard to see."),
    }
}

const GAMMA: [ColorRow; 3] = [gamma(("Красный:", "Red:")), gamma(("Зеленый:", "Green:")), gamma(("Синий:", "Blue:"))];
const BY_PLAYER: Text = ("С помощью настроек видеопроигрывателя", "With the video player settings");
const BY_NVIDIA: Text = ("С помощью настроек NVIDIA", "With the NVIDIA settings");
const PLAYER: Text = ("Использовать настройку видеопроигрывателя", "Use the video player setting");
const OURS: Text = ("Использовать настройку NVIDIA", "Use the NVIDIA setting");

const EDGE: ColorRow = ColorRow {
    name: ("Сила:", "Strength:"),
    range: 0..=100,
    neutral: 0,
    unit: "%",
    about: ("Делает контуры в видео чётче.", "Makes edges in video sharper."),
    usage: ("Видео выглядит размытым.", "Video looks blurry."),
};
const NOISE: ColorRow = ColorRow {
    name: ("Сила:", "Strength:"),
    range: 0..=100,
    neutral: 0,
    unit: "%",
    about: ("Убирает зерно и помехи сжатия.", "Removes grain and compression noise."),
    usage: ("В старом или сжатом видео много шума.", "Old or compressed video looks noisy."),
};

impl Desk {
    pub fn open_film(&mut self, i: usize) {
        let (tab, split) = self.film.as_ref().map_or((0, false), |f| (f.tab, f.split));
        self.film = None;
        let pick = i.min(self.shown.len().saturating_sub(1));
        let Some(s) = self.shown.get(pick) else { return };
        let twins = self.shown[..pick].iter().filter(|x| x.out.edid == s.out.edid).count();
        let mut film = Film {
            pick,
            at: None,
            start: NEUTRAL,
            now: NEUTRAL,
            upscale: false,
            hdr: false,
            tab,
            split,
            error: None,
        };
        let read = video::read([0, 0]).map(|_| video::place(s.out.edid, twins));
        match read.and_then(|at| at.map(|at| video::read(at).map(|v| (at, v))).transpose()) {
            Ok(Some((at, v))) => {
                (film.at, film.start, film.now) = (Some(at), v, v);
                (film.upscale, film.hdr) = (video::can_upscale(at), video::hdr_ready(at));
                film.split |= v.gamma[0] != v.gamma[1] || v.gamma[1] != v.gamma[2];
            }
            Ok(None) => {
                film.error = Some(
                    t(("Драйвер не нашёл этот дисплей среди своих.", "The driver does not list this display.")).into(),
                );
            }
            Err(e) => film.error = Some(e.to_string()),
        }
        self.film = Some(film);
    }
}

fn choice(ui: &mut egui::Ui, on: &mut bool, names: [Text; 2]) {
    if ui::radio(ui, !*on, t(names[0])).clicked() {
        *on = false;
    }
    if ui::radio(ui, *on, t(names[1])).clicked() {
        *on = true;
    }
}

impl App {
    pub fn turn_film(&mut self, to: Video) {
        let r = self.desk.film.as_mut().map_or(Ok(()), |f| f.turn(to));
        if self.report(r).is_some() {
            self.status = None;
        }
    }

    fn film_page(&mut self, ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui, &mut Film, &mut Video, &mut (Text, Text))) {
        let mut open = None;
        let mut to = None;
        let mut tip = self.tip;
        scroll(ui, |ui| {
            ui::step(ui, t(PICK_DISPLAY));
            let Some(film) = &mut self.desk.film else { return };
            ui.horizontal(|ui| {
                for (i, s) in self.desk.shown.iter().enumerate() {
                    let on = i == film.pick;
                    if ui::monitor(ui, on, on || !film.dirty(), &s.out.name, &s.about(), s.aspect()) && !on {
                        open = Some(i);
                    }
                }
            });
            ui.add_space(8.0);
            if let Some(e) = &film.error {
                let title = t(("Настройки видео недоступны.", "Video settings are not available."));
                return ui::fact(ui, ui::VIDEO, p().bad, title, e);
            }
            let mut v = film.now;
            add(ui, film, &mut v, &mut tip);
            to = (v != film.now).then_some(v);
        });
        self.tip = tip;
        if let Some(v) = to {
            self.turn_film(v);
        }
        if let Some(i) = open {
            self.desk.open_film(i);
        }
    }

    pub fn page_video_color(&mut self, ui: &mut egui::Ui) {
        self.film_page(ui, |ui, film, v, tip| {
            ui::step(ui, t(("2. Как выполнить настройку цвета?", "2. How do you make color adjustments?")));
            ui::card(ui, |ui| {
                choice(ui, &mut v.own, [BY_PLAYER, BY_NVIDIA]);
                ui.add_space(4.0);
                let names = [("Цвет", "Color"), ("Гамма", "Gamma"), ("Дополнительно", "Advanced")].map(t);
                film.tab = ui::tabs(ui, &names, film.tab).unwrap_or(film.tab);
                ui.add_space(8.0);
                ui.add_enabled_ui(v.own, |ui| match film.tab {
                    0 => {
                        BRIGHTNESS.show(ui, tip, &mut v.brightness, None);
                        CONTRAST.show(ui, tip, &mut v.contrast, None);
                        let (gray, vivid) = (Color32::from_gray(120), Color32::from_rgb(255, 72, 40));
                        HUE.show(ui, tip, &mut v.hue, Some(&|x| Hsva::new((x + 0.5).fract(), 0.72, 0.92, 1.0).into()));
                        SATURATION.show(ui, tip, &mut v.saturation, Some(&|x| gray.lerp_to_gamma(vivid, x)));
                    }
                    1 => {
                        let before = v.gamma;
                        for (row, value) in GAMMA.iter().zip(&mut v.gamma) {
                            row.show(ui, tip, value, None);
                        }
                        let moved = (0..3).find(|i| v.gamma[*i] != before[*i]);
                        let mut linked = !film.split;
                        if ui::check(ui, &mut linked, t(("Менять все три вместе", "Move all three together"))).changed() {
                            film.split = !linked;
                        }
                        if linked && let Some(i) = moved {
                            v.gamma = [v.gamma[i]; 3];
                        }
                    }
                    _ => {
                        let items = [
                            (false, t(("Ограниченный (16-235)", "Limited (16-235)")).to_string()),
                            (true, t(("Полный (0-255)", "Full (0-255)")).to_string()),
                        ];
                        let picked = row(ui, ("Динамический диапазон:", "Dynamic range:"), |ui| {
                            ui::choose(ui, 260.0, v.full, &items)
                        });
                        v.full = picked.unwrap_or(v.full);
                    }
                });
            });
        });
    }

    pub fn page_video_image(&mut self, ui: &mut egui::Ui) {
        self.film_page(ui, |ui, film, v, tip| {
            ui::step(ui, t(("2. Настройте параметры изображения.", "2. Adjust the image settings.")));
            for (name, value, strength) in [
                (("Повышение резкости контуров:", "Edge enhancement:"), &mut v.edge, EDGE),
                (("Подавление шума:", "Noise reduction:"), &mut v.noise, NOISE),
            ] {
                ui::card(ui, |ui| {
                    ui::step(ui, t(name));
                    let mut on = value.is_some();
                    choice(ui, &mut on, [PLAYER, OURS]);
                    let mut n = value.unwrap_or(0);
                    ui.add_enabled_ui(on, |ui| strength.show(ui, tip, &mut n, None));
                    *value = on.then_some(n);
                });
            }
            ui::card(ui, |ui| {
                ui::step(ui, t(("Устранение чересстрочности:", "Deinterlacing:")));
                let text = t(("Использовать обратное телекино", "Use inverse telecine"));
                ui::check(ui, &mut v.film, text);
            });
            ui::card(ui, |ui| {
                ui::step(ui, t(("Улучшение видео RTX:", "RTX video enhancement:")));
                let mut on = v.upscale != 0;
                ui.add_enabled_ui(film.upscale, |ui| {
                    if ui::check(ui, &mut on, t(("Суперразрешение", "Super resolution"))).changed() {
                        v.upscale = if on { AUTO } else { 0 };
                    }
                });
                if on {
                    let mut items = vec![(AUTO, t(("Автоматически", "Auto")).to_string())];
                    items.extend((1..=4).map(|i| (i, i.to_string())));
                    let picked = row(ui, ("Качество:", "Quality:"), |ui| ui::choose(ui, 260.0, v.upscale, &items));
                    v.upscale = picked.unwrap_or(v.upscale);
                }
                ui.add_enabled_ui(film.hdr, |ui| ui::check(ui, &mut v.hdr, t(("Расширенный динамический диапазон", "High Dynamic Range"))));
                if !film.hdr {
                    ui::note(ui, t(("Сначала включите HDR в параметрах экрана Windows.", "Enable HDR in Windows Display Settings first.")));
                }
            });
        });
    }
}