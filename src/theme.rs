use iced::overlay;
use iced::theme::Palette;
use iced::widget::{button, container, pick_list, progress_bar, scrollable, text_input, toggler};
use iced::{Border, Color, Font, Shadow, Theme, Vector, color, font};

// Sage Lembut tokens (aturan-ui-sage.md). Every colour in the UI comes from here.
pub const RADIUS_CARD: f32 = 20.0;
pub const RADIUS_CONTROL: f32 = 12.0;
pub const RADIUS_COVER: f32 = 16.0;

pub const SPACE_4: f32 = 4.0;
pub const SPACE_8: f32 = 8.0;
pub const SPACE_12: f32 = 12.0;
pub const SPACE_16: f32 = 16.0;
pub const SPACE_24: f32 = 24.0;
pub const SPACE_32: f32 = 32.0;

pub const CONTROL_HEIGHT: f32 = 40.0;
pub const SIDEBAR_WIDTH: f32 = 228.0;

pub const FONT_SIZE_TITLE: f32 = 24.0;
pub const FONT_SIZE_SUBTITLE: f32 = 18.0;
pub const FONT_SIZE_BODY: f32 = 14.0;
pub const FONT_SIZE_CAPTION: f32 = 13.0;

pub const fn pad(top: f32, right: f32, bottom: f32, left: f32) -> iced::Padding {
    iced::Padding {
        top,
        right,
        bottom,
        left,
    }
}

pub const INTER: &str = "Inter";

pub const FONT_REGULAR: Font = Font {
    family: font::Family::Name(INTER),
    weight: font::Weight::Normal,
    ..Font::DEFAULT
};
pub const FONT_SEMIBOLD: Font = Font {
    family: font::Family::Name(INTER),
    weight: font::Weight::Semibold,
    ..Font::DEFAULT
};
pub const FONT_BOLD: Font = Font {
    family: font::Family::Name(INTER),
    weight: font::Weight::Bold,
    ..Font::DEFAULT
};

pub const MOTION_SLOW: u64 = 220;

#[derive(Debug, Clone, Copy)]
pub struct Colors {
    pub bg: Color,
    pub surface: Color,
    pub border: Color,
    pub text: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub on_accent: Color,
    pub danger: Color,
    pub warning: Color,
    // Derived helpers, all defined here so screens never invent colours.
    pub hover: Color,
    pub accent_soft: Color,
    pub accent_hover: Color,
    pub accent_pressed: Color,
    pub accent_disabled: Color,
    pub overlay: Color,
    pub shadow: Color,
    pub disabled_text: Color,
    pub danger_soft: Color,
    pub warning_soft: Color,
    pub scroller: Color,
}

pub fn with_alpha(color: Color, alpha: f32) -> Color {
    Color { a: alpha, ..color }
}

pub fn colors(dark: bool) -> Colors {
    if dark {
        Colors {
            bg: color!(0x121512),
            surface: color!(0x1A1F1B),
            border: color!(0x2C342D),
            text: color!(0xE9EDE8),
            text_muted: color!(0x9DA89F),
            accent: color!(0x93BC9C),
            on_accent: color!(0x121512),
            danger: color!(0xE58C80),
            warning: color!(0xD9B15C),
            hover: with_alpha(color!(0xE9EDE8), 0.07),
            accent_soft: with_alpha(color!(0x93BC9C), 0.14),
            accent_hover: with_alpha(color!(0x93BC9C), 0.86),
            accent_pressed: with_alpha(color!(0x93BC9C), 0.74),
            accent_disabled: with_alpha(color!(0x93BC9C), 0.32),
            overlay: with_alpha(color!(0x000000), 0.52),
            shadow: with_alpha(color!(0x000000), 0.40),
            disabled_text: with_alpha(color!(0x9DA89F), 0.55),
            danger_soft: with_alpha(color!(0xE58C80), 0.12),
            warning_soft: with_alpha(color!(0xD9B15C), 0.12),
            scroller: with_alpha(color!(0x9DA89F), 0.35),
        }
    } else {
        Colors {
            bg: color!(0xF4F5F0),
            surface: color!(0xFFFFFF),
            border: color!(0xDDE2D8),
            text: color!(0x232B25),
            text_muted: color!(0x5C665E),
            accent: color!(0x4D7358),
            on_accent: color!(0xFFFFFF),
            danger: color!(0xB4453A),
            warning: color!(0x8A6100),
            hover: with_alpha(color!(0x232B25), 0.06),
            accent_soft: with_alpha(color!(0x4D7358), 0.11),
            accent_hover: with_alpha(color!(0x4D7358), 0.88),
            accent_pressed: with_alpha(color!(0x4D7358), 0.78),
            accent_disabled: with_alpha(color!(0x4D7358), 0.32),
            overlay: with_alpha(color!(0x000000), 0.32),
            shadow: with_alpha(color!(0x000000), 0.12),
            disabled_text: with_alpha(color!(0x5C665E), 0.55),
            danger_soft: with_alpha(color!(0xB4453A), 0.09),
            warning_soft: with_alpha(color!(0x8A6100), 0.10),
            scroller: with_alpha(color!(0x5C665E), 0.32),
        }
    }
}

