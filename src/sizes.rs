use crate::app::{answers, dialog, App, Change, CANCEL};
use crate::custom::{self, Custom, Line, Timing, MANUAL, STANDARDS};
use crate::desk::row;
use crate::lang::{t, tr, Text};
use crate::ui::{self, p};
use eframe::egui::{self, vec2, DragValue, RichText};

pub struct Form {
    size: (u32, u32),
    hz: f32,
    standard: u32,
    lines: [Line; 2],
    timing: Option<Timing>,
    old: Option<Custom>,
}

pub struct Maker {
    id: u32,
    form: Option<Form>,
}

impl Maker {
    pub fn new(id: u32) -> Self {
        Maker { id, form: None }
    }
}

impl Form {
    fn new(id: u32, size: (u32, u32), hz: f32) -> Self {
        let line = Line { active: 0, front: 0, sync: 0, total: 0, negative: false };
        let mut f = Form { size, hz, standard: STANDARDS[0].0, lines: [line; 2], timing: None, old: None };
        f.count(id);
        f
    }

    fn edit(c: Custom) -> Self {
        let now = c.timing();
        let hz = now.millihertz() as f32 / 1000.0;
        Form { size: c.size(), hz, standard: MANUAL, lines: now.lines(), timing: Some(now), old: Some(c) }
    }

    fn count(&mut self, id: u32) {
        if self.standard == MANUAL {
            self.timing = Timing::by_hand(self.lines, self.hz);
        } else {
            self.timing = custom::timing(id, self.size, self.hz, self.standard).ok();
            if let Some(x) = &self.timing {
                self.lines = x.lines();
            }
        }
    }

    fn show(&mut self, ui: &mut egui::Ui, id: u32) {
        let mut changed = false;
        ui::step(ui, t(("Режим отображения (на базе Windows):", "Display mode (as reported by Windows):")));
        let number = |ui: &mut egui::Ui, v: &mut u32| {
            ui.add_sized([FIELD, 32.0], DragValue::new(v).range(320..=16_384).speed(2.0)).changed()
        };
        changed |= row(ui, ("Горизонтальные пиксели:", "Horizontal pixels:"), |ui| number(ui, &mut self.size.0));
        changed |= row(ui, ("Вертикальные линии:", "Vertical lines:"), |ui| number(ui, &mut self.size.1));
        changed |= row(ui, ("Частота обновления (Гц):", "Refresh rate (Hz):"), |ui| {
            let v = DragValue::new(&mut self.hz).range(20.0..=1000.0).speed(0.1).max_decimals(3);
            ui.add_sized([FIELD, 32.0], v).changed()
        });
        ui.add_space(6.0);
        ui::step(ui, t(("Синхронизация:", "Timing:")));
        let names: Vec<_> = STANDARDS.iter().map(|s| (s.0, t(s.1).to_string())).collect();
        if let Some(s) = row(ui, ("Стандарт:", "Standard:"), |ui| ui::choose(ui, 260.0, self.standard, &names)) {
            self.standard = s;
            changed = true;
        }
        let by_hand = self.standard == MANUAL;
        egui::Grid::new("timing").num_columns(3).spacing([14.0, 6.0]).show(ui, |ui| {
            ui.allocate_space(vec2(204.0, 0.0));
            for name in [("По горизонтали", "Horizontal"), ("По вертикали", "Vertical")] {
                ui.label(RichText::new(t(name)).color(p().muted));
            }
            ui.end_row();
            type Part = fn(&mut Line) -> &mut i32;
            let parts: [(Text, Part); 4] = [
                (("Активные пиксели", "Active pixels"), |l| &mut l.active),
                (("Передняя площадка", "Front porch"), |l| &mut l.front),
                (("Ширина синхроимпульса", "Sync width"), |l| &mut l.sync),
                (("Всего пикселей", "Total pixels"), |l| &mut l.total),
            ];
            for (name, part) in parts {
                ui.label(t(name));
                for l in &mut self.lines {
                    let v = DragValue::new(part(l)).range(1..=32_767);
                    changed |= ui.add_enabled_ui(by_hand, |ui| ui.add_sized([FIELD, 28.0], v)).inner.changed();
                }
                ui.end_row();
            }
            ui.label(t(("Полярность", "Polarity")));
            for l in &mut self.lines {
                let text = if l.negative { ("Отрицательная", "Negative") } else { ("Положительная", "Positive") };
                if ui.add_enabled_ui(by_hand, |ui| ui::wide(ui, t(text), FIELD)).inner.clicked() {
                    l.negative = !l.negative;
                    changed = true;
                }
            }
            ui.end_row();
        });
        if changed {
            self.count(id);
        }
        ui.add_space(4.0);
        let Some(x) = &self.timing else {
            let text = t((
                "Такой режим по этому стандарту не получается. Измените числа или стандарт.",
                "This standard cannot produce such a mode. Change the numbers or the standard.",
            ));
            ui.label(RichText::new(text).color(p().bad));
            return;
        };
        let (hz, clock) = (x.millihertz() as f32 / 1000.0, x.megahertz());
        let signal = tr!(
            "Сигнал: {hz:.3} Гц, частота пикселей {clock:.2} МГц.",
            "Signal: {hz:.3} Hz, pixel clock {clock:.2} MHz."
        );
        let (w, h) = x.active();
        let scaled = if (w, h) == self.size {
            String::new()
        } else {
            tr!(" Монитор получит {w} x {h}, картинку растянет видеокарта.", " The monitor gets {w} x {h}, the graphics card scales the picture.")
        };
        ui::note(ui, &(signal + &scaled));
    }
}

