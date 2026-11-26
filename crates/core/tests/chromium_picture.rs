use std::fs;
use std::path::{Path, PathBuf};

use browser_launcher_core::chromium::{
    ChromiumProfile, PictureFields, ProfileKey, parse_local_state, resolve_picture,
    stock_avatar_file,
};
use browser_launcher_core::picture::{ArgbColor, Drawing, Paint, Picture};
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

fn head(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    bytes.extend(width.to_be_bytes());
    bytes.extend(height.to_be_bytes());
    bytes.extend([8, 6, 0, 0, 0, 0, 0, 0, 0]);
    bytes
}

fn cut_in_its_header(bytes: &[u8]) -> Vec<u8> {
    bytes[..20].to_vec()
}

fn account_file() -> PathBuf {
    Path::new(KEY).join(PICTURE_FILE)
}

fn stock_file() -> PathBuf {
    Path::new("Avatars").join(STOCK_FILE)
}

fn chosen(dir: &Path, picture: Picture) -> Option<PathBuf> {
    match picture {
        Picture::File { file, paint: None } => {
            Some(file.path.strip_prefix(dir).unwrap().to_path_buf())
        }
        Picture::File { .. } | Picture::Drawing { .. } | Picture::Initials(_) => None,
    }
}

fn fields(use_account_picture: bool, is_using_default_avatar: bool) -> PictureFields {
    PictureFields {
        account_picture_file: Some(PICTURE_FILE.to_owned()),
        stock_avatar_index: Some(STOCK_INDEX),
        is_using_default_avatar,
        use_account_picture,
        fill: Some(ArgbColor(0xFF1A_1F30)),
        stroke: Some(ArgbColor(0xFFE9_E9E9)),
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
) -> Option<PathBuf> {
    let account = account_png();
    let dir = user_data_dir(present.then_some(&account[..]), Some(&stock_png()));
    let picture = resolve_picture(
        dir.path(),
        &profile(
            KEY,
            "Orchard Ledger",
            fields(use_account_picture, is_using_default_avatar),
        ),
    );
    chosen(dir.path(), picture)
}

fn account_of(bytes: &[u8]) -> Option<PathBuf> {
    let dir = user_data_dir(Some(bytes), Some(&stock_png()));
    let picture = resolve_picture(
        dir.path(),
        &profile(KEY, "Orchard Ledger", fields(true, true)),
    );
    chosen(dir.path(), picture)
}

fn placeholder_for(picture: PictureFields) -> Picture {
    let dir = TempDir::new().unwrap();
    resolve_picture(dir.path(), &profile(KEY, "Orchard Ledger", picture))
}

const ORCHARD_MARK: Picture = Picture::Drawing {
    drawing: Drawing::ChromiumPlaceholder,
    paint: Some(Paint {
        fill: ArgbColor(0xFF1A_1F30),
        ink: ArgbColor(0xFFE9_E9E9),
    }),
};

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
    assert_eq!(selection(true, true, true), Some(account_file()));
}

#[test]
fn account_flag_and_default_flag_with_the_picture_absent_shows_the_stock_avatar() {
    assert_eq!(selection(true, true, false), Some(stock_file()));
}

#[test]
fn account_flag_alone_with_the_picture_present_shows_the_account_picture() {
    assert_eq!(selection(true, false, true), Some(account_file()));
}

#[test]
fn account_flag_alone_with_the_picture_absent_shows_the_stock_avatar() {
    assert_eq!(selection(true, false, false), Some(stock_file()));
}

#[test]
fn default_flag_alone_with_the_picture_present_shows_the_account_picture() {
    assert_eq!(selection(false, true, true), Some(account_file()));
}

#[test]
fn default_flag_alone_with_the_picture_absent_shows_the_stock_avatar() {
    assert_eq!(selection(false, true, false), Some(stock_file()));
}

#[test]
fn neither_flag_with_the_picture_present_shows_the_stock_avatar() {
    assert_eq!(selection(false, false, true), Some(stock_file()));
}

#[test]
fn neither_flag_with_the_picture_absent_shows_the_stock_avatar() {
    assert_eq!(selection(false, false, false), Some(stock_file()));
}

#[test]
fn an_unreadable_account_picture_falls_through_to_the_stock_avatar() {
    let dir = user_data_dir(None, Some(&stock_png()));
    fs::create_dir_all(account_picture_path(&dir)).unwrap();

    assert_eq!(
        chosen(
            dir.path(),
            resolve_picture(
                dir.path(),
                &profile(KEY, "Orchard Ledger", fields(true, true))
            )
        ),
        Some(stock_file())
    );
}

#[test]
fn an_account_picture_that_is_not_an_image_falls_through_to_the_stock_avatar() {
    let dir = user_data_dir(Some(b"Wren Halloway, not a picture"), Some(&stock_png()));

    assert_eq!(
        chosen(
            dir.path(),
            resolve_picture(
                dir.path(),
                &profile(KEY, "Orchard Ledger", fields(true, true))
            )
        ),
        Some(stock_file())
    );
}

#[test]
fn an_account_picture_cut_short_in_its_header_falls_through_to_the_stock_avatar() {
    let dir = user_data_dir(Some(&cut_in_its_header(&account_png())), Some(&stock_png()));

    assert_eq!(
        chosen(
            dir.path(),
            resolve_picture(
                dir.path(),
                &profile(KEY, "Orchard Ledger", fields(true, true))
            )
        ),
        Some(stock_file())
    );
}