pub fn sage_theme(dark: bool) -> Theme {
    let c = colors(dark);
    Theme::custom(
        if dark { "Sage Gelap" } else { "Sage Terang" },
        Palette {
            background: c.bg,
            text: c.text,
            primary: c.accent,
            success: c.accent,
            warning: c.warning,
            danger: c.danger,
        },
    )
}

// ------------------------------------------------------------------ surfaces

pub fn card(c: Colors) -> container::Style {
    container::Style {
        text_color: Some(c.text),
        background: Some(c.surface.into()),
        border: Border {
            color: c.border,
            width: 1.0,
            radius: RADIUS_CARD.into(),
        },
        shadow: Shadow::default(),
        ..container::Style::default()
    }
}

pub fn sidebar(c: Colors) -> container::Style {
    container::Style {
        text_color: Some(c.text),
        background: Some(c.surface.into()),
        ..container::Style::default()
    }
}

pub fn modal_card(c: Colors) -> container::Style {
    container::Style {
        text_color: Some(c.text),
        background: Some(c.surface.into()),
        border: Border {
            color: c.border,
            width: 1.0,
            radius: RADIUS_CARD.into(),
        },
        shadow: Shadow {
            color: c.shadow,
            offset: Vector::new(0.0, 8.0),
            blur_radius: 24.0,
        },
        ..container::Style::default()
    }
}

pub fn backdrop(c: Colors, alpha: f32) -> container::Style {
    container::Style {
        background: Some(with_alpha(c.overlay, c.overlay.a * alpha).into()),
        ..container::Style::default()
    }
}

pub fn error_banner(c: Colors) -> container::Style {
    container::Style {
        text_color: Some(c.text),
        background: Some(c.danger_soft.into()),
        border: Border {
            color: with_alpha(c.danger, 0.35),
            width: 1.0,
            radius: RADIUS_CONTROL.into(),
        },
        ..container::Style::default()
    }
}

pub fn warning_banner(c: Colors) -> container::Style {
    container::Style {
        text_color: Some(c.text),
        background: Some(c.warning_soft.into()),
        border: Border {
            color: with_alpha(c.warning, 0.35),
            width: 1.0,
            radius: RADIUS_CONTROL.into(),
        },
        ..container::Style::default()
    }
}

// ------------------------------------------------------------------- buttons

