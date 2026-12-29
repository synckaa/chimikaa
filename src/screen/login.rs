use iced::widget::svg;
use iced::widget::{button, column, container, row, space, text, text_input};
use iced::{Alignment, Element, Fill, Length};

use crate::domain::Language;
use crate::error::Failure;
use crate::i18n::t;
use crate::service::auth::DeviceAuthorization;
use crate::theme::{self, Colors, FONT_BOLD, FONT_SEMIBOLD};
use crate::widget::{Icon, icon, spinner, vcenter};

#[derive(Debug, Clone)]
pub enum LoginMessage {
    StartDevice,
    OpenVerification(String),
    CopyLink(String),
    ShowFallback,
    ShowDevice,
    AccessChanged(String),
    RefreshChanged(String),
    ImportTokens,
    DeviceStarted(Result<DeviceAuthorization, Failure>),
    DevicePolled(PollStatus),
    Imported(Result<(), Failure>),
}

#[derive(Debug, Clone)]
pub enum PollStatus {
    Pending,
    Expired,
    Denied,
    Error(Failure),
}

#[derive(Debug, Clone)]
pub enum DeviceStage {
    Idle,
    Starting,
    Waiting {
        device: DeviceAuthorization,
        expired: bool,
        denied: bool,
    },
}

pub struct LoginState {
    pub device: DeviceStage,
    pub fallback: bool,
    pub access_token: String,
    pub refresh_token: String,
    pub busy: bool,
    pub error: Option<Failure>,
}

impl Default for LoginState {
    fn default() -> Self {
        Self {
            device: DeviceStage::Idle,
            fallback: false,
            access_token: String::new(),
            refresh_token: String::new(),
            busy: false,
            error: None,
        }
    }
}

impl LoginState {
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

pub fn view<'a>(
    state: &'a LoginState,
    lang: Language,
    colors: Colors,
    spinner_angle: f32,
) -> Element<'a, LoginMessage> {
    let mark = svg(svg::Handle::from_memory(
        &include_bytes!("../../assets/chimikaa.svg")[..],
    ))
    .width(64.0)
    .height(64.0);

    let card_content = if state.fallback {
        fallback_content(state, lang, colors, spinner_angle)
    } else {
        device_content(state, lang, colors, spinner_angle)
    };

    let card = container(card_content)
        .width(Length::Fixed(460.0))
        .padding(theme::SPACE_24)
        .style(move |_theme| theme::card(colors));

    let content = column![
        mark,
        text("Chimikaa")
            .size(theme::FONT_SIZE_TITLE)
            .font(FONT_BOLD)
            .color(colors.text),
        text(t(
            lang,
            "Unduh musik Tidal dalam kualitas terbaik.",
            "Download Tidal music in the best quality."
        ))
        .size(theme::FONT_SIZE_BODY)
        .color(colors.text_muted),
        space().height(theme::SPACE_24),
        card,
    ]
    .spacing(theme::SPACE_8)
    .align_x(Alignment::Center)
    .width(Fill);

    container(content)
        .width(Fill)
        .height(Fill)
        .center(Fill)
        .padding(theme::SPACE_32)
        .style(move |_theme| iced::widget::container::Style {
            background: Some(colors.bg.into()),
            ..Default::default()
        })
        .into()
}

