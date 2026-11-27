use std::fmt;

#[derive(Debug, thiserror::Error)]
pub enum TargetError {
    #[error(
        "{0} is not a target this packager builds for: x86_64 or aarch64, on Linux, Windows or macOS"
    )]
    Unknown(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Os {
    Linux,
    Macos,
    Windows,
}

impl Os {
    #[must_use]
    pub const fn running() -> Self {
        #[cfg(target_os = "linux")]
        {
            Self::Linux
        }
        #[cfg(target_os = "macos")]
        {
            Self::Macos
        }
        #[cfg(target_os = "windows")]
        {
            Self::Windows
        }
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Linux => "linux",
            Self::Macos => "macos",
            Self::Windows => "windows",
        }
    }

    fn of(triple: &str) -> Option<Self> {
        if triple.contains("-linux-") {
            Some(Self::Linux)
        } else if triple.contains("-windows-") {
            Some(Self::Windows)
        } else if triple.contains("-apple-darwin") {
            Some(Self::Macos)
        } else {
            None
        }
    }
}

impl fmt::Display for Os {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Arch {
    X86_64,
    Aarch64,
}

impl Arch {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::X86_64 => "x86_64",
            Self::Aarch64 => "aarch64",
        }
    }

    #[must_use]
    pub const fn debian(self) -> &'static str {
        match self {
            Self::X86_64 => "amd64",
            Self::Aarch64 => "arm64",
        }
    }

    #[must_use]
    pub const fn windows(self) -> &'static str {
        match self {
            Self::X86_64 => "x64",
            Self::Aarch64 => "arm64",
        }
    }

    fn of(triple: &str) -> Option<Self> {
        match triple.split('-').next() {
            Some("x86_64") => Some(Self::X86_64),
            Some("aarch64") => Some(Self::Aarch64),
            _ => None,
        }
    }
}

impl fmt::Display for Arch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub os: Os,
    pub arch: Arch,
}

impl Target {
    pub fn parse(triple: &str) -> Result<Self, TargetError> {
        let unknown = || TargetError::Unknown(triple.to_owned());
        let arch = Arch::of(triple).ok_or_else(unknown)?;
        let os = Os::of(triple).ok_or_else(unknown)?;
        Ok(Self { os, arch })
    }

    #[must_use]
    pub const fn exe(&self) -> &'static str {
        match self.os {
            Os::Windows => ".exe",
            Os::Linux | Os::Macos => "",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(triple: &str) -> (Os, Arch) {
        let target = Target::parse(triple).unwrap();
        (target.os, target.arch)
    }

    #[test]
    fn each_shipped_target_reads_as_its_system_and_processor() {
        assert_eq!(read("x86_64-unknown-linux-gnu"), (Os::Linux, Arch::X86_64));
        assert_eq!(
            read("aarch64-unknown-linux-gnu"),
            (Os::Linux, Arch::Aarch64)
        );
        assert_eq!(read("x86_64-pc-windows-msvc"), (Os::Windows, Arch::X86_64));
        assert_eq!(read("aarch64-apple-darwin"), (Os::Macos, Arch::Aarch64));
        assert_eq!(read("x86_64-apple-darwin"), (Os::Macos, Arch::X86_64));
    }

    #[test]
    fn a_processor_the_packages_do_not_ship_for_is_refused() {
        assert!(matches!(
            Target::parse("riscv64gc-unknown-linux-gnu"),
            Err(TargetError::Unknown(triple)) if triple == "riscv64gc-unknown-linux-gnu"
        ));
    }

    #[test]
    fn a_system_the_packages_do_not_ship_for_is_refused() {
        assert!(matches!(
            Target::parse("x86_64-unknown-freebsd"),
            Err(TargetError::Unknown(triple)) if triple == "x86_64-unknown-freebsd"
        ));
    }

    #[test]
    fn each_processor_has_its_own_debian_and_windows_name() {
        let names = |arch: Arch| (arch.name(), arch.debian(), arch.windows());
        assert_eq!(names(Arch::X86_64), ("x86_64", "amd64", "x64"));
        assert_eq!(names(Arch::Aarch64), ("aarch64", "arm64", "arm64"));
    }

    #[test]
    fn each_system_is_named_in_plain_words() {
        assert_eq!(
            [Os::Linux, Os::Macos, Os::Windows].map(Os::name),
            ["linux", "macos", "windows"]
        );
    }

    #[test]
    fn only_a_windows_program_ends_in_exe() {
        assert_eq!(
            Target::parse("x86_64-pc-windows-msvc").unwrap().exe(),
            ".exe"
        );
        assert_eq!(Target::parse("x86_64-unknown-linux-gnu").unwrap().exe(), "");
        assert_eq!(Target::parse("aarch64-apple-darwin").unwrap().exe(), "");
    }
}
