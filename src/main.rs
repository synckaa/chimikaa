#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

pub use chimikaa::{domain, error, service};

mod app;
mod i18n;
mod screen;
mod theme;
mod widget;

use iced::font::{Family, Weight};
use iced::{Font, Size, window};

fn main() -> iced::Result {
    tracing_subscriber::fmt()
        .with_env_filter("warn,wgpu_hal=error,iced_winit=error")
        .init();

    let icon = window::icon::from_file_data(include_bytes!("../assets/chimikaa.png"), None).ok();
    let window = window::Settings {
        size: Size::new(1180.0, 760.0),
        min_size: Some(Size::new(920.0, 640.0)),
        icon,
        ..window::Settings::default()
    };

    let default_font = Font {
        family: Family::Name(theme::INTER),
        weight: Weight::Normal,
        ..Font::DEFAULT
    };

    iced::application::timed(
        app::App::boot,
        app::App::update,
        app::App::subscription,
        app::App::view,
    )
    .title(app::App::title)
    .theme(app::App::theme)
    .font(&include_bytes!("../assets/fonts/Inter-Regular.ttf")[..])
    .font(&include_bytes!("../assets/fonts/Inter-SemiBold.ttf")[..])
    .font(&include_bytes!("../assets/fonts/Inter-Bold.ttf")[..])
    .default_font(default_font)
    .window(window)
    .run()
}