#[test]
fn a_square_picture_up_to_the_largest_side_is_taken_from_its_header_alone() {
    assert_eq!(
        [
            account_of(&head(1_023, 1_023)),
            account_of(&head(1_024, 1_024))
        ],
        [Some(account_file()), Some(account_file())]
    );
}

#[test]
fn a_square_picture_past_the_largest_side_falls_through_to_the_stock_avatar() {
    assert_eq!(account_of(&head(1_025, 1_025)), Some(stock_file()));
}

#[test]
fn a_picture_that_is_not_square_falls_through_to_the_stock_avatar() {
    assert_eq!(
        [account_of(&head(96, 128)), account_of(&head(128, 96))],
        [Some(stock_file()), Some(stock_file())]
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
        chosen(
            dir.path(),
            resolve_picture(dir.path(), &profile(KEY, "Orchard Ledger", picture))
        ),
        Some(stock_file())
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
        chosen(
            dir.path(),
            resolve_picture(dir.path(), &profile(KEY, "Orchard Ledger", picture))
        ),
        Some(stock_file())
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
        chosen(
            &dir,
            resolve_picture(
                &dir,
                &profile("../Elsewhere", "Orchard Ledger", fields(true, true))
            )
        ),
        Some(stock_file())
    );
}

#[test]
fn a_failed_account_picture_with_the_placeholder_index_falls_through_to_chromes_mark() {
    let dir = user_data_dir(None, None);
    let picture = PictureFields {
        stock_avatar_index: Some(26),
        ..fields(true, true)
    };

    assert_eq!(
        resolve_picture(dir.path(), &profile(KEY, "Orchard Ledger", picture)),
        ORCHARD_MARK
    );
}

#[test]
fn a_stock_avatar_whose_file_is_absent_falls_through_to_chromes_mark() {
    let dir = user_data_dir(None, None);

    assert_eq!(
        resolve_picture(
            dir.path(),
            &profile(KEY, "Orchard Ledger", fields(false, false))
        ),
        ORCHARD_MARK
    );
}

#[test]
fn an_unreadable_stock_avatar_falls_through_to_chromes_mark() {
    let dir = user_data_dir(None, None);
    fs::create_dir_all(stock_avatar_path(&dir, STOCK_FILE)).unwrap();

    assert_eq!(
        resolve_picture(
            dir.path(),
            &profile(KEY, "Orchard Ledger", fields(false, false))
        ),
        ORCHARD_MARK
    );
}

#[test]
fn a_stock_avatar_that_is_not_an_image_falls_through_to_chromes_mark() {
    let dir = user_data_dir(None, Some(b"panda, not a picture"));

    assert_eq!(
        resolve_picture(
            dir.path(),
            &profile(KEY, "Orchard Ledger", fields(false, false))
        ),
        ORCHARD_MARK
    );
}

#[test]
fn a_stock_avatar_cut_short_in_its_header_falls_through_to_chromes_mark() {
    let dir = user_data_dir(None, Some(&cut_in_its_header(&stock_png())));

    assert_eq!(
        resolve_picture(
            dir.path(),
            &profile(KEY, "Orchard Ledger", fields(false, false))
        ),
        ORCHARD_MARK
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
        chosen(
            dir.path(),
            resolve_picture(dir.path(), &profile(KEY, "Orchard Ledger", picture))
        ),
        Some(Path::new("Avatars").join("avatar_illustration_cheese.png"))
    );
}

#[test]
fn the_placeholder_index_shows_chromes_mark() {
    let dir = user_data_dir(None, None);
    let picture = PictureFields {
        stock_avatar_index: Some(26),
        ..fields(false, false)
    };

    assert_eq!(
        resolve_picture(dir.path(), &profile(KEY, "Orchard Ledger", picture)),
        ORCHARD_MARK
    );
}

#[test]
fn an_index_past_the_table_shows_chromes_mark() {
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
        ORCHARD_MARK
    );
}

#[test]
fn an_avatar_reference_that_is_not_a_theme_address_shows_chromes_mark() {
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
        ORCHARD_MARK
    );
}

#[test]
fn an_index_outside_zero_to_fifty_five_names_no_file() {
    for index in [56, 99, u32::MAX] {
        assert_eq!(stock_avatar_file(index), None, "{index}");
    }
}

#[test]
fn chromes_mark_takes_the_profiles_fill_for_its_disc_and_its_stroke_for_the_person() {
    assert_eq!(placeholder_for(fields(false, false)), ORCHARD_MARK);
}

#[test]
fn chromes_mark_with_no_fill_written_takes_no_colour_from_the_browser() {
    let picture = PictureFields {
        fill: None,
        ..fields(false, false)
    };

    assert_eq!(
        placeholder_for(picture),
        Picture::Drawing {
            drawing: Drawing::ChromiumPlaceholder,
            paint: None,
        }
    );
}

#[test]
fn chromes_mark_with_no_stroke_written_takes_no_colour_from_the_browser() {
    let picture = PictureFields {
        stroke: None,
        ..fields(false, false)
    };

    assert_eq!(
        placeholder_for(picture),
        Picture::Drawing {
            drawing: Drawing::ChromiumPlaceholder,
            paint: None,
        }
    );
}

#[test]
fn resolving_leaves_the_user_data_directory_unchanged() {
    let dir = user_data_dir(Some(&cut_in_its_header(&account_png())), Some(&stock_png()));
    let before = files_under(dir.path());

    let picture = resolve_picture(
        dir.path(),
        &profile(KEY, "Orchard Ledger", fields(true, true)),
    );

    assert_eq!(chosen(dir.path(), picture), Some(stock_file()));
    assert_eq!(files_under(dir.path()), before);
}
