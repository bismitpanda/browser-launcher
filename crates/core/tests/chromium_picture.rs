use std::fs;
use std::path::{Path, PathBuf};

use browser_launcher_core::chromium::{
    ArgbColor, ChromiumProfile, Mark, PictureFields, ProfileKey, ProfilePicture, parse_local_state,
    resolve_picture, stock_avatar_file,
};
use tempfile::TempDir;

const KEY: &str = "Profile 7";
const PICTURE_FILE: &str = "Wren Picture.png";
const STOCK_INDEX: u32 = 33;
const STOCK_FILE: &str = "avatar_origami_panda.png";

fn png(width: u32, height: u32, seed: u32) -> Vec<u8> {
    let mut state = seed;
    let pixels: Vec<u8> = (0..width * height * 4)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            state.to_be_bytes()[0]
        })
        .collect();
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&pixels).unwrap();
    writer.finish().unwrap();
    bytes
}

fn account_png() -> Vec<u8> {
    png(24, 24, 7)
}

fn stock_png() -> Vec<u8> {
    png(20, 20, 33)
}

fn cut_short(bytes: &[u8]) -> Vec<u8> {
    bytes[..bytes.len() / 2].to_vec()
}

fn fields(use_account_picture: bool, is_using_default_avatar: bool) -> PictureFields {
    PictureFields {
        account_picture_file: Some(PICTURE_FILE.to_owned()),
        stock_avatar_index: Some(STOCK_INDEX),
        is_using_default_avatar,
        use_account_picture,
        fill: Some(ArgbColor(0xFF1A_1F30)),
        stroke: Some(ArgbColor(0xFFE9_E9E9)),
        highlight: Some(ArgbColor(0x5511_2233)),
    }
}

fn profile(key: &str, name: &str, picture: PictureFields) -> ChromiumProfile {
    ChromiumProfile {
        key: ProfileKey::new(key),
        name: name.to_owned(),
        account: Some("wren.halloway@quillmere.example".to_owned()),
        account_name: Some("Wren Halloway".to_owned()),
        picture,
        last_active: None,
        browser_order: 3,
        is_managed: true,
    }
}

fn write(path: &Path, bytes: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

fn account_picture_path(dir: &TempDir) -> PathBuf {
    dir.path().join(KEY).join(PICTURE_FILE)
}

fn stock_avatar_path(dir: &TempDir, file: &str) -> PathBuf {
    dir.path().join("Avatars").join(file)
}

fn user_data_dir(account_picture: Option<&[u8]>, stock_avatar: Option<&[u8]>) -> TempDir {
    let dir = TempDir::new().unwrap();
    if let Some(bytes) = account_picture {
        write(&account_picture_path(&dir), bytes);
    }
    if let Some(bytes) = stock_avatar {
        write(&stock_avatar_path(&dir, STOCK_FILE), bytes);
    }
    dir
}

fn selection(
    use_account_picture: bool,
    is_using_default_avatar: bool,
    present: bool,
) -> ProfilePicture {
    let account = account_png();
    let dir = user_data_dir(present.then_some(&account[..]), Some(&stock_png()));
    resolve_picture(
        dir.path(),
        &profile(
            KEY,
            "Orchard Ledger",
            fields(use_account_picture, is_using_default_avatar),
        ),
    )
}

fn mark_for(key: &str, name: &str, picture: PictureFields) -> Mark {
    let dir = TempDir::new().unwrap();
    match resolve_picture(dir.path(), &profile(key, name, picture)) {
        ProfilePicture::Mark(mark) => mark,
        ProfilePicture::Png(_) => panic!("{key} resolved to a picture"),
    }
}

fn initial_of(name: &str) -> String {
    let mut picture = fields(false, false);
    picture.stock_avatar_index = Some(26);
    mark_for(KEY, name, picture).initial
}

fn uncoloured() -> PictureFields {
    PictureFields {
        fill: None,
        stroke: None,
        highlight: None,
        ..fields(false, false)
    }
}

fn orchard_mark() -> ProfilePicture {
    ProfilePicture::Mark(Mark {
        initial: "O".to_owned(),
        fill: ArgbColor(0xFF1A_1F30),
        letter: ArgbColor(0xFFE9_E9E9),
    })
}

fn files_under(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.push((path.clone(), Vec::new()));
            found.extend(files_under(&path));
        } else {
            found.push((path.clone(), fs::read(&path).unwrap()));
        }
    }
    found.sort();
    found
}