fn device_content<'a>(
    state: &'a LoginState,
    lang: Language,
    colors: Colors,
    spinner_angle: f32,
) -> Element<'a, LoginMessage> {
    let header = column![
        text(t(lang, "Masuk ke Tidal", "Sign in to Tidal"))
            .size(theme::FONT_SIZE_SUBTITLE)
            .font(FONT_SEMIBOLD)
            .color(colors.text),
        text(t(
            lang,
            "Chimikaa memakai akun Tidal-mu untuk mengunduh lagu, album, dan playlist.",
            "Chimikaa uses your Tidal account to download tracks, albums, and playlists."
        ))
        .size(theme::FONT_SIZE_BODY)
        .color(colors.text_muted),
    ]
    .spacing(theme::SPACE_8);

    let body: Element<'a, LoginMessage> = match &state.device {
        DeviceStage::Idle => {
            let mut items =
                column![header, space().height(theme::SPACE_16)].spacing(theme::SPACE_8);
            items = items.push(primary_button(
                t(lang, "Masuk dengan Tidal", "Sign in with Tidal"),
                LoginMessage::StartDevice,
                colors,
                spinner_angle,
                state.busy,
            ));
            items = items.push(ghost_button(
                t(
                    lang,
                    "Punya token dari browser? Tempel di sini",
                    "Have browser tokens? Paste them here",
                ),
                LoginMessage::ShowFallback,
                colors,
            ));
            if let Some(error) = &state.error {
                items = items.push(error_banner(error, lang, colors));
            }
            items.into()
        }
        DeviceStage::Starting => column![
            header,
            space().height(theme::SPACE_16),
            row![
                spinner(18.0, spinner_angle, colors.accent),
                text(t(
                    lang,
                    "Menyiapkan tautan verifikasi…",
                    "Preparing verification link…"
                ))
                .size(theme::FONT_SIZE_BODY)
                .color(colors.text_muted),
            ]
            .spacing(theme::SPACE_8)
            .align_y(Alignment::Center),
        ]
        .spacing(theme::SPACE_8)
        .into(),
        DeviceStage::Waiting {
            device,
            expired,
            denied,
        } => {
            let link = device.verification_link();
            let mut items = column![
                header,
                space().height(theme::SPACE_16),
                text(t(
                    lang,
                    "Buka tautan verifikasi lalu setujui kode ini:",
                    "Open the verification link, then approve this code:"
                ))
                .size(theme::FONT_SIZE_BODY)
                .color(colors.text),
                container(
                    text(&device.user_code)
                        .size(theme::FONT_SIZE_TITLE)
                        .font(FONT_BOLD)
                        .color(colors.text)
                )
                .width(Fill)
                .padding([theme::SPACE_12, theme::SPACE_16])
                .align_x(Alignment::Center)
                .style(move |_theme| iced::widget::container::Style {
                    background: Some(colors.hover.into()),
                    border: iced::Border {
                        color: colors.border,
                        width: 1.0,
                        radius: theme::RADIUS_CONTROL.into(),
                    },
                    ..Default::default()
                }),
                text(link.clone())
                    .size(theme::FONT_SIZE_CAPTION)
                    .color(colors.text_muted)
                    .width(Fill),
                space().height(theme::SPACE_4),
            ]
            .spacing(theme::SPACE_8);

            if *expired || *denied {
                let message = if *denied {
                    t(
                        lang,
                        "Persetujuan ditolak. Coba masuk lagi.",
                        "Approval was denied. Try signing in again.",
                    )
                } else {
                    t(
                        lang,
                        "Tautan verifikasi sudah kedaluwarsa. Buat tautan baru.",
                        "The verification link expired. Create a new one.",
                    )
                };
                items = items.push(
                    container(
                        row![
                            icon(Icon::AlertCircle, 18.0, colors.warning),
                            text(message)
                                .size(theme::FONT_SIZE_BODY)
                                .color(colors.text)
                                .width(Fill),
                        ]
                        .spacing(theme::SPACE_8)
                        .align_y(Alignment::Center),
                    )
                    .width(Fill)
                    .padding(theme::SPACE_12)
                    .style(move |_theme| theme::warning_banner(colors)),
                );
                items = items.push(primary_button(
                    t(lang, "Buat tautan baru", "Create a new link"),
                    LoginMessage::StartDevice,
                    colors,
                    spinner_angle,
                    state.busy,
                ));
            } else {
                items = items.push(
                    row![
                        button(vcenter(
                            text(t(lang, "Buka tautan verifikasi", "Open verification link"))
                                .size(theme::FONT_SIZE_BODY)
                                .font(FONT_SEMIBOLD)
                        ))
                        .on_press(LoginMessage::OpenVerification(link.clone()))
                        .height(theme::CONTROL_HEIGHT)
                        .padding([0.0, 16.0])
                        .style(move |_theme, status| theme::primary_button(colors, status)),
                        button(vcenter(
                            text(t(lang, "Salin tautan", "Copy link"))
                                .size(theme::FONT_SIZE_BODY)
                                .font(FONT_SEMIBOLD)
                        ))
                        .on_press(LoginMessage::CopyLink(link))
                        .height(theme::CONTROL_HEIGHT)
                        .padding([0.0, 14.0])
                        .style(move |_theme, status| theme::secondary_button(colors, status)),
                    ]
                    .spacing(theme::SPACE_8)
                    .align_y(Alignment::Center),
                );
                items = items.push(
                    row![
                        spinner(16.0, spinner_angle, colors.accent),
                        text(t(
                            lang,
                            "Menunggu persetujuan di browser…",
                            "Waiting for approval in your browser…"
                        ))
                        .size(theme::FONT_SIZE_CAPTION)
                        .color(colors.text_muted),
                    ]
                    .spacing(theme::SPACE_8)
                    .align_y(Alignment::Center),
                );
            }

            items = items.push(ghost_button(
                t(
                    lang,
                    "Punya token dari browser? Tempel di sini",
                    "Have browser tokens? Paste them here",
                ),
                LoginMessage::ShowFallback,
                colors,
            ));
            if let Some(error) = &state.error {
                items = items.push(error_banner(error, lang, colors));
            }
            items.into()
        }
    };

    body
}

