use crate::driver;
use crate::lang::{t, tr};
use crate::nvapi::{Error, Res};
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::OnceLock;
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_WITH_ALTERED_SEARCH_PATH};

pub type Place = [u32; 2];
type Start = unsafe extern "C" fn(u32, *mut c_void) -> i32;
type Access = unsafe extern "C" fn(u32, *const Place, u32, *mut c_void, u64) -> i32;
type Run = unsafe extern "C" fn(u32, *const Place, u32) -> i32;

struct Api {
    get: Access,
    set: Access,
    run: Run,
}

const NOW: u32 = 1;
const APPLY: u32 = 0x10_0000;

const PRIORITY: u32 = 0x12B;
const BRIGHTNESS: u32 = 0x120;
const CONTRAST: u32 = 0x123;
const HUE: u32 = 0x126;
const SATURATION: u32 = 0x127;
const RANGE: u32 = 0x12F;
const EDGE: u32 = 0x130;
const NOISE: u32 = 0x131;
const GAMMA: u32 = 0x132;
const TELECINE: u32 = 0x135;
const UPSCALE: u32 = 0x308;
const HDR: u32 = 0x309;
const HDR_ON: u32 = 0x30C;
const MAKER: u32 = 0x2E0;
const PRODUCT: u32 = 0x2E1;

pub const AUTO: u32 = 5;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Video {
    pub own: bool,
    pub brightness: i32,
    pub contrast: i32,
    pub hue: i32,
    pub saturation: i32,
    pub gamma: [i32; 3],
    pub full: bool,
    pub edge: Option<i32>,
    pub noise: Option<i32>,
    pub film: bool,
    pub upscale: u32,
    pub hdr: bool,
}

pub const NEUTRAL: Video = Video {
    own: false,
    brightness: 50,
    contrast: 50,
    hue: 0,
    saturation: 50,
    gamma: [100; 3],
    full: false,
    edge: None,
    noise: None,
    film: true,
    upscale: 0,
    hdr: false,
};

fn api() -> Res<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    let load = || unsafe {
        let path = driver::wide(&driver::file("nvcpl.dll")?);
        let lib = LoadLibraryExW(path.as_ptr(), null_mut(), LOAD_WITH_ALTERED_SEARCH_PATH);
        if lib.is_null() {
            return None;
        }
        let find = |name: &std::ffi::CStr| GetProcAddress(lib, name.as_ptr().cast());
        type Raw = unsafe extern "system" fn() -> isize;
        let start = std::mem::transmute::<Raw, Start>(find(c"NvCplApiInit")?);
        let api = Api {
            get: std::mem::transmute::<Raw, Access>(find(c"NvCplApiGetSetting")?),
            set: std::mem::transmute::<Raw, Access>(find(c"NvCplApiSetSetting")?),
            run: std::mem::transmute::<Raw, Run>(find(c"NvCplApiExecute")?),
        };
        (start(1, null_mut()) == 0).then_some(api)
    };
    API.get_or_init(load).as_ref().ok_or_else(|| {
        Error::msg(t((
            "Драйвер не открыл настройки видео (nvcpl.dll)",
            "The driver did not open the video settings (nvcpl.dll)",
        )))
    })
}

fn words(id: u32) -> usize {
    match id {
        EDGE | NOISE => 11,
        GAMMA => 4,
        _ => 1,
    }
}

fn get(at: Place, id: u32) -> Option<[u32; 11]> {
    let mut v = [0u32; 11];
    let size = words(id) as u64 * 4;
    (unsafe { (api().ok()?.get)(NOW, &at, id, v.as_mut_ptr().cast(), size) } == 0).then_some(v)
}

fn set(at: Place, id: u32, mut v: [u32; 11]) -> Res<()> {
    let a = api()?;
    let code = unsafe {
        match (a.set)(NOW, &at, id, v.as_mut_ptr().cast(), words(id) as u64 * 4) {
            0 => (a.run)(APPLY, &at, id),
            code => code,
        }
    };
    if code == 0 {
        return Ok(());
    }
    let text = tr!("драйвер не принял настройку 0x{id:X}", "the driver refused setting 0x{id:X}");
    Err(Error { what: "NVIDIA".into(), code, text })
}