#[test]
fn account_flag_and_default_flag_with_the_picture_present_shows_the_account_picture() {
    assert_eq!(
        selection(true, true, true),
        ProfilePicture::Png(account_png())
    );
}

#[test]
fn account_flag_and_default_flag_with_the_picture_absent_shows_the_stock_avatar() {
    assert_eq!(
        selection(true, true, false),
        ProfilePicture::Png(stock_png())
    );
}

#[test]
fn account_flag_alone_with_the_picture_present_shows_the_account_picture() {
    assert_eq!(
        selection(true, false, true),
        ProfilePicture::Png(account_png())
    );
}

#[test]
fn account_flag_alone_with_the_picture_absent_shows_the_stock_avatar() {
    assert_eq!(
        selection(true, false, false),
        ProfilePicture::Png(stock_png())
    );
}

#[test]
fn default_flag_alone_with_the_picture_present_shows_the_account_picture() {
    assert_eq!(
        selection(false, true, true),
        ProfilePicture::Png(account_png())
    );
}

#[test]
fn default_flag_alone_with_the_picture_absent_shows_the_stock_avatar() {
    assert_eq!(
        selection(false, true, false),
        ProfilePicture::Png(stock_png())
    );
}

#[test]
fn neither_flag_with_the_picture_present_shows_the_stock_avatar() {
    assert_eq!(
        selection(false, false, true),
        ProfilePicture::Png(stock_png())
    );
}

#[test]
fn neither_flag_with_the_picture_absent_shows_the_stock_avatar() {
    assert_eq!(
        selection(false, false, false),
        ProfilePicture::Png(stock_png())
    );
}

#[test]
fn an_unreadable_account_picture_falls_through_to_the_stock_avatar() {
    let dir = user_data_dir(None, Some(&stock_png()));
    fs::create_dir_all(account_picture_path(&dir)).unwrap();

    assert_eq!(
        resolve_picture(
            dir.path(),
            &profile(KEY, "Orchard Ledger", fields(true, true))
        ),
        ProfilePicture::Png(stock_png())
    );
}

#[test]
fn an_account_picture_that_is_not_an_image_falls_through_to_the_stock_avatar() {
    let dir = user_data_dir(Some(b"Wren Halloway, not a picture"), Some(&stock_png()));

    assert_eq!(
        resolve_picture(
            dir.path(),
            &profile(KEY, "Orchard Ledger", fields(true, true))
        ),
        ProfilePicture::Png(stock_png())
    );
}

#[test]
fn an_account_picture_cut_short_falls_through_to_the_stock_avatar() {
    let dir = user_data_dir(Some(&cut_short(&account_png())), Some(&stock_png()));

    assert_eq!(
        resolve_picture(
            dir.path(),
            &profile(KEY, "Orchard Ledger", fields(true, true))
        ),
        ProfilePicture::Png(stock_png())
    );
}

#[test]
fn an_account_picture_with_no_file_name_falls_through_to_the_stock_avatar() {
    let dir = user_data_dir(Some(&account_png()), Some(&stock_png()));
    let picture = PictureFields {
        account_picture_file: None,
        ..fields(true, true)
    };

    assert_eq!(
        resolve_picture(dir.path(), &profile(KEY, "Orchard Ledger", picture)),
        ProfilePicture::Png(stock_png())
    );
}

#[test]
fn an_account_picture_named_by_an_absolute_path_is_not_read() {
    let dir = user_data_dir(None, Some(&stock_png()));
    let elsewhere = dir.path().join("Elsewhere").join(PICTURE_FILE);
    write(&elsewhere, &account_png());
    let picture = PictureFields {
        account_picture_file: Some(elsewhere.to_str().unwrap().to_owned()),
        ..fields(true, true)
    };

    assert_eq!(
        resolve_picture(dir.path(), &profile(KEY, "Orchard Ledger", picture)),
        ProfilePicture::Png(stock_png())
    );
}

