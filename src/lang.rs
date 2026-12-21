use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

pub type Text = (&'static str, &'static str);

static EN: AtomicBool = AtomicBool::new(false);

pub fn en() -> bool {
    EN.load(Relaxed)
}

pub fn set(en: bool) {
    EN.store(en, Relaxed);
}

pub fn t(x: Text) -> &'static str {
    if en() { x.1 } else { x.0 }
}

fn file() -> std::path::PathBuf {
    crate::settings::data_dir().join("lang.txt")
}

pub fn load() {
    set(std::fs::read_to_string(file()).is_ok_and(|s| s.trim() == "en"));
}

pub fn save() -> std::io::Result<()> {
    std::fs::create_dir_all(crate::settings::data_dir())?;
    std::fs::write(file(), if en() { "en" } else { "ru" })
}

macro_rules! tr {
    ($ru:literal, $en:literal) => {
        if $crate::lang::en() { format!($en) } else { format!($ru) }
    };
}
pub(crate) use tr;
