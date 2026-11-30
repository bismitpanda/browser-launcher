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
    use std::ffi::OsString;
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::process::CommandExt;
    use std::path::{Path, PathBuf};
    use std::process::{self, Command, Stdio};
    use std::time::{Duration, Instant};
    use std::{env, fs, thread};

    use browser_launcher_core::launch::{StartError, Starter};

    use super::WindowsStarter;
    use crate::fixture::{
        ARGUMENTS_TO_RECORD, arguments_to_record, file, folders, recorded, recorded_arguments,
        returns_while_running,
    };

    const STAND_IN: &str = "--stand-in-recording-into";
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const FILE_SHARE_WRITE: u32 = 0x0000_0002;

    struct StandIn {
        dir: PathBuf,
        arguments: Vec<String>,
    }

    impl StandIn {
        fn record(&self, bytes: &[u8]) {
            let part = self.dir.join("part");
            fs::write(&part, bytes).unwrap();
            fs::rename(part, self.dir.join("record")).unwrap();
        }

        fn record_its_console(&self) {
            let console = fs::OpenOptions::new()
                .read(true)
                .write(true)
                .share_mode(FILE_SHARE_WRITE)
                .open(r"\\.\CONOUT$");
            let record = match console {
                Ok(_) => "a console".to_owned(),
                Err(error) => format!("no console: {error}"),
            };
            self.record(record.as_bytes());
        }
    }

    fn started_as_stand_in() -> Option<StandIn> {
        let mut given = env::args()
            .skip_while(|argument| argument != STAND_IN)
            .skip(1);
        let dir = PathBuf::from(given.next()?);
        Some(StandIn {
            dir,
            arguments: given.collect(),
        })
    }

    fn this_test_binary() -> PathBuf {
        env::current_exe().unwrap()
    }

    fn running_as_stand_in(test: &str, dir: &Path, arguments: Vec<OsString>) -> Vec<OsString> {
        let (_, module) = module_path!().split_once("::").unwrap();
        [
            OsString::from("--exact"),
            format!("{module}::{test}").into(),
            "--".into(),
            STAND_IN.into(),
            dir.into(),
        ]
        .into_iter()
        .chain(arguments)
        .collect()
    }

    #[test]
    fn the_program_receives_each_argument_whole_with_its_spaces_and_quotes() {
        if let Some(stand_in) = started_as_stand_in() {
            stand_in.record(stand_in.arguments.join("\0").as_bytes());
            return;
        }
        let dir = folders(&[]);

        WindowsStarter
            .start(
                &this_test_binary(),
                &running_as_stand_in(
                    "the_program_receives_each_argument_whole_with_its_spaces_and_quotes",
                    dir.path(),
                    arguments_to_record(),
                ),
            )
            .unwrap();

        assert_eq!(recorded_arguments(dir.path()), ARGUMENTS_TO_RECORD);
    }

    #[test]
    fn starting_returns_while_the_program_keeps_running() {
        if let Some(stand_in) = started_as_stand_in() {
            let deadline = Instant::now() + Duration::from_secs(30);
            while stand_in.dir.exists() && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(50));
            }
            return;
        }
        let dir = folders(&[]);

        returns_while_running(|| {
            WindowsStarter
                .start(
                    &this_test_binary(),
                    &running_as_stand_in(
                        "starting_returns_while_the_program_keeps_running",
                        dir.path(),
                        Vec::new(),
                    ),
                )
                .unwrap();
        });
    }

    #[test]
    fn the_program_starts_without_a_console() {
        if let Some(stand_in) = started_as_stand_in() {
            stand_in.record_its_console();
            return;
        }
        let dir = folders(&[]);

        WindowsStarter
            .start(
                &this_test_binary(),
                &running_as_stand_in(
                    "the_program_starts_without_a_console",
                    dir.path(),
                    Vec::new(),
                ),
            )
            .unwrap();

        let record = String::from_utf8(recorded(dir.path())).unwrap();
        assert!(record.starts_with("no console"), "{record}");
    }

    #[test]
    fn a_program_started_with_a_hidden_console_is_seen_to_have_one() {
        if let Some(stand_in) = started_as_stand_in() {
            stand_in.record_its_console();
            return;
        }
        let dir = folders(&[]);

        Command::new(this_test_binary())
            .args(running_as_stand_in(
                "a_program_started_with_a_hidden_console_is_seen_to_have_one",
                dir.path(),
                Vec::new(),
            ))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .unwrap();

        assert_eq!(
            String::from_utf8(recorded(dir.path())).unwrap(),
            "a console"
        );
    }

    #[test]
    fn a_program_that_exits_at_once_with_a_failure_code_is_started() {
        if started_as_stand_in().is_some() {
            process::exit(3);
        }
        let dir = folders(&[]);

        let started = WindowsStarter.start(
            &this_test_binary(),
            &running_as_stand_in(
                "a_program_that_exits_at_once_with_a_failure_code_is_started",
                dir.path(),
                Vec::new(),
            ),
        );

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