#[test]
fn an_account_picture_under_a_key_leaving_the_user_data_directory_is_not_read() {
    let parent = TempDir::new().unwrap();
    let dir = parent.path().join("Browser Data");
    write(&dir.join("Avatars").join(STOCK_FILE), &stock_png());
    write(
        &parent.path().join("Elsewhere").join(PICTURE_FILE),
        &account_png(),
    );

    assert_eq!(
        resolve_picture(
            &dir,
            &profile("../Elsewhere", "Orchard Ledger", fields(true, true))
        ),
        ProfilePicture::Png(stock_png())
    );
}

#[test]
fn a_failed_account_picture_with_the_placeholder_index_falls_through_to_the_mark() {
    let dir = user_data_dir(None, None);
    let picture = PictureFields {
        stock_avatar_index: Some(26),
        ..fields(true, true)
    };

    assert_eq!(
        resolve_picture(dir.path(), &profile(KEY, "Orchard Ledger", picture)),
        orchard_mark()
    );
}

#[test]
fn a_stock_avatar_whose_file_is_absent_falls_through_to_the_mark() {
    let dir = user_data_dir(None, None);

    assert_eq!(
        resolve_picture(
            dir.path(),
            &profile(KEY, "Orchard Ledger", fields(false, false))
        ),
        orchard_mark()
    );
}

#[test]
fn an_unreadable_stock_avatar_falls_through_to_the_mark() {
    let dir = user_data_dir(None, None);
    fs::create_dir_all(stock_avatar_path(&dir, STOCK_FILE)).unwrap();

    assert_eq!(
        resolve_picture(
            dir.path(),
            &profile(KEY, "Orchard Ledger", fields(false, false))
        ),
        orchard_mark()
    );
}

#[test]
fn a_stock_avatar_that_is_not_an_image_falls_through_to_the_mark() {
    let dir = user_data_dir(None, Some(b"panda, not a picture"));

    assert_eq!(
        resolve_picture(
            dir.path(),
            &profile(KEY, "Orchard Ledger", fields(false, false))
        ),
        orchard_mark()
    );
}

#[test]
fn a_stock_avatar_cut_short_falls_through_to_the_mark() {
    let dir = user_data_dir(None, Some(&cut_short(&stock_png())));

    assert_eq!(
        resolve_picture(
            dir.path(),
            &profile(KEY, "Orchard Ledger", fields(false, false))
        ),
        orchard_mark()
    );
}

#[test]
fn the_stock_avatar_is_read_from_the_file_its_index_names() {
    let dir = user_data_dir(None, None);
    write(
        &stock_avatar_path(&dir, "avatar_illustration_cheese.png"),
        &stock_png(),
    );
    let picture = PictureFields {
        stock_avatar_index: Some(41),
        ..fields(false, false)
    };

    assert_eq!(
        resolve_picture(dir.path(), &profile(KEY, "Orchard Ledger", picture)),
        ProfilePicture::Png(stock_png())
    );
}

#[test]
fn the_placeholder_index_shows_the_mark() {
    let dir = user_data_dir(None, None);
    let picture = PictureFields {
        stock_avatar_index: Some(26),
        ..fields(false, false)
    };

    assert_eq!(
        resolve_picture(dir.path(), &profile(KEY, "Orchard Ledger", picture)),
        orchard_mark()
    );
}

#[test]
fn an_index_past_the_table_shows_the_mark() {
    let dir = user_data_dir(None, None);
    for file in [
        "avatar_generic.png",
        "avatar_illustration_ramen.png",
        "avatar_abstract_sandwich.png",
    ] {
        write(&stock_avatar_path(&dir, file), &stock_png());
    }
    let picture = PictureFields {
        stock_avatar_index: Some(99),
        ..fields(false, false)
    };

    assert_eq!(
        resolve_picture(dir.path(), &profile(KEY, "Orchard Ledger", picture)),
        orchard_mark()
    );
}

