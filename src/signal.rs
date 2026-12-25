use crate::lang::{t, Text};
use crate::nvapi::{initialize, nvcall, Buf, Handle, Res};
use std::ffi::c_void;
use std::ptr::null_mut;
use winreg::enums::HKEY_LOCAL_MACHINE;
use winreg::RegKey;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Signal {
    pub own: bool,
    pub format: u8,
    pub range: u8,
    pub depth: u32,
}

pub const FORMATS: [(u8, Text); 4] = [
    (0, ("RGB", "RGB")),
    (2, ("YCbCr444", "YCbCr444")),
    (1, ("YCbCr422", "YCbCr422")),
    (3, ("YCbCr420", "YCbCr420")),
];
pub const DEPTHS: [(u32, Text); 5] = [
    (1, ("6 бит", "6 bpc")),
    (2, ("8 бит", "8 bpc")),
    (3, ("10 бит", "10 bpc")),
    (4, ("12 бит", "12 bpc")),
    (5, ("16 бит", "16 bpc")),
];
pub const RANGES: [(u8, Text); 2] = [(0, ("Полный", "Full")), (1, ("Ограниченный", "Limited"))];

const SIZE: usize = 24;
const GET: u32 = 1;
const SET: u32 = 2;
const SUPPORTED: u32 = 3;
const BY_USER: u32 = 0;
const BY_DRIVER: u32 = 1;

fn control(id: u32, command: u32, s: Option<Signal>) -> Res<Buf> {
    initialize()?;
    let mut b = Buf::versioned(SIZE, 5);
    b.set(4, SIZE as u32 | command << 16);
    if let Some(s) = s {
        let kind = if s.format == 0 { 0 } else { 2 };
        b.set(8, s.format as u32 | kind << 8 | (s.range as u32) << 16);
        b.set(12, s.depth);
        b.set(16, if s.own { BY_USER } else { BY_DRIVER });
    }
    nvcall!(0x92F9D80D, "ColorControl", (u32, *mut c_void), id, b.ptr())?;
    Ok(b)
}

pub fn read(id: u32) -> Res<Signal> {
    let b = control(id, GET, None)?;
    let x = b.get(8).to_le_bytes();
    Ok(Signal { own: b.get(16) == BY_USER, format: x[0], range: x[2], depth: b.get(12) })
}

pub fn write(id: u32, s: Signal) -> Res<()> {
    control(id, SET, Some(s)).map(|_| ())
}

pub fn supported(id: u32) -> Vec<Signal> {
    let mut out = Vec::new();
    for (format, _) in FORMATS {
        for (depth, _) in DEPTHS {
            for (range, _) in RANGES {
                let s = Signal { own: true, format, range, depth };
                if control(id, SUPPORTED, Some(s)).is_ok() {
                    out.push(s);
                }
            }
        }
    }
    out
}

pub fn hdcp() -> Res<bool> {
    initialize()?;
    let mut list: [Handle; 64] = [null_mut(); 64];
    let mut n = 0u32;
    nvcall!(0xE5AC921F, "EnumPhysicalGPUs", (*mut Handle, *mut u32), list.as_mut_ptr(), &mut n)?;
    let mut b = Buf::versioned(16, 1);
    nvcall!(0xF089EEF5, "GetHDCPSupportStatus", (Handle, *mut c_void), list[0], b.ptr())?;
    Ok(b.get(4) == 2)
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Sync {
    pub possible: bool,
    pub active: bool,
}

pub fn sync(id: u32) -> Sync {
    let mut b = Buf::versioned(24, 1);
    let r = initialize().and_then(|_| nvcall!(0xDF8FDA57, "GetVRRInfo", (u32, *mut c_void), id, b.ptr()));
    let bits = if r.is_ok() { b.get(4) } else { 0 };
    Sync { possible: bits & 2 != 0, active: bits & 0b1_0001 != 0 }
}

const PLAYBACK: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Render";
const DEVICE: &str = "{a45c254e-df1c-4efd-8020-67d146a850e0},2";
const ADAPTER: &str = "{b3f8fa53-0004-438e-9003-51a46e139bfc},6";

pub fn audio() -> Vec<String> {
    let Ok(all) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(PLAYBACK) else { return Vec::new() };
    let mut out = Vec::new();
    for key in all.enum_keys().flatten() {
        let Ok(k) = all.open_subkey(&key) else { continue };
        let active = k.get_value::<u32, _>("DeviceState").is_ok_and(|s| s & 0xF == 1);
        let Ok(p) = k.open_subkey("Properties") else { continue };
        let adapter = p.get_value::<String, _>(ADAPTER).unwrap_or_default();
        if active && adapter.contains("NVIDIA") {
            out.extend(p.get_value::<String, _>(DEVICE));
        }
    }
    out.sort();
    out
}

pub fn name<T: PartialEq + Copy>(list: &[(T, Text)], v: T) -> &'static str {
    list.iter().find(|x| x.0 == v).map_or(t(("Другое", "Other")), |x| t(x.1))
}
