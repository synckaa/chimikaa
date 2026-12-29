use std::path::PathBuf;

use iced::widget::{button, column, container, row, scrollable, space, text, toggler};
use iced::{Alignment, Element, Fill, Length};

use crate::domain::{AuthData, AuthSource, Language, Quality, Settings, ThemePreference};
use crate::i18n::{self, t};
use crate::theme::{self, Colors, FONT_BOLD, FONT_SEMIBOLD};
use crate::widget::select::language_pick_list;
use crate::widget::{Icon, icon, quality_pick_list, spinner, theme_pick_list, vcenter};

#[derive(Debug, Clone)]
pub enum SettingsMessage {
    PickFolder,
    FolderPicked(Option<PathBuf>),
    OpenFolder,
    QualitySelected(Quality),
    SaveCoverToggled(bool),
    EmbedLyricsToggled(bool),
    ThemeSelected(ThemePreference),
    LanguageSelected(Language),
    LogoutPressed,
}

pub fn view<'a>(
    settings: &'a Settings,
    account: Option<&'a AuthData>,
    picking_folder: bool,
    colors: Colors,
    spinner_angle: f32,
) -> Element<'a, SettingsMessage> {
    let c = colors;
    let lang = settings.language;

    let header = column![
        text(t(lang, "Pengaturan", "Settings"))
            .size(theme::FONT_SIZE_TITLE)
            .font(FONT_BOLD)
            .color(c.text),
        text(t(
            lang,
            "Hanya pengaturan musik dan tampilan yang penting.",
            "Just the music and appearance settings that matter."
        ))
        .size(theme::FONT_SIZE_CAPTION)
        .color(c.text_muted),
    ]
    .spacing(theme::SPACE_4)
    .width(Fill);

    // ------------------------------------------------------------------ download
    let folder_path = settings.download_dir.display().to_string();
    let folder_info = column![
        text(t(lang, "Folder unduhan", "Download folder"))
            .size(theme::FONT_SIZE_BODY)
            .font(FONT_SEMIBOLD)
            .color(c.text),
        text(folder_path)
            .size(theme::FONT_SIZE_CAPTION)
            .color(c.text_muted)
            .width(Fill),
    ]
    .spacing(theme::SPACE_4)
    .width(Fill);

    let folder_actions = row![
        button(vcenter(
            row![
                if picking_folder {
                    spinner(14.0, spinner_angle, c.text)
                } else {
                    icon(Icon::FolderOpen, 14.0, c.text)
                },
                text(if picking_folder {
                    t(lang, "Memilih…", "Choosing…")
                } else {
                    t(lang, "Pilih folder", "Choose folder")
                })
                .size(theme::FONT_SIZE_CAPTION)
                .font(FONT_SEMIBOLD),
            ]
            .spacing(theme::SPACE_4)
            .align_y(Alignment::Center),
        ))
        .on_press_maybe((!picking_folder).then_some(SettingsMessage::PickFolder))
        .height(36.0)
        .padding([0.0, 12.0])
        .style(move |_theme, status| theme::secondary_button(c, status)),
        button(vcenter(
            text(t(lang, "Buka", "Open"))
                .size(theme::FONT_SIZE_CAPTION)
                .font(FONT_SEMIBOLD),
        ))
        .on_press(SettingsMessage::OpenFolder)
        .height(36.0)
        .padding([0.0, 12.0])
        .style(move |_theme, status| theme::ghost_button(c, status)),
    ]
    .spacing(theme::SPACE_4)
    .align_y(Alignment::Center);

    let folder_row = row![folder_info, folder_actions]
        .spacing(theme::SPACE_16)
        .align_y(Alignment::Center)
        .width(Fill);

    let quality_control = quality_pick_list(
        settings.default_quality,
        lang,
        c,
        Length::Fixed(136.0),
        SettingsMessage::QualitySelected,
    );
    let quality_desc = match lang {
        Language::Indonesian => format!(
            "Dipakai untuk unduhan baru. {} · otomatis turun bila Max tidak tersedia.",
            i18n::quality_detail(settings.default_quality)
        ),
        Language::English => format!(
            "Used for new downloads. {} · falls back automatically when Max is unavailable.",
            i18n::quality_detail(settings.default_quality)
        ),
    };
    let quality_row = setting_row(
        t(lang, "Kualitas default", "Default quality"),
        &quality_desc,
        quality_control,
        c,
    );

    let cover_row = setting_row(
        t(lang, "Simpan cover .jpg", "Save cover .jpg"),
        t(
            lang,
            "Cover tetap ditanam di file musik. Aktifkan ini untuk menyimpan cover.jpg di folder album.",
            "Cover art is always embedded in the music file. Turn this on to also save cover.jpg in the album folder.",
        ),
        toggler(settings.save_cover)
            .on_toggle(SettingsMessage::SaveCoverToggled)
            .style(move |_theme, status| theme::toggler_style(c, status))
            .into(),
        c,
    );

    let lyrics_row = setting_row(
        t(lang, "Tanam lirik + .lrc", "Embed lyrics + .lrc"),
        t(
            lang,
            "Menanam lirik ke metadata lagu dan menulis file .lrc di samping lagu.",
            "Embeds lyrics in the track metadata and writes a .lrc file next to the track.",
        ),
        toggler(settings.embed_lyrics)
            .on_toggle(SettingsMessage::EmbedLyricsToggled)
            .style(move |_theme, status| theme::toggler_style(c, status))
            .into(),
        c,
    );

    let download_card = section_card(
        t(lang, "Unduhan", "Downloads"),
        vec![folder_row.into(), quality_row, cover_row, lyrics_row],
        c,
    );

    // ----------------------------------------------------------------- appearance
    let theme_row = setting_row(
        t(lang, "Tema", "Theme"),
        t(
            lang,
            "Ikuti sistem, terang, atau gelap.",
            "Match the system, light, or dark.",
        ),
        theme_pick_list(
            settings.theme,
            lang,
            c,
            Length::Fixed(160.0),
            SettingsMessage::ThemeSelected,
        ),
        c,
    );
    let language_row = setting_row(
        t(lang, "Bahasa", "Language"),
        t(
            lang,
            "Bahasa antarmuka Chimikaa.",
            "Language of the Chimikaa interface.",
        ),
        language_pick_list(
            settings.language,
            c,
            Length::Fixed(180.0),
            SettingsMessage::LanguageSelected,
        ),
        c,
    );
    let appearance_card = section_card(
        t(lang, "Tampilan", "Appearance"),
        vec![theme_row, language_row],
        c,
    );

    // ---------------------------------------------------------------------- account
    let account_content: Element<'a, SettingsMessage> = match account {
        Some(account) => {
            let name = account
                .display_name
                .clone()
                .or_else(|| account.email.clone())
                .unwrap_or_else(|| account.user_id.clone());
            let source = match account.source {
                AuthSource::Device => t(
                    lang,
                    "Masuk lewat tautan verifikasi Tidal",
                    "Signed in with a Tidal verification link",
                ),
                AuthSource::Browser => t(
                    lang,
                    "Masuk lewat token browser",
                    "Signed in with browser tokens",
                ),
            };
            let details = column![
                text(name)
                    .size(theme::FONT_SIZE_BODY)
                    .font(FONT_SEMIBOLD)
                    .color(c.text),
                text(format!("{} · {}", source, account.country_code))
                    .size(theme::FONT_SIZE_CAPTION)
                    .color(c.text_muted),
            ]
            .spacing(theme::SPACE_4)
            .width(Fill);

            row![
                details,
                button(vcenter(
                    row![
                        icon(Icon::LogOut, 14.0, c.danger),
                        text(t(lang, "Keluar", "Sign out"))
                            .size(theme::FONT_SIZE_CAPTION)
                            .font(FONT_SEMIBOLD),
                    ]
                    .spacing(theme::SPACE_4)
                    .align_y(Alignment::Center),
                ))
                .on_press(SettingsMessage::LogoutPressed)
                .height(36.0)
                .padding([0.0, 12.0])
                .style(move |_theme, status| theme::danger_button(c, status)),
            ]
            .spacing(theme::SPACE_16)
            .align_y(Alignment::Center)
            .width(Fill)
            .into()
        }
        None => text(t(lang, "Belum masuk ke Tidal.", "Not signed in to Tidal."))
            .size(theme::FONT_SIZE_BODY)
            .color(c.text_muted)
            .into(),
    };
    let account_card = section_card(t(lang, "Akun", "Account"), vec![account_content], c);

    // ------------------------------------------------------------------------ about
    let about = column![
        row![
            icon(Icon::Info, 16.0, c.text_muted),
            text(format!("Chimikaa v{}", env!("CARGO_PKG_VERSION")))
                .size(theme::FONT_SIZE_BODY)
                .font(FONT_SEMIBOLD)
                .color(c.text),
        ]
        .spacing(theme::SPACE_8)
        .align_y(Alignment::Center),
        text(t(
            lang,
            "Untuk penggunaan pribadi. Tidak berafiliasi dengan Tidal.",
            "For personal use. Not affiliated with Tidal."
        ))
        .size(theme::FONT_SIZE_CAPTION)
        .color(c.text_muted),
    ]
    .spacing(theme::SPACE_4);

    let content = column![
        header,
        space().height(theme::SPACE_8),
        download_card,
        appearance_card,
        account_card,
        container(about)
            .width(Fill)
            .padding([theme::SPACE_8, theme::SPACE_4]),
    ]
    .spacing(theme::SPACE_24)
    .width(Fill);

    scrollable(container(content).padding(theme::pad(
        theme::SPACE_24,
        theme::SPACE_32,
        theme::SPACE_32,
        theme::SPACE_32,
    )))
    .height(Fill)
    .width(Fill)
    .style(move |theme, status| theme::scrollable_style(c, theme, status))
    .into()
}

