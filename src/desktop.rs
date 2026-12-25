use crate::display::{target_name, Output};
use crate::lang::{t, Text};
use crate::nvapi::{Error, Res};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Devices::Display::*;
use windows_sys::Win32::Graphics::Gdi::*;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Mode {
    pub width: u32,
    pub height: u32,
    pub hz: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Setup {
    pub mode: Mode,
    pub turn: u32,
}

impl Setup {
    pub fn turned(self, turn: u32) -> Self {
        let Mode { width, height, hz } = self.mode;
        let mode = if (turn + self.turn) % 2 == 1 { Mode { width: height, height: width, hz } } else { self.mode };
        Setup { mode, turn }
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn gone() -> Error {
    Error::msg(t(("Монитор больше не подключён", "The monitor is no longer connected")))
}

fn devmode(gdi: &str, index: u32) -> Option<DEVMODEW> {
    let mut d = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
    (unsafe { EnumDisplaySettingsExW(wide(gdi).as_ptr(), index, &mut d, 0) } != 0).then_some(d)
}

fn mode_of(d: &DEVMODEW) -> Mode {
    Mode { width: d.dmPelsWidth, height: d.dmPelsHeight, hz: d.dmDisplayFrequency }
}

pub fn setup(gdi: &str) -> Res<Setup> {
    let d = devmode(gdi, ENUM_CURRENT_SETTINGS).ok_or_else(gone)?;
    Ok(Setup { mode: mode_of(&d), turn: unsafe { d.Anonymous1.Anonymous2.dmDisplayOrientation } })
}

pub fn modes(gdi: &str) -> Vec<Mode> {
    let mut out: Vec<Mode> =
        (0..).map_while(|i| devmode(gdi, i)).filter(|d| d.dmBitsPerPel == 32).map(|d| mode_of(&d)).collect();
    out.sort_by(|a, b| b.cmp(a));
    out.dedup();
    out
}

pub fn merged(modes: Vec<Mode>, same: impl Fn(Mode, Mode) -> bool) -> Vec<Mode> {
    let mut out: Vec<Mode> = Vec::new();
    for m in modes {
        let twin = out.last().is_some_and(|up| *up == Mode { hz: m.hz + 1, ..m } && same(*up, m));
        if !twin {
            out.push(m);
        }
    }
    out
}

pub fn listed(m: Mode, modes: &[Mode]) -> Mode {
    let up = Mode { hz: m.hz + 1, ..m };
    if !modes.contains(&m) && modes.contains(&up) { up } else { m }
}

#[derive(Clone, Copy, PartialEq)]
pub enum How {
    Check,
    Try,
    Save,
}

pub fn change(gdi: &str, to: Setup, how: How) -> Res<()> {
    let mut d = devmode(gdi, ENUM_CURRENT_SETTINGS).ok_or_else(gone)?;
    d.dmPelsWidth = to.mode.width;
    d.dmPelsHeight = to.mode.height;
    d.dmDisplayFrequency = to.mode.hz;
    d.Anonymous1.Anonymous2.dmDisplayOrientation = to.turn;
    d.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY | DM_DISPLAYORIENTATION;
    let flags = match how {
        How::Check => CDS_TEST,
        How::Try => 0,
        How::Save => CDS_UPDATEREGISTRY,
    };
    match unsafe { ChangeDisplaySettingsExW(wide(gdi).as_ptr(), &d, null_mut(), flags, null()) } {
        DISP_CHANGE_SUCCESSFUL => Ok(()),
        DISP_CHANGE_BADMODE => Err(Error::msg(t((
            "Дисплей не поддерживает этот режим",
            "The display does not support this mode",
        )))),
        code => Err(Error { what: "Windows".into(), code, text: t(("режим не применился", "the mode was not applied")).into() }),
    }
}

pub type Target = (u32, i32, u32);

#[derive(Clone, PartialEq, Debug)]
pub struct Place {
    pub target: Target,
    pub name: String,
    pub on: bool,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Clone)]
pub enum Layout {
    Supplied(Vec<DISPLAYCONFIG_PATH_INFO>, Vec<DISPLAYCONFIG_MODE_INFO>),
    Extend,
}

fn target(p: &DISPLAYCONFIG_PATH_INFO) -> Target {
    let a = p.targetInfo.adapterId;
    (a.LowPart, a.HighPart, p.targetInfo.id)
}

fn query(flags: u32) -> Res<(Vec<DISPLAYCONFIG_PATH_INFO>, Vec<DISPLAYCONFIG_MODE_INFO>)> {
    let fail = |code: u32| Error {
        what: "QueryDisplayConfig".into(),
        code: code as i32,
        text: t(("не прочитать расположение дисплеев", "cannot read the display layout")).into(),
    };
    let (mut np, mut nm) = (0u32, 0u32);
    let code = unsafe { GetDisplayConfigBufferSizes(flags, &mut np, &mut nm) };
    if code != 0 {
        return Err(fail(code as u32));
    }
    let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize];
    let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize];
    let code =
        unsafe { QueryDisplayConfig(flags, &mut np, paths.as_mut_ptr(), &mut nm, modes.as_mut_ptr(), null_mut()) };
    if code != 0 {
        return Err(fail(code as u32));
    }
    paths.truncate(np as usize);
    modes.truncate(nm as usize);
    Ok((paths, modes))
}

