use std::fs;
use std::path::{Path, PathBuf};

use browser_launcher_core::icon::{Icon, read_image};

const THEME: [&str; 2] = ["icons", "hicolor"];
const APPS: &str = "apps";
const SCALABLE: &str = "scalable";
const PIXMAPS: &str = "pixmaps";
const PIXMAP_EXTENSIONS: [&str; 2] = ["png", "svg"];
const PREFERRED_SIZE: u32 = 64;

pub fn desktop_icon(icon: &str, share_dirs: &[PathBuf]) -> Option<Icon> {
    let path = Path::new(icon);
    if path.is_absolute() {
        return read_image(path);
    }
    if icon.contains('/') {
        return None;
    }
    share_dirs
        .iter()
        .find_map(|share_dir| in_theme(icon, share_dir))
        .or_else(|| {
            share_dirs
                .iter()
                .find_map(|share_dir| in_pixmaps(icon, share_dir))
        })
}

fn in_theme(name: &str, share_dir: &Path) -> Option<Icon> {
    let theme: PathBuf = THEME
        .iter()
        .fold(share_dir.to_path_buf(), |dir, part| dir.join(part));
    let mut sized: Vec<(u32, PathBuf)> = fs::read_dir(&theme)
        .ok()?
        .filter_map(|entry| {
            let entry = entry.ok()?;
            Some((size_dir(entry.file_name().to_str()?)?, entry.path()))
        })
        .collect();
    sized.sort_by_key(|(size, _)| preference(*size));
    sized
        .into_iter()
        .map(|(_, dir)| dir.join(APPS).join(format!("{name}.png")))
        .chain([theme.join(SCALABLE).join(APPS).join(format!("{name}.svg"))])
        .find_map(|file| read_image(&file))
}

fn size_dir(name: &str) -> Option<u32> {
    let (width, height) = name.split_once('x')?;
    height.parse::<u32>().ok()?;
    width.parse().ok()
}

const fn preference(size: u32) -> (bool, u32) {
    (size < PREFERRED_SIZE, size.abs_diff(PREFERRED_SIZE))
}

fn in_pixmaps(name: &str, share_dir: &Path) -> Option<Icon> {
    let pixmaps = share_dir.join(PIXMAPS);
    PIXMAP_EXTENSIONS
        .iter()
        .find_map(|extension| read_image(&pixmaps.join(format!("{name}.{extension}"))))
}

#[cfg(test)]
mod tests {
    use std::fs::{self, File};
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    use browser_launcher_core::icon::{Icon, IconKind};
    use tempfile::TempDir;

    use super::desktop_icon;

    const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

    fn png_bytes(label: &str) -> Vec<u8> {
        [PNG_SIGNATURE, label.as_bytes()].concat()
    }

    fn png(label: &str) -> Icon {
        Icon {
            kind: IconKind::Png,
            bytes: png_bytes(label).into(),
        }
    }

    fn svg(text: &str) -> Icon {
        Icon {
            kind: IconKind::Svg,
            bytes: text.as_bytes().into(),
        }
    }

