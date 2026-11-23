use std::path::PathBuf;

use browser_launcher_core::catalog::{FirefoxPicture, Picture, Profile, ProfileId};
use browser_launcher_core::installed::Command;
use browser_launcher_core::table::Family;

pub fn profile(name: &str, picture: Picture) -> Profile {
    Profile {
        id: ProfileId {
            data_dir: PathBuf::from("/srv/wren/.quillmere"),
            selector: "Profile 7".into(),
        },
        browser: "Quillmere".to_owned(),
        family: Family::Firefox,
        launch: Family::Firefox.launch_arguments(),
        command: Command {
            program: PathBuf::from("/opt/quillmere/quillmere"),
            leading_arguments: Vec::new(),
        },
        name: name.to_owned(),
        account: Some("ossian.vale@larchmere.example".to_owned()),
        account_name: Some("Ossian Vale".to_owned()),
        picture,
        last_used: None,
        is_managed: true,
        icon: None,
    }
}

pub fn named(name: &str) -> Profile {
    profile(
        name,
        Picture::Firefox(FirefoxPicture {
            avatar: Some("briefcase".to_owned()),
            theme_foreground: None,
            theme_background: None,
        }),
    )
}
