use std::ffi::OsString;
use std::path::Path;
use std::process::{Command, Stdio};
use std::{fs, io};

use browser_launcher_core::launch::StartError;

pub fn start_detached(
    program: &Path,
    arguments: &[OsString],
    detach: impl FnOnce(&mut Command) -> &mut Command,
) -> Result<(), StartError> {
    let refused = |source| StartError::Refused {
        program: program.to_path_buf(),
        source,
    };
    let is_file = match fs::metadata(program) {
        Ok(metadata) => metadata.is_file(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => false,
        Err(error) => return Err(refused(error)),
    };
    if !is_file {
        return Err(StartError::NoProgram {
            program: program.to_path_buf(),
        });
    }
    let mut command = Command::new(program);
    command
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    detach(&mut command).spawn().map(drop).map_err(refused)
}

#[cfg(test)]
mod tests {
    use browser_launcher_core::launch::{StartError, Starter};

    use crate::fixture::folders;

    #[test]
    fn a_program_that_is_not_there_is_refused_as_missing() {
        let machine = folders(&[]);
        let program = machine.path().join("heronwick");

        let refused = crate::starter().start(&program, &["--hush".into()]);

        assert!(
            matches!(&refused, Err(StartError::NoProgram { program: named }) if *named == program),
            "{refused:?}"
        );
    }

    #[test]
    fn a_folder_where_the_program_should_be_is_refused_as_missing() {
        let machine = folders(&["heronwick"]);
        let program = machine.path().join("heronwick");

        let refused = crate::starter().start(&program, &[]);

        assert!(
            matches!(&refused, Err(StartError::NoProgram { program: named }) if *named == program),
            "{refused:?}"
        );
    }
}
