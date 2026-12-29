use iced::widget::svg;
use iced::{Color, Element};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    House,
    Download,
    Library,
    Settings,
    Search,
    X,
    ArrowLeft,
    FolderOpen,
    LogIn,
    LogOut,
    Check,
    AlertCircle,
    Music,
    Clock,
    CircleCheck,
    ListMusic,
    Info,
}

impl Icon {
    pub fn bytes(self) -> &'static [u8] {
        match self {
            Self::House => &include_bytes!("../../assets/icons/house.svg")[..],
            Self::Download => &include_bytes!("../../assets/icons/download.svg")[..],
            Self::Library => &include_bytes!("../../assets/icons/library-big.svg")[..],
            Self::Settings => &include_bytes!("../../assets/icons/settings.svg")[..],
            Self::Search => &include_bytes!("../../assets/icons/search.svg")[..],
            Self::X => &include_bytes!("../../assets/icons/x.svg")[..],
            Self::ArrowLeft => &include_bytes!("../../assets/icons/arrow-left.svg")[..],
            Self::FolderOpen => &include_bytes!("../../assets/icons/folder-open.svg")[..],
            Self::LogIn => &include_bytes!("../../assets/icons/log-in.svg")[..],
            Self::LogOut => &include_bytes!("../../assets/icons/log-out.svg")[..],
            Self::Check => &include_bytes!("../../assets/icons/check.svg")[..],
            Self::AlertCircle => &include_bytes!("../../assets/icons/circle-alert.svg")[..],
            Self::Music => &include_bytes!("../../assets/icons/music-2.svg")[..],
            Self::Clock => &include_bytes!("../../assets/icons/clock-3.svg")[..],
            Self::CircleCheck => &include_bytes!("../../assets/icons/circle-check.svg")[..],
            Self::ListMusic => &include_bytes!("../../assets/icons/list-music.svg")[..],
            Self::Info => &include_bytes!("../../assets/icons/info.svg")[..],
        }
    }
}

pub fn icon<'a, Message: 'a>(kind: Icon, size: f32, color: Color) -> Element<'a, Message> {
    svg(svg::Handle::from_memory(kind.bytes()))
        .width(size)
        .height(size)
        .style(move |_theme, _status| svg::Style { color: Some(color) })
        .into()
}
