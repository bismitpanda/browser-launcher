#[cfg(test)]
mod tests;

use std::borrow::Cow;

use browser_launcher_core::layout::FolderIcon;
use gpui_kit::assets::{Assets, IconName, icon_assets};
use gpui_kit::{AssetSource, SharedString};

icon_assets!(
    Drawn,
    [
        AppWindow,
        ArrowBigUp,
        ArrowDownAZ,
        Baby,
        Book,
        Briefcase,
        Building2,
        Camera,
        Car,
        Check,
        ChevronRight,
        Clock,
        ClockArrowDown,
        Code,
        Coffee,
        CornerDownLeft,
        Dumbbell,
        ExternalLink,
        Film,
        Flag,
        FlaskConical,
        Folder,
        FolderInput,
        FolderMinus,
        Gamepad2,
        Globe,
        Grid2x2,
        Grid3x2,
        Grid3x3,
        GraduationCap,
        HatGlasses,
        Heart,
        House,
        Landmark,
        LayoutGrid,
        Leaf,
        Link,
        LoaderCircle,
        Monitor,
        Music,
        Palette,
        Pencil,
        Pin,
        PinOff,
        Plane,
        Plus,
        Search,
        Settings,
        Shield,
        ShoppingBag,
        Star,
        Trash,
        Undo2,
        User,
        UserRound,
        Users,
        Wallet,
        Wrench,
        X,
    ]
);

pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> gpui_kit::Result<Option<Cow<'static, [u8]>>> {
        Drawn
            .load(path)?
            .map_or_else(|| Assets.load(path), |bytes| Ok(Some(bytes)))
    }

    fn list(&self, path: &str) -> gpui_kit::Result<Vec<SharedString>> {
        let mut listed = Drawn.list(path)?;
        listed.extend(Assets.list(path)?);
        Ok(listed)
    }
}

#[must_use]
pub const fn folder_icon(icon: FolderIcon) -> IconName {
    match icon {
        FolderIcon::Folder => IconName::Folder,
        FolderIcon::Briefcase => IconName::Briefcase,
        FolderIcon::Building => IconName::Building2,
        FolderIcon::House => IconName::House,
        FolderIcon::Users => IconName::Users,
        FolderIcon::User => IconName::User,
        FolderIcon::Heart => IconName::Heart,
        FolderIcon::ShoppingBag => IconName::ShoppingBag,
        FolderIcon::Wallet => IconName::Wallet,
        FolderIcon::Landmark => IconName::Landmark,
        FolderIcon::Plane => IconName::Plane,
        FolderIcon::GraduationCap => IconName::GraduationCap,
        FolderIcon::Book => IconName::Book,
        FolderIcon::Flask => IconName::FlaskConical,
        FolderIcon::Code => IconName::Code,
        FolderIcon::Palette => IconName::Palette,
        FolderIcon::Gamepad => IconName::Gamepad2,
        FolderIcon::Music => IconName::Music,
        FolderIcon::Camera => IconName::Camera,
        FolderIcon::Film => IconName::Film,
        FolderIcon::Globe => IconName::Globe,
        FolderIcon::Shield => IconName::Shield,
        FolderIcon::Wrench => IconName::Wrench,
        FolderIcon::Leaf => IconName::Leaf,
        FolderIcon::Star => IconName::Star,
        FolderIcon::Flag => IconName::Flag,
        FolderIcon::Coffee => IconName::Coffee,
        FolderIcon::Dumbbell => IconName::Dumbbell,
        FolderIcon::Car => IconName::Car,
        FolderIcon::Baby => IconName::Baby,
    }
}
