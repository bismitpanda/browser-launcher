use std::path::Path;

use browser_launcher_core::identity::{CLI_PROGRAM, PRODUCT, WINDOWS_CLASS, WINDOWS_CLIENT};

use crate::formats::nsis::Options;
use crate::launcher::{LICENSE_FILE, NOTICES, PUBLISHER, SUMMARY, VERSION, WINDOWS_ICON};
use crate::target::Target;
use crate::windows::{cli_program_name, program_name};

#[must_use]
pub fn defines(
    target: &Target,
    stage: &Path,
    license: &Path,
    out_file: &Path,
    options: &Options,
) -> Vec<(String, String)> {
    [
        ("PRODUCT", PRODUCT.to_owned()),
        ("PROGRAM", program_name(target)),
        ("CLI_PROGRAM", cli_program_name(target)),
        ("CLI_NAME", CLI_PROGRAM.to_owned()),
        ("CLIENT", WINDOWS_CLIENT.to_owned()),
        ("CLASS", WINDOWS_CLASS.to_owned()),
        ("VERSION", VERSION.to_owned()),
        ("PUBLISHER", PUBLISHER.to_owned()),
        ("SUMMARY", SUMMARY.to_owned()),
        ("URL", options.url.as_str().replace('$', "$$")),
        ("ICON", WINDOWS_ICON.to_owned()),
        ("LICENSE_NAME", LICENSE_FILE.to_owned()),
        ("STAGE", stage.to_string_lossy().into_owned()),
        ("LICENSE_FILE", license.to_string_lossy().into_owned()),
        ("OUTFILE", out_file.to_string_lossy().into_owned()),
    ]
    .into_iter()
    .chain(
        NOTICES
            .iter()
            .map(|notice| (notice.define, notice.file.to_owned())),
    )
    .chain(
        options
            .sign_command
            .iter()
            .map(|command| ("SIGN", command.clone())),
    )
    .map(|(name, value)| (name.to_owned(), value))
    .collect()
}
