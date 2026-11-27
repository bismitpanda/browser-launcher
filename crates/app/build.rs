use std::path::PathBuf;
use std::process::ExitCode;
use std::{env, fs};

const ICON: [&str; 5] = ["..", "..", "brand", "icons", "browser-launcher.ico"];
const RESOURCE_FILE: &str = "browser-launcher.rc";
const WINDOW_ICON_ID: u32 = 1;

fn folder(variable: &str) -> Result<PathBuf, String> {
    env::var_os(variable)
        .map(PathBuf::from)
        .ok_or_else(|| format!("Cargo set no {variable}"))
}

fn embed() -> Result<(), String> {
    let icon: PathBuf = ICON
        .iter()
        .fold(folder("CARGO_MANIFEST_DIR")?, |path, part| path.join(part));
    println!("cargo:rerun-if-changed={}", icon.display());
    let resource = folder("OUT_DIR")?.join(RESOURCE_FILE);
    let quoted = icon.display().to_string().replace('\\', "\\\\");
    fs::write(&resource, format!("{WINDOW_ICON_ID} ICON \"{quoted}\"\n"))
        .map_err(|error| format!("{}: {error}", resource.display()))?;
    embed_resource::compile(&resource, embed_resource::NONE)
        .manifest_required()
        .map_err(|error| error.to_string())
}

fn main() -> ExitCode {
    println!("cargo:rerun-if-changed=build.rs");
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