pub fn layout() -> Res<(Layout, Vec<Place>)> {
    let (paths, modes) = query(QDC_ONLY_ACTIVE_PATHS)?;
    let mut places: Vec<Place> = Vec::new();
    for p in &paths {
        let Some(m) = modes.get(unsafe { p.sourceInfo.Anonymous.modeInfoIdx } as usize) else { continue };
        let s = unsafe { m.Anonymous.sourceMode };
        places.push(Place {
            target: target(p),
            name: target_name(p).unwrap_or_default(),
            on: true,
            x: s.position.x,
            y: s.position.y,
            width: s.width as i32,
            height: s.height as i32,
        });
    }
    for p in query(QDC_ALL_PATHS)?.0 {
        let id = target(&p);
        if p.targetInfo.targetAvailable == 0 || places.iter().any(|x| x.target == id) {
            continue;
        }
        let name = target_name(&p).filter(|n| !n.is_empty());
        if let Some(name) = name {
            places.push(Place { target: id, name, on: false, x: 0, y: 0, width: 1920, height: 1080 });
        }
    }
    Ok((Layout::Supplied(paths, modes), places))
}

impl Layout {
    pub fn arranged(&self, places: &[Place]) -> Layout {
        let Layout::Supplied(paths, modes) = self else { return Layout::Extend };
        let shown = |p: &Place| paths.iter().any(|x| target(x) == p.target);
        if places.iter().any(|p| p.on && !shown(p)) {
            return Layout::Extend;
        }
        let find = |p: &DISPLAYCONFIG_PATH_INFO| places.iter().find(|x| x.on && x.target == target(p));
        let paths: Vec<_> = paths.iter().filter(|p| find(p).is_some()).copied().collect();
        let mut modes = modes.clone();
        for p in &paths {
            let index = unsafe { p.sourceInfo.Anonymous.modeInfoIdx } as usize;
            if let (Some(m), Some(place)) = (modes.get_mut(index), find(p)) {
                m.Anonymous.sourceMode.position.x = place.x;
                m.Anonymous.sourceMode.position.y = place.y;
            }
        }
        Layout::Supplied(paths, modes)
    }

    pub fn apply(&self, how: How) -> Res<()> {
        let verb = if how == How::Check { SDC_VALIDATE } else { SDC_APPLY };
        let code = match self {
            Layout::Extend => unsafe { SetDisplayConfig(0, null(), 0, null(), verb | SDC_TOPOLOGY_EXTEND) },
            Layout::Supplied(p, m) => {
                let save = if how == How::Save { SDC_SAVE_TO_DATABASE } else { 0 };
                let flags = verb | save | SDC_USE_SUPPLIED_DISPLAY_CONFIG | SDC_ALLOW_CHANGES;
                unsafe { SetDisplayConfig(p.len() as u32, p.as_ptr(), m.len() as u32, m.as_ptr(), flags) }
            }
        };
        if code == 0 {
            return Ok(());
        }
        Err(Error {
            what: "Windows".into(),
            code,
            text: t(("такое расположение не принято", "this layout was not accepted")).into(),
        })
    }
}

pub fn snap(places: &mut [Place], moved: usize) {
    let Some(me) = places.get(moved).cloned().filter(|p| p.on) else { return };
    let mut best: Option<(i64, i32, i32)> = None;
    for o in places.iter().enumerate().filter(|(i, o)| *i != moved && o.on).map(|x| x.1) {
        let near = |v: i32, marks: [i32; 3]| {
            marks.into_iter().find(|m| (m - v).abs() < 160).unwrap_or(v)
        };
        let y = near(me.y, [o.y, o.y + o.height - me.height, o.y + (o.height - me.height) / 2])
            .clamp(o.y - me.height + 1, o.y + o.height - 1);
        let x = near(me.x, [o.x, o.x + o.width - me.width, o.x + (o.width - me.width) / 2])
            .clamp(o.x - me.width + 1, o.x + o.width - 1);
        for (x, y) in [(o.x - me.width, y), (o.x + o.width, y), (x, o.y - me.height), (x, o.y + o.height)] {
            let hit = |p: &Place| x < p.x + p.width && p.x < x + me.width && y < p.y + p.height && p.y < y + me.height;
            if places.iter().enumerate().any(|(i, p)| i != moved && p.on && hit(p)) {
                continue;
            }
            let far = (x - me.x) as i64 * (x - me.x) as i64 + (y - me.y) as i64 * (y - me.y) as i64;
            if best.is_none_or(|b| far < b.0) {
                best = Some((far, x, y));
            }
        }
    }
    if let Some((_, x, y)) = best {
        (places[moved].x, places[moved].y) = (x, y);
    }
}

pub fn make_primary(places: &mut [Place], i: usize) {
    let (x, y) = (places[i].x, places[i].y);
    for p in places.iter_mut().filter(|p| p.on) {
        p.x -= x;
        p.y -= y;
    }
}

pub fn is_primary(p: &Place) -> bool {
    p.on && (p.x, p.y) == (0, 0)
}

pub fn link(o: &Output) -> &'static str {
    let name: Text = match o.link {
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_HDMI => ("HDMI", "HDMI"),
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EXTERNAL | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED => {
            ("DisplayPort", "DisplayPort")
        }
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_USB_TUNNEL => ("USB-C", "USB-C"),
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DVI => ("DVI", "DVI"),
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_HD15 => ("VGA", "VGA"),
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS => {
            ("Встроенный дисплей", "Built-in display")
        }
        _ => ("Другой разъем", "Other connector"),
    };
    t(name)
}
