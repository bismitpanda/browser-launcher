use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use browser_launcher_core::identity::{APP_ID, CLI_PROGRAM, PROGRAM};

use crate::formats::{Format, Kind, PackagerError};
use crate::launcher::{LauncherFiles, VERSION};
use crate::linux::desktop_entry::desktop_entry;
use crate::linux::layout::{cli_program_path, program_path, stage_linux};
use crate::target::{Os, Target};
use crate::tools::{
    FILE_MODE, PROGRAM_MODE, ToolError, build_into, copy, output, run, set_dir_modes, set_mode,
    symlink, write,
};

pub const FORMAT: Format = Format {
    kind: Kind::AppImage,
    target: Some(Os::Linux),
    builds_on: Some(Os::Linux),
};

const BASE_SYSTEM: [&str; 13] = [
    "ld-linux-x86-64.so.2",
    "ld-linux-aarch64.so.1",
    "libc.so.6",
    "libm.so.6",
    "libdl.so.2",
    "libpthread.so.0",
    "librt.so.1",
    "libresolv.so.2",
    "libutil.so.1",
    "libgcc_s.so.1",
    "libstdc++.so.6",
    "linux-vdso.so.1",
    "linux-gate.so.1",
];

pub const LEFT_TO_THE_SYSTEM: [&str; 1] = ["libxcb.so.1"];

const ICON_SIZE: u32 = 256;

#[derive(Debug, thiserror::Error)]
pub enum AppImageError {
    #[error("ldd cannot find {0} on this system, so the AppImage cannot be put together")]
    SystemLibraryMissing(String),
    #[error(transparent)]
    Tool(#[from] ToolError),
}

#[must_use]
pub fn app_run() -> String {
    format!(
        "#!/bin/sh\n\
         here=\"${{APPDIR:-$(dirname \"$(readlink -f \"$0\")\")}}\"\n\
         started=\"${{ARGV0:-$0}}\"\n\
         case \"${{started##*/}}\" in\n\
         \x20 {CLI_PROGRAM}) exec \"$here{cli}\" \"$@\" ;;\n\
         \x20 *) exec \"$here{program}\" \"$@\" ;;\n\
         esac\n",
        cli = cli_program_path(),
        program = program_path(),
    )
}

#[derive(Debug, Clone, clap::Args)]
pub struct Options {
    #[arg(long, value_name = "PATH")]
    #[doc = "The appimagetool program"]
    pub appimagetool: PathBuf,
    #[arg(long, value_name = "PATH")]
    #[doc = "The runtime each appimage starts with"]
    pub runtime: PathBuf,
}

#[must_use]
pub fn read_ldd(text: &str) -> BTreeMap<String, PathBuf> {
    text.lines()
        .filter_map(|line| {
            let (name, rest) = line.trim().split_once(" => ")?;
            let path = rest.split(" (").next()?.trim();
            path.starts_with('/')
                .then(|| (name.trim().to_owned(), PathBuf::from(path)))
        })
        .collect()
}

pub fn unresolved(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| line.trim().strip_suffix(" => not found"))
        .map(str::to_owned)
        .collect()
}

fn ldd(file: &Path) -> Result<BTreeMap<String, PathBuf>, AppImageError> {
    let text = output(Command::new("ldd").arg(file))?;
    let missing = unresolved(&text);
    if !missing.is_empty() {
        return Err(AppImageError::SystemLibraryMissing(missing.join(", ")));
    }
    Ok(read_ldd(&text))
}

#[must_use]
pub fn bundled(
    needed: &BTreeMap<String, PathBuf>,
    system_closure: &BTreeSet<String>,
) -> BTreeMap<String, PathBuf> {
    needed
        .iter()
        .filter(|(name, _)| {
            !BASE_SYSTEM.contains(&name.as_str()) && !system_closure.contains(name.as_str())
        })
        .map(|(name, path)| (name.clone(), path.clone()))
        .collect()
}

fn libraries_to_bundle(program: &Path) -> Result<BTreeMap<String, PathBuf>, AppImageError> {
    let needed = ldd(program)?;
    let mut system = BTreeSet::new();
    for name in LEFT_TO_THE_SYSTEM {
        let Some(path) = needed.get(name) else {
            continue;
        };
        system.insert(name.to_owned());
        system.extend(ldd(path)?.into_keys());
    }
    Ok(bundled(&needed, &system))
}

fn set_runpath(file: &Path, runpath: &str) -> Result<(), ToolError> {
    run(Command::new("patchelf")
        .arg("--set-rpath")
        .arg(runpath)
        .arg(file))
}