fn fallback_content<'a>(
    state: &'a LoginState,
    lang: Language,
    colors: Colors,
    spinner_angle: f32,
) -> Element<'a, LoginMessage> {
    let description = column![
        text(t(lang, "Tempel token dari browser", "Paste browser tokens"))
            .size(theme::FONT_SIZE_SUBTITLE)
            .font(FONT_SEMIBOLD)
            .color(colors.text),
        text(t(
            lang,
            "Di tidal.com: buka DevTools → Network → Fetch/XHR, masuk, lalu salin nilai Bearer dari request clients dan refresh token dari request token.",
            "On tidal.com: open DevTools → Network → Fetch/XHR, sign in, then copy the Bearer value from the clients request and the refresh token from the token request."
        ))
        .size(theme::FONT_SIZE_CAPTION)
        .color(colors.text_muted)
        .width(Fill),
    ]
    .spacing(theme::SPACE_8);

    let access = text_input(
        t(lang, "Access token (Bearer …)", "Access token (Bearer …)"),
        &state.access_token,
    )
    .secure(true)
    .on_input(LoginMessage::AccessChanged)
    .padding([10.0, 12.0])
    .size(theme::FONT_SIZE_BODY)
    .font(theme::FONT_REGULAR)
    .style(move |_theme, status| theme::text_input_style(colors, status));

    let refresh = text_input(
        t(lang, "Refresh token", "Refresh token"),
        &state.refresh_token,
    )
    .secure(true)
    .on_input(LoginMessage::RefreshChanged)
    .padding([10.0, 12.0])
    .size(theme::FONT_SIZE_BODY)
    .font(theme::FONT_REGULAR)
    .style(move |_theme, status| theme::text_input_style(colors, status));

    let can_import = !state.busy
        && !state.access_token.trim().is_empty()
        && !state.refresh_token.trim().is_empty();

    let actions = row![
        button(vcenter(
            row![
                if state.busy {
                    spinner(16.0, spinner_angle, colors.on_accent)
                } else {
                    icon(Icon::Check, 16.0, colors.on_accent)
                },
                text(t(lang, "Simpan token", "Save tokens"))
                    .size(theme::FONT_SIZE_BODY)
                    .font(FONT_SEMIBOLD),
            ]
            .spacing(theme::SPACE_8)
            .align_y(Alignment::Center)
        ))
        .on_press_maybe(can_import.then_some(LoginMessage::ImportTokens))
        .height(theme::CONTROL_HEIGHT)
        .padding([0.0, 16.0])
        .style(move |_theme, status| theme::primary_button(colors, status)),
        button(vcenter(
            text(t(lang, "Kembali", "Back"))
                .size(theme::FONT_SIZE_BODY)
                .font(theme::FONT_SEMIBOLD)
        ))
        .on_press(LoginMessage::ShowDevice)
        .height(theme::CONTROL_HEIGHT)
        .padding([0.0, 14.0])
        .style(move |_theme, status| theme::secondary_button(colors, status)),
    ]
    .spacing(theme::SPACE_8);

    let mut content = column![description, space().height(theme::SPACE_4), access, refresh]
        .spacing(theme::SPACE_8);
    if let Some(error) = &state.error {
        content = content.push(error_banner(error, lang, colors));
    }
    content = content.push(actions);
    content.into()
}

fn error_banner<'a>(
    error: &'a Failure,
    lang: Language,
    colors: Colors,
) -> Element<'a, LoginMessage> {
    container(
        row![
            icon(Icon::AlertCircle, 18.0, colors.danger),
            text(error.message(lang))
                .size(theme::FONT_SIZE_CAPTION)
                .color(colors.text)
                .width(Fill),
        ]
        .spacing(theme::SPACE_8)
        .align_y(Alignment::Center),
    )
    .width(Fill)
    .padding(theme::SPACE_12)
    .style(move |_theme| theme::error_banner(colors))
    .into()
}

fn primary_button<'a>(
    label: &'a str,
    message: LoginMessage,
    colors: Colors,
    spinner_angle: f32,
    busy: bool,
) -> Element<'a, LoginMessage> {
    let content = container(
        row![
            if busy {
                spinner(16.0, spinner_angle, colors.on_accent)
            } else {
                icon(Icon::LogIn, 16.0, colors.on_accent)
            },
            text(label).size(theme::FONT_SIZE_BODY).font(FONT_SEMIBOLD),
        ]
        .spacing(theme::SPACE_8)
        .align_y(Alignment::Center),
    )
    .width(Fill)
    .height(Fill)
    .align_x(Alignment::Center)
    .align_y(Alignment::Center);

    button(content)
        .on_press_maybe((!busy).then_some(message))
        .width(Fill)
        .height(theme::CONTROL_HEIGHT)
        .padding([0.0, 16.0])
        .style(move |_theme, status| theme::primary_button(colors, status))
        .into()
}

fn ghost_button<'a>(
    label: &'a str,
    message: LoginMessage,
    colors: Colors,
) -> Element<'a, LoginMessage> {
    button(
        text(label)
            .size(theme::FONT_SIZE_CAPTION)
            .font(theme::FONT_REGULAR)
            .width(Fill)
            .align_x(Alignment::Center),
    )
    .on_press(message)
    .width(Fill)
    .padding([theme::SPACE_8, theme::SPACE_8])
    .style(move |_theme, status| theme::ghost_button(colors, status))
    .into()
}
