#[path = "../packager/src/ico.rs"]
mod ico;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, fs};

const ICONS: [&str; 4] = ["..", "..", "brand", "icons"];
const ICON_FILE: &str = "browser-launcher.ico";
const RESOURCE_FILE: &str = "browser-launcher.rc";
const WINDOW_ICON_ID: u32 = 1;

fn folder(variable: &str) -> Result<PathBuf, String> {
    env::var_os(variable)
        .map(PathBuf::from)
        .ok_or_else(|| format!("Cargo set no {variable}"))
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|error| format!("{}: {error}", path.display()))
}

fn write(path: &Path, contents: &[u8]) -> Result<(), String> {
    fs::write(path, contents).map_err(|error| format!("{}: {error}", path.display()))
}

fn embed() -> Result<(), String> {
    let icons: PathBuf = ICONS
        .iter()
        .fold(folder("CARGO_MANIFEST_DIR")?, |path, part| path.join(part));
    let out = folder("OUT_DIR")?;
    let mut images = Vec::new();
    for size in ico::ICO_SIZES {
        let png = icons.join(format!("{size}.png"));
        println!("cargo:rerun-if-changed={}", png.display());
        images.push((size, read(&png)?));
    }
    let icon = out.join(ICON_FILE);
    write(&icon, &ico::ico(&images))?;
    let resource = out.join(RESOURCE_FILE);
    let quoted = icon.display().to_string().replace('\\', "\\\\");
    write(
        &resource,
        format!("{WINDOW_ICON_ID} ICON \"{quoted}\"\n").as_bytes(),
    )?;
    embed_resource::compile(&resource, embed_resource::NONE)
        .manifest_required()
        .map_err(|error| error.to_string())
}

fn main() -> ExitCode {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../packager/src/ico.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return ExitCode::SUCCESS;
    }
    match embed() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("The launcher's icon cannot be embedded in the Windows program: {message}");
            ExitCode::FAILURE
        }
    }
}
