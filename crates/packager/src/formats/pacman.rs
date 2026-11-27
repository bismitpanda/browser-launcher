use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::process::Command;

use browser_launcher_core::identity::PROGRAM;

use crate::formats::{Format, Kind, PackagerError};
use crate::launcher::{LauncherFiles, Packager, ProjectUrl, SUMMARY, URL, VERSION, licences};
use crate::linux::deps::{glibc_needed, pacman_depends};
use crate::linux::layout::stage_linux;
use crate::target::{Os, Target};
use crate::tools::{fresh_dir, io_error, remove_dir, run, write};

pub const FORMAT: Format = Format {
    kind: Kind::Pacman,
    os: Os::Linux,
};

#[derive(Debug, Clone, clap::Args)]
pub struct Options {
    #[arg(long, value_name = "PACKAGER")]
    #[doc = "Who builds the package, as a name and an email address: \"Name <name@example.org>\""]
    pub packager: Packager,
    #[arg(long, value_name = "URL", default_value = URL)]
    #[doc = "The project's web address, starting with http:// or https://"]
    pub url: ProjectUrl,
    #[arg(long, value_name = "NUMBER", default_value_t = NonZeroU32::MIN)]
    #[doc = "The package's revision, raised for each new package of the same version"]
    pub revision: NonZeroU32,
}

const EXTENSION: &str = ".pkg.tar.zst";

fn shell_quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

#[must_use]
pub fn pkgbuild(depends: &[String], arch: &str, root: &Path, options: &Options) -> String {
    let depends = depends
        .iter()
        .map(|name| shell_quoted(name))
        .collect::<Vec<_>>()
        .join(" ");
    [
        format!("pkgname={PROGRAM}"),
        format!("pkgver={VERSION}"),
        format!("pkgrel={}", options.revision),
        format!("pkgdesc={}", shell_quoted(SUMMARY)),
        format!("url={}", shell_quoted(options.url.as_str())),
        format!("arch=({})", shell_quoted(arch)),
        format!(
            "license=({})",
            licences()
                .into_iter()
                .map(shell_quoted)
                .collect::<Vec<_>>()
                .join(" ")
        ),
        format!("depends=({depends})"),
        "options=('!strip' '!debug' '!lto' '!emptydirs')".to_owned(),
        "package() {".to_owned(),
        format!(
            "  cp -a {}/. \"$pkgdir/\"",
            shell_quoted(&root.to_string_lossy())
        ),
        "}".to_owned(),
        String::new(),
    ]
    .join("\n")
}

pub fn build(
    launcher: &LauncherFiles,
    target: &Target,
    options: &Options,
    out: &Path,
) -> Result<Vec<PathBuf>, PackagerError> {
    let work = fresh_dir(&out.join(".pacman"))?;
    let root = work.join("root");
    stage_linux(launcher, &root)?;
    let build = work.join("build");
    write(
        &build.join("PKGBUILD"),
        pkgbuild(
            &pacman_depends(glibc_needed(&launcher.program)?.as_ref()),
            target.arch.name(),
            &root,
            options,
        ),
    )?;
    let name = format!(
        "{PROGRAM}-{VERSION}-{}-{}{EXTENSION}",
        options.revision, target.arch
    );
    let made = out.join(&name);
    if made.exists() {
        std::fs::remove_file(&made).map_err(io_error(&made))?;
    }
    run(Command::new("makepkg")
        .args(["--nodeps", "--noconfirm", "--noprogressbar"])
        .current_dir(&build)
        .env("PKGDEST", out)
        .env("BUILDDIR", work.join("makepkg"))
        .env("SRCDEST", work.join("sources"))
        .env("PKGEXT", EXTENSION)
        .env("PACKAGER", options.packager.to_string())
        .env("CARCH", target.arch.name()))?;
    remove_dir(&work)?;
    Ok(vec![made])
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    proptest! {
        #[test]
        fn a_quoted_word_reads_back_through_the_shell_rules(text in ".{0,30}") {
            let quoted = shell_quoted(&text);
            let inner = &quoted[1..quoted.len() - 1];
            prop_assert_eq!(inner.replace(r"'\''", "'"), text);
        }
    }

    #[test]
    fn the_pkgbuild_names_its_url_and_revision_and_copies_the_staged_tree_into_the_package() {
        let text = pkgbuild(
            &["glibc".to_owned(), "wayland".to_owned()],
            "x86_64",
            Path::new("/work/root"),
            &Options {
                packager: "Wren Halloway <wren@kestrel.example>".parse().unwrap(),
                url: "https://kestrel.example/launcher".parse().unwrap(),
                revision: NonZeroU32::new(7).unwrap(),
            },
        );
        assert_eq!(
            text,
            format!(
                "pkgname=browser-launcher\n\
                 pkgver={}\n\
                 pkgrel=7\n\
                 pkgdesc='Choose the browser profile a link opens in'\n\
                 url='https://kestrel.example/launcher'\n\
                 arch=('x86_64')\n\
                 license=('GPL-3.0-or-later' 'OFL-1.1' 'BSD-3-Clause' 'MPL-2.0')\n\
                 depends=('glibc' 'wayland')\n\
                 options=('!strip' '!debug' '!lto' '!emptydirs')\n\
                 package() {{\n  \
                 cp -a '/work/root'/. \"$pkgdir/\"\n\
                 }}\n",
                env!("CARGO_PKG_VERSION")
            )
        );
    }
}
