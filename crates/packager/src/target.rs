#[derive(Debug, thiserror::Error)]
pub enum TargetError {
    #[error(
        "{0} is not a target this packager builds for: x86_64 or aarch64, on Linux, Windows or macOS"
    )]
    Unknown(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub os: &'static str,
    pub arch: &'static str,
}

impl Target {
    pub fn parse(triple: &str) -> Result<Self, TargetError> {
        let unknown = || TargetError::Unknown(triple.to_owned());
        let arch = match triple.split('-').next() {
            Some("x86_64") => "x86_64",
            Some("aarch64") => "aarch64",
            _ => return Err(unknown()),
        };
        let os = if triple.contains("-linux-") {
            "linux"
        } else if triple.contains("-windows-") {
            "windows"
        } else if triple.contains("-apple-darwin") {
            "macos"
        } else {
            return Err(unknown());
        };
        Ok(Self { os, arch })
    }

    #[must_use]
    pub const fn deb_arch(&self) -> &'static str {
        match self.arch.as_bytes() {
            b"aarch64" => "arm64",
            _ => "amd64",
        }
    }

    #[must_use]
    pub const fn windows_arch(&self) -> &'static str {
        match self.arch.as_bytes() {
            b"aarch64" => "arm64",
            _ => "x64",
        }
    }

    #[must_use]
    pub const fn exe(&self) -> &'static str {
        match self.os.as_bytes() {
            b"windows" => ".exe",
            _ => "",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(triple: &str) -> (&'static str, &'static str) {
        let target = Target::parse(triple).unwrap();
        (target.os, target.arch)
    }

    #[test]
    fn each_shipped_target_reads_as_its_system_and_processor() {
        assert_eq!(read("x86_64-unknown-linux-gnu"), ("linux", "x86_64"));
        assert_eq!(read("aarch64-unknown-linux-gnu"), ("linux", "aarch64"));
        assert_eq!(read("x86_64-pc-windows-msvc"), ("windows", "x86_64"));
        assert_eq!(read("aarch64-apple-darwin"), ("macos", "aarch64"));
        assert_eq!(read("x86_64-apple-darwin"), ("macos", "x86_64"));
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
    fn each_processor_has_its_debian_and_windows_name() {
        let names = |triple: &str| {
            let target = Target::parse(triple).unwrap();
            (target.deb_arch(), target.windows_arch())
        };
        assert_eq!(names("x86_64-unknown-linux-gnu"), ("amd64", "x64"));
        assert_eq!(names("aarch64-unknown-linux-gnu"), ("arm64", "arm64"));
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