#[test]
fn an_avatar_reference_that_is_not_a_theme_address_shows_the_mark() {
    let dir = user_data_dir(None, None);
    write(
        &stock_avatar_path(&dir, "avatar_generic_purple.png"),
        &stock_png(),
    );
    let state = parse_local_state(
        br#"{ "profile": { "info_cache": { "Profile 7": {
            "name": "Orchard Ledger",
            "avatar_icon": "chrome://theme/IDR_LOGIN_DEFAULT_USER_5",
            "is_using_default_avatar": false,
            "default_avatar_fill_color": -15065296,
            "default_avatar_stroke_color": -1447447
        } } } }"#,
    )
    .unwrap();

    assert_eq!(
        resolve_picture(dir.path(), &state.profiles[0]),
        orchard_mark()
    );
}

#[test]
fn every_stock_index_names_the_file_chromium_names() {
    assert_eq!(
        (0..=55)
            .map(|index| (index, stock_avatar_file(index)))
            .collect::<Vec<_>>(),
        vec![
            (0, Some("avatar_generic.png")),
            (1, Some("avatar_generic_aqua.png")),
            (2, Some("avatar_generic_blue.png")),
            (3, Some("avatar_generic_green.png")),
            (4, Some("avatar_generic_orange.png")),
            (5, Some("avatar_generic_purple.png")),
            (6, Some("avatar_generic_red.png")),
            (7, Some("avatar_generic_yellow.png")),
            (8, Some("avatar_secret_agent.png")),
            (9, Some("avatar_superhero.png")),
            (10, Some("avatar_volley_ball.png")),
            (11, Some("avatar_businessman.png")),
            (12, Some("avatar_ninja.png")),
            (13, Some("avatar_alien.png")),
            (14, Some("avatar_awesome.png")),
            (15, Some("avatar_flower.png")),
            (16, Some("avatar_pizza.png")),
            (17, Some("avatar_soccer.png")),
            (18, Some("avatar_burger.png")),
            (19, Some("avatar_cat.png")),
            (20, Some("avatar_cupcake.png")),
            (21, Some("avatar_dog.png")),
            (22, Some("avatar_horse.png")),
            (23, Some("avatar_margarita.png")),
            (24, Some("avatar_note.png")),
            (25, Some("avatar_sun_cloud.png")),
            (26, None),
            (27, Some("avatar_origami_cat.png")),
            (28, Some("avatar_origami_corgi.png")),
            (29, Some("avatar_origami_dragon.png")),
            (30, Some("avatar_origami_elephant.png")),
            (31, Some("avatar_origami_fox.png")),
            (32, Some("avatar_origami_monkey.png")),
            (33, Some("avatar_origami_panda.png")),
            (34, Some("avatar_origami_penguin.png")),
            (35, Some("avatar_origami_pinkbutterfly.png")),
            (36, Some("avatar_origami_rabbit.png")),
            (37, Some("avatar_origami_unicorn.png")),
            (38, Some("avatar_illustration_basketball.png")),
            (39, Some("avatar_illustration_bike.png")),
            (40, Some("avatar_illustration_bird.png")),
            (41, Some("avatar_illustration_cheese.png")),
            (42, Some("avatar_illustration_football.png")),
            (43, Some("avatar_illustration_ramen.png")),
            (44, Some("avatar_illustration_sunglasses.png")),
            (45, Some("avatar_illustration_sushi.png")),
            (46, Some("avatar_illustration_tamagotchi.png")),
            (47, Some("avatar_illustration_vinyl.png")),
            (48, Some("avatar_abstract_avocado.png")),
            (49, Some("avatar_abstract_cappuccino.png")),
            (50, Some("avatar_abstract_icecream.png")),
            (51, Some("avatar_abstract_icewater.png")),
            (52, Some("avatar_abstract_melon.png")),
            (53, Some("avatar_abstract_onigiri.png")),
            (54, Some("avatar_abstract_pizza.png")),
            (55, Some("avatar_abstract_sandwich.png")),
        ]
    );
}

#[test]
fn an_index_outside_zero_to_fifty_five_names_no_file() {
    for index in [56, 99, u32::MAX] {
        assert_eq!(stock_avatar_file(index), None, "{index}");
    }
}

