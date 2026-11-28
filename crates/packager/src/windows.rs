use browser_launcher_core::identity::{CLI_PROGRAM, PROGRAM};

use crate::target::Target;

pub mod defines;

pub const NSIS_SCRIPT: &str = include_str!("../windows/installer.nsi");

#[must_use]
pub fn program_name(target: &Target) -> String {
    format!("{PROGRAM}{}", target.exe())
}

#[must_use]
pub fn cli_program_name(target: &Target) -> String {
    format!("{CLI_PROGRAM}{}", target.exe())
}

#[cfg(test)]
mod tests;
