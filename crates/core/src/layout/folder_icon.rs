#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FolderIcon {
    #[default]
    Folder = 0,
    Briefcase = 1,
    Building = 2,
    House = 3,
    Users = 4,
    User = 5,
    Heart = 6,
    ShoppingBag = 7,
    Wallet = 8,
    Landmark = 9,
    Plane = 10,
    GraduationCap = 11,
    Book = 12,
    Flask = 13,
    Code = 14,
    Palette = 15,
    Gamepad = 16,
    Music = 17,
    Camera = 18,
    Film = 19,
    Globe = 20,
    Shield = 21,
    Wrench = 22,
    Leaf = 23,
    Star = 24,
    Flag = 25,
    Coffee = 26,
    Dumbbell = 27,
    Car = 28,
    Baby = 29,
}

impl FolderIcon {
    pub const ALL: [Self; 30] = [
        Self::Folder,
        Self::Briefcase,
        Self::Building,
        Self::House,
        Self::Users,
        Self::User,
        Self::Heart,
        Self::ShoppingBag,
        Self::Wallet,
        Self::Landmark,
        Self::Plane,
        Self::GraduationCap,
        Self::Book,
        Self::Flask,
        Self::Code,
        Self::Palette,
        Self::Gamepad,
        Self::Music,
        Self::Camera,
        Self::Film,
        Self::Globe,
        Self::Shield,
        Self::Wrench,
        Self::Leaf,
        Self::Star,
        Self::Flag,
        Self::Coffee,
        Self::Dumbbell,
        Self::Car,
        Self::Baby,
    ];

    #[must_use]
    pub const fn code(self) -> u8 {
        self as u8
    }

    #[must_use]
    pub fn from_code(code: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|icon| icon.code() == code)
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Folder => "folder",
            Self::Briefcase => "briefcase",
            Self::Building => "building",
            Self::House => "house",
            Self::Users => "users",
            Self::User => "user",
            Self::Heart => "heart",
            Self::ShoppingBag => "shopping-bag",
            Self::Wallet => "wallet",
            Self::Landmark => "landmark",
            Self::Plane => "plane",
            Self::GraduationCap => "graduation-cap",
            Self::Book => "book",
            Self::Flask => "flask",
            Self::Code => "code",
            Self::Palette => "palette",
            Self::Gamepad => "gamepad",
            Self::Music => "music",
            Self::Camera => "camera",
            Self::Film => "film",
            Self::Globe => "globe",
            Self::Shield => "shield",
            Self::Wrench => "wrench",
            Self::Leaf => "leaf",
            Self::Star => "star",
            Self::Flag => "flag",
            Self::Coffee => "coffee",
            Self::Dumbbell => "dumbbell",
            Self::Car => "car",
            Self::Baby => "baby",
        }
    }
}