fn to_raw(percent: i32, min: i32, span: i32) -> u32 {
    (min + (percent * span + 50) / 100) as u32
}

fn to_percent(raw: u32, min: i32, span: i32) -> i32 {
    ((raw as i32 - min) * 100 + span / 2) / span
}

fn raw(v: &Video) -> [(u32, [u32; 11]); 12] {
    let one = |x: u32| {
        let mut a = [0; 11];
        a[0] = x;
        a
    };
    let filter = |x: Option<i32>| {
        let mut a = one(x.is_some().into());
        a[8] = x.unwrap_or(0).min(99) as u32;
        a
    };
    let mut gamma = [0; 11];
    (0..3).for_each(|i| gamma[i] = (v.gamma[i] as f32).to_bits());
    [
        (PRIORITY, one(v.own.into())),
        (BRIGHTNESS, one(to_raw(v.brightness, -101, 202))),
        (CONTRAST, one(to_raw(v.contrast, 40, 120))),
        (HUE, one(v.hue as u32)),
        (SATURATION, one(to_raw(v.saturation, 13, 174))),
        (GAMMA, gamma),
        (RANGE, one((!v.full).into())),
        (EDGE, filter(v.edge)),
        (NOISE, filter(v.noise)),
        (TELECINE, one(v.film.into())),
        (UPSCALE, one(v.upscale)),
        (HDR, one(v.hdr.into())),
    ]
}

pub fn read(at: Place) -> Res<Video> {
    api()?;
    let one = |id: u32| get(at, id).map(|v| v[0]);
    let filter = |id: u32| get(at, id).filter(|v| v[0] != 0).map(|v| if v[8] >= 99 { 100 } else { v[8] as i32 });
    let part = |id, min, span| one(id).map_or(50, |v| to_percent(v, min, span));
    Ok(Video {
        own: one(PRIORITY) == Some(1),
        brightness: part(BRIGHTNESS, -101, 202),
        contrast: part(CONTRAST, 40, 120),
        hue: one(HUE).unwrap_or(0) as i32,
        saturation: part(SATURATION, 13, 174),
        gamma: get(at, GAMMA).map_or([100; 3], |v| [0, 1, 2].map(|i| f32::from_bits(v[i]).round() as i32)),
        full: one(RANGE) == Some(0),
        edge: filter(EDGE),
        noise: filter(NOISE),
        film: one(TELECINE).is_none_or(|v| v != 0),
        upscale: one(UPSCALE).unwrap_or(0),
        hdr: one(HDR).is_some_and(|v| v != 0),
    })
}

pub fn change(at: Place, old: &Video, new: &Video) -> Res<()> {
    let pairs = raw(old).into_iter().zip(raw(new));
    pairs.filter(|(a, b)| a != b).try_for_each(|(_, (id, v))| set(at, id, v))
}

pub fn can_upscale(at: Place) -> bool {
    get(at, UPSCALE).is_some()
}

pub fn hdr_ready(at: Place) -> bool {
    get(at, HDR).is_some() && get(at, HDR_ON).is_some_and(|v| v[0] != 0)
}

pub fn places() -> Vec<(Place, (u16, u16))> {
    let all = (0..4).flat_map(|gpu| (0..8).map(move |i| [gpu, i]));
    all.filter_map(|at| Some((at, (get(at, MAKER)?[0] as u16, get(at, PRODUCT)?[0] as u16)))).collect()
}

pub fn place(edid: (u16, u16), nth: usize) -> Option<Place> {
    let same = |x: &(Place, (u16, u16))| x.1 == edid || (x.1.0.swap_bytes(), x.1.1) == edid;
    places().into_iter().filter(same).nth(nth).map(|x| x.0)
}
