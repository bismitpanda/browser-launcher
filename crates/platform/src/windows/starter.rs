use std::ffi::OsString;
use std::os::windows::process::CommandExt;
use std::path::Path;

use browser_launcher_core::launch::{FolderOpener, OpenFolderError, StartError, Starter};
use known_folders::{KnownFolder, get_known_folder_path};

use crate::start::start_detached;

const DETACHED_PROCESS: u32 = 0x0000_0008;
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
const EXPLORER: &str = "explorer.exe";

#[derive(Debug, Clone, Copy, Default)]
pub struct WindowsStarter;

impl Starter for WindowsStarter {
    fn start(&self, program: &Path, arguments: &[OsString]) -> Result<(), StartError> {
        start_detached(program, arguments, |command| {
            command.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
        })
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct WindowsOpener;

impl FolderOpener for WindowsOpener {
    fn open_folder(&self, folder: &Path) -> Result<(), OpenFolderError> {
        let program = get_known_folder_path(KnownFolder::Windows)
            .map(|windows| windows.join(EXPLORER))
            .ok_or(OpenFolderError::NoOpener { program: EXPLORER })?;
        Ok(WindowsStarter.start(&program, &[folder.into()])?)
    }
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::ffi::OsString;
    use std::path::{Path, PathBuf};

    use browser_launcher_core::launch::{StartError, Starter};

    use super::WindowsStarter;
    use crate::fixture::{
        ARGUMENTS_TO_RECORD, arguments_to_record, file, folders, recorded, recorded_arguments,
        returns_while_running,
    };

    fn powershell() -> PathBuf {
        PathBuf::from(env::var_os("SystemRoot").unwrap())
            .join("System32")
            .join("WindowsPowerShell")
            .join("v1.0")
            .join("powershell.exe")
    }

    fn powershell_running(command: &str, arguments: Vec<OsString>) -> Vec<OsString> {
        ["-NoProfile", "-NonInteractive", "-Command", command]
            .into_iter()
            .map(OsString::from)
            .chain(arguments)
            .collect()
    }

    fn recording_into(dir: &Path) -> String {
        let part = dir.join("part");
        let record = dir.join("record");
        format!(
            "$given = [Environment]::GetCommandLineArgs(); \
             [IO.File]::WriteAllText('{}', [string]::Join([string][char]0, $given, 5, $given.Length - 5)); \
             Move-Item -LiteralPath '{}' -Destination '{}'; exit 0 #",
            part.display(),
            part.display(),
            record.display()
        )
    }

    #[test]
    fn the_program_receives_each_argument_whole_with_its_spaces_and_quotes() {
        let dir = folders(&[]);

        WindowsStarter
            .start(
                &powershell(),
                &powershell_running(&recording_into(dir.path()), arguments_to_record()),
            )
            .unwrap();

        assert_eq!(recorded_arguments(dir.path()), ARGUMENTS_TO_RECORD);
    }

    #[test]
    fn starting_returns_while_the_program_keeps_running() {
        returns_while_running(|| {
            WindowsStarter
                .start(
                    &powershell(),
                    &powershell_running("Start-Sleep -Seconds 30", Vec::new()),
                )
                .unwrap();
        });
    }

    #[test]
    fn the_program_starts_without_a_console() {
        let dir = folders(&[]);
        let script = dir.path().join("stand-in.ps1");
        let part = dir.path().join("part");
        file(
            &script,
            &format!(
                "Add-Type -Namespace StandIn -Name Console -MemberDefinition \
                 '[DllImport(\"kernel32.dll\")] public static extern IntPtr GetConsoleWindow();'\r\n\
                 [IO.File]::WriteAllText('{}', [StandIn.Console]::GetConsoleWindow().ToString())\r\n\
                 Move-Item -LiteralPath '{}' -Destination '{}'\r\n",
                part.display(),
                part.display(),
                dir.path().join("record").display()
            ),
        );

        WindowsStarter
            .start(
                &powershell(),
                &[
                    "-NoProfile".into(),
                    "-NonInteractive".into(),
                    "-ExecutionPolicy".into(),
                    "Bypass".into(),
                    "-File".into(),
                    script.into(),
                ],
            )
            .unwrap();

        assert_eq!(recorded(dir.path()), b"0");
    }

    #[test]
    fn a_program_that_exits_at_once_with_a_failure_code_is_started() {
        let started =
            WindowsStarter.start(&powershell(), &powershell_running("exit 3", Vec::new()));

        assert!(started.is_ok(), "{started:?}");
    }

    #[test]
    fn a_file_the_system_will_not_run_is_refused_with_the_systems_reason() {
        let dir = folders(&[]);
        let program = dir.path().join("heronwick.exe");
        file(&program, "not a program");

        let refused = WindowsStarter.start(&program, &[]);

        assert!(
            matches!(&refused, Err(StartError::Refused { program: named, .. }) if *named == program),
            "{refused:?}"
        );
    }
}
