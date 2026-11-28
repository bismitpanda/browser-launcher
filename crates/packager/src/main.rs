use std::path::PathBuf;
use std::process::ExitCode;

use browser_launcher_packager::{Bundle, LauncherFiles, PackagerError, package};
use clap::{Args, Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(name = "browser-launcher-packager", version)]
#[doc = "Builds the launcher's packages from a program already built: most formats with its own code, the rest with that format's own tool."]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    #[doc = "Build one installer: the options every format takes come first, then the format and its own options"]
    Bundle(BundleArgs),
}

#[derive(Debug, Args)]
#[command(subcommand_value_name = "FORMAT", subcommand_help_heading = "Formats")]
struct BundleArgs {
    #[arg(long, value_name = "PATH")]
    #[doc = "The browser-launcher program"]
    program: PathBuf,
    #[arg(long, value_name = "PATH")]
    #[doc = "The blauncher program, the command line installed beside it"]
    cli_program: PathBuf,
    #[arg(long, value_name = "TRIPLE")]
    #[doc = "The Rust target the program was built for"]
    target_triple: String,
    #[arg(long, value_name = "REPOSITORY")]
    #[doc = "The repository's root, for the licence and the icons"]
    root: PathBuf,
    #[arg(long, value_name = "FOLDER")]
    #[doc = "Where to write the installer"]
    out: PathBuf,
    #[command(subcommand)]
    format: Bundle,
}

fn run(command: Command) -> Result<Vec<PathBuf>, PackagerError> {
    match command {
        Command::Bundle(args) => {
            let launcher = LauncherFiles {
                program: args.program,
                cli_program: args.cli_program,
                target_triple: args.target_triple,
                root: args.root,
            };
            package(&launcher, &args.format, &args.out)
        }
    }
}