    fn write(path: &Path, bytes: &[u8]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    fn sized(share_dir: &Path, size: u32, name: &str) {
        write(
            &share_dir
                .join(format!("icons/hicolor/{size}x{size}/apps"))
                .join(format!("{name}.png")),
            &png_bytes(&format!("{name}-{size}")),
        );
    }

    fn scalable(share_dir: &Path, name: &str) {
        write(
            &share_dir
                .join("icons/hicolor/scalable/apps")
                .join(format!("{name}.svg")),
            format!("<svg id=\"{name}\"/>").as_bytes(),
        );
    }

    fn shares(root: &TempDir, names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(|name| root.path().join(name)).collect()
    }

    #[test]
    fn an_absolute_path_is_that_image_file() {
        let root = TempDir::new().unwrap();
        let file = root.path().join("opt/wrenfield/wrenfield.png");
        write(&file, &png_bytes("wrenfield"));

        let icon = desktop_icon(file.to_str().unwrap(), &[]);

        assert_eq!(icon, Some(png("wrenfield")));
    }

    #[test]
    fn an_absolute_path_to_an_svg_file_is_that_drawing() {
        let root = TempDir::new().unwrap();
        let file = root.path().join("opt/wrenfield/wrenfield.svg");
        write(&file, b"<svg id=\"wrenfield\"/>");

        let icon = desktop_icon(file.to_str().unwrap(), &[]);

        assert_eq!(icon, Some(svg("<svg id=\"wrenfield\"/>")));
    }

    #[test]
    fn an_absolute_path_to_a_missing_file_has_no_icon() {
        let root = TempDir::new().unwrap();
        let file = root.path().join("opt/wrenfield/wrenfield.png");

        let icon = desktop_icon(file.to_str().unwrap(), &[]);

        assert_eq!(icon, None);
    }

    #[test]
    fn an_absolute_path_to_a_file_over_eight_mebibytes_has_no_icon() {
        let root = TempDir::new().unwrap();
        let file = root.path().join("opt/wrenfield/wrenfield.png");
        write(&file, &png_bytes("wrenfield"));
        File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_len(8 * 1024 * 1024 + 1)
            .unwrap();

        let icon = desktop_icon(file.to_str().unwrap(), &[]);

        assert_eq!(icon, None);
    }

    #[test]
    fn an_absolute_path_to_a_file_of_exactly_eight_mebibytes_is_read() {
        let root = TempDir::new().unwrap();
        let file = root.path().join("opt/wrenfield/wrenfield.png");
        write(&file, &png_bytes("wrenfield"));
        File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_len(8 * 1024 * 1024)
            .unwrap();

        let icon = desktop_icon(file.to_str().unwrap(), &[]);

        assert_eq!(icon.map(|icon| icon.bytes.len()), Some(8 * 1024 * 1024));
    }

    #[test]
    fn an_absolute_path_to_a_png_file_without_the_png_signature_has_no_icon() {
        let root = TempDir::new().unwrap();
        let file = root.path().join("opt/wrenfield/wrenfield.png");
        write(&file, b"GIF89a wrenfield");

        let icon = desktop_icon(file.to_str().unwrap(), &[]);

        assert_eq!(icon, None);
    }

    #[test]
    fn an_absolute_path_to_an_image_of_another_format_has_no_icon() {
        let root = TempDir::new().unwrap();
        let file = root.path().join("opt/wrenfield/wrenfield.xpm");
        write(&file, &png_bytes("wrenfield"));

        let icon = desktop_icon(file.to_str().unwrap(), &[]);

        assert_eq!(icon, None);
    }

    #[test]
    fn a_name_takes_the_size_nearest_to_and_not_below_sixty_four() {
        let root = TempDir::new().unwrap();
        let share = root.path().join("share");
        for size in [16, 48, 64, 128, 256] {
            sized(&share, size, "wrenfield");
        }
        scalable(&share, "wrenfield");

        let icon = desktop_icon("wrenfield", &[share]);

        assert_eq!(icon, Some(png("wrenfield-64")));
    }

    #[test]
    fn a_name_takes_a_larger_size_over_a_nearer_one_below_sixty_four() {
        let root = TempDir::new().unwrap();
        let share = root.path().join("share");
        for size in [32, 512] {
            sized(&share, size, "wrenfield");
        }

        let icon = desktop_icon("wrenfield", &[share]);

        assert_eq!(icon, Some(png("wrenfield-512")));
    }

    #[test]
    fn a_name_with_only_sizes_below_sixty_four_takes_the_largest() {
        let root = TempDir::new().unwrap();
        let share = root.path().join("share");
        for size in [16, 48, 32] {
            sized(&share, size, "wrenfield");
        }
        scalable(&share, "wrenfield");

        let icon = desktop_icon("wrenfield", &[share]);

        assert_eq!(icon, Some(png("wrenfield-48")));
    }

    #[test]
    fn a_name_with_only_a_scalable_icon_takes_the_drawing() {
        let root = TempDir::new().unwrap();
        let share = root.path().join("share");
        scalable(&share, "wrenfield");

        let icon = desktop_icon("wrenfield", &[share]);

        assert_eq!(icon, Some(svg("<svg id=\"wrenfield\"/>")));
    }

    #[test]
    fn a_name_passes_over_the_sizes_holding_only_other_icons() {
        let root = TempDir::new().unwrap();
        let share = root.path().join("share");
        sized(&share, 64, "bracken");
        sized(&share, 128, "wrenfield");

        let icon = desktop_icon("wrenfield", &[share]);

        assert_eq!(icon, Some(png("wrenfield-128")));
    }

    #[test]
    fn a_name_passes_over_a_scaled_size_folder() {
        let root = TempDir::new().unwrap();
        let share = root.path().join("share");
        write(
            &share.join("icons/hicolor/64x64@2/apps/wrenfield.png"),
            &png_bytes("wrenfield-64@2"),
        );
        scalable(&share, "wrenfield");

        let icon = desktop_icon("wrenfield", &[share]);

        assert_eq!(icon, Some(svg("<svg id=\"wrenfield\"/>")));
    }

    #[test]
    fn a_name_with_only_a_pixmap_takes_the_pixmap() {
        let root = TempDir::new().unwrap();
        let share = root.path().join("share");
        write(
            &share.join("pixmaps/wrenfield.png"),
            &png_bytes("wrenfield-pixmap"),
        );

        let icon = desktop_icon("wrenfield", &[share]);

        assert_eq!(icon, Some(png("wrenfield-pixmap")));
    }

    #[test]
    fn a_name_with_only_a_pixmap_drawing_takes_the_drawing() {
        let root = TempDir::new().unwrap();
        let share = root.path().join("share");
        write(
            &share.join("pixmaps/wrenfield.svg"),
            b"<svg id=\"pixmap\"/>",
        );

        let icon = desktop_icon("wrenfield", &[share]);

        assert_eq!(icon, Some(svg("<svg id=\"pixmap\"/>")));
    }

    #[test]
    fn a_name_found_in_two_folders_takes_the_earlier_folders_icon() {
        let root = TempDir::new().unwrap();
        let shares = shares(&root, &["first", "second"]);
        sized(&shares[0], 16, "wrenfield");
        sized(&shares[1], 64, "wrenfield");

        let icon = desktop_icon("wrenfield", &shares);

        assert_eq!(icon, Some(png("wrenfield-16")));
    }

    #[test]
    fn a_name_in_the_theme_of_a_later_folder_comes_before_a_pixmap_of_an_earlier_one() {
        let root = TempDir::new().unwrap();
        let shares = shares(&root, &["first", "second"]);
        write(
            &shares[0].join("pixmaps/wrenfield.png"),
            &png_bytes("wrenfield-pixmap"),
        );
        sized(&shares[1], 48, "wrenfield");

        let icon = desktop_icon("wrenfield", &shares);

        assert_eq!(icon, Some(png("wrenfield-48")));
    }

    #[test]
    fn a_name_holding_a_path_separator_is_not_followed() {
        let root = TempDir::new().unwrap();
        let share = root.path().join("share");
        write(
            &share.join("pixmaps/wren/wrenfield.png"),
            &png_bytes("wrenfield"),
        );

        let icon = desktop_icon("wren/wrenfield", &[share]);

        assert_eq!(icon, None);
    }

    #[test]
    fn a_fifo_in_place_of_an_icon_file_is_passed_over_without_waiting_for_a_writer() {
        let root = TempDir::new().unwrap();
        let share = root.path().join("share");
        let apps = share.join("icons/hicolor/64x64/apps");
        fs::create_dir_all(&apps).unwrap();
        let made = Command::new("mkfifo")
            .arg(apps.join("wrenfield.png"))
            .status()
            .unwrap();
        assert!(made.success());
        let (sent, received) = mpsc::channel();
        thread::spawn(move || sent.send(desktop_icon("wrenfield", &[share])).unwrap());

        assert_eq!(received.recv_timeout(Duration::from_secs(10)), Ok(None));
    }

    #[test]
    fn a_name_found_nowhere_has_no_icon() {
        let root = TempDir::new().unwrap();
        let share = root.path().join("share");
        sized(&share, 64, "bracken");

        let icon = desktop_icon("wrenfield", &[share]);

        assert_eq!(icon, None);
    }
}
