use std::fs::{self, File, Metadata};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::icon::{PNG_HEAD, png_size, read_limited};

const LARGEST_SIDE: u32 = 1_024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ArgbColor(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Paint {
    pub fill: ArgbColor,
    pub ink: ArgbColor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Drawing {
    ChromiumPlaceholder,
    Firefox(&'static str),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Picture {
    File {
        file: PictureFile,
        paint: Option<Paint>,
    },
    Drawing {
        drawing: Drawing,
        paint: Option<Paint>,
    },
    Initials(Option<Paint>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureFile {
    pub path: PathBuf,
    pub modified: Option<SystemTime>,
}

#[must_use]
pub fn read_picture(file: &PictureFile) -> Option<Vec<u8>> {
    read_limited(&file.path).filter(|bytes| drawable(bytes))
}

pub(crate) fn read_png(path: &Path) -> Option<PictureFile> {
    let metadata = fs::metadata(path).ok().filter(Metadata::is_file)?;
    let mut head = [0; PNG_HEAD];
    File::open(path).ok()?.read_exact(&mut head).ok()?;
    drawable(&head).then(|| PictureFile {
        path: path.to_path_buf(),
        modified: metadata.modified().ok(),
    })
}

fn drawable(png: &[u8]) -> bool {
    png_size(png)
        .is_some_and(|(width, height)| width == height && (1..=LARGEST_SIDE).contains(&width))
}
