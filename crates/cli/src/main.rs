mod arguments;
mod run;
mod show;

use std::error::Error;
use std::io::Write;
use std::process::ExitCode;
use std::time::SystemTime;
use std::{io, iter};

use browser_launcher_platform::{directories, installed_browsers, privacy, starter};
use clap::Parser;

use crate::arguments::Arguments;
use crate::run::{System, run};

fn main() -> ExitCode {
    let arguments = Arguments::parse();
    let system = System {
        directories: directories(),
        installed: installed_browsers(),
        starter: starter(),
        privacy: privacy(),
    };
    match run(&arguments, system, SystemTime::now()) {
        Ok(done) => {
            io::stdout().lock().write_all(done.out.as_bytes()).ok();
            for note in done.notes {
                eprintln!("{note}");
            }
            ExitCode::SUCCESS
        }
        Err(refusal) => {
            let first: &(dyn Error + 'static) = &refusal;
            for line in iter::successors(Some(first), |error| (*error).source()) {
                eprintln!("{line}");
            }
            ExitCode::FAILURE
        }
    }
}
