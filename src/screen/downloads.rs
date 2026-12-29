use std::collections::HashMap;
use std::path::PathBuf;

use iced::widget::{button, column, container, image, progress_bar, row, scrollable, space, text};
use iced::{Alignment, Element, Fill};

use crate::domain::{DownloadStatus, Language, Quality, QueueItem};
use crate::error::Failure;
use crate::i18n::{self, t};
use crate::theme::{self, Colors, FONT_BOLD, FONT_SEMIBOLD};
use crate::widget::{Icon, cover, icon, vcenter};

#[derive(Debug, Clone)]
pub enum DownloadsMessage {
    CancelOrRemove(String),
    Retry(String),
    OpenFolder(PathBuf),
    ClearFinished,
    GoHome,
}

pub struct ViewCtx<'a> {
    pub language: Language,
    pub colors: Colors,
    pub covers: &'a HashMap<String, image::Handle>,
}

pub fn view<'a>(queue: &'a [QueueItem], ctx: &ViewCtx<'a>) -> Element<'a, DownloadsMessage> {
    let c = ctx.colors;
    let has_finished = queue
        .iter()
        .any(|item| matches!(item.status, DownloadStatus::Done | DownloadStatus::Failed));

    let clear_action: Element<'a, DownloadsMessage> = if has_finished {
        button(vcenter(
            text(t(ctx.language, "Hapus yang selesai", "Clear finished"))
                .size(theme::FONT_SIZE_CAPTION)
                .font(FONT_SEMIBOLD),
        ))
        .on_press(DownloadsMessage::ClearFinished)
        .height(32.0)
        .padding([0.0, 12.0])
        .style(move |_theme, status| theme::ghost_button(c, status))
        .into()
    } else {
        space().into()
    };

    let header = row![
        text(t(ctx.language, "Unduhan", "Downloads"))
            .size(theme::FONT_SIZE_TITLE)
            .font(FONT_BOLD)
            .color(c.text)
            .width(Fill),
        clear_action,
    ]
    .align_y(Alignment::Center)
    .width(Fill);

    let body: Element<'a, DownloadsMessage> = if queue.is_empty() {
        container(
            column![
                icon(Icon::Download, 32.0, theme::with_alpha(c.text_muted, 0.65)),
                text(t(ctx.language, "Belum ada unduhan.", "No downloads yet."))
                    .size(theme::FONT_SIZE_SUBTITLE)
                    .font(FONT_SEMIBOLD)
                    .color(c.text),
                text(t(
                    ctx.language,
                    "Cari lagu atau tempel tautan album di Beranda untuk mulai.",
                    "Search for music or paste an album link on Home to get started.",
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
                .on_press(DownloadsMessage::GoHome)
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
        let rows: Vec<Element<'a, DownloadsMessage>> =
            queue.iter().map(|item| queue_row(item, ctx)).collect();
        scrollable(column(rows).spacing(theme::SPACE_12).padding(theme::pad(
            0.0,
            theme::SPACE_32,
            theme::SPACE_32,
            theme::SPACE_32,
        )))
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
        body,
    ]
    .width(Fill)
    .height(Fill)
    .into()
}

fn queue_row<'a>(item: &'a QueueItem, ctx: &ViewCtx<'a>) -> Element<'a, DownloadsMessage> {
    let c = ctx.colors;
    let url = item.cover_url.as_deref();
    let handle = url.and_then(|url| ctx.covers.get(url));

    let kind = i18n::kind_label(item.kind, ctx.language);
    let requested = i18n::quality_name(item.quality);
    let caption = format!("{kind} · {requested}");

    let mut details = column![
        text(&item.title)
            .size(theme::FONT_SIZE_BODY)
            .font(FONT_SEMIBOLD)
            .color(c.text)
            .width(Fill),
    ]
    .spacing(theme::SPACE_4)
    .width(Fill);
    if !item.subtitle.trim().is_empty() {
        details = details.push(
            text(&item.subtitle)
                .size(theme::FONT_SIZE_CAPTION)
                .color(c.text_muted)
                .width(Fill),
        );
    }
    details = details.push(
        text(caption)
            .size(theme::FONT_SIZE_CAPTION)
            .color(c.text_muted),
    );

    let status: Element<'a, DownloadsMessage> = match &item.status {
        DownloadStatus::Queued => row![
            icon(Icon::Clock, 15.0, c.text_muted),
            text(t(ctx.language, "Menunggu", "Queued"))
                .size(theme::FONT_SIZE_CAPTION)
                .color(c.text_muted),
        ]
        .spacing(theme::SPACE_4)
        .align_y(Alignment::Center)
        .into(),
        DownloadStatus::Downloading { progress } => column![
            progress_bar(0.0..=1.0, *progress)
                .girth(6.0)
                .length(Fill)
                .style(move |_theme| theme::progress_bar_style(c)),
            row![
                text(i18n::progress_text(
                    ctx.language,
                    item.done_tracks,
                    item.total_tracks,
                    item.current_track.as_deref()
                ))
                .size(theme::FONT_SIZE_CAPTION)
                .color(c.text_muted)
                .width(Fill),
                text(format!(
                    "{}%",
                    (progress.clamp(0.0, 1.0) * 100.0).round() as i32
                ))
                .size(theme::FONT_SIZE_CAPTION)
                .color(c.text_muted),
            ]
            .width(Fill),
        ]
        .spacing(theme::SPACE_4)
        .width(Fill)
        .into(),
        DownloadStatus::Done => {
            let label = done_text(ctx.language, item);
            row![
                icon(Icon::CircleCheck, 16.0, c.accent),
                text(label)
                    .size(theme::FONT_SIZE_CAPTION)
                    .color(c.text_muted),
            ]
            .spacing(theme::SPACE_4)
            .align_y(Alignment::Center)
            .into()
        }
        DownloadStatus::Failed => {
            let message = item
                .failure
                .as_ref()
                .unwrap_or(&Failure::Other(String::new()))
                .message(ctx.language);
            let mut status = column![
                row![
                    icon(Icon::AlertCircle, 16.0, c.danger),
                    text(message)
                        .size(theme::FONT_SIZE_CAPTION)
                        .color(c.text)
                        .width(Fill),
                ]
                .spacing(theme::SPACE_4)
                .align_y(Alignment::Center)
                .width(Fill)
            ]
            .spacing(theme::SPACE_4);
            if item.failed_tracks > 0 && item.total_tracks > 0 {
                status = status.push(
                    text(i18n::failed_tracks_text(
                        ctx.language,
                        item.failed_tracks,
                        item.total_tracks,
                    ))
                    .size(theme::FONT_SIZE_CAPTION)
                    .color(c.text_muted),
                );
            }
            status.into()
        }
    };

    details = details.push(status);

    let mut actions: Vec<Element<'a, DownloadsMessage>> = Vec::new();
    match item.status {
        DownloadStatus::Queued | DownloadStatus::Downloading { .. } => {
            actions.push(
                button(vcenter(
                    text(t(ctx.language, "Batalkan", "Cancel"))
                        .size(theme::FONT_SIZE_CAPTION)
                        .font(FONT_SEMIBOLD),
                ))
                .on_press(DownloadsMessage::CancelOrRemove(item.key.clone()))
                .height(32.0)
                .padding([0.0, 12.0])
                .style(move |_theme, status| theme::secondary_button(c, status))
                .into(),
            );
        }
        DownloadStatus::Failed => {
            actions.push(
                button(vcenter(
                    text(t(ctx.language, "Coba lagi", "Try again"))
                        .size(theme::FONT_SIZE_CAPTION)
                        .font(FONT_SEMIBOLD),
                ))
                .on_press(DownloadsMessage::Retry(item.key.clone()))
                .height(32.0)
                .padding([0.0, 12.0])
                .style(move |_theme, status| theme::secondary_button(c, status))
                .into(),
            );
        }
        DownloadStatus::Done => {}
    }
    if let Some(path) = &item.path
        && !matches!(
            item.status,
            DownloadStatus::Queued | DownloadStatus::Downloading { .. }
        )
    {
        {
            actions.push(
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
                .on_press(DownloadsMessage::OpenFolder(path.clone()))
                .height(32.0)
                .padding([0.0, 12.0])
                .style(move |_theme, status| theme::secondary_button(c, status))
                .into(),
            );
        }
    }
    if !matches!(
        item.status,
        DownloadStatus::Queued | DownloadStatus::Downloading { .. }
    ) {
        actions.push(
            button(vcenter(
                text(t(ctx.language, "Hapus", "Remove"))
                    .size(theme::FONT_SIZE_CAPTION)
                    .font(theme::FONT_REGULAR),
            ))
            .on_press(DownloadsMessage::CancelOrRemove(item.key.clone()))
            .height(32.0)
            .padding([0.0, 10.0])
            .style(move |_theme, status| theme::ghost_button(c, status))
            .into(),
        );
    }

    let action_row = row(actions)
        .spacing(theme::SPACE_4)
        .align_y(Alignment::Center);

    container(
        row![cover(handle, 56.0, 10.0, c), details, action_row,]
            .spacing(theme::SPACE_16)
            .align_y(Alignment::Center)
            .width(Fill),
    )
    .width(Fill)
    .padding(theme::SPACE_16)
    .style(move |_theme| theme::card(c))
    .into()
}

fn done_text(lang: Language, item: &QueueItem) -> String {
    let Some(actual) = item.actual_quality else {
        return t(lang, "Selesai", "Done").to_owned();
    };
    if actual < item.quality {
        let actual_name = i18n::quality_name(actual);
        let requested_name = i18n::quality_name(item.quality);
        match lang {
            Language::Indonesian => {
                format!("Selesai · {actual_name} ({requested_name} tidak tersedia)")
            }
            Language::English => format!("Done · {actual_name} ({requested_name} not available)"),
        }
    } else {
        match lang {
            Language::Indonesian => format!("Selesai · {}", i18n::quality_name(actual)),
            Language::English => format!("Done · {}", i18n::quality_name(actual)),
        }
    }
}

#[allow(dead_code)]
fn _quality_hint(quality: Quality) -> &'static str {
    i18n::quality_detail(quality)
}
