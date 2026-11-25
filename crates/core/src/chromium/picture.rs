use std::fs::{self, File, Metadata};
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

use unicode_segmentation::UnicodeSegmentation;

use crate::chromium::profile::{ArgbColor, ChromiumProfile};
use crate::icon::{PNG_HEAD, png_size, read_limited};

const AVATARS_FOLDER: &str = "Avatars";
const LARGEST_SIDE: u32 = 1_024;
const WHITE: ArgbColor = ArgbColor(0xFFFF_FFFF);
const FALLBACK_FILLS: [ArgbColor; 5] = [
    ArgbColor(0xFF1A_73E8),
    ArgbColor(0xFFD9_3025),
    ArgbColor(0xFF1E_8E3E),
    ArgbColor(0xFFF9_AB00),
    ArgbColor(0xFF93_34E6),
];
const FNV_OFFSET_BASIS: u32 = 0x811C_9DC5;
const FNV_PRIME: u32 = 0x0100_0193;

const STOCK_AVATARS: [Option<&str>; 56] = [
    Some("avatar_generic.png"),
    Some("avatar_generic_aqua.png"),
    Some("avatar_generic_blue.png"),
    Some("avatar_generic_green.png"),
    Some("avatar_generic_orange.png"),
    Some("avatar_generic_purple.png"),
    Some("avatar_generic_red.png"),
    Some("avatar_generic_yellow.png"),
    Some("avatar_secret_agent.png"),
    Some("avatar_superhero.png"),
    Some("avatar_volley_ball.png"),
    Some("avatar_businessman.png"),
    Some("avatar_ninja.png"),
    Some("avatar_alien.png"),
    Some("avatar_awesome.png"),
    Some("avatar_flower.png"),
    Some("avatar_pizza.png"),
    Some("avatar_soccer.png"),
    Some("avatar_burger.png"),
    Some("avatar_cat.png"),
    Some("avatar_cupcake.png"),
    Some("avatar_dog.png"),
    Some("avatar_horse.png"),
    Some("avatar_margarita.png"),
    Some("avatar_note.png"),
    Some("avatar_sun_cloud.png"),
    None,
    Some("avatar_origami_cat.png"),
    Some("avatar_origami_corgi.png"),
    Some("avatar_origami_dragon.png"),
    Some("avatar_origami_elephant.png"),
    Some("avatar_origami_fox.png"),
    Some("avatar_origami_monkey.png"),
    Some("avatar_origami_panda.png"),
    Some("avatar_origami_penguin.png"),
    Some("avatar_origami_pinkbutterfly.png"),
    Some("avatar_origami_rabbit.png"),
    Some("avatar_origami_unicorn.png"),
    Some("avatar_illustration_basketball.png"),
    Some("avatar_illustration_bike.png"),
    Some("avatar_illustration_bird.png"),
    Some("avatar_illustration_cheese.png"),
    Some("avatar_illustration_football.png"),
    Some("avatar_illustration_ramen.png"),
    Some("avatar_illustration_sunglasses.png"),
    Some("avatar_illustration_sushi.png"),
    Some("avatar_illustration_tamagotchi.png"),
    Some("avatar_illustration_vinyl.png"),
    Some("avatar_abstract_avocado.png"),
    Some("avatar_abstract_cappuccino.png"),
    Some("avatar_abstract_icecream.png"),
    Some("avatar_abstract_icewater.png"),
    Some("avatar_abstract_melon.png"),
    Some("avatar_abstract_onigiri.png"),
    Some("avatar_abstract_pizza.png"),
    Some("avatar_abstract_sandwich.png"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfilePicture {
    Png(PictureFile),
    Mark(Mark),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureFile {
    pub path: PathBuf,
    pub modified: Option<SystemTime>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    pub initial: String,
    pub fill: ArgbColor,
    pub letter: ArgbColor,
}

#[must_use]
pub fn resolve_picture(user_data_dir: &Path, profile: &ChromiumProfile) -> ProfilePicture {
    account_picture(user_data_dir, profile)
        .or_else(|| stock_avatar(user_data_dir, profile))
        .map_or_else(|| ProfilePicture::Mark(mark(profile)), ProfilePicture::Png)
}

#[must_use]
pub fn stock_avatar_file(index: u32) -> Option<&'static str> {
    STOCK_AVATARS
        .get(usize::try_from(index).ok()?)
        .copied()
        .flatten()
}

#[must_use]
pub fn read_picture(file: &PictureFile) -> Option<Vec<u8>> {
    read_limited(&file.path).filter(|bytes| drawable(bytes))
}

fn account_picture(user_data_dir: &Path, profile: &ChromiumProfile) -> Option<PictureFile> {
    let fields = &profile.picture;
    if !(fields.use_account_picture || fields.is_using_default_avatar) {
        return None;
    }
    let relative = Path::new(profile.key.as_str()).join(fields.account_picture_file.as_deref()?);
    if !relative
        .components()
        .all(|component| matches!(component, Component::Normal(_)))
    {
        return None;
    }
    read_png(&user_data_dir.join(relative))
}

fn stock_avatar(user_data_dir: &Path, profile: &ChromiumProfile) -> Option<PictureFile> {
    let file = stock_avatar_file(profile.picture.stock_avatar_index?)?;
    read_png(&user_data_dir.join(AVATARS_FOLDER).join(file))
}

fn read_png(path: &Path) -> Option<PictureFile> {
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

#[must_use]
pub fn initial(name: &str) -> String {
    name.graphemes(true).next().unwrap_or_default().to_owned()
}

fn mark(profile: &ChromiumProfile) -> Mark {
    let fields = &profile.picture;
    Mark {
        initial: initial(&profile.name),
        fill: fields
            .fill
            .or(fields.highlight)
            .unwrap_or_else(|| fallback_fill(profile.key.as_str())),
        letter: fields.stroke.unwrap_or(WHITE),
    }
}

fn fallback_fill(key: &str) -> ArgbColor {
    let hash = key.bytes().fold(FNV_OFFSET_BASIS, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(FNV_PRIME)
    });
    FALLBACK_FILLS[hash as usize % FALLBACK_FILLS.len()]
}
