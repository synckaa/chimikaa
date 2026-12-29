use iced::widget::svg;
use iced::{Color, Element};

pub fn spinner<'a, Message: 'a>(size: f32, angle: f32, color: Color) -> Element<'a, Message> {
    svg(svg::Handle::from_memory(
        &include_bytes!("../../assets/icons/loader-circle.svg")[..],
    ))
    .width(size)
    .height(size)
    .rotation(angle)
    .style(move |_theme, _status| svg::Style { color: Some(color) })
    .into()
}
