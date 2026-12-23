use crate::lang::t;
use crate::settings::data_dir;
use std::io;
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

const KEY: &str = r"Software\Classes\DesktopBackground\Shell\NvPanel";
fn title() -> &'static str {
    t(("NvPanel – настройки видеокарты", "NvPanel – graphics settings"))
}

pub fn command() -> Option<String> {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(format!(r"{KEY}\command"))
        .and_then(|k| k.get_value(""))
        .ok()
}

fn own_command() -> io::Result<String> {
    Ok(format!("\"{}\"", std::env::current_exe()?.display()))
}

pub fn installed() -> bool {
    matches!((command(), own_command()), (Some(a), Ok(b)) if a.eq_ignore_ascii_case(&b))
}

pub fn install() -> io::Result<()> {
    let dir = data_dir();
    std::fs::create_dir_all(&dir)?;
    let icon = dir.join("nvpanel.ico");
    std::fs::write(&icon, ico())?;
    let (k, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(KEY)?;
    k.set_value("MUIVerb", &title())?;
    k.set_value("Icon", &icon.to_string_lossy().as_ref())?;
    let (c, _) = k.create_subkey("command")?;
    c.set_value("", &own_command()?)
}

pub fn uninstall() -> io::Result<()> {
    match RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(KEY) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

pub const ICON: usize = 32;

pub fn icon_rgba() -> Vec<u8> {
    let mut px = vec![0u8; ICON * ICON * 4];
    for y in 0..ICON {
        for x in 0..ICON {
            let (dx, dy) = (x.min(ICON - 1 - x), y.min(ICON - 1 - y));
            if dx + dy < 3 {
                continue;
            }
            let mut c = [32, 36, 40];
            for (row, knob) in [(8usize, 20usize), (16, 11), (24, 23)] {
                if (6..26).contains(&x) && y.abs_diff(row) < 1 {
                    c = [150, 158, 166];
                }
                if x.abs_diff(knob).pow(2) + y.abs_diff(row).pow(2) <= 10 {
                    c = [126, 200, 40];
                }
            }
            let i = (y * ICON + x) * 4;
            px[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
    px
}

fn ico() -> Vec<u8> {
    let rgba = icon_rgba();
    let mask = ICON * ICON / 8;
    let size = 40 + rgba.len() + mask;
    let mut o = Vec::with_capacity(22 + size);
    let w16 = |o: &mut Vec<u8>, v: u16| o.extend(v.to_le_bytes());
    let w32 = |o: &mut Vec<u8>, v: u32| o.extend(v.to_le_bytes());
    for v in [0, 1, 1] {
        w16(&mut o, v);
    }
    o.extend([ICON as u8, ICON as u8, 0, 0]);
    w16(&mut o, 1);
    w16(&mut o, 32);
    w32(&mut o, size as u32);
    w32(&mut o, 22);
    w32(&mut o, 40);
    w32(&mut o, ICON as u32);
    w32(&mut o, ICON as u32 * 2);
    w16(&mut o, 1);
    w16(&mut o, 32);
    o.extend([0; 24]);
    for row in rgba.chunks(ICON * 4).rev() {
        for p in row.chunks(4) {
            o.extend([p[2], p[1], p[0], p[3]]);
        }
    }
    o.extend(vec![0; mask]);
    o
}
