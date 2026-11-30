use std::path::{Path, PathBuf};
use std::process::Command;

use browser_launcher_core::identity::{BUNDLE_ID, CLI_PROGRAM, PROGRAM};

use crate::formats::{Format, Kind, PackagerError};
use crate::launcher::{LauncherFiles, VERSION};
use crate::macos::MacosError;
use crate::macos::bundle::{self, bundle, bundle_name};
use crate::macos::plist::component_plist;
use crate::target::{Os, Target};
use crate::tools::{DIR_MODE, ToolError, build_into, fresh_dir, run, set_mode, write};

pub const FORMAT: Format = Format {
    kind: Kind::Pkg,
    target: Some(Os::Macos),
    builds_on: Some(Os::Macos),
};

const APPLICATIONS: &str = "/Applications";
const COMMANDS: &str = "usr/local/bin";
const APPLICATIONS_MODE: u32 = 0o775;
const SCRIPT_MODE: u32 = 0o755;
const POSTINSTALL: &str = "postinstall";

#[derive(Debug, Clone, clap::Args)]
#[group(skip)]
pub struct Options {
    #[command(flatten)]
    pub bundle: bundle::Options,
    #[arg(long, value_name = "IDENTITY")]
    #[doc = "The installer signing identity in the keychain that signs the package; when not given, the package is not signed"]
    pub installer_sign_identity: Option<String>,
}

#[must_use]
pub fn cli_link_target() -> String {
    format!(
        "{APPLICATIONS}/{}/Contents/MacOS/{CLI_PROGRAM}",
        bundle_name()
    )
}

#[must_use]
pub fn postinstall_script() -> String {
    format!(
        "#!/bin/sh\n\
         set -e\n\
         commands=\"${{3%/}}/{COMMANDS}\"\n\
         mkdir -p \"$commands\"\n\
         ln -sfn '{target}' \"$commands/{CLI_PROGRAM}\"\n",
        target = cli_link_target()
    )
}

#[must_use]
pub fn pkgbuild_arguments(
    root: &Path,
    component: &Path,
    scripts: &Path,
    made: &Path,
    options: &Options,
) -> Vec<String> {
    let mut arguments = vec![
        "--root".to_owned(),
        root.display().to_string(),
        "--component-plist".to_owned(),
        component.display().to_string(),
        "--scripts".to_owned(),
        scripts.display().to_string(),
        "--identifier".to_owned(),
        BUNDLE_ID.to_owned(),
        "--version".to_owned(),
        VERSION.to_owned(),
        "--install-location".to_owned(),
        APPLICATIONS.to_owned(),
    ];
    if let Some(identity) = &options.installer_sign_identity {
        arguments.extend(["--sign".to_owned(), identity.clone()]);
    }
    arguments.push(made.display().to_string());
    arguments
}

pub fn payload_root(work: &Path) -> Result<PathBuf, ToolError> {
    let root = fresh_dir(&work.join("root"))?;
    set_mode(&root, APPLICATIONS_MODE)?;
    Ok(root)
}

