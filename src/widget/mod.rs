pub mod cover;
pub mod icon;
pub mod select;
pub mod spinner;

use iced::widget::container;
use iced::{Alignment, Element, Fill};

pub use cover::cover;
pub use icon::{Icon, icon};
pub use select::{quality_pick_list, theme_pick_list};
pub use spinner::spinner;

/// Vertically center content inside a fixed-height button.
pub fn vcenter<'a, Message: 'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content)
        .height(Fill)
        .align_y(Alignment::Center)
        .into()
}
