#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::error::Error;

use gpui_kit::App;

pub const FAMILY: &str = "Noto Sans";

const FILES: [&[u8]; 2] = [
    include_bytes!("../../../brand/fonts/noto-sans/NotoSans-Regular.ttf"),
    include_bytes!("../../../brand/fonts/noto-sans/NotoSans-Medium.ttf"),
];

#[derive(Debug, thiserror::Error)]
#[error("The launcher's own font could not be loaded")]
pub struct FontError {
    #[source]
    source: Box<dyn Error + Send + Sync>,
}

pub fn install(cx: &App) -> Result<(), FontError> {
    cx.text_system()
        .add_fonts(FILES.iter().copied().map(Cow::Borrowed).collect())
        .map_err(|error| FontError {
            source: error.into(),
        })
}
