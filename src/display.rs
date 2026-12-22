use crate::lang::{t, tr, Text};
use crate::nvapi::{initialize, nvcall, Buf, Error, Res};
use std::ffi::c_void;
use std::ptr::null_mut;
use windows_sys::Win32::Devices::Display::*;

const PATH: usize = 48;
const TARGET: usize = 24;
const SOURCE: usize = 32;
const DETAILS: usize = 128;

pub const TEMPORARY: u32 = 0;
pub const PERSIST: u32 = 2;

pub const MODES: &[(u32, Text)] = &[
    (2, ("Во весь экран", "Full-screen")),
    (5, ("Сохранять пропорции", "Aspect ratio")),
    (3, ("Без масштабирования", "No scaling")),
    (8, ("Целочисленное", "Integer")),
];

pub fn mode_name(v: u32) -> String {
    let s = match v {
        0 => ("По умолчанию", "Default"),
        1 => ("Во весь экран (без принуждения)", "Full-screen (not forced)"),
        6 => ("Сохранять пропорции (без принуждения)", "Aspect ratio (not forced)"),
        7 => ("Без масштабирования (без принуждения)", "No scaling (not forced)"),
        _ => match MODES.iter().find(|m| m.0 == v) {
            Some(m) => m.1,
            None => return tr!("другое ({v})", "other ({v})"),
        },
    };
    t(s).into()
}

#[derive(Clone, Debug)]
pub struct Monitor {
    pub id: u32,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub refresh_mhz: u32,
    pub scaling: u32,
}

struct Config {
    count: u32,
    paths: Buf,
    parts: Vec<(Buf, Buf, Vec<Buf>)>,
}

impl Config {
    fn load() -> Res<Self> {
        initialize()?;
        let get = |n: &mut u32, p: *mut c_void| {
            nvcall!(0x11ABCCF8, "GetDisplayConfig", (*mut u32, *mut c_void), n, p)
        };
        let mut count = 0u32;
        get(&mut count, null_mut())?;
        let n = count as usize;
        let mut paths = Buf::new(n * PATH);
        for i in 0..n {
            paths.set(i * PATH, PATH as u32 | 2 << 16);
        }
        get(&mut count, paths.ptr())?;
        if count as usize != n {
            return Err(Error::msg(tr!(
                "Конфигурация мониторов изменилась, обнови страницу",
                "The monitor setup has changed, refresh the page"
            )));
        }
        let mut parts = Vec::new();
        for i in 0..n {
            let tc = paths.get(i * PATH + 8) as usize;
            let (mut src, mut targets) = (Buf::new(SOURCE), Buf::new(tc * TARGET));
            let mut details = Vec::new();
            for j in 0..tc {
                let mut d = Buf::versioned(DETAILS, 1);
                targets.set_ptr(j * TARGET + 8, d.ptr());
                details.push(d);
            }
            paths.set_ptr(i * PATH + 16, targets.ptr());
            paths.set_ptr(i * PATH + 24, src.ptr());
            parts.push((src, targets, details));
        }
        get(&mut count, paths.ptr())?;
        Ok(Config { count, paths, parts })
    }
}

#[derive(Clone, Debug)]
pub struct Output {
    pub gdi: String,
    pub name: String,
    pub path: String,
}

pub fn outputs() -> Vec<Output> {
    let text = |w: &[u16]| {
        String::from_utf16_lossy(&w[..w.iter().position(|&c| c == 0).unwrap_or(w.len())])
    };
    let mut out = Vec::new();
    unsafe {
        let (mut np, mut nm) = (0u32, 0u32);
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut np, &mut nm) != 0 {
            return out;
        }
        let mut paths: Vec<DISPLAYCONFIG_PATH_INFO> = vec![std::mem::zeroed(); np as usize];
        let mut modes: Vec<DISPLAYCONFIG_MODE_INFO> = vec![std::mem::zeroed(); nm as usize];
        if QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut np,
            paths.as_mut_ptr(),
            &mut nm,
            modes.as_mut_ptr(),
            null_mut(),
        ) != 0
        {
            return out;
        }
        for p in &paths[..(np as usize).min(paths.len())] {
            let mut s: DISPLAYCONFIG_SOURCE_DEVICE_NAME = std::mem::zeroed();
            s.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
            s.header.size = size_of_val(&s) as u32;
            s.header.adapterId = p.sourceInfo.adapterId;
            s.header.id = p.sourceInfo.id;
            let mut t: DISPLAYCONFIG_TARGET_DEVICE_NAME = std::mem::zeroed();
            t.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
            t.header.size = size_of_val(&t) as u32;
            t.header.adapterId = p.targetInfo.adapterId;
            t.header.id = p.targetInfo.id;
            if DisplayConfigGetDeviceInfo(&mut s.header) == 0 && DisplayConfigGetDeviceInfo(&mut t.header) == 0 {
                let gdi = text(&s.viewGdiDeviceName);
                let short = gdi.trim_start_matches("\\\\.\\").to_string();
                let friendly = text(&t.monitorFriendlyDeviceName);
                let name = if friendly.is_empty() { short } else { format!("{friendly} ({short})") };
                out.push(Output { gdi, name, path: text(&t.monitorDevicePath) });
            }
        }
    }
    out
}

pub fn monitors() -> Res<Vec<Monitor>> {
    let cfg = Config::load()?;
    let mut names = Vec::new();
    for Output { gdi, name, .. } in outputs() {
        let c = std::ffi::CString::new(gdi.as_str()).unwrap_or_default();
        let mut id = 0u32;
        let r = nvcall!(
            0xAE457190,
            "GetDisplayIdByDisplayName",
            (*const i8, *mut u32),
            c.as_ptr().cast(),
            &mut id
        );
        if r.is_ok() {
            names.push((id, name));
        }
    }
    let mut out = Vec::new();
    for (src, targets, details) in &cfg.parts {
        for (j, d) in details.iter().enumerate() {
            let id = targets.get(j * TARGET);
            out.push(Monitor {
                id,
                name: names
                    .iter()
                    .find(|n| n.0 == id)
                    .map_or_else(|| tr!("Монитор 0x{id:08X}", "Monitor 0x{id:08X}"), |n| n.1.clone()),
                width: src.get(0),
                height: src.get(4),
                refresh_mhz: d.get(12),
                scaling: d.get(8),
            });
        }
    }
    Ok(out)
}

pub fn set_scaling(id: u32, scaling: u32, flags: u32) -> Res<()> {
    let mut cfg = Config::load()?;
    let mut hit = false;
    for (_, targets, details) in &mut cfg.parts {
        for (j, d) in details.iter_mut().enumerate() {
            if targets.get(j * TARGET) == id {
                d.set(8, scaling);
                hit = true;
            }
        }
    }
    if !hit {
        return Err(Error::msg(tr!("Монитор больше не подключён", "The monitor is no longer connected")));
    }
    nvcall!(
        0x5D8CF8DE,
        "SetDisplayConfig",
        (u32, *mut c_void, u32),
        cfg.count,
        cfg.paths.ptr(),
        flags
    )
}
