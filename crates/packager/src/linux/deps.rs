use std::fmt;
use std::path::Path;

use crate::linux::elf::{ElfError, versions_needed};

struct Library {
    soname: &'static str,
    deb: &'static str,
    pacman: &'static str,
    glibc: bool,
}

const fn library(soname: &'static str, deb: &'static str, pacman: &'static str) -> Library {
    Library {
        soname,
        deb,
        pacman,
        glibc: false,
    }
}

const fn glibc(soname: &'static str) -> Library {
    Library {
        soname,
        deb: "libc6",
        pacman: "glibc",
        glibc: true,
    }
}

const LIBRARIES: [Library; 10] = [
    glibc("libc.so.6"),
    glibc("libm.so.6"),
    library("libgcc_s.so.1", "libgcc-s1", "libgcc"),
    library("libxcb.so.1", "libxcb1", "libxcb"),
    library("libxkbcommon.so.0", "libxkbcommon0", "libxkbcommon"),
    library(
        "libxkbcommon-x11.so.0",
        "libxkbcommon-x11-0",
        "libxkbcommon-x11",
    ),
    library("libvulkan.so.1", "libvulkan1", "vulkan-icd-loader"),
    library("libEGL.so.1", "libegl1", "libglvnd"),
    library("libwayland-client.so.0", "libwayland-client0", "wayland"),
    library("libwayland-egl.so.1", "libwayland-egl1", "wayland"),
];

const RPM_64_BIT: &str = "()(64bit)";
const GLIBC_SONAME: &str = "libc.so.6";
const GLIBC_VERSION: &str = "GLIBC_";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct GlibcVersion(Vec<u32>);

impl fmt::Display for GlibcVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let parts: Vec<String> = self.0.iter().map(u32::to_string).collect();
        f.write_str(&parts.join("."))
    }
}

#[must_use]
pub fn newest_glibc<'a>(versions: impl IntoIterator<Item = &'a str>) -> Option<GlibcVersion> {
    versions
        .into_iter()
        .filter_map(|name| name.strip_prefix(GLIBC_VERSION))
        .filter_map(|version| {
            version
                .split('.')
                .map(|part| part.parse::<u32>().ok())
                .collect::<Option<Vec<u32>>>()
        })
        .map(GlibcVersion)
        .max()
}

pub fn glibc_needed(program: &Path) -> Result<Option<GlibcVersion>, ElfError> {
    Ok(newest_glibc(
        versions_needed(program)?.iter().map(String::as_str),
    ))
}

fn sorted_once(names: impl Iterator<Item = String>) -> Vec<String> {
    let mut names: Vec<String> = names.collect();
    names.sort();
    names.dedup();
    names
}

#[must_use]
pub fn deb_depends(glibc: Option<&GlibcVersion>) -> Vec<String> {
    sorted_once(LIBRARIES.iter().map(|library| match glibc {
        Some(version) if library.glibc => format!("{} (>= {version})", library.deb),
        _ => library.deb.to_owned(),
    }))
}

#[must_use]
pub fn pacman_depends(glibc: Option<&GlibcVersion>) -> Vec<String> {
    sorted_once(LIBRARIES.iter().map(|library| match glibc {
        Some(version) if library.glibc => format!("{}>={version}", library.pacman),
        _ => library.pacman.to_owned(),
    }))
}

#[must_use]
pub fn rpm_requires(glibc: Option<&GlibcVersion>) -> Vec<String> {
    sorted_once(
        LIBRARIES
            .iter()
            .map(|library| format!("{}{RPM_64_BIT}", library.soname))
            .chain(glibc.map(|version| format!("{GLIBC_SONAME}({GLIBC_VERSION}{version})(64bit)"))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(parts: &[u32]) -> GlibcVersion {
        GlibcVersion(parts.to_vec())
    }

    #[test]
    fn the_newest_glibc_version_a_program_needs_is_compared_part_by_part() {
        assert_eq!(
            newest_glibc([
                "GLIBC_2.3.4",
                "GLIBC_2.34",
                "GLIBC_2.2.5",
                "GLIBC_PRIVATE",
                "GCC_3.0",
                "GLIBC_2.9",
            ]),
            Some(version(&[2, 34]))
        );
    }

    #[test]
    fn a_program_needing_no_glibc_version_needs_none() {
        assert_eq!(newest_glibc(["GCC_3.0", "GLIBC_PRIVATE"]), None);
    }

    #[test]
    fn a_glibc_version_is_written_with_its_dots() {
        assert_eq!(version(&[2, 2, 5]).to_string(), "2.2.5");
    }

    #[test]
    fn the_deb_depends_on_each_library_package_once_and_on_the_glibc_needed() {
        assert_eq!(
            deb_depends(Some(&version(&[2, 34]))),
            [
                "libc6 (>= 2.34)",
                "libegl1",
                "libgcc-s1",
                "libvulkan1",
                "libwayland-client0",
                "libwayland-egl1",
                "libxcb1",
                "libxkbcommon-x11-0",
                "libxkbcommon0",
            ]
        );
    }

    #[test]
    fn the_deb_depends_on_any_glibc_when_none_is_needed() {
        assert_eq!(deb_depends(None)[0], "libc6");
    }

    #[test]
    fn the_pacman_package_depends_on_each_library_package_once_and_on_the_glibc_needed() {
        assert_eq!(
            pacman_depends(Some(&version(&[2, 34]))),
            [
                "glibc>=2.34",
                "libgcc",
                "libglvnd",
                "libxcb",
                "libxkbcommon",
                "libxkbcommon-x11",
                "vulkan-icd-loader",
                "wayland",
            ]
        );
    }

    #[test]
    fn the_pacman_package_depends_on_any_glibc_when_none_is_needed() {
        assert_eq!(pacman_depends(None)[0], "glibc");
    }

    #[test]
    fn the_rpm_requires_each_library_by_its_64_bit_soname_and_the_glibc_version_needed() {
        assert_eq!(
            rpm_requires(Some(&version(&[2, 34]))),
            [
                "libEGL.so.1()(64bit)",
                "libc.so.6()(64bit)",
                "libc.so.6(GLIBC_2.34)(64bit)",
                "libgcc_s.so.1()(64bit)",
                "libm.so.6()(64bit)",
                "libvulkan.so.1()(64bit)",
                "libwayland-client.so.0()(64bit)",
                "libwayland-egl.so.1()(64bit)",
                "libxcb.so.1()(64bit)",
                "libxkbcommon-x11.so.0()(64bit)",
                "libxkbcommon.so.0()(64bit)",
            ]
        );
    }

    #[test]
    fn the_rpm_requires_no_glibc_version_when_none_is_needed() {
        assert!(
            !rpm_requires(None)
                .iter()
                .any(|name| name.contains("GLIBC_"))
        );
    }
}
