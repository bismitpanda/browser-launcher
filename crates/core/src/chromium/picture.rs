use std::path::{Component, Path};

use crate::chromium::profile::ChromiumProfile;
use crate::picture::{Drawing, Paint, Picture, PictureFile, read_png};

const AVATARS_FOLDER: &str = "Avatars";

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

#[must_use]
pub fn resolve_picture(user_data_dir: &Path, profile: &ChromiumProfile) -> Picture {
    account_picture(user_data_dir, profile)
        .or_else(|| stock_avatar(user_data_dir, profile))
        .map_or_else(
            || placeholder(profile),
            |file| Picture::File { file, paint: None },
        )
}

#[must_use]
pub fn stock_avatar_file(index: u32) -> Option<&'static str> {
    STOCK_AVATARS
        .get(usize::try_from(index).ok()?)
        .copied()
        .flatten()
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

fn placeholder(profile: &ChromiumProfile) -> Picture {
    let fields = &profile.picture;
    Picture::Drawing {
        drawing: Drawing::ChromiumPlaceholder,
        paint: fields
            .fill
            .zip(fields.stroke)
            .map(|(fill, ink)| Paint { fill, ink }),
    }
}
