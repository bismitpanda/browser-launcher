use browser_launcher_core::identity::PROGRAM;

use crate::target::Target;

pub mod defines;

pub const NSIS_SCRIPT: &str = include_str!("../windows/installer.nsi");

#[must_use]
pub fn program_name(target: &Target) -> String {
    format!("{PROGRAM}{}", target.exe())
}

#[cfg(test)]
mod tests;