fn appimage(
    launcher: &LauncherFiles,
    tools: &Options,
    work: &Path,
    staged: &Path,
    arch: &str,
) -> Result<(), AppImageError> {
    let appdir = work.join(format!("{PROGRAM}.AppDir"));
    stage_linux(launcher, &appdir)?;
    let lib = appdir.join("usr").join("lib");
    let mut libraries = libraries_to_bundle(&launcher.program)?;
    libraries.extend(libraries_to_bundle(&launcher.cli_program)?);
    for (name, path) in libraries {
        let copied = lib.join(&name);
        copy(&path, &copied, FILE_MODE)?;
        set_runpath(&copied, "$ORIGIN")?;
    }
    for program in [program_path(), cli_program_path()] {
        let installed = appdir.join(program.trim_start_matches('/'));
        set_runpath(&installed, "$ORIGIN/../lib")?;
        set_mode(&installed, PROGRAM_MODE)?;
    }
    let entry = appdir.join(format!("{APP_ID}.desktop"));
    write(&entry, desktop_entry())?;
    set_mode(&entry, FILE_MODE)?;
    copy(
        &launcher.icon(ICON_SIZE),
        &appdir.join(format!("{APP_ID}.png")),
        FILE_MODE,
    )?;
    let app_run_path = appdir.join("AppRun");
    write(&app_run_path, app_run())?;
    set_mode(&app_run_path, PROGRAM_MODE)?;
    symlink(&format!("{APP_ID}.png"), &appdir.join(".DirIcon"))?;
    set_dir_modes(&appdir)?;
    run(Command::new(&tools.appimagetool)
        .arg("--runtime-file")
        .arg(&tools.runtime)
        .arg("--no-appstream")
        .arg(&appdir)
        .arg(staged)
        .env("ARCH", arch)
        .env("APPIMAGE_EXTRACT_AND_RUN", "1"))?;
    Ok(())
}

pub fn build(
    launcher: &LauncherFiles,
    target: &Target,
    options: &Options,
    out: &Path,
) -> Result<Vec<PathBuf>, PackagerError> {
    let made = out.join(format!("{PROGRAM}_{VERSION}_{}.AppImage", target.arch));
    let work = out.join(".appimage");
    build_into(&made, &work, |staged| {
        appimage(launcher, options, &work, staged, target.arch.name())
    })?;
    Ok(vec![made])
}

#[cfg(test)]
mod tests {
    use super::*;

    const LDD: &str = "\tlinux-vdso.so.1 (0x00007ffd)\n\tlibxkbcommon.so.0 => /lib/x86_64-linux-gnu/libxkbcommon.so.0 (0x00007f01)\n\tlibxcb.so.1 => /lib/x86_64-linux-gnu/libxcb.so.1 (0x00007f02)\n\tlibXau.so.6 => /lib/x86_64-linux-gnu/libXau.so.6 (0x00007f03)\n\tlibc.so.6 => /lib/x86_64-linux-gnu/libc.so.6 (0x00007f04)\n\t/lib64/ld-linux-x86-64.so.2 (0x00007f05)\n";

    #[test]
    fn reads_each_resolved_library_from_ldd() {
        let read = read_ldd(LDD);
        assert_eq!(
            read.keys().map(String::as_str).collect::<Vec<_>>(),
            [
                "libXau.so.6",
                "libc.so.6",
                "libxcb.so.1",
                "libxkbcommon.so.0"
            ]
        );
        assert_eq!(
            read["libxkbcommon.so.0"],
            Path::new("/lib/x86_64-linux-gnu/libxkbcommon.so.0")
        );
    }

    #[test]
    fn names_each_library_ldd_cannot_find() {
        let text = format!("{LDD}\tlibxkbcommon-x11.so.0 => not found\n");
        assert_eq!(unresolved(&text), ["libxkbcommon-x11.so.0"]);
        assert_eq!(unresolved(LDD), Vec::<String>::new());
    }

    #[test]
    fn the_app_run_starts_the_command_line_by_its_name_and_the_window_otherwise() {
        assert_eq!(
            app_run(),
            "#!/bin/sh\n\
             here=\"${APPDIR:-$(dirname \"$(readlink -f \"$0\")\")}\"\n\
             started=\"${ARGV0:-$0}\"\n\
             case \"${started##*/}\" in\n  \
             blauncher) exec \"$here/usr/bin/blauncher\" \"$@\" ;;\n  \
             *) exec \"$here/usr/bin/browser-launcher\" \"$@\" ;;\n\
             esac\n"
        );
    }

    #[cfg(target_os = "linux")]
    fn started_as(argv0: &str) -> String {
        use std::os::unix::fs::PermissionsExt;

        let appdir = tempfile::tempdir().unwrap();
        let bin = appdir.path().join("usr/bin");
        std::fs::create_dir_all(&bin).unwrap();
        for name in ["browser-launcher", "blauncher"] {
            let program = bin.join(name);
            std::fs::write(&program, format!("#!/bin/sh\necho {name} \"$@\"\n")).unwrap();
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        std::fs::write(appdir.path().join("AppRun"), app_run()).unwrap();
        let ran = Command::new("/bin/sh")
            .arg(appdir.path().join("AppRun"))
            .args(["profile", "list"])
            .env("APPDIR", appdir.path())
            .env("ARGV0", argv0)
            .output()
            .unwrap();
        String::from_utf8(ran.stdout).unwrap()
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_image_started_through_a_link_named_blauncher_runs_the_command_line() {
        assert_eq!(
            [
                started_as("/home/wren/bin/blauncher"),
                started_as("blauncher"),
                started_as("/home/wren/Apps/browser-launcher_0.1.0_x86_64.AppImage"),
            ],
            [
                "blauncher profile list\n",
                "blauncher profile list\n",
                "browser-launcher profile list\n",
            ]
        );
    }

    #[test]
    fn bundles_what_neither_the_base_system_nor_a_system_library_brings() {
        let needed = read_ldd(LDD);
        let system: BTreeSet<String> = ["libxcb.so.1", "libXau.so.6"].map(str::to_owned).into();
        assert_eq!(
            bundled(&needed, &system).into_keys().collect::<Vec<_>>(),
            ["libxkbcommon.so.0"]
        );
    }
}