pub fn build(
    launcher: &LauncherFiles,
    target: &Target,
    options: &Options,
    out: &Path,
) -> Result<Vec<PathBuf>, PackagerError> {
    let made = out.join(format!("{PROGRAM}_{VERSION}_{}.pkg", target.arch));
    let work = out.join(".pkg");
    build_into(&made, &work, |staged| {
        let root = payload_root(&work)?;
        bundle(launcher, &options.bundle, &root, &work)?;
        let scripts = fresh_dir(&work.join("scripts"))?;
        set_mode(&scripts, DIR_MODE)?;
        let postinstall = scripts.join(POSTINSTALL);
        write(&postinstall, postinstall_script())?;
        set_mode(&postinstall, SCRIPT_MODE)?;
        let component = work.join("component.plist");
        component_plist(&bundle_name())
            .to_file_xml(&component)
            .map_err(|source| MacosError::ComponentPlist {
                path: component.clone(),
                source,
            })?;
        run(Command::new("pkgbuild").args(pkgbuild_arguments(
            &root, &component, &scripts, staged, options,
        )))?;
        Ok::<(), PackagerError>(())
    })?;
    Ok(vec![made])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(installer: Option<&str>) -> Options {
        Options {
            bundle: bundle::Options {
                minimum_system_version: None,
                sign_identity: None,
            },
            installer_sign_identity: installer.map(str::to_owned),
        }
    }

    fn arguments(installer: Option<&str>) -> Vec<String> {
        pkgbuild_arguments(
            Path::new("/w/root"),
            Path::new("/w/c.plist"),
            Path::new("/w/scripts"),
            Path::new("/o/k.pkg"),
            &options(installer),
        )
    }

    #[test]
    fn the_command_line_link_points_into_the_installed_app() {
        assert_eq!(
            cli_link_target(),
            "/Applications/Browser Launcher.app/Contents/MacOS/blauncher"
        );
    }

    #[test]
    fn pkgbuild_installs_the_app_alone_into_applications_with_the_scripts_and_signs_nothing_unasked()
     {
        assert_eq!(
            arguments(None),
            [
                "--root",
                "/w/root",
                "--component-plist",
                "/w/c.plist",
                "--scripts",
                "/w/scripts",
                "--identifier",
                BUNDLE_ID,
                "--version",
                env!("CARGO_PKG_VERSION"),
                "--install-location",
                "/Applications",
                "/o/k.pkg"
            ]
        );
    }

    #[test]
    fn an_installer_identity_signs_the_package() {
        let arguments = arguments(Some("Developer ID Installer: Kestrel Works (AB12CD34EF)"));
        assert_eq!(
            arguments[arguments.len() - 3..],
            [
                "--sign",
                "Developer ID Installer: Kestrel Works (AB12CD34EF)",
                "/o/k.pkg"
            ]
        );
    }

    #[test]
    fn the_postinstall_script_links_the_command_line_on_the_target_volume() {
        assert_eq!(
            postinstall_script(),
            "#!/bin/sh\n\
             set -e\n\
             commands=\"${3%/}/usr/local/bin\"\n\
             mkdir -p \"$commands\"\n\
             ln -sfn '/Applications/Browser Launcher.app/Contents/MacOS/blauncher' \"$commands/blauncher\"\n"
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_payload_root_standing_for_applications_has_the_mode_macos_gives_applications() {
        use std::os::unix::fs::PermissionsExt;

        let work = tempfile::tempdir().unwrap();
        let root = payload_root(work.path()).unwrap();
        assert_eq!(
            std::fs::metadata(root).unwrap().permissions().mode() & 0o7777,
            0o775
        );
    }

    #[cfg(unix)]
    fn run_postinstall(volume: &Path) {
        let script = volume.join("postinstall");
        std::fs::write(&script, postinstall_script()).unwrap();
        let ran = Command::new("/bin/sh")
            .arg(&script)
            .args(["/Volumes/Kestrel/kestrel.pkg", "/Applications"])
            .arg(format!("{}/", volume.display()))
            .output()
            .unwrap();
        assert!(
            ran.status.success(),
            "{}",
            String::from_utf8_lossy(&ran.stderr)
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_postinstall_script_makes_the_folder_and_the_link_when_neither_exists() {
        let volume = tempfile::tempdir().unwrap();
        run_postinstall(volume.path());
        assert_eq!(
            std::fs::read_link(volume.path().join("usr/local/bin/blauncher")).unwrap(),
            Path::new("/Applications/Browser Launcher.app/Contents/MacOS/blauncher")
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_postinstall_script_leaves_an_existing_folder_mode_and_its_other_files_alone() {
        use std::os::unix::fs::PermissionsExt;

        let volume = tempfile::tempdir().unwrap();
        let commands = volume.path().join("usr/local/bin");
        std::fs::create_dir_all(&commands).unwrap();
        std::fs::write(commands.join("kestrel-tool"), "tool").unwrap();
        std::fs::set_permissions(&commands, std::fs::Permissions::from_mode(0o770)).unwrap();

        run_postinstall(volume.path());

        assert_eq!(
            std::fs::metadata(&commands).unwrap().permissions().mode() & 0o7777,
            0o770
        );
        assert_eq!(
            std::fs::read_to_string(commands.join("kestrel-tool")).unwrap(),
            "tool"
        );
        assert!(
            std::fs::symlink_metadata(commands.join("blauncher"))
                .unwrap()
                .file_type()
                .is_symlink()
        );
    }
}