const FIELD: f32 = 124.0;

impl App {
    pub fn maker_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut maker) = self.desk.maker.take() else { return };
        let Some(s) = self.desk.shown.iter().find(|s| s.id == maker.id) else { return };
        let now = s.setup.mode;
        let error = self.status.as_ref().filter(|x| !x.0).map(|x| x.1.clone());
        let failed = |ui: &mut egui::Ui| {
            if let Some(e) = &error {
                ui.add(egui::Label::new(RichText::new(e).color(p().bad)).wrap());
            }
        };
        if let Some(form) = &mut maker.form {
            let mut answer = None;
            dialog("form").show(ctx, |ui| {
                ui.set_width(560.0);
                ui.heading(t(("Создание пользовательского разрешения", "Create Custom Resolution")));
                form.show(ui, maker.id);
                ui::note(ui, t((
                    "При проверке экран может погаснуть. Если картинки нет, подождите 15 секунд, прежний режим вернётся сам. Частота выше возможностей монитора для него вредна.",
                    "The screen may go blank during the test. If there is no picture, wait 15 seconds and the previous mode comes back. A rate beyond the monitor's limits can harm it.",
                )));
                failed(ui);
                answer = ui
                    .add_enabled_ui(true, |ui| answers(ui, t(("Тест", "Test")), t(CANCEL)))
                    .inner
                    .filter(|yes| !yes || form.timing.is_some());
            });
            match (answer, form.timing) {
                (Some(true), Some(timing)) => {
                    self.status = None;
                    let new = Custom::new(form.size.0, form.size.1, timing);
                    let change = Change::Custom { id: maker.id, old: form.old, new };
                    self.desk.maker = Some(maker);
                    return self.start_trial(vec![change]);
                }
                (Some(false), _) => {
                    self.status = None;
                    maker.form = None;
                }
                _ => {}
            }
            self.desk.maker = Some(maker);
            return;
        }
        let mut close = false;
        let mut delete = None;
        dialog("customize").show(ctx, |ui| {
            ui.set_width(520.0);
            ui.heading(t(("Настройка", "Customize")));
            ui::note(ui, t((
                "Здесь можно добавить разрешение, которого нет в списке Windows, например 1000 x 1000 или 1080 x 1080.",
                "Add a resolution that Windows does not list, for example 1000 x 1000 or 1080 x 1080.",
            )));
            ui.add_space(4.0);
            ui::step(ui, t(("Разрешения:", "Resolutions:")));
            if s.own.is_empty() {
                ui::note(ui, t(("Своих разрешений пока нет.", "No custom resolutions yet.")));
            }
            for c in &s.own {
                let ((w, h), hz) = (c.size(), c.hz());
                let used = (now.width, now.height, now.hz) == (w, h, hz);
                ui.horizontal(|ui| {
                    let name = tr!("{w} x {h}, {hz} Гц", "{w} x {h}, {hz} Hz");
                    ui.allocate_ui_with_layout(vec2(250.0, 32.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.set_min_width(250.0);
                        ui.label(name);
                    });
                    ui.add_enabled_ui(!used, |ui| {
                        let hint = t(("Этот режим сейчас включён", "This mode is in use now"));
                        if ui::plain(ui, t(("Изменить", "Edit"))).on_disabled_hover_text(hint).clicked() {
                            maker.form = Some(Form::edit(*c));
                        }
                        if ui::plain(ui, t(("Удалить", "Delete"))).on_disabled_hover_text(hint).clicked() {
                            delete = Some(*c);
                        }
                    });
                });
            }
            failed(ui);
            let create = t(("Создать пользовательское разрешение...", "Create Custom Resolution..."));
            match answers(ui, create, t(("Закрыть", "Close"))) {
                Some(true) => maker.form = Some(Form::new(maker.id, (now.width, now.height), now.hz as f32)),
                Some(false) => close = true,
                None => {}
            }
        });
        if maker.form.is_some() || close {
            self.status = None;
        }
        if let Some(c) = delete {
            let r = custom::delete(maker.id, &c);
            if self.report(r).is_some() {
                self.desk.look();
            }
        }
        self.desk.maker = (!close).then_some(maker);
    }
}