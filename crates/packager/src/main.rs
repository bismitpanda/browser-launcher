use std::path::PathBuf;
use std::process::ExitCode;

use browser_launcher_packager::formats::appimage::AppImageTools;
use browser_launcher_packager::{Kind, LauncherFiles, PackagerError, Tools, package};
use clap::Parser;

#[derive(Debug, Parser)]
#[command(name = "browser-launcher-packager", version)]
#[doc = "Builds the launcher's installers with each format's own tool, from a program already built."]
struct Args {
    #[arg(long, value_name = "PATH")]
    #[doc = "The browser-launcher program"]
    program: PathBuf,
    #[arg(long, value_name = "TRIPLE")]
    #[doc = "The Rust target the program was built for"]
    target_triple: String,
    #[arg(long, value_name = "REPOSITORY")]
    #[doc = "The repository's root, for the licence and the icons"]
    root: PathBuf,
    #[arg(long, value_name = "FOLDER")]
    #[doc = "Where to write the installers"]
    out: PathBuf,
    #[arg(long, value_name = "FORMAT", value_delimiter = ',', required = true)]
    #[doc = "The installers to build, separated by commas"]
    formats: Vec<Kind>,
    #[arg(long, value_name = "PATH", requires = "appimage_runtime")]
    #[doc = "The appimagetool program, for the appimage format"]
    appimagetool: Option<PathBuf>,
    #[arg(long, value_name = "PATH", requires = "appimagetool")]
    #[doc = "The runtime each appimage starts with"]
    appimage_runtime: Option<PathBuf>,
}

fn run(args: Args) -> Result<Vec<PathBuf>, PackagerError> {
    let launcher = LauncherFiles {
        program: args.program,
        target_triple: args.target_triple,
        root: args.root,
    };
    let tools = Tools {
        appimage: args
            .appimagetool
            .zip(args.appimage_runtime)
            .map(|(appimagetool, runtime)| AppImageTools {
                appimagetool,
                runtime,
            }),
    };
    package(&launcher, &args.formats, &tools, &args.out)
}

fn main() -> ExitCode {
    match run(Args::parse()) {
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
    use clap::error::ErrorKind;

    use super::*;

    fn with_formats(formats: &str) -> Result<Args, clap::Error> {
        Args::try_parse_from([
            "browser-launcher-packager",
            "--program",
            "kestrel",
            "--target-triple",
            "x86_64-unknown-linux-gnu",
            "--root",
            "repository",
            "--out",
            "packages",
            "--formats",
            formats,
        ])
    }

    #[test]
    fn the_formats_are_read_from_one_comma_separated_list() {
        assert_eq!(
            with_formats("pacman,appimage,deb").unwrap().formats,
            [Kind::Pacman, Kind::AppImage, Kind::Deb]
        );
    }

    #[test]
    fn an_unknown_format_is_refused_by_the_command_line() {
        assert_eq!(
            with_formats("deb,msi").unwrap_err().kind(),
            ErrorKind::InvalidValue
        );
    }
}
