use crate::display;
use crate::lang::{t, Text};
use crate::nvapi::{Res, Session};
use crate::settings::lookup;
use std::collections::BTreeSet;
use std::path::PathBuf;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use winreg::RegKey;

const GAMES: &str = r"System\GameConfigStore\Children";
const STARTED: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\MuiCache";
const ADAPTERS: &str = r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";

#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    pub profile: String,
    pub exe: String,
}

impl Program {
    pub fn label(&self) -> String {
        if self.exe.is_empty() { self.profile.clone() } else { format!("{} ({})", self.profile, self.exe) }
    }
}

fn paths() -> BTreeSet<PathBuf> {
    let user = RegKey::predef(HKEY_CURRENT_USER);
    let mut out = BTreeSet::new();
    if let Ok(games) = user.open_subkey(GAMES) {
        for key in games.enum_keys().flatten() {
            let path = games.open_subkey(key).and_then(|k| k.get_value::<String, _>("MatchedExeFullPath"));
            out.extend(path.map(PathBuf::from));
        }
    }
    if let Ok(started) = user.open_subkey(STARTED) {
        for (name, _) in started.enum_values().flatten() {
            out.extend(name.strip_suffix(".FriendlyAppName").map(PathBuf::from));
        }
    }
    out.retain(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) && p.is_file());
    out
}

pub fn found() -> Res<Vec<Program>> {
    let s = Session::open()?;
    let mut out: Vec<Program> = Vec::new();
    for path in paths() {
        let Some(p) = lookup(&s, &path)? else { continue };
        let profile = s.info(p)?.name;
        if !out.iter().any(|x| x.profile == profile) {
            let exe = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            out.push(Program { profile, exe });
        }
    }
    Ok(out)
}

fn driver_version(windows: &str) -> Option<String> {
    let parts: Vec<&str> = windows.split('.').collect();
    let [_, _, a, b] = parts[..] else { return None };
    let digits = format!("{}{b:0>4}", a.chars().last()?);
    Some(format!("{}.{}", digits.get(..3)?, digits.get(3..)?))
}

pub fn system() -> Vec<(Text, String)> {
    let mut out = Vec::new();
    if let Ok(list) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(ADAPTERS) {
        for key in list.enum_keys().flatten() {
            let Ok(k) = list.open_subkey(key) else { continue };
            let Ok(name) = k.get_value::<String, _>("DriverDesc") else { continue };
            if !name.starts_with("NVIDIA") {
                continue;
            }
            out.push((("Видеокарта", "Graphics card"), name));
            let version = k.get_value::<String, _>("DriverVersion").ok();
            if let Some(v) = version.and_then(|v| driver_version(&v)) {
                out.push((("Версия драйвера", "Driver version"), v));
            }
            if let Ok(bytes) = k.get_value::<u64, _>("HardwareInformation.qwMemorySize") {
                let size = format!("{} {}", bytes >> 20, t(("МБ", "MB")));
                out.push((("Видеопамять", "Video memory"), size));
            }
        }
    }
    for m in display::monitors().unwrap_or_default() {
        let hz = t(("Гц", "Hz"));
        let mode = format!("{}, {} x {}, {:.0} {hz}", m.name, m.width, m.height, m.refresh_mhz as f32 / 1000.0);
        out.push((("Дисплей", "Display"), mode));
    }
    out
}