fn section_card<'a>(
    title: &'a str,
    rows: Vec<Element<'a, SettingsMessage>>,
    colors: Colors,
) -> Element<'a, SettingsMessage> {
    container(
        column![
            text(title)
                .size(theme::FONT_SIZE_SUBTITLE)
                .font(FONT_SEMIBOLD)
                .color(colors.text),
            column(rows).spacing(theme::SPACE_16),
        ]
        .spacing(theme::SPACE_16)
        .width(Fill),
    )
    .width(Fill)
    .padding(theme::SPACE_24)
    .style(move |_theme| theme::card(colors))
    .into()
}

fn setting_row<'a>(
    title: &'a str,
    description: impl Into<String>,
    control: Element<'a, SettingsMessage>,
    colors: Colors,
) -> Element<'a, SettingsMessage> {
    let description = description.into();
    row![
        column![
            text(title)
                .size(theme::FONT_SIZE_BODY)
                .font(FONT_SEMIBOLD)
                .color(colors.text),
            text(description)
                .size(theme::FONT_SIZE_CAPTION)
                .color(colors.text_muted)
                .width(Fill),
        ]
        .spacing(theme::SPACE_4)
        .width(Fill),
        control,
    ]
    .spacing(theme::SPACE_24)
    .align_y(Alignment::Center)
    .width(Fill)
    .into()
}