pub fn primary_button(c: Colors, status: button::Status) -> button::Style {
    let (background, text_color) = match status {
        button::Status::Active => (Some(c.accent.into()), c.on_accent),
        button::Status::Hovered => (Some(c.accent_hover.into()), c.on_accent),
        button::Status::Pressed => (Some(c.accent_pressed.into()), c.on_accent),
        button::Status::Disabled => (
            Some(c.accent_disabled.into()),
            with_alpha(c.on_accent, 0.75),
        ),
    };
    button::Style {
        background,
        text_color,
        border: Border {
            radius: RADIUS_CONTROL.into(),
            ..Border::default()
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

pub fn secondary_button(c: Colors, status: button::Status) -> button::Style {
    let (background, border_color, text_color) = match status {
        button::Status::Active => (Some(c.surface.into()), c.border, c.text),
        button::Status::Hovered => (Some(c.hover.into()), c.border, c.text),
        button::Status::Pressed => (Some(c.hover.into()), c.text_muted, c.text),
        button::Status::Disabled => (
            Some(c.surface.into()),
            with_alpha(c.border, 0.6),
            c.disabled_text,
        ),
    };
    button::Style {
        background,
        text_color,
        border: Border {
            color: border_color,
            width: 1.0,
            radius: RADIUS_CONTROL.into(),
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

pub fn ghost_button(c: Colors, status: button::Status) -> button::Style {
    let (background, text_color) = match status {
        button::Status::Active => (None, c.text_muted),
        button::Status::Hovered => (Some(c.hover.into()), c.text),
        button::Status::Pressed => (Some(c.accent_soft.into()), c.text),
        button::Status::Disabled => (None, c.disabled_text),
    };
    button::Style {
        background,
        text_color,
        border: Border {
            radius: RADIUS_CONTROL.into(),
            ..Border::default()
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

pub fn danger_button(c: Colors, status: button::Status) -> button::Style {
    let (background, border_color, text_color) = match status {
        button::Status::Active => (Some(c.surface.into()), with_alpha(c.danger, 0.55), c.danger),
        button::Status::Hovered => (Some(c.danger_soft.into()), c.danger, c.danger),
        button::Status::Pressed => (Some(with_alpha(c.danger, 0.18).into()), c.danger, c.danger),
        button::Status::Disabled => (
            Some(c.surface.into()),
            with_alpha(c.border, 0.6),
            c.disabled_text,
        ),
    };
    button::Style {
        background,
        text_color,
        border: Border {
            color: border_color,
            width: 1.0,
            radius: RADIUS_CONTROL.into(),
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

// -------------------------------------------------------------------- inputs

pub fn text_input_style(c: Colors, status: text_input::Status) -> text_input::Style {
    let (border_color, border_width) = match status {
        text_input::Status::Focused { .. } => (c.accent, 2.0),
        text_input::Status::Hovered => (with_alpha(c.text_muted, 0.55), 1.0),
        _ => (c.border, 1.0),
    };
    text_input::Style {
        background: c.surface.into(),
        border: Border {
            color: border_color,
            width: border_width,
            radius: RADIUS_CONTROL.into(),
        },
        icon: c.text_muted,
        placeholder: with_alpha(c.text_muted, 0.8),
        value: c.text,
        selection: c.accent_soft,
    }
}

pub fn pick_list_style(c: Colors, status: pick_list::Status) -> pick_list::Style {
    let border_color = match status {
        pick_list::Status::Opened { .. } => c.accent,
        pick_list::Status::Hovered => with_alpha(c.text_muted, 0.55),
        pick_list::Status::Active => c.border,
    };
    pick_list::Style {
        text_color: c.text,
        placeholder_color: c.text_muted,
        handle_color: c.text_muted,
        background: c.surface.into(),
        border: Border {
            color: border_color,
            width: if matches!(status, pick_list::Status::Opened { .. }) {
                2.0
            } else {
                1.0
            },
            radius: RADIUS_CONTROL.into(),
        },
    }
}

pub fn menu_style(c: Colors) -> overlay::menu::Style {
    overlay::menu::Style {
        background: c.surface.into(),
        border: Border {
            color: c.border,
            width: 1.0,
            radius: RADIUS_CONTROL.into(),
        },
        text_color: c.text,
        selected_text_color: c.text,
        selected_background: c.accent_soft.into(),
        shadow: Shadow {
            color: c.shadow,
            offset: Vector::new(0.0, 8.0),
            blur_radius: 24.0,
        },
    }
}

pub fn toggler_style(c: Colors, status: toggler::Status) -> toggler::Style {
    let (is_toggled, hovered, disabled) = match status {
        toggler::Status::Active { is_toggled } => (is_toggled, false, false),
        toggler::Status::Hovered { is_toggled } => (is_toggled, true, false),
        toggler::Status::Disabled { is_toggled } => (is_toggled, false, true),
    };
    let background = if disabled {
        if is_toggled {
            c.accent_disabled.into()
        } else {
            c.border.into()
        }
    } else if is_toggled {
        (if hovered { c.accent_hover } else { c.accent }).into()
    } else if hovered {
        with_alpha(c.text_muted, 0.5).into()
    } else {
        c.border.into()
    };
    toggler::Style {
        background,
        background_border_width: 0.0,
        background_border_color: Color::TRANSPARENT,
        foreground: c.surface.into(),
        foreground_border_width: 0.0,
        foreground_border_color: Color::TRANSPARENT,
        text_color: Some(if disabled { c.disabled_text } else { c.text }),
        border_radius: None,
        padding_ratio: 0.16,
    }
}

// -------------------------------------------------------------------- others

pub fn progress_bar_style(c: Colors) -> progress_bar::Style {
    progress_bar::Style {
        background: c.border.into(),
        bar: c.accent.into(),
        border: Border {
            radius: 4.0.into(),
            ..Border::default()
        },
    }
}

pub fn scrollable_style(c: Colors, theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let mut style = scrollable::default(theme, status);
    style.container = container::Style::default();
    style.gap = None;
    style.vertical_rail.background = None;
    style.vertical_rail.border = Border::default();
    style.vertical_rail.scroller.background = c.scroller.into();
    style.vertical_rail.scroller.border = Border {
        radius: 4.0.into(),
        ..Border::default()
    };
    style.horizontal_rail.background = None;
    style.horizontal_rail.border = Border::default();
    style.horizontal_rail.scroller.background = c.scroller.into();
    style.horizontal_rail.scroller.border = Border {
        radius: 4.0.into(),
        ..Border::default()
    };
    style
}