#[test]
fn the_initial_of_a_name_starting_with_a_combining_sequence_keeps_the_whole_sequence() {
    assert_eq!(initial_of("e\u{301}\u{328}tienne"), "e\u{301}\u{328}");
}

#[test]
fn the_initial_of_a_name_whose_first_letter_takes_a_spacing_vowel_sign_keeps_the_sign() {
    assert_eq!(initial_of("\u{915}\u{93F}\u{930}\u{923}"), "\u{915}\u{93F}");
}

#[test]
fn the_initial_of_a_lowercase_name_stays_lowercase() {
    assert_eq!(initial_of("wren"), "w");
}

#[test]
fn the_initial_of_a_name_starting_with_a_digit_is_the_digit() {
    assert_eq!(initial_of("7 Harbour"), "7");
}

#[test]
fn the_initial_of_a_name_starting_with_an_emoji_sequence_is_the_whole_emoji() {
    assert_eq!(
        initial_of("\u{1F469}\u{1F3FD}\u{200D}\u{1F680} Orbit"),
        "\u{1F469}\u{1F3FD}\u{200D}\u{1F680}"
    );
}

#[test]
fn an_empty_name_has_an_empty_initial() {
    assert_eq!(initial_of(""), "");
}

#[test]
fn the_mark_is_filled_with_the_fill_colour_when_one_is_written() {
    assert_eq!(
        mark_for(KEY, "Orchard Ledger", fields(false, false)).fill,
        ArgbColor(0xFF1A_1F30)
    );
}

#[test]
fn the_mark_is_filled_with_the_highlight_when_the_fill_is_absent() {
    let picture = PictureFields {
        fill: None,
        ..fields(false, false)
    };

    assert_eq!(
        mark_for(KEY, "Orchard Ledger", picture).fill,
        ArgbColor(0x5511_2233)
    );
}

#[test]
fn the_letter_takes_the_stroke_colour_when_one_is_written() {
    assert_eq!(
        mark_for(KEY, "Orchard Ledger", fields(false, false)).letter,
        ArgbColor(0xFFE9_E9E9)
    );
}

#[test]
fn the_letter_is_white_when_the_stroke_is_absent() {
    assert_eq!(
        mark_for(KEY, "Orchard Ledger", uncoloured()).letter,
        ArgbColor(0xFFFF_FFFF)
    );
}

#[test]
fn the_fallback_fill_for_one_key_is_the_same_on_every_resolution() {
    assert_eq!(
        [
            mark_for("Profile 7", "Orchard Ledger", uncoloured()).fill,
            mark_for("Profile 7", "Tidewater", uncoloured()).fill,
        ],
        [ArgbColor(0xFFD9_3025), ArgbColor(0xFFD9_3025)]
    );
}

#[test]
fn the_fallback_fill_differs_between_two_keys() {
    assert_eq!(
        [
            mark_for("Profile 7", "Orchard Ledger", uncoloured()).fill,
            mark_for("Default", "Orchard Ledger", uncoloured()).fill,
        ],
        [ArgbColor(0xFFD9_3025), ArgbColor(0xFF93_34E6)]
    );
}

#[test]
fn the_fallback_fills_cover_the_five_mark_colours() {
    assert_eq!(
        [
            "Profile 3",
            "Profile 2",
            "Profile 6",
            "Profile 1",
            "Profile 5"
        ]
        .map(|key| mark_for(key, "Orchard Ledger", uncoloured()).fill),
        [
            ArgbColor(0xFF1A_73E8),
            ArgbColor(0xFFD9_3025),
            ArgbColor(0xFF1E_8E3E),
            ArgbColor(0xFFF9_AB00),
            ArgbColor(0xFF93_34E6),
        ]
    );
}

#[test]
fn resolving_leaves_the_user_data_directory_unchanged() {
    let dir = user_data_dir(Some(&cut_short(&account_png())), Some(&stock_png()));
    let before = files_under(dir.path());

    let picture = resolve_picture(
        dir.path(),
        &profile(KEY, "Orchard Ledger", fields(true, true)),
    );

    assert_eq!(picture, ProfilePicture::Png(stock_png()));
    assert_eq!(files_under(dir.path()), before);
}
