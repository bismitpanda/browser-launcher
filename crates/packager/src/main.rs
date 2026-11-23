use std::path::PathBuf;
use std::process::ExitCode;

use browser_launcher_packager::appimage::AppImageTools;
use browser_launcher_packager::{AppFiles, Format, PackagerError, Tools, package};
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
    #[doc = "The installers to build, separated by commas: deb, rpm, pacman, appimage, app, dmg, nsis"]
    formats: Vec<String>,
    #[arg(long, value_name = "PATH", requires = "appimage_runtime")]
    #[doc = "The appimagetool program, for the appimage format"]
    appimagetool: Option<PathBuf>,
    #[arg(long, value_name = "PATH", requires = "appimagetool")]
    #[doc = "The runtime each appimage starts with"]
    appimage_runtime: Option<PathBuf>,
}

fn run(args: Args) -> Result<Vec<PathBuf>, PackagerError> {
    let app = AppFiles {
        program: args.program,
        target_triple: args.target_triple,
        root: args.root,
    };
    let formats = args
        .formats
        .iter()
        .map(|format| Format::parse(format))
        .collect::<Result<Vec<_>, _>>()?;
    let tools = Tools {
        appimage: args
            .appimagetool
            .zip(args.appimage_runtime)
            .map(|(appimagetool, runtime)| AppImageTools {
                appimagetool,
                runtime,
            }),
    };
    package(&app, &formats, &tools, &args.out)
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
