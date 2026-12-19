use implib::{Flavor, ImportLibrary, MachineType};
use std::io::Cursor;

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |key: &str| {
        args.iter()
            .position(|a| a == key)
            .and_then(|i| args.get(i + 1))
            .ok_or_else(|| format!("missing {key}"))
    };
    let (def, dll, lib) = (arg("-d")?, arg("-D")?, arg("-l")?);
    if arg("-m")? != "i386:x86-64" {
        return Err("only x86-64 is supported".into());
    }
    let text = std::fs::read_to_string(def).map_err(|e| format!("{def}: {e}"))?;
    let text = format!("LIBRARY \"{dll}\"\n{text}");
    let id = text.bytes().fold(0x6c62272e07bb014262b821756295c58d_u128, |h, b| {
        (h ^ b as u128).wrapping_mul(0x0000000001000000000000000000013B)
    });
    let mut out = Cursor::new(Vec::new());
    ImportLibrary::new(&text, MachineType::AMD64, Flavor::Gnu)
        .map_err(|e| format!("{def}: {e}"))?
        .with_gnu_import_id(id)
        .write_to(&mut out)
        .map_err(|e| format!("{lib}: {e}"))?;
    std::fs::write(lib, out.into_inner()).map_err(|e| format!("{lib}: {e}"))
}

fn main() {
    if let Err(e) = run() {
        eprintln!("dlltool: {e}");
        std::process::exit(1);
    }
}