fn main() -> ExitCode {
    match run(Cli::parse().command) {
        Ok(made) => {
            for path in made {
                println!("{}", path.display());
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use browser_launcher_core::identity::WINDOWS_CLIENT;
    use browser_launcher_packager::{Kind, launcher};
    use clap::CommandFactory;
    use clap::error::ErrorKind;

    use super::*;

    const PACKAGER: &str = "Wren Halloway <wren@kestrel.example>";
    const SUBJECT: &str = "CN=Kestrel Works, O=Kestrel Works, C=PT";

    fn bundle(format: &[&str]) -> Result<Bundle, clap::Error> {
        let parsed = Cli::try_parse_from(
            [
                "browser-launcher-packager",
                "bundle",
                "--program",
                "kestrel",
                "--cli-program",
                "kestrel-cli",
                "--target-triple",
                "x86_64-unknown-linux-gnu",
                "--root",
                "repository",
                "--out",
                "packages",
            ]
            .iter()
            .chain(format),
        )?;
        let Command::Bundle(args) = parsed.command;
        Ok(args.format)
    }

    #[test]
    fn each_format_is_read_as_its_own_kind() {
        let read = [
            vec!["deb", "--packager", PACKAGER],
            vec!["rpm", "--packager", PACKAGER],
            vec!["pacman", "--packager", PACKAGER],
            vec!["appimage", "--appimagetool", "tool", "--runtime", "runtime"],
            vec!["archive"],
            vec!["dmg"],
            vec!["appzip"],
            vec!["pkg"],
            vec!["nsis"],
            vec!["msix", "--publisher", SUBJECT],
        ]
        .map(|format| bundle(&format).unwrap().kind());
        assert_eq!(
            read,
            [
                Kind::Deb,
                Kind::Rpm,
                Kind::Pacman,
                Kind::AppImage,
                Kind::Archive,
                Kind::Dmg,
                Kind::AppZip,
                Kind::Pkg,
                Kind::Nsis,
                Kind::Msix
            ]
        );
    }

    #[test]
    fn an_unknown_format_is_refused_by_the_command_line() {
        assert_eq!(
            bundle(&["msi"]).unwrap_err().kind(),
            ErrorKind::InvalidSubcommand
        );
    }

    #[test]
    fn a_flag_of_another_format_is_refused() {
        assert_eq!(
            bundle(&["deb", "--packager", PACKAGER, "--revision", "2"])
                .unwrap_err()
                .kind(),
            ErrorKind::UnknownArgument
        );
    }

    #[test]
    fn the_appimage_is_refused_without_its_tools() {
        assert_eq!(
            bundle(&["appimage", "--appimagetool", "tool"])
                .unwrap_err()
                .kind(),
            ErrorKind::MissingRequiredArgument
        );
    }

    #[test]
    fn a_linux_package_is_refused_without_its_packager() {
        for format in ["deb", "rpm", "pacman"] {
            assert_eq!(
                bundle(&[format]).unwrap_err().kind(),
                ErrorKind::MissingRequiredArgument,
                "{format}"
            );
        }
    }

    #[test]
    fn a_packager_with_no_address_is_refused_by_the_command_line() {
        assert_eq!(
            bundle(&["deb", "--packager", "Wren Halloway"])
                .unwrap_err()
                .kind(),
            ErrorKind::ValueValidation
        );
    }

    #[test]
    fn the_url_defaults_to_the_repository_and_the_revision_to_one() {
        let Bundle::Rpm(options) = bundle(&["rpm", "--packager", PACKAGER]).unwrap() else {
            panic!("not an rpm");
        };
        assert_eq!(options.url.as_str(), launcher::URL);
        assert_eq!(options.revision.get(), 1);
        assert_eq!(options.packager.to_string(), PACKAGER);
    }

    #[test]
    fn the_url_and_the_revision_are_taken_as_given() {
        let Bundle::Pacman(options) = bundle(&[
            "pacman",
            "--packager",
            PACKAGER,
            "--url",
            "https://kestrel.example",
            "--revision",
            "4",
        ])
        .unwrap() else {
            panic!("not a pacman package");
        };
        assert_eq!(options.url.as_str(), "https://kestrel.example/");
        assert_eq!(options.revision, NonZeroU32::new(4).unwrap());
    }

    #[test]
    fn a_url_that_is_not_one_web_address_is_refused_by_the_command_line() {
        for (format, url) in [
            ("deb", "https://kestrel.example\nEssential: yes"),
            ("rpm", ""),
            ("pacman", "ftp://kestrel.example/launcher"),
            ("deb", "kestrel.example"),
            ("rpm", "https://kestrel.example/a launcher"),
        ] {
            assert_eq!(
                bundle(&[format, "--packager", PACKAGER, "--url", url])
                    .unwrap_err()
                    .kind(),
                ErrorKind::ValueValidation,
                "{url:?}"
            );
        }
        assert_eq!(
            bundle(&["nsis", "--url", "https://kestrel.example\r\n"])
                .unwrap_err()
                .kind(),
            ErrorKind::ValueValidation
        );
    }

    #[test]
    fn a_revision_of_zero_is_refused() {
        assert_eq!(
            bundle(&["rpm", "--packager", PACKAGER, "--revision", "0"])
                .unwrap_err()
                .kind(),
            ErrorKind::ValueValidation
        );
    }

    #[test]
    fn nothing_is_signed_unless_an_identity_or_a_command_is_given() {
        let Bundle::Dmg(dmg) = bundle(&["dmg"]).unwrap() else {
            panic!("not a dmg");
        };
        let Bundle::Nsis(nsis) = bundle(&["nsis"]).unwrap() else {
            panic!("not an nsis installer");
        };
        let Bundle::Pkg(pkg) = bundle(&["pkg"]).unwrap() else {
            panic!("not a macOS installer package");
        };
        let Bundle::Msix(msix) = bundle(&["msix", "--publisher", SUBJECT]).unwrap() else {
            panic!("not an msix package");
        };
        assert_eq!(dmg.sign_identity, None);
        assert_eq!(dmg.minimum_system_version, None);
        assert_eq!(nsis.sign_command, None);
        assert_eq!(pkg.bundle.sign_identity, None);
        assert_eq!(pkg.installer_sign_identity, None);
        assert_eq!(msix.sign_command, None);
    }

    #[test]
    fn the_signing_identity_and_the_minimum_version_are_taken_as_given() {
        let Bundle::AppZip(options) = bundle(&[
            "appzip",
            "--sign-identity",
            "Developer ID Application: Kestrel Works (AB12CD34EF)",
            "--minimum-system-version",
            "12.3",
        ])
        .unwrap() else {
            panic!("not a zipped app");
        };
        assert_eq!(
            options.sign_identity.as_deref(),
            Some("Developer ID Application: Kestrel Works (AB12CD34EF)")
        );
        assert_eq!(
            options
                .minimum_system_version
                .map(|version| version.to_string()),
            Some("12.3".to_owned())
        );
    }

    #[test]
    fn the_msix_is_refused_without_its_publisher() {
        assert_eq!(
            bundle(&["msix"]).unwrap_err().kind(),
            ErrorKind::MissingRequiredArgument
        );
    }

    #[test]
    fn a_publisher_that_is_not_a_certificate_subject_is_refused_by_the_command_line() {
        assert_eq!(
            bundle(&["msix", "--publisher", "Kestrel Works"])
                .unwrap_err()
                .kind(),
            ErrorKind::ValueValidation
        );
    }

    #[test]
    fn the_msix_names_its_publisher_and_package_as_given_and_defaults_the_rest() {
        let Bundle::Msix(options) = bundle(&["msix", "--publisher", SUBJECT]).unwrap() else {
            panic!("not an msix package");
        };
        assert_eq!(
            (
                options.publisher.to_string(),
                options.publisher_display_name,
                options.identity_name.to_string()
            ),
            (
                SUBJECT.to_owned(),
                launcher::PUBLISHER.to_owned(),
                WINDOWS_CLIENT.to_owned()
            )
        );
        let Bundle::Msix(named) = bundle(&[
            "msix",
            "--publisher",
            SUBJECT,
            "--identity-name",
            "KestrelWorks.Launcher",
            "--publisher-display-name",
            "Kestrel Works",
        ])
        .unwrap() else {
            panic!("not an msix package");
        };
        assert_eq!(
            (
                named.identity_name.to_string(),
                named.publisher_display_name
            ),
            (
                "KestrelWorks.Launcher".to_owned(),
                "Kestrel Works".to_owned()
            )
        );
    }

    #[test]
    fn the_installer_signing_identity_of_the_pkg_is_taken_as_given() {
        let Bundle::Pkg(options) = bundle(&[
            "pkg",
            "--installer-sign-identity",
            "Developer ID Installer: Kestrel Works (AB12CD34EF)",
        ])
        .unwrap() else {
            panic!("not a macOS installer package");
        };
        assert_eq!(
            options.installer_sign_identity.as_deref(),
            Some("Developer ID Installer: Kestrel Works (AB12CD34EF)")
        );
    }

    #[test]
    fn the_command_line_is_well_formed() {
        Cli::command().debug_assert();
    }
}
