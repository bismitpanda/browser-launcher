use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use browser_launcher_core::catalog::{Profile, ProfileId};
use browser_launcher_core::icon::IconKind;
use gpui_kit::{Image, ImageFormat};

#[derive(Default)]
pub struct Images {
    pictures: HashMap<ProfileId, Arc<Image>>,
    icons: HashMap<PathBuf, Arc<Image>>,
}

impl Images {
    pub fn clear(&mut self) {
        self.pictures.clear();
        self.icons.clear();
    }

    pub fn picture(&mut self, profile: &Profile, bytes: &[u8]) -> Arc<Image> {
        Arc::clone(
            self.pictures
                .entry(profile.id.clone())
                .or_insert_with(|| Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec()))),
        )
    }

    pub fn icon(&mut self, profile: &Profile) -> Option<Arc<Image>> {
        let icon = profile.icon.as_ref()?;
        Some(Arc::clone(
            self.icons
                .entry(profile.id.data_dir.clone())
                .or_insert_with(|| {
                    let format = match icon.kind {
                        IconKind::Png => ImageFormat::Png,
                        IconKind::Svg => ImageFormat::Svg,
                    };
                    Arc::new(Image::from_bytes(format, icon.bytes.to_vec()))
                }),
        ))
    }
}
