use std::path::{Path, PathBuf};
use winreg::enums::HKEY_LOCAL_MACHINE;
use winreg::RegKey;

const ADAPTERS: &str = r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";

pub fn file(name: &str) -> Option<PathBuf> {
    let all = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(ADAPTERS).ok()?;
    let keys = all.enum_keys().flatten().filter_map(|k| all.open_subkey(k).ok());
    let parts = keys.filter_map(|k| k.get_value::<Vec<String>, _>("UserModeDriverName").ok()).flatten();
    let mut ours = parts.filter(|p| p.to_lowercase().contains("nvldumd"));
    ours.find_map(|p| Path::new(&p).parent().map(|d| d.join(name)).filter(|f| f.is_file()))
}

pub fn wide(p: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    p.as_os_str().encode_wide().chain([0]).collect()
}