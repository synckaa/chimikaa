use std::collections::HashMap;
use std::path::PathBuf;

use iced::widget::{button, column, container, image, row, scrollable, space, text};
use iced::{Alignment, Element, Fill};

use crate::domain::{HistoryEntry, Language};
use crate::i18n::{self, t};
use crate::theme::{self, Colors, FONT_BOLD, FONT_SEMIBOLD};
use crate::widget::{Icon, cover, icon, vcenter};

#[derive(Debug, Clone)]
pub enum CollectionMessage {
    OpenFolder(PathBuf),
    ClearHistory,
    GoHome,
}

pub struct ViewCtx<'a> {
    pub language: Language,
    pub colors: Colors,
    pub covers: &'a HashMap<String, image::Handle>,
}

pub fn view<'a>(history: &'a [HistoryEntry], ctx: &ViewCtx<'a>) -> Element<'a, CollectionMessage> {
    let c = ctx.colors;
    let clear_action: Element<'a, CollectionMessage> = if history.is_empty() {
        space().into()
    } else {
        button(vcenter(
            text(t(ctx.language, "Hapus riwayat", "Clear history"))
                .size(theme::FONT_SIZE_CAPTION)
                .font(FONT_SEMIBOLD),
        ))
        .on_press(CollectionMessage::ClearHistory)
        .height(32.0)
        .padding([0.0, 12.0])
        .style(move |_theme, status| theme::ghost_button(c, status))
        .into()
    };

    let header = row![
        column![
            text(t(ctx.language, "Koleksi", "Collection"))
                .size(theme::FONT_SIZE_TITLE)
                .font(FONT_BOLD)
                .color(c.text),
            text(t(
                ctx.language,
                "Riwayat unduhan yang selesai.",
                "History of completed downloads."
            ))
            .size(theme::FONT_SIZE_CAPTION)
            .color(c.text_muted),
        ]
        .spacing(theme::SPACE_4)
        .width(Fill),
        clear_action,
    ]
    .align_y(Alignment::Center)
    .width(Fill);

    let body: Element<'a, CollectionMessage> = if history.is_empty() {
        container(
            column![
                icon(Icon::Library, 32.0, theme::with_alpha(c.text_muted, 0.65)),
                text(t(
                    ctx.language,
                    "Belum ada riwayat unduhan.",
                    "No download history yet."
                ))
                .size(theme::FONT_SIZE_SUBTITLE)
                .font(FONT_SEMIBOLD)
                .color(c.text),
                text(t(
                    ctx.language,
                    "Unduhan yang selesai akan tercatat di sini.",
                    "Completed downloads will be listed here."
                ))
                .size(theme::FONT_SIZE_BODY)
                .color(c.text_muted)
                .align_x(Alignment::Center),
                space().height(theme::SPACE_4),
                button(vcenter(
                    text(t(ctx.language, "Ke Beranda", "Go to Home"))
                        .size(theme::FONT_SIZE_BODY)
                        .font(FONT_SEMIBOLD),
                ))
                .on_press(CollectionMessage::GoHome)
                .height(theme::CONTROL_HEIGHT)
                .padding([0.0, 16.0])
                .style(move |_theme, status| theme::secondary_button(c, status)),
            ]
            .spacing(theme::SPACE_8)
            .align_x(Alignment::Center)
            .width(Fill),
        )
        .width(Fill)
        .padding([theme::SPACE_32, theme::SPACE_32])
        .into()
    } else {
        let rows: Vec<Element<'a, CollectionMessage>> = history
            .iter()
            .map(|entry| history_row(entry, ctx))
            .collect();
        scrollable(
            container(column(rows).spacing(theme::SPACE_4))
                .width(Fill)
                .padding(theme::SPACE_8)
                .style(move |_theme| theme::card(c)),
        )
        .height(Fill)
        .width(Fill)
        .style(move |theme, status| theme::scrollable_style(c, theme, status))
        .into()
    };

    column![
        container(header).padding(theme::pad(
            theme::SPACE_24,
            theme::SPACE_32,
            theme::SPACE_16,
            theme::SPACE_32,
        )),
        container(body).padding(theme::pad(
            0.0,
            theme::SPACE_32,
            theme::SPACE_32,
            theme::SPACE_32,
        )),
    ]
    .width(Fill)
    .height(Fill)
    .into()
}

fn history_row<'a>(entry: &'a HistoryEntry, ctx: &ViewCtx<'a>) -> Element<'a, CollectionMessage> {
    let c = ctx.colors;
    let url = entry.cover_url.as_deref();
    let handle = url.and_then(|url| ctx.covers.get(url));

    let mut meta = vec![
        i18n::kind_label(entry.kind, ctx.language).to_owned(),
        i18n::format_date(entry.completed_at, ctx.language),
    ];
    if let Some(quality) = entry.quality {
        meta.insert(1, i18n::quality_name(quality).to_owned());
    }

    let mut info = column![
        text(&entry.title)
            .size(theme::FONT_SIZE_BODY)
            .font(FONT_SEMIBOLD)
            .color(c.text)
            .width(Fill),
    ]
    .spacing(theme::SPACE_4)
    .width(Fill);
    if !entry.subtitle.trim().is_empty() {
        info = info.push(
            text(&entry.subtitle)
                .size(theme::FONT_SIZE_CAPTION)
                .color(c.text_muted)
                .width(Fill),
        );
    }
    info = info.push(
        text(meta.join(" · "))
            .size(theme::FONT_SIZE_CAPTION)
            .color(c.text_muted),
    );

    let mut actions = row![].spacing(theme::SPACE_4).align_y(Alignment::Center);
    if let Some(path) = &entry.path {
        actions = actions.push(
            button(vcenter(
                row![
                    icon(Icon::FolderOpen, 14.0, c.text_muted),
                    text(t(ctx.language, "Buka folder", "Open folder"))
                        .size(theme::FONT_SIZE_CAPTION)
                        .font(FONT_SEMIBOLD),
                ]
                .spacing(theme::SPACE_4)
                .align_y(Alignment::Center),
            ))
            .on_press(CollectionMessage::OpenFolder(path.clone()))
            .height(32.0)
            .padding([0.0, 12.0])
            .style(move |_theme, status| theme::secondary_button(c, status)),
        );
    }

    row![cover(handle, 44.0, 10.0, c), info, actions,]
        .spacing(theme::SPACE_12)
        .align_y(Alignment::Center)
        .padding([theme::SPACE_8, theme::SPACE_8])
        .width(Fill)
        .into()
}
