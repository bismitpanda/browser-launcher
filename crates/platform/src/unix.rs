use std::ffi::OsString;
use std::os::unix::process::CommandExt;
use std::path::Path;

use browser_launcher_core::launch::{StartError, Starter};

use crate::start::start_detached;

#[derive(Debug, Clone, Copy, Default)]
pub struct UnixStarter;

impl Starter for UnixStarter {
    fn start(&self, program: &Path, arguments: &[OsString]) -> Result<(), StartError> {
        start_detached(program, arguments, |command| command.process_group(0))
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

    use super::UnixStarter;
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
}
