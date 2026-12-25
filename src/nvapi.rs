use crate::lang::tr;
use std::ffi::c_void;
use std::path::Path;
use std::ptr::null_mut;
use std::sync::OnceLock;
use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32,
};

pub type Handle = *mut c_void;
pub type Res<T> = Result<T, Error>;

pub const END_ENUMERATION: i32 = -7;
pub const SETTING_NOT_FOUND: i32 = -160;
pub const EXECUTABLE_NOT_FOUND: i32 = -166;

#[derive(Debug, Clone)]
pub struct Error {
    pub what: String,
    pub code: i32,
    pub text: String,
}

impl Error {
    pub fn msg(text: impl Into<String>) -> Self {
        Error { what: String::new(), code: 0, text: text.into() }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.what.is_empty() {
            write!(f, "{}", self.text)
        } else {
            write!(f, "{}: {} ({})", self.what, self.text, self.code)
        }
    }
}

type QueryFn = unsafe extern "C" fn(u32) -> *mut c_void;

pub(crate) fn query(id: u32) -> Res<*mut c_void> {
    static QUERY: OnceLock<Option<QueryFn>> = OnceLock::new();
    let q = QUERY.get_or_init(|| unsafe {
        let name: Vec<u16> = "nvapi64.dll\0".encode_utf16().collect();
        let lib = LoadLibraryExW(name.as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if lib.is_null() {
            return None;
        }
        GetProcAddress(lib, c"nvapi_QueryInterface".as_ptr().cast())
            .map(|p| std::mem::transmute::<unsafe extern "system" fn() -> isize, QueryFn>(p))
    });
    let q = q.ok_or_else(|| Error::msg(tr!("Не найден драйвер NVIDIA (nvapi64.dll)", "NVIDIA driver not found (nvapi64.dll)")))?;
    let p = unsafe { q(id) };
    if p.is_null() {
        return Err(Error::msg(tr!("Драйвер не поддерживает вызов 0x{id:08X}", "The driver does not support call 0x{id:08X}")));
    }
    Ok(p)
}

pub(crate) fn check(code: i32, what: &str) -> Res<()> {
    if code == 0 {
        return Ok(());
    }
    let mut b = Buf::new(64);
    let mut text = tr!("ошибка NVAPI", "NVAPI error");
    if let Ok(p) = query(0x6C2D048C) {
        let f: unsafe extern "C" fn(i32, *mut c_void) -> i32 = unsafe { std::mem::transmute(p) };
        if unsafe { f(code, b.ptr()) } == 0 {
            text = b.astr();
        }
    }
    Err(Error { what: what.into(), code, text })
}

macro_rules! nvcall {
    ($id:literal, $what:literal, ($($t:ty),*), $($a:expr),*) => {
        match $crate::nvapi::query($id) {
            Ok(p) => {
                #[allow(clippy::missing_transmute_annotations)]
                let f: unsafe extern "C" fn($($t),*) -> i32 = unsafe { std::mem::transmute(p) };
                $crate::nvapi::check(unsafe { f($($a),*) }, $what)
            }
            Err(e) => Err(e),
        }
    };
}
pub(crate) use nvcall;

pub(crate) struct Buf {
    mem: Vec<u64>,
    len: usize,
}

impl Buf {
    pub fn new(len: usize) -> Self {
        Buf { mem: vec![0; len.div_ceil(8)], len }
    }
    pub fn versioned(len: usize, ver: u32) -> Self {
        let mut b = Self::new(len);
        b.set(0, len as u32 | ver << 16);
        b
    }
    pub fn ptr(&mut self) -> *mut c_void {
        self.mem.as_mut_ptr().cast()
    }
    fn at(&self, off: usize, n: usize) -> *const u8 {
        assert!(off + n <= self.len, "field outside of the structure");
        unsafe { self.mem.as_ptr().cast::<u8>().add(off) }
    }
    pub fn get(&self, off: usize) -> u32 {
        unsafe { self.at(off, 4).cast::<u32>().read_unaligned() }
    }
    pub fn set(&mut self, off: usize, v: u32) {
        let p = self.at(off, 4) as *mut u8;
        unsafe { p.cast::<u32>().write_unaligned(v) }
    }
    pub fn set_ptr(&mut self, off: usize, v: *mut c_void) {
        let p = self.at(off, 8) as *mut u8;
        unsafe { p.cast::<*mut c_void>().write_unaligned(v) }
    }
    fn astr(&self) -> String {
        let s = unsafe { std::slice::from_raw_parts(self.at(0, self.len), self.len) };
        let n = s.iter().position(|&c| c == 0).unwrap_or(s.len());
        String::from_utf8_lossy(&s[..n]).into_owned()
    }
    pub fn wstr(&self, off: usize) -> String {
        let p = self.at(off, 4096).cast::<u16>();
        let v: Vec<u16> =
            (0..2048).map(|i| unsafe { p.add(i).read_unaligned() }).take_while(|&c| c != 0).collect();
        String::from_utf16_lossy(&v)
    }
    pub fn set_wstr(&mut self, off: usize, s: &str) {
        let p = self.at(off, 4096) as *mut u16;
        for (i, c) in s.encode_utf16().take(2047).enumerate() {
            unsafe { p.add(i).write_unaligned(c) }
        }
    }
}

fn ustr(s: &str) -> Buf {
    let mut b = Buf::new(4096);
    b.set_wstr(0, s);
    b
}

pub fn initialize() -> Res<()> {
    nvcall!(0x0150E828, "Initialize", (),)
}

const INTERNAL: [u32; 7] =
    [0x10835000, 0x0005F543, 0x10835005, 0x10ECECC9, 0x00598928, 0x002ED8CD, 0x10029538];

const SETTING_SIZE: usize = 12320;
const PROFILE_SIZE: usize = 4116;
const APP_V1_SIZE: usize = 12296;
const APP_V4_SIZE: usize = 20492;
const VALUES_SIZE: usize = 12 + 4100 * 101;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Own,
    Nvidia,
    Global,
    Default,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Value {
    pub value: u32,
    pub source: Source,
}

#[derive(Debug, Clone)]
pub struct ProfileInfo {
    pub name: String,
    pub apps: u32,
    pub predefined: bool,
}

pub struct Session(Handle);

impl Drop for Session {
    fn drop(&mut self) {
        let _ = nvcall!(0xDAD9CFF8, "DestroySession", (Handle), self.0);
    }
}

impl Session {
    pub fn open() -> Res<Self> {
        initialize()?;
        let mut h: Handle = null_mut();
        nvcall!(0x0694D52E, "CreateSession", (*mut Handle), &mut h)?;
        let s = Session(h);
        nvcall!(0x375DBD6B, "LoadSettings", (Handle), h)?;
        Ok(s)
    }

    pub fn save(&self) -> Res<()> {
        nvcall!(0xFCBC7E14, "SaveSettings", (Handle), self.0)
    }

    pub fn export(&self, file: &Path) -> Res<()> {
        let mut n = ustr(&file.to_string_lossy());
        nvcall!(0x2BE25DF8, "SaveSettingsToFile", (Handle, *mut c_void), self.0, n.ptr())
    }

    pub fn import(&self, file: &Path) -> Res<()> {
        let mut n = ustr(&file.to_string_lossy());
        nvcall!(0xD3EDE889, "LoadSettingsFromFile", (Handle, *mut c_void), self.0, n.ptr())
    }

    pub fn base(&self) -> Res<Handle> {
        let mut p = null_mut();
        nvcall!(0xDA8466A0, "GetBaseProfile", (Handle, *mut Handle), self.0, &mut p)?;
        Ok(p)
    }

    pub fn by_name(&self, name: &str) -> Res<Handle> {
        let (mut n, mut p) = (ustr(name), null_mut());
        nvcall!(0x7E4A9A0B, "FindProfileByName", (Handle, *mut c_void, *mut Handle), self.0, n.ptr(), &mut p)?;
        Ok(p)
    }

    pub fn by_exe(&self, exe: &str) -> Res<Option<Handle>> {
        let (mut n, mut p) = (ustr(exe), null_mut());
        let mut app = Buf::versioned(APP_V4_SIZE, 4);
        let r = nvcall!(
            0xEEE566B2,
            "FindApplicationByName",
            (Handle, *mut c_void, *mut Handle, *mut c_void),
            self.0,
            n.ptr(),
            &mut p,
            app.ptr()
        );
        match r {
            Ok(()) => Ok(Some(p)),
            Err(e) if e.code == EXECUTABLE_NOT_FOUND => Ok(None),
            Err(e) => Err(e),
        }
    }

    pub fn info(&self, p: Handle) -> Res<ProfileInfo> {
        let mut b = Buf::versioned(PROFILE_SIZE, 1);
        nvcall!(0x61CD6FD6, "GetProfileInfo", (Handle, Handle, *mut c_void), self.0, p, b.ptr())?;
        Ok(ProfileInfo { name: b.wstr(4), apps: b.get(4108), predefined: b.get(4104) != 0 })
    }

    pub fn profiles(&self) -> Res<Vec<ProfileInfo>> {
        let mut out = Vec::new();
        for i in 0u32.. {
            let mut p = null_mut();
            match nvcall!(0xBC371EE0, "EnumProfiles", (Handle, u32, *mut Handle), self.0, i, &mut p) {
                Ok(()) => out.push(self.info(p)?),
                Err(e) if e.code == END_ENUMERATION => break,
                Err(e) => return Err(e),
            }
        }
        Ok(out)
    }

    pub fn apps(&self, p: Handle) -> Res<Vec<String>> {
        let total = self.info(p)?.apps;
        let mut out = Vec::new();
        for i in 0..total {
            let mut b = Buf::versioned(APP_V1_SIZE, 1);
            let mut n = 1u32;
            let r = nvcall!(
                0x7FA2173A,
                "EnumApplications",
                (Handle, Handle, u32, *mut u32, *mut c_void),
                self.0,
                p,
                i,
                &mut n,
                b.ptr()
            );
            match r {
                Ok(()) => out.push(b.wstr(8)),
                Err(e) if e.code == END_ENUMERATION => break,
                Err(e) => return Err(e),
            }
        }
        Ok(out)
    }

    pub fn create(&self, name: &str, exe: &str) -> Res<Handle> {
        let mut b = Buf::versioned(PROFILE_SIZE, 1);
        b.set_wstr(4, name);
        let mut p = null_mut();
        nvcall!(0xCC176068, "CreateProfile", (Handle, *mut c_void, *mut Handle), self.0, b.ptr(), &mut p)?;
        let mut a = Buf::versioned(APP_V1_SIZE, 1);
        a.set_wstr(8, exe);
        a.set_wstr(8 + 4096, name);
        nvcall!(0x4347A9DE, "CreateApplication", (Handle, Handle, *mut c_void), self.0, p, a.ptr())?;
        Ok(p)
    }

    pub fn delete_profile(&self, p: Handle) -> Res<()> {
        nvcall!(0x17093206, "DeleteProfile", (Handle, Handle), self.0, p)
    }

    pub fn get(&self, p: Handle, id: u32) -> Res<Option<Value>> {
        let mut b = Buf::versioned(SETTING_SIZE, 1);
        let r = if INTERNAL.contains(&id) {
            let mut x = 0u32;
            nvcall!(
                0xEA99498D,
                "GetSetting",
                (Handle, Handle, u32, *mut c_void, *mut u32),
                self.0,
                p,
                id,
                b.ptr(),
                &mut x
            )
        } else {
            nvcall!(
                0x73BF8338,
                "GetSetting",
                (Handle, Handle, u32, *mut c_void),
                self.0,
                p,
                id,
                b.ptr()
            )
        };
        match r {
            Ok(()) => {
                let source = match (b.get(4108), b.get(4112) != 0) {
                    (0, false) => Source::Own,
                    (0, true) => Source::Nvidia,
                    (1 | 2, _) => Source::Global,
                    _ => Source::Default,
                };
                Ok(Some(Value { value: b.get(8220), source }))
            }
            Err(e) if e.code == SETTING_NOT_FOUND => Ok(None),
            Err(e) => Err(e),
        }
    }

    pub fn set(&self, p: Handle, id: u32, value: u32) -> Res<()> {
        let mut b = Buf::versioned(SETTING_SIZE, 1);
        b.set(4100, id);
        b.set(4104, 0);
        b.set(8220, value);
        if INTERNAL.contains(&id) {
            return nvcall!(
                0x8A2CF5F5,
                "SetSetting",
                (Handle, Handle, *mut c_void, u32, u32),
                self.0,
                p,
                b.ptr(),
                0,
                0
            );
        }
        nvcall!(0x577DD202, "SetSetting", (Handle, Handle, *mut c_void), self.0, p, b.ptr())
    }

    pub fn clear(&self, p: Handle, id: u32) -> Res<()> {
        let ok_if_absent = |r: Res<()>| match r {
            Err(e) if e.code == SETTING_NOT_FOUND => Ok(()),
            r => r,
        };
        let own = |v: Option<Value>| v.is_some_and(|v| v.source == Source::Own);
        if !own(self.get(p, id)?) {
            return Ok(());
        }
        if INTERNAL.contains(&id) {
            return ok_if_absent(nvcall!(
                0xD20D29DF,
                "DeleteProfileSetting",
                (Handle, Handle, u32),
                self.0,
                p,
                id
            ));
        }
        ok_if_absent(nvcall!(
            0x53F0381E,
            "RestoreProfileDefaultSetting",
            (Handle, Handle, u32),
            self.0,
            p,
            id
        ))?;
        if own(self.get(p, id)?) {
            ok_if_absent(nvcall!(
                0xE4A26362,
                "DeleteProfileSetting",
                (Handle, Handle, u32),
                self.0,
                p,
                id
            ))?;
        }
        Ok(())
    }
}

pub fn setting_name(id: u32) -> Option<String> {
    let mut b = Buf::new(4096);
    nvcall!(0xD61CBE6E, "GetSettingNameFromId", (u32, *mut c_void), id, b.ptr()).ok()?;
    Some(b.wstr(0))
}

pub fn setting_values(id: u32) -> Res<(u32, Vec<u32>)> {
    let mut b = Buf::versioned(VALUES_SIZE, 1);
    let mut n = 100u32;
    nvcall!(
        0x2EC39F90,
        "EnumAvailableSettingValues",
        (u32, *mut u32, *mut c_void),
        id,
        &mut n,
        b.ptr()
    )?;
    let count = (b.get(4) as usize).min(100);
    Ok((b.get(12), (0..count).map(|i| b.get(12 + 4100 * (i + 1))).collect()))
}
