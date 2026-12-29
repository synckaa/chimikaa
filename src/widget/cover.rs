use iced::widget::{container, image};
use iced::{Border, ContentFit, Element, Fill};

use crate::theme::{self, Colors};
use crate::widget::{Icon, icon};

/// Album cover with a calm placeholder while the image is loading or missing.
pub fn cover<'a, Message: 'a>(
    handle: Option<&'a image::Handle>,
    size: f32,
    radius: f32,
    colors: Colors,
) -> Element<'a, Message> {
    match handle {
        Some(handle) => image(handle.clone())
            .width(size)
            .height(size)
            .content_fit(ContentFit::Cover)
            .border_radius(radius)
            .into(),
        None => container(
            container(icon(
                Icon::Music,
                (size * 0.28).clamp(14.0, 36.0),
                theme::with_alpha(colors.text_muted, 0.65),
            ))
            .center(Fill),
        )
        .width(size)
        .height(size)
        .style(move |_theme| iced::widget::container::Style {
            background: Some(colors.accent_soft.into()),
            border: Border {
                color: colors.border,
                width: 1.0,
                radius: radius.into(),
            },
            ..Default::default()
        })
        .into(),
    }
}
