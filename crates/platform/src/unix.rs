use std::ffi::OsString;
use std::fs::{self, Permissions};
use std::io;
use std::os::unix::fs::PermissionsExt as _;
use std::os::unix::process::CommandExt;
use std::path::Path;

use browser_launcher_core::launch::{StartError, Starter};
use browser_launcher_core::locate::Privacy;

use crate::start::start_detached;

#[derive(Debug, Clone, Copy, Default)]
pub struct UnixStarter;

impl Starter for UnixStarter {
    fn start(&self, program: &Path, arguments: &[OsString]) -> Result<(), StartError> {
        start_detached(program, arguments, |command| command.process_group(0))
    }
}

const OWNER_ONLY_DIR: u32 = 0o700;

const OWNER_ONLY_FILE: u32 = 0o600;

#[derive(Debug, Clone, Copy, Default)]
pub struct UnixPrivacy;

impl Privacy for UnixPrivacy {
    fn keep_dir_private(&self, dir: &Path) -> io::Result<()> {
        fs::set_permissions(dir, Permissions::from_mode(OWNER_ONLY_DIR))
    }

    fn keep_file_private(&self, file: &Path) -> io::Result<()> {
        fs::set_permissions(file, Permissions::from_mode(OWNER_ONLY_FILE))
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::fs::{self, Permissions};
    use std::io;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    use browser_launcher_core::launch::{StartError, Starter};
    use browser_launcher_core::locate::Privacy as _;

    use super::{UnixPrivacy, UnixStarter};
    use crate::fixture::{
        ARGUMENTS_TO_RECORD, arguments_to_record, file, folders, recorded, recorded_arguments,
        returns_while_running,
    };

    const SHELL: &str = "/bin/sh";

    const RECORD_ARGUMENTS: &str =
        r#"cd "$1" && shift && printf '%s\0' "$@" > part && mv part record"#;

    const RECORD_PROCESS_GROUP: &str =
        r#"cd "$1" && printf '%s %s' "$$" "$(ps -o pgid= -p $$)" > part && mv part record"#;

    const RECORD_DISCARDED_STREAMS: &str = r#"cd "$1" || exit 1
exec 3> part
for stream in stdin stdout stderr; do
  [ "/dev/$stream" -ef /dev/null ] && printf '%s ' "$stream" >&3
done
exec 3>&-
mv part record"#;

    fn shell_running(script: &str, dir: &Path, arguments: Vec<OsString>) -> Vec<OsString> {
        [
            OsString::from("-c"),
            script.into(),
            "stand-in".into(),
            dir.into(),
        ]
        .into_iter()
        .chain(arguments)
        .collect()
    }

    fn start_shell(script: &str, dir: &Path, arguments: Vec<OsString>) {
        UnixStarter
            .start(Path::new(SHELL), &shell_running(script, dir, arguments))
            .unwrap();
    }

    #[test]
    fn the_program_receives_each_argument_whole_with_its_spaces_and_quotes() {
        let dir = folders(&[]);

        start_shell(RECORD_ARGUMENTS, dir.path(), arguments_to_record());

        assert_eq!(recorded_arguments(dir.path()), ARGUMENTS_TO_RECORD);
    }

    #[test]
    fn starting_returns_while_the_program_keeps_running() {
        returns_while_running(|| {
            UnixStarter
                .start(Path::new(SHELL), &["-c".into(), "sleep 30".into()])
                .unwrap();
        });
    }

    #[test]
    fn a_program_that_exits_at_once_with_a_failure_code_is_started() {
        let started = UnixStarter.start(Path::new(SHELL), &["-c".into(), "exit 3".into()]);

        assert!(started.is_ok(), "{started:?}");
    }

    #[test]
    fn the_program_leads_a_process_group_of_its_own() {
        let dir = folders(&[]);

        start_shell(RECORD_PROCESS_GROUP, dir.path(), Vec::new());

        let record = String::from_utf8(recorded(dir.path())).unwrap();
        let ids: Vec<&str> = record.split_whitespace().collect();
        assert!(matches!(ids[..], [pid, group] if pid == group), "{ids:?}");
    }

    #[test]
    fn the_programs_standard_input_output_and_error_are_discarded() {
        let dir = folders(&[]);

        start_shell(RECORD_DISCARDED_STREAMS, dir.path(), Vec::new());

        assert_eq!(recorded(dir.path()), b"stdin stdout stderr ");
    }

    #[test]
    fn a_program_in_a_folder_that_cannot_be_searched_is_refused_with_the_systems_reason() {
        let dir = folders(&["Harbour"]);
        let closed = dir.path().join("Harbour");
        let program = closed.join("heronwick");
        file(&program, "#!/bin/sh\n");
        fs::set_permissions(&closed, Permissions::from_mode(0o000)).unwrap();

        let refused = UnixStarter.start(&program, &[]);

        fs::set_permissions(&closed, Permissions::from_mode(0o755)).unwrap();
        assert!(
            matches!(
                &refused,
                Err(StartError::Refused { program: named, source })
                    if *named == program && source.kind() == io::ErrorKind::PermissionDenied
            ),
            "{refused:?}"
        );
    }

    #[test]
    fn a_file_the_system_will_not_run_is_refused_with_the_systems_reason() {
        let dir = folders(&[]);
        let program = dir.path().join("heronwick");
        file(&program, "#!/bin/sh\n");
        fs::set_permissions(&program, Permissions::from_mode(0o644)).unwrap();

        let refused = UnixStarter.start(&program, &[]);

        assert!(
            matches!(
                &refused,
                Err(StartError::Refused { program: named, source })
                    if *named == program && source.kind() == io::ErrorKind::PermissionDenied
            ),
            "{refused:?}"
        );
    }

    fn mode(path: &Path) -> u32 {
        fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn the_launchers_folder_is_narrowed_to_its_owner_alone() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("browser-launcher");
        fs::create_dir(&folder).unwrap();
        fs::set_permissions(&folder, Permissions::from_mode(0o755)).unwrap();

        UnixPrivacy.keep_dir_private(&folder).unwrap();

        assert_eq!(mode(&folder), 0o700);
    }

    #[test]
    fn the_claim_file_is_narrowed_to_its_owner_alone() {
        let root = tempfile::tempdir().unwrap();
        let claim = root.path().join("instance.port");
        fs::write(&claim, "").unwrap();
        fs::set_permissions(&claim, Permissions::from_mode(0o644)).unwrap();

        UnixPrivacy.keep_file_private(&claim).unwrap();

        assert_eq!(mode(&claim), 0o600);
    }
}
