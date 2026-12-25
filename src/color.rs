use crate::display::{outputs, Output};
use crate::lang::tr;
use crate::nvapi::{initialize, nvcall, Buf, Error, Handle, Res};
use crate::settings::data_dir;
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Graphics::Gdi::{CreateDCW, DeleteDC, HDC};
use windows_sys::Win32::UI::ColorSystem::{GetDeviceGammaRamp, SetDeviceGammaRamp};
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

pub type Ramp = [[u16; 256]; 3];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Tone {
    pub brightness: i32,
    pub contrast: i32,
    pub gamma: i32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Color {
    pub tone: [Tone; 3],
    pub vibrance: i32,
    pub hue: i32,
}

pub const EVEN: Tone = Tone { brightness: 50, contrast: 50, gamma: 100 };
pub const NEUTRAL: Color = Color { tone: [EVEN; 3], vibrance: 50, hue: 0 };

impl Tone {
    fn row(&self) -> [u16; 256] {
        let gain = 0.5 + self.contrast as f64 / 100.0;
        let shift = (self.brightness - 50) as f64 / 200.0;
        let power = 100.0 / self.gamma.max(1) as f64;
        std::array::from_fn(|i| {
            let y = (i as f64 / 255.0).powf(power);
            (((y - 0.5) * gain + 0.5 + shift).clamp(0.0, 1.0) * 65535.0).round() as u16
        })
    }
}

impl Color {
    pub fn ramp(&self) -> Ramp {
        self.tone.map(|t| t.row())
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct State {
    pub ramp: Ramp,
    pub vibrance: i32,
    pub hue: i32,
}

fn with_dc<T>(gdi: &str, f: impl FnOnce(HDC) -> T) -> Res<T> {
    let name: Vec<u16> = gdi.encode_utf16().chain([0]).collect();
    let dc = unsafe { CreateDCW(null(), name.as_ptr(), null(), null()) };
    if dc.is_null() {
        return Err(Error::msg(tr!("Монитор больше не подключён", "The monitor is no longer connected")));
    }
    let r = f(dc);
    unsafe { DeleteDC(dc) };
    Ok(r)
}

fn set_ramp(gdi: &str, ramp: &Ramp) -> Res<()> {
    if with_dc(gdi, |dc| unsafe { SetDeviceGammaRamp(dc, ramp.as_ptr().cast()) })? == 0 {
        return Err(Error::msg(tr!(
            "Windows не приняла такую яркость, контраст или гамму",
            "Windows rejected this brightness, contrast or gamma"
        )));
    }
    Ok(())
}

const INVALID_ARGUMENT: i32 = -5;

fn nv_handle(gdi: &str) -> Res<Handle> {
    initialize()?;
    let name = std::ffi::CString::new(gdi).unwrap_or_default();
    let mut h = null_mut();
    nvcall!(
        0x35C29134,
        "GetAssociatedNvidiaDisplayHandle",
        (*const i8, *mut Handle),
        name.as_ptr().cast(),
        &mut h
    )?;
    Ok(h)
}

fn vibrance_info(h: Handle) -> Res<Buf> {
    let mut b = Buf::versioned(20, 1);
    nvcall!(0x0E45002D, "GetDVCInfoEx", (Handle, u32, *mut c_void), h, 0, b.ptr())?;
    Ok(b)
}

fn set_vibrance(gdi: &str, v: i32) -> Res<()> {
    let h = nv_handle(gdi)?;
    let mut b = vibrance_info(h)?;
    b.set(4, v.clamp(b.get(8) as i32, b.get(12) as i32) as u32);
    nvcall!(0x4A82C2B1, "SetDVCLevelEx", (Handle, u32, *mut c_void), h, 0, b.ptr())
}

fn set_hue(gdi: &str, v: i32) -> Res<()> {
    let h = nv_handle(gdi)?;
    nvcall!(0xF5A0F22C, "SetHUEAngle", (Handle, u32, u32), h, 0, v.rem_euclid(360) as u32)
}

pub fn read(gdi: &str) -> Res<State> {
    let mut ramp: Ramp = [[0; 256]; 3];
    if with_dc(gdi, |dc| unsafe { GetDeviceGammaRamp(dc, ramp.as_mut_ptr().cast()) })? == 0 {
        return Err(Error::msg(tr!("Не прочитать гамму монитора", "Cannot read the monitor's gamma")));
    }
    let h = nv_handle(gdi)?;
    let vibrance = vibrance_info(h)?.get(4) as i32;
    let mut b = Buf::versioned(12, 1);
    nvcall!(0x95B64341, "GetHUEInfo", (Handle, u32, *mut c_void), h, 0, b.ptr())?;
    Ok(State { ramp, vibrance, hue: b.get(4) as i32 })
}

pub fn restore(gdi: &str, s: &State) -> Res<()> {
    let now = read(gdi)?;
    let keep = |same: bool, put: &dyn Fn() -> Res<()>| if same { Ok(()) } else { put() };
    let r = [
        keep(now.ramp == s.ramp, &|| set_ramp(gdi, &s.ramp)),
        keep(now.vibrance == s.vibrance, &|| set_vibrance(gdi, s.vibrance)),
        keep(now.hue == s.hue, &|| set_hue(gdi, s.hue)),
    ];
    r.into_iter().collect()
}

fn refused(r: Res<()>) -> Res<()> {
    r.map_err(|e| match e.code {
        INVALID_ARGUMENT => Error {
            text: tr!(
                "видеодрайвер завис и не принимает цвет. Нажмите Win+Ctrl+Shift+B: он перезапустится, экран мигнёт",
                "the graphics driver is stuck and refuses color changes. Press Win+Ctrl+Shift+B to restart it, the screen will blink"
            ),
            ..e
        },
        _ => e,
    })
}

pub fn change(gdi: &str, from: &Color, to: &Color) -> Res<()> {
    if from.tone != to.tone {
        set_ramp(gdi, &to.ramp())?;
    }
    if from.vibrance != to.vibrance {
        refused(set_vibrance(gdi, to.vibrance))?;
    }
    if from.hue != to.hue {
        refused(set_hue(gdi, to.hue))?;
    }
    Ok(())
}

fn close(a: &Ramp, b: &Ramp) -> bool {
    a.iter().flatten().zip(b.iter().flatten()).all(|(a, b)| a.abs_diff(*b) <= 300)
}

pub fn positions(s: &State, saved: Option<&Color>) -> Color {
    let tone = saved.filter(|c| close(&c.ramp(), &s.ramp)).copied().unwrap_or(NEUTRAL);
    Color { vibrance: s.vibrance, hue: s.hue, ..tone }
}

pub type Saved = BTreeMap<String, Color>;

fn file() -> std::path::PathBuf {
    data_dir().join("color.txt")
}

fn parse(text: &str) -> Saved {
    let line = |l: &str| {
        let mut p = l.split('|');
        let key = p.next()?.to_string();
        let v: Vec<i32> = p.map(|x| x.parse().ok()).collect::<Option<_>>()?;
        let tone = |v: &[i32]| Tone {
            brightness: v[0].clamp(0, 100),
            contrast: v[1].clamp(0, 100),
            gamma: v[2].clamp(30, 280),
        };
        let (tone, rest) = match v.len() {
            5 => ([tone(&v); 3], &v[3..]),
            11 => ([tone(&v), tone(&v[3..]), tone(&v[6..])], &v[9..]),
            _ => return None,
        };
        Some((key, Color { tone, vibrance: rest[0].clamp(0, 100), hue: rest[1].rem_euclid(360) }))
    };
    text.lines().filter_map(line).collect()
}

fn print(s: &Saved) -> String {
    let tone = |t: &Tone| format!("{}|{}|{}", t.brightness, t.contrast, t.gamma);
    s.iter()
        .map(|(k, c)| format!("{k}|{}|{}|{}\n", c.tone.each_ref().map(tone).join("|"), c.vibrance, c.hue))
        .collect()
}

pub fn saved() -> Saved {
    std::fs::read_to_string(file()).map(|t| parse(&t)).unwrap_or_default()
}

pub fn save(o: &Output, c: Color) -> std::io::Result<()> {
    let mut all = saved();
    all.insert(o.path.clone(), c);
    std::fs::create_dir_all(data_dir())?;
    std::fs::write(file(), print(&all))
}

pub fn apply_saved() -> Res<()> {
    let saved = saved();
    for o in outputs() {
        if let Some(c) = saved.get(&o.path) {
            let now = positions(&read(&o.gdi)?, Some(c));
            change(&o.gdi, &now, c)?;
        }
    }
    Ok(())
}

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_NAME: &str = "NvPanelColor";

fn run_command() -> std::io::Result<String> {
    Ok(format!("\"{}\" --apply-color", std::env::current_exe()?.display()))
}

pub fn autostart() -> bool {
    let now = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(RUN)
        .and_then(|k| k.get_value::<String, _>(RUN_NAME));
    matches!((now, run_command()), (Ok(a), Ok(b)) if a.eq_ignore_ascii_case(&b))
}

pub fn set_autostart(on: bool) -> std::io::Result<()> {
    let (k, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN)?;
    if on {
        return k.set_value(RUN_NAME, &run_command()?);
    }
    match k.delete_value(RUN_NAME) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}
