use std::collections::HashMap;

use iced::widget::{button, column, container, image, row, scrollable, space, text, text_input};
use iced::{Alignment, Element, Fill, Length};

use crate::domain::{
    Album, AlbumDetail, ArtistDetail, BrowseItem, BrowseSection, DownloadRequest, DownloadStatus,
    HomePage, Language, MixDetail, PlaylistDetail, Quality, QueueItem, ResourceKind, ResourceRef,
    SearchResults, SectionKey, Track, cover_url,
};
use crate::error::Failure;
use crate::i18n::{self, t};
use crate::theme::{self, Colors, FONT_BOLD, FONT_REGULAR, FONT_SEMIBOLD};
use crate::widget::{Icon, cover, icon, quality_pick_list, spinner, vcenter};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HomeTab {
    Trends,
    Mixes,
    Playlists,
    Favorites,
}

impl HomeTab {
    pub const ALL: [Self; 4] = [Self::Trends, Self::Mixes, Self::Playlists, Self::Favorites];

    pub fn label(self, lang: Language) -> &'static str {
        match self {
            Self::Trends => t(lang, "Tren", "Trends"),
            Self::Mixes => t(lang, "Mix Saya", "My Mixes"),
            Self::Playlists => t(lang, "Playlist Saya", "My Playlists"),
            Self::Favorites => t(lang, "Favorit", "Favorites"),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Load<T> {
    Idle,
    Loading,
    Loaded(T),
    Failed(Failure),
}

impl<T> Load<T> {
    pub fn is_loading(&self) -> bool {
        matches!(self, Self::Loading)
    }
}

#[derive(Debug, Clone)]
pub enum TabData {
    Trends(HomePage),
    Mixes(HomePage),
    Playlists(BrowseSection),
    Favorites(HomePage),
}

#[derive(Debug, Clone)]
pub struct SearchState {
    pub query: String,
    pub result: Load<Vec<BrowseSection>>,
}

#[allow(clippy::large_enum_variant)] // loaded once per detail screen
#[derive(Debug, Clone)]
pub enum DetailContent {
    Album(AlbumDetail),
    Artist(ArtistDetail),
    Playlist(PlaylistDetail),
    Mix(MixDetail),
    Track { track: Track, album: Album },
}

#[derive(Debug, Clone)]
pub struct DetailState {
    pub resource: ResourceRef,
    pub content: Load<DetailContent>,
}

#[allow(clippy::large_enum_variant)] // UI messages are short-lived
#[derive(Debug, Clone)]
pub enum HomeMessage {
    QueryChanged(String),
    SubmitSearch,
    ClearSearch,
    TabSelected(HomeTab),
    QualitySelected(Quality),
    RetryTab,
    RetrySearch,
    RetryDetail,
    Back,
    OpenItem(BrowseItem),
    OpenResource(ResourceRef),
    Download(DownloadRequest),
    GoDownloads,
    TabLoaded {
        tab: HomeTab,
        result: Result<TabData, Failure>,
    },
    SearchLoaded(Result<SearchResults, Failure>),
    DetailLoaded {
        resource: ResourceRef,
        result: Result<DetailContent, Failure>,
    },
}

#[derive(Debug, Clone)]
pub struct HomeState {
    pub query: String,
    pub tab: HomeTab,
    pub trends: Load<HomePage>,
    pub mixes: Load<HomePage>,
    pub playlists: Load<BrowseSection>,
    pub favorites: Load<HomePage>,
    pub search: Option<SearchState>,
    pub details: Vec<DetailState>,
}

impl Default for HomeState {
    fn default() -> Self {
        Self {
            query: String::new(),
            tab: HomeTab::Trends,
            trends: Load::Idle,
            mixes: Load::Idle,
            playlists: Load::Idle,
            favorites: Load::Idle,
            search: None,
            details: Vec::new(),
        }
    }
}

impl HomeState {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn is_loading(&self) -> bool {
        self.trends.is_loading()
            || self.mixes.is_loading()
            || self.playlists.is_loading()
            || self.favorites.is_loading()
            || self
                .search
                .as_ref()
                .is_some_and(|search| search.result.is_loading())
            || self
                .details
                .last()
                .is_some_and(|detail| detail.content.is_loading())
    }

    pub fn apply_tab_data(&mut self, tab: HomeTab, result: Result<TabData, Failure>) {
        match tab {
            HomeTab::Trends => {
                self.trends = match result {
                    Ok(TabData::Trends(page)) => Load::Loaded(page),
                    Ok(_) => Load::Failed(Failure::Other("unexpected tab data".into())),
                    Err(error) => Load::Failed(error),
                }
            }
            HomeTab::Mixes => {
                self.mixes = match result {
                    Ok(TabData::Mixes(page)) => Load::Loaded(page),
                    Ok(_) => Load::Failed(Failure::Other("unexpected tab data".into())),
                    Err(error) => Load::Failed(error),
                }
            }
            HomeTab::Playlists => {
                self.playlists = match result {
                    Ok(TabData::Playlists(section)) => Load::Loaded(section),
                    Ok(_) => Load::Failed(Failure::Other("unexpected tab data".into())),
                    Err(error) => Load::Failed(error),
                }
            }
            HomeTab::Favorites => {
                self.favorites = match result {
                    Ok(TabData::Favorites(page)) => Load::Loaded(page),
                    Ok(_) => Load::Failed(Failure::Other("unexpected tab data".into())),
                    Err(error) => Load::Failed(error),
                }
            }
        }
    }
}

pub struct ViewCtx<'a> {
    pub language: Language,
    pub colors: Colors,
    pub covers: &'a HashMap<String, image::Handle>,
    pub queue: &'a [QueueItem],
    pub quality: Quality,
    pub spinner_angle: f32,
}

pub fn view<'a>(state: &'a HomeState, ctx: &ViewCtx<'a>) -> Element<'a, HomeMessage> {
    if let Some(detail) = state.details.last() {
        detail_view(detail, ctx)
    } else {
        let content = if let Some(search) = &state.search {
            search_view(search, ctx)
        } else {
            browse_view(state, ctx)
        };
        column![top_bar(state, ctx), content]
            .width(Fill)
            .height(Fill)
            .into()
    }
}

// ------------------------------------------------------------------ browse

fn top_bar<'a>(state: &'a HomeState, ctx: &ViewCtx<'a>) -> Element<'a, HomeMessage> {
    let c = ctx.colors;
    let search = text_input(
        t(
            ctx.language,
            "Cari lagu, album, artis, atau tempel tautan Tidal",
            "Search songs, albums, artists, or paste a Tidal link",
        ),
        &state.query,
    )
    .on_input(HomeMessage::QueryChanged)
    .on_submit(HomeMessage::SubmitSearch)
    .padding([10.0, 14.0])
    .size(theme::FONT_SIZE_BODY)
    .font(FONT_REGULAR)
    .style(move |_theme, status| theme::text_input_style(c, status));

    let quality = quality_pick_list(
        ctx.quality,
        ctx.language,
        c,
        Length::Fixed(120.0),
        HomeMessage::QualitySelected,
    );

    container(
        row![container(search).width(Fill), quality]
            .spacing(theme::SPACE_12)
            .align_y(Alignment::Center),
    )
    .width(Fill)
    .padding([theme::SPACE_24, theme::SPACE_32])
    .into()
}

fn browse_view<'a>(state: &'a HomeState, ctx: &ViewCtx<'a>) -> Element<'a, HomeMessage> {
    let c = ctx.colors;
    let tabs = row(HomeTab::ALL
        .iter()
        .map(|tab| tab_item(*tab, state.tab == *tab, ctx)))
    .spacing(theme::SPACE_24)
    .width(Fill);

    let body = match state.tab {
        HomeTab::Trends => page_content(&state.trends, ctx),
        HomeTab::Mixes => page_content(&state.mixes, ctx),
        HomeTab::Favorites => page_content(&state.favorites, ctx),
        HomeTab::Playlists => match &state.playlists {
            Load::Idle | Load::Loading => loading_state(
                ctx,
                t(ctx.language, "Memuat playlist…", "Loading playlists…"),
            ),
            Load::Failed(error) => error_state(
                error,
                t(ctx.language, "Coba lagi", "Try again"),
                HomeMessage::RetryTab,
                ctx,
            ),
            Load::Loaded(section) if section.items.is_empty() => empty_state(
                Icon::ListMusic,
                t(ctx.language, "Belum ada playlist", "No playlists yet"),
                t(
                    ctx.language,
                    "Playlist yang kamu buat atau sukai akan muncul di sini.",
                    "Playlists you create or like will appear here.",
                ),
                ctx,
            ),
            Load::Loaded(section) => sections_content(std::slice::from_ref(section), ctx),
        },
    };

    column![
        container(tabs).padding([0.0, theme::SPACE_32]),
        scrollable(body)
            .height(Fill)
            .width(Fill)
            .style(move |theme, status| theme::scrollable_style(c, theme, status)),
    ]
    .width(Fill)
    .height(Fill)
    .into()
}

fn tab_item<'a>(tab: HomeTab, active: bool, ctx: &ViewCtx<'a>) -> Element<'a, HomeMessage> {
    let c = ctx.colors;
    let label = button(
        text(tab.label(ctx.language))
            .size(theme::FONT_SIZE_BODY)
            .font(if active { FONT_SEMIBOLD } else { FONT_REGULAR }),
    )
    .on_press(HomeMessage::TabSelected(tab))
    .padding([theme::SPACE_8, 0.0])
    .style(move |_theme, status| {
        let mut style = theme::ghost_button(c, status);
        style.text_color = if active { c.text } else { c.text_muted };
        style.background = None;
        style
    });

    let underline = container(space())
        .height(2.0)
        .width(Fill)
        .style(move |_theme| iced::widget::container::Style {
            background: Some(if active { c.accent } else { c.bg }.into()),
            border: iced::Border {
                radius: 1.0.into(),
                ..Default::default()
            },
            ..Default::default()
        });

    column![label, underline]
        .spacing(theme::SPACE_4)
        .width(Length::Shrink)
        .into()
}

fn page_content<'a>(load: &'a Load<HomePage>, ctx: &ViewCtx<'a>) -> Element<'a, HomeMessage> {
    match load {
        Load::Idle | Load::Loading => loading_state(
            ctx,
            t(ctx.language, "Memuat dari Tidal…", "Loading from Tidal…"),
        ),
        Load::Failed(error) => error_state(
            error,
            t(ctx.language, "Coba lagi", "Try again"),
            HomeMessage::RetryTab,
            ctx,
        ),
        Load::Loaded(page) if page.sections.is_empty() => empty_state(
            Icon::Music,
            t(ctx.language, "Belum ada konten", "Nothing here yet"),
            t(
                ctx.language,
                "Konten Tidal untuk bagian ini belum tersedia.",
                "Tidal has no content for this section yet.",
            ),
            ctx,
        ),
        Load::Loaded(page) => sections_content(&page.sections, ctx),
    }
}

fn search_view<'a>(search: &'a SearchState, ctx: &ViewCtx<'a>) -> Element<'a, HomeMessage> {
    let c = ctx.colors;
    let heading = row![
        column![
            text(t(ctx.language, "Hasil pencarian", "Search results"))
                .size(theme::FONT_SIZE_SUBTITLE)
                .font(FONT_SEMIBOLD)
                .color(c.text),
            text(format!("“{}”", search.query))
                .size(theme::FONT_SIZE_CAPTION)
                .color(c.text_muted),
        ]
        .spacing(theme::SPACE_4)
        .width(Fill),
        button(vcenter(
            text(t(ctx.language, "Tutup", "Close"))
                .size(theme::FONT_SIZE_CAPTION)
                .font(FONT_REGULAR),
        ))
        .on_press(HomeMessage::ClearSearch)
        .height(32.0)
        .padding([0.0, 12.0])
        .style(move |_theme, status| theme::ghost_button(c, status)),
    ]
    .align_y(Alignment::Center)
    .width(Fill);

    let body = match &search.result {
        Load::Idle | Load::Loading => loading_state(
            ctx,
            t(ctx.language, "Mencari di Tidal…", "Searching Tidal…"),
        ),
        Load::Failed(error) => error_state(
            error,
            t(ctx.language, "Coba lagi", "Try again"),
            HomeMessage::RetrySearch,
            ctx,
        ),
        Load::Loaded(sections) => {
            if sections.is_empty() {
                empty_state(
                    Icon::Search,
                    t(ctx.language, "Tidak ada hasil", "No results"),
                    t(
                        ctx.language,
                        "Coba kata kunci lain atau tempel tautan Tidal.",
                        "Try another keyword or paste a Tidal link.",
                    ),
                    ctx,
                )
            } else {
                sections_content(sections, ctx)
            }
        }
    };

    scrollable(
        column![heading, space().height(theme::SPACE_16), body].padding([0.0, theme::SPACE_32]),
    )
    .height(Fill)
    .width(Fill)
    .style(move |theme, status| theme::scrollable_style(c, theme, status))
    .into()
}

pub fn search_sections(results: &SearchResults, lang: Language) -> Vec<BrowseSection> {
    let mut sections = Vec::new();
    if !results.albums.items.is_empty() {
        sections.push(BrowseSection {
            key: SectionKey::Api,
            title: t(lang, "Album", "Albums").into(),
            items: results
                .albums
                .items
                .iter()
                .cloned()
                .map(BrowseItem::Album)
                .collect(),
            total: results.albums.total_number_of_items,
            ..BrowseSection::default()
        });
    }
    if !results.artists.items.is_empty() {
        sections.push(BrowseSection {
            key: SectionKey::Api,
            title: t(lang, "Artis", "Artists").into(),
            items: results
                .artists
                .items
                .iter()
                .cloned()
                .map(BrowseItem::Artist)
                .collect(),
            total: results.artists.total_number_of_items,
            ..BrowseSection::default()
        });
    }
    if !results.tracks.items.is_empty() {
        sections.push(BrowseSection {
            key: SectionKey::Api,
            title: t(lang, "Lagu", "Tracks").into(),
            items: results
                .tracks
                .items
                .iter()
                .cloned()
                .map(BrowseItem::Track)
                .collect(),
            total: results.tracks.total_number_of_items,
            ..BrowseSection::default()
        });
    }
    if !results.playlists.items.is_empty() {
        sections.push(BrowseSection {
            key: SectionKey::Api,
            title: t(lang, "Playlist", "Playlists").into(),
            items: results
                .playlists
                .items
                .iter()
                .cloned()
                .map(BrowseItem::Playlist)
                .collect(),
            total: results.playlists.total_number_of_items,
            ..BrowseSection::default()
        });
    }
    sections
}

fn sections_content<'a>(
    sections: &'a [BrowseSection],
    ctx: &ViewCtx<'a>,
) -> Element<'a, HomeMessage> {
    let mut blocks: Vec<Element<'a, HomeMessage>> = Vec::new();
    for section in sections {
        if section.items.is_empty() {
            continue;
        }
        blocks.push(section_block(section, ctx));
    }
    if blocks.is_empty() {
        return empty_state(
            Icon::Music,
            t(ctx.language, "Belum ada konten", "Nothing here yet"),
            t(
                ctx.language,
                "Coba bagian lain atau cari di Tidal.",
                "Try another section or search Tidal.",
            ),
            ctx,
        );
    }
    container(column(blocks).spacing(theme::SPACE_32).padding(theme::pad(
        0.0,
        theme::SPACE_32,
        theme::SPACE_32,
        theme::SPACE_32,
    )))
    .width(Fill)
    .into()
}

fn section_block<'a>(section: &'a BrowseSection, ctx: &ViewCtx<'a>) -> Element<'a, HomeMessage> {
    let c = ctx.colors;
    let title = i18n::section_title(section.key, &section.title, ctx.language);
    let mut content = column![].spacing(theme::SPACE_12);
    if !title.is_empty() {
        content = content.push(
            text(title)
                .size(theme::FONT_SIZE_SUBTITLE)
                .font(FONT_SEMIBOLD)
                .color(c.text),
        );
    }

    let has_tracks = section
        .items
        .iter()
        .any(|item| matches!(item, BrowseItem::Track(_)));
    if has_tracks {
        let mut cards: Vec<Element<'a, HomeMessage>> = Vec::new();
        let mut tracks: Vec<Element<'a, HomeMessage>> = Vec::new();
        for item in &section.items {
            match item {
                BrowseItem::Track(track) => {
                    tracks.push(track_row(track, None, ctx));
                }
                other => cards.push(browse_card(other, ctx)),
            }
        }
        if !cards.is_empty() {
            content = content.push(row(cards).spacing(theme::SPACE_16).wrap());
        }
        if !tracks.is_empty() {
            content = content.push(column(tracks).spacing(theme::SPACE_4));
        }
    } else {
        let cards: Vec<Element<'a, HomeMessage>> = section
            .items
            .iter()
            .map(|item| browse_card(item, ctx))
            .collect();
        content = content.push(row(cards).spacing(theme::SPACE_16).wrap());
    }

    content.into()
}

fn browse_card<'a>(item: &'a BrowseItem, ctx: &ViewCtx<'a>) -> Element<'a, HomeMessage> {
    let subtitle = {
        let subtitle = item.subtitle();
        if subtitle.trim().is_empty() {
            i18n::kind_label(item.kind(), ctx.language).to_owned()
        } else {
            subtitle
        }
    };
    info_card(
        item.title().to_owned(),
        subtitle,
        item.cover_url(320),
        HomeMessage::OpenItem(item.clone()),
        ctx,
    )
}

fn album_card<'a>(album: &'a Album, ctx: &ViewCtx<'a>) -> Element<'a, HomeMessage> {
    let subtitle = {
        let artist = album.artist_name();
        if artist.trim().is_empty() {
            t(ctx.language, "Album", "Album").to_owned()
        } else {
            artist
        }
    };
    info_card(
        album.title.clone(),
        subtitle,
        album.cover.as_deref().and_then(|id| cover_url(id, 320)),
        HomeMessage::OpenItem(BrowseItem::Album(album.clone())),
        ctx,
    )
}

fn info_card<'a>(
    title: String,
    subtitle: String,
    cover_url_opt: Option<String>,
    message: HomeMessage,
    ctx: &ViewCtx<'a>,
) -> Element<'a, HomeMessage> {
    let c = ctx.colors;
    let handle = cover_handle(ctx.covers, cover_url_opt.as_deref());
    button(
        column![
            cover(handle, 168.0, theme::RADIUS_COVER, c),
            space().height(theme::SPACE_8),
            text(title)
                .size(theme::FONT_SIZE_BODY)
                .font(FONT_SEMIBOLD)
                .color(c.text)
                .width(Fill),
            text(subtitle)
                .size(theme::FONT_SIZE_CAPTION)
                .color(c.text_muted)
                .width(Fill),
        ]
        .spacing(theme::SPACE_4)
        .width(Fill),
    )
    .on_press(message)
    .width(Length::Fixed(176.0))
    .padding(theme::SPACE_4)
    .style(move |_theme, status| card_button_style(c, status))
    .into()
}

fn track_row<'a>(
    track: &'a Track,
    fallback_album: Option<&'a Album>,
    ctx: &ViewCtx<'a>,
) -> Element<'a, HomeMessage> {
    let c = ctx.colors;
    let cover_id = track
        .album
        .cover
        .as_deref()
        .filter(|id| !id.trim().is_empty())
        .or_else(|| fallback_album.and_then(|album| album.cover.as_deref()));
    let url = cover_id.and_then(|id| cover_url(id, 320));
    let handle = cover_handle(ctx.covers, url.as_deref());

    let embedded_title = track.album.title.clone();
    let album_title = if embedded_title.trim().is_empty() {
        fallback_album
            .map(|album| album.title.clone())
            .filter(|title| !title.trim().is_empty())
    } else {
        Some(embedded_title)
    };
    let artist = track.display_artists();
    let subtitle = match album_title {
        Some(album) if !artist.is_empty() => format!("{artist} — {album}"),
        Some(album) => album,
        None => artist,
    };
    let duration = track.duration.map(i18n::duration_text).unwrap_or_default();
    let title = track.title_version();
    let open =
        HomeMessage::OpenResource(ResourceRef::new(ResourceKind::Track, track.id.to_string()));

    let title_area = button(
        column![
            text(title)
                .size(theme::FONT_SIZE_BODY)
                .font(FONT_SEMIBOLD)
                .color(c.text)
                .width(Fill),
            text(subtitle)
                .size(theme::FONT_SIZE_CAPTION)
                .color(c.text_muted)
                .width(Fill),
        ]
        .spacing(2.0)
        .width(Fill)
        .align_x(iced::Left),
    )
    .on_press(open)
    .width(Fill)
    .padding([theme::SPACE_4, theme::SPACE_8])
    .style(move |_theme, status| row_button_style(c, status));

    row![
        cover(handle, 44.0, 10.0, c),
        title_area,
        text(duration)
            .size(theme::FONT_SIZE_CAPTION)
            .color(c.text_muted)
            .width(Length::Fixed(44.0)),
        track_download_control(track, cover_id, ctx),
    ]
    .spacing(theme::SPACE_12)
    .align_y(Alignment::Center)
    .padding([theme::SPACE_4, 0.0])
    .into()
}

fn track_download_control<'a>(
    track: &'a Track,
    cover_id: Option<&'a str>,
    ctx: &ViewCtx<'a>,
) -> Element<'a, HomeMessage> {
    let c = ctx.colors;
    let key = format!("track:{}", track.id);
    let status = ctx
        .queue
        .iter()
        .rev()
        .find(|item| item.key == key)
        .map(|item| item.status.clone());

    match status {
        Some(DownloadStatus::Downloading { .. }) => row![
            spinner(14.0, ctx.spinner_angle, c.accent),
            text(t(ctx.language, "Mengunduh…", "Downloading…"))
                .size(theme::FONT_SIZE_CAPTION)
                .color(c.text_muted),
        ]
        .spacing(theme::SPACE_4)
        .align_y(Alignment::Center)
        .into(),
        Some(DownloadStatus::Queued) => row![
            icon(Icon::Clock, 14.0, c.text_muted),
            text(t(ctx.language, "Di antrean", "Queued"))
                .size(theme::FONT_SIZE_CAPTION)
                .color(c.text_muted),
        ]
        .spacing(theme::SPACE_4)
        .align_y(Alignment::Center)
        .into(),
        Some(DownloadStatus::Done) => row![
            icon(Icon::CircleCheck, 16.0, c.accent),
            text(t(ctx.language, "Selesai", "Done"))
                .size(theme::FONT_SIZE_CAPTION)
                .color(c.text_muted),
        ]
        .spacing(theme::SPACE_4)
        .align_y(Alignment::Center)
        .into(),
        _ => button(vcenter(
            row![
                icon(Icon::Download, 14.0, c.text_muted),
                text(t(ctx.language, "Unduh", "Download"))
                    .size(theme::FONT_SIZE_CAPTION)
                    .font(FONT_SEMIBOLD),
            ]
            .spacing(theme::SPACE_4)
            .align_y(Alignment::Center),
        ))
        .on_press(HomeMessage::Download(track_request(track, cover_id)))
        .height(32.0)
        .padding([0.0, 10.0])
        .style(move |_theme, status| theme::secondary_button(c, status))
        .into(),
    }
}

fn track_request(track: &Track, cover_id: Option<&str>) -> DownloadRequest {
    DownloadRequest {
        resource: ResourceRef::new(ResourceKind::Track, track.id.to_string()),
        title: track.title_version(),
        subtitle: track.display_artists(),
        cover_url: cover_id.and_then(|id| cover_url(id, 640)),
    }
}

// ------------------------------------------------------------------ detail

fn detail_view<'a>(detail: &'a DetailState, ctx: &ViewCtx<'a>) -> Element<'a, HomeMessage> {
    let c = ctx.colors;
    let back = button(vcenter(
        row![
            icon(Icon::ArrowLeft, 16.0, c.text_muted),
            text(t(ctx.language, "Kembali", "Back")).size(theme::FONT_SIZE_CAPTION),
        ]
        .spacing(theme::SPACE_4)
        .align_y(Alignment::Center),
    ))
    .on_press(HomeMessage::Back)
    .height(32.0)
    .padding([0.0, 10.0])
    .style(move |_theme, status| theme::ghost_button(c, status));

    let body = match &detail.content {
        Load::Idle | Load::Loading => loading_state(
            ctx,
            t(ctx.language, "Memuat dari Tidal…", "Loading from Tidal…"),
        ),
        Load::Failed(error) => error_state(
            error,
            t(ctx.language, "Coba lagi", "Try again"),
            HomeMessage::RetryDetail,
            ctx,
        ),
        Load::Loaded(content) => detail_content(content, ctx),
    };

    column![
        container(back).padding(theme::pad(
            theme::SPACE_24,
            theme::SPACE_32,
            theme::SPACE_8,
            theme::SPACE_32,
        )),
        scrollable(container(body).padding(theme::pad(
            0.0,
            theme::SPACE_32,
            theme::SPACE_32,
            theme::SPACE_32,
        )))
        .height(Fill)
        .width(Fill)
        .style(move |theme, status| theme::scrollable_style(c, theme, status)),
    ]
    .width(Fill)
    .height(Fill)
    .into()
}

fn detail_content<'a>(content: &'a DetailContent, ctx: &ViewCtx<'a>) -> Element<'a, HomeMessage> {
    match content {
        DetailContent::Album(detail) => album_detail(detail, ctx),
        DetailContent::Artist(detail) => artist_detail(detail, ctx),
        DetailContent::Playlist(detail) => playlist_detail(detail, ctx),
        DetailContent::Mix(detail) => mix_detail(detail, ctx),
        DetailContent::Track { track, album } => track_detail(track, album, ctx),
    }
}

fn header_block<'a>(
    cover_handle_value: Option<&'a image::Handle>,
    kind: String,
    title: String,
    subtitle: String,
    meta: String,
    request: DownloadRequest,
    ctx: &ViewCtx<'a>,
) -> Element<'a, HomeMessage> {
    let c = ctx.colors;
    let mut info = column![
        text(kind)
            .size(theme::FONT_SIZE_CAPTION)
            .color(c.text_muted),
        text(title)
            .size(theme::FONT_SIZE_TITLE)
            .font(FONT_BOLD)
            .color(c.text),
    ]
    .spacing(theme::SPACE_4);
    if !subtitle.trim().is_empty() {
        info = info.push(
            text(subtitle)
                .size(theme::FONT_SIZE_BODY)
                .color(c.text_muted),
        );
    }
    if !meta.trim().is_empty() {
        info = info.push(
            text(meta)
                .size(theme::FONT_SIZE_CAPTION)
                .color(c.text_muted),
        );
    }
    info = info.push(space().height(theme::SPACE_8));
    info = info.push(detail_download_control(request, ctx));

    row![
        cover(cover_handle_value, 176.0, theme::RADIUS_COVER, c),
        container(info).width(Fill),
    ]
    .spacing(theme::SPACE_24)
    .align_y(Alignment::Start)
    .into()
}

fn detail_download_control<'a>(
    request: DownloadRequest,
    ctx: &ViewCtx<'a>,
) -> Element<'a, HomeMessage> {
    let c = ctx.colors;
    let key = request.resource.key();
    let status = ctx
        .queue
        .iter()
        .rev()
        .find(|item| item.key == key)
        .map(|item| item.status.clone());
    let active = matches!(
        status,
        Some(DownloadStatus::Queued) | Some(DownloadStatus::Downloading { .. })
    );

    if active {
        let label = match status {
            Some(DownloadStatus::Downloading { .. }) => {
                t(ctx.language, "Sedang diunduh", "Downloading")
            }
            _ => t(ctx.language, "Ada di antrean", "Queued"),
        };
        return row![
            text(label)
                .size(theme::FONT_SIZE_CAPTION)
                .color(c.text_muted),
            button(vcenter(
                text(t(ctx.language, "Lihat unduhan", "View downloads"))
                    .size(theme::FONT_SIZE_CAPTION)
                    .font(FONT_SEMIBOLD),
            ))
            .on_press(HomeMessage::GoDownloads)
            .height(32.0)
            .padding([0.0, 12.0])
            .style(move |_theme, status| theme::secondary_button(c, status)),
        ]
        .spacing(theme::SPACE_12)
        .align_y(Alignment::Center)
        .into();
    }

    let label = match request.resource.kind {
        ResourceKind::Album => t(ctx.language, "Unduh album", "Download album"),
        ResourceKind::Artist => t(ctx.language, "Unduh diskografi", "Download discography"),
        ResourceKind::Playlist => t(ctx.language, "Unduh playlist", "Download playlist"),
        ResourceKind::Mix => t(ctx.language, "Unduh mix", "Download mix"),
        ResourceKind::Track => t(ctx.language, "Unduh lagu", "Download track"),
    };

    button(vcenter(
        row![
            icon(Icon::Download, 16.0, c.on_accent),
            text(label).size(theme::FONT_SIZE_BODY).font(FONT_SEMIBOLD),
        ]
        .spacing(theme::SPACE_8)
        .align_y(Alignment::Center),
    ))
    .on_press(HomeMessage::Download(request))
    .height(theme::CONTROL_HEIGHT)
    .padding([0.0, theme::SPACE_16])
    .style(move |_theme, status| theme::primary_button(c, status))
    .into()
}

fn album_detail<'a>(detail: &'a AlbumDetail, ctx: &ViewCtx<'a>) -> Element<'a, HomeMessage> {
    let c = ctx.colors;
    let album = &detail.album;
    let request = DownloadRequest {
        resource: ResourceRef::new(ResourceKind::Album, album.id.to_string()),
        title: album.title.clone(),
        subtitle: album.artist_name(),
        cover_url: album.cover.as_deref().and_then(|id| cover_url(id, 640)),
    };
    let header_cover = album.cover.as_deref().and_then(|id| cover_url(id, 750));
    let handle = cover_handle(ctx.covers, header_cover.as_deref());

    let mut meta = Vec::new();
    if let Some(year) = album.year() {
        meta.push(year.to_owned());
    }
    meta.push(i18n::track_count(ctx.language, detail.tracks.len()));
    if let Some(kind) = album_type_label(album.display_type(), ctx.language) {
        meta.push(kind.to_owned());
    }

    let header = header_block(
        handle,
        t(ctx.language, "Album", "Album").into(),
        album.title.clone(),
        album.artist_name(),
        meta.join(" · "),
        request,
        ctx,
    );

    let tracks: Vec<Element<'a, HomeMessage>> = detail
        .tracks
        .iter()
        .map(|track| track_row(track, Some(album), ctx))
        .collect();

    column![
        header,
        space().height(theme::SPACE_24),
        text(t(ctx.language, "Lagu", "Tracks"))
            .size(theme::FONT_SIZE_SUBTITLE)
            .font(FONT_SEMIBOLD)
            .color(c.text),
        column(tracks).spacing(theme::SPACE_4),
    ]
    .spacing(theme::SPACE_12)
    .into()
}

fn artist_detail<'a>(detail: &'a ArtistDetail, ctx: &ViewCtx<'a>) -> Element<'a, HomeMessage> {
    let c = ctx.colors;
    let artist = &detail.artist;
    let request = DownloadRequest {
        resource: ResourceRef::new(ResourceKind::Artist, artist.id.to_string()),
        title: artist.name.clone(),
        subtitle: t(ctx.language, "Diskografi", "Discography").into(),
        cover_url: artist.picture.as_deref().and_then(|id| cover_url(id, 640)),
    };
    let header_cover = artist.picture.as_deref().and_then(|id| cover_url(id, 750));
    let handle = cover_handle(ctx.covers, header_cover.as_deref());

    let meta = format!(
        "{} · {}",
        i18n::album_count(ctx.language, detail.albums.len()),
        i18n::single_count(ctx.language, detail.singles.len())
    );

    let header = header_block(
        handle,
        t(ctx.language, "Artis", "Artist").into(),
        artist.name.clone(),
        String::new(),
        meta,
        request,
        ctx,
    );

    let mut content = column![header].spacing(theme::SPACE_24);
    if !detail.albums.is_empty() {
        content = content.push(
            column![
                text(t(ctx.language, "Album", "Albums"))
                    .size(theme::FONT_SIZE_SUBTITLE)
                    .font(FONT_SEMIBOLD)
                    .color(c.text),
                row(detail.albums.iter().map(|album| album_card(album, ctx)))
                    .spacing(theme::SPACE_16)
                    .wrap(),
            ]
            .spacing(theme::SPACE_12),
        );
    }
    if !detail.singles.is_empty() {
        content = content.push(
            column![
                text(t(ctx.language, "Single & EP", "Singles & EPs"))
                    .size(theme::FONT_SIZE_SUBTITLE)
                    .font(FONT_SEMIBOLD)
                    .color(c.text),
                row(detail.singles.iter().map(|album| album_card(album, ctx)))
                    .spacing(theme::SPACE_16)
                    .wrap(),
            ]
            .spacing(theme::SPACE_12),
        );
    }
    content.into()
}

fn playlist_detail<'a>(detail: &'a PlaylistDetail, ctx: &ViewCtx<'a>) -> Element<'a, HomeMessage> {
    let c = ctx.colors;
    let playlist = &detail.playlist;
    let request = DownloadRequest {
        resource: ResourceRef::new(ResourceKind::Playlist, playlist.uuid.to_string()),
        title: playlist.title.clone(),
        subtitle: String::new(),
        cover_url: playlist
            .square_image
            .as_deref()
            .or(playlist.image.as_deref())
            .and_then(|id| cover_url(id, 640)),
    };
    let header_cover = playlist
        .square_image
        .as_deref()
        .or(playlist.image.as_deref())
        .and_then(|id| cover_url(id, 750));
    let handle = cover_handle(ctx.covers, header_cover.as_deref());
    let subtitle = shorten(playlist.description.clone().unwrap_or_default(), 160);
    let header = header_block(
        handle,
        t(ctx.language, "Playlist", "Playlist").into(),
        playlist.title.clone(),
        subtitle,
        i18n::track_count(ctx.language, detail.tracks.len()),
        request,
        ctx,
    );
    let tracks: Vec<Element<'a, HomeMessage>> = detail
        .tracks
        .iter()
        .map(|track| track_row(track, None, ctx))
        .collect();

    column![
        header,
        space().height(theme::SPACE_24),
        text(t(ctx.language, "Lagu", "Tracks"))
            .size(theme::FONT_SIZE_SUBTITLE)
            .font(FONT_SEMIBOLD)
            .color(c.text),
        column(tracks).spacing(theme::SPACE_4),
    ]
    .spacing(theme::SPACE_12)
    .into()
}

fn mix_detail<'a>(detail: &'a MixDetail, ctx: &ViewCtx<'a>) -> Element<'a, HomeMessage> {
    let c = ctx.colors;
    let mix = &detail.mix;
    let request = DownloadRequest {
        resource: ResourceRef::new(ResourceKind::Mix, mix.id.to_string()),
        title: mix.title.clone(),
        subtitle: mix.sub_title.clone().unwrap_or_default(),
        cover_url: mix
            .images
            .url_for(640)
            .or_else(|| mix.detail_images.url_for(640)),
    };
    let header_cover = mix
        .images
        .url_for(750)
        .or_else(|| mix.detail_images.url_for(750));
    let handle = cover_handle(ctx.covers, header_cover.as_deref());
    let header = header_block(
        handle,
        t(ctx.language, "Mix", "Mix").into(),
        mix.title.clone(),
        mix.sub_title.clone().unwrap_or_default(),
        i18n::track_count(ctx.language, detail.tracks.len()),
        request,
        ctx,
    );
    let tracks: Vec<Element<'a, HomeMessage>> = detail
        .tracks
        .iter()
        .map(|track| track_row(track, None, ctx))
        .collect();

    column![
        header,
        space().height(theme::SPACE_24),
        text(t(ctx.language, "Lagu", "Tracks"))
            .size(theme::FONT_SIZE_SUBTITLE)
            .font(FONT_SEMIBOLD)
            .color(c.text),
        column(tracks).spacing(theme::SPACE_4),
    ]
    .spacing(theme::SPACE_12)
    .into()
}

fn track_detail<'a>(
    track: &'a Track,
    album: &'a Album,
    ctx: &ViewCtx<'a>,
) -> Element<'a, HomeMessage> {
    let c = ctx.colors;
    let request = track_request(track, album.cover.as_deref());
    let header_cover = album.cover.as_deref().and_then(|id| cover_url(id, 750));
    let handle = cover_handle(ctx.covers, header_cover.as_deref());

    let mut meta = Vec::new();
    if !album.title.is_empty() {
        meta.push(album.title.clone());
    }
    if let Some(year) = album.year() {
        meta.push(year.to_owned());
    }
    if let Some(duration) = track.duration {
        meta.push(i18n::duration_text(duration));
    }

    column![
        header_block(
            handle,
            t(ctx.language, "Lagu", "Track").into(),
            track.title_version(),
            track.display_artists(),
            meta.join(" · "),
            request,
            ctx,
        ),
        space().height(theme::SPACE_24),
        text(t(ctx.language, "Detail", "Details"))
            .size(theme::FONT_SIZE_SUBTITLE)
            .font(FONT_SEMIBOLD)
            .color(c.text),
        text(album.title.clone())
            .size(theme::FONT_SIZE_BODY)
            .color(c.text_muted),
    ]
    .spacing(theme::SPACE_8)
    .into()
}

// ------------------------------------------------------------------ states

fn loading_state<'a>(ctx: &ViewCtx<'a>, label: &'a str) -> Element<'a, HomeMessage> {
    container(
        column![
            spinner(24.0, ctx.spinner_angle, ctx.colors.accent),
            text(label)
                .size(theme::FONT_SIZE_BODY)
                .color(ctx.colors.text_muted),
        ]
        .spacing(theme::SPACE_12)
        .align_x(Alignment::Center),
    )
    .width(Fill)
    .padding([theme::SPACE_32, 0.0])
    .align_x(Alignment::Center)
    .into()
}

fn error_state<'a>(
    error: &'a Failure,
    retry_label: &'a str,
    retry: HomeMessage,
    ctx: &ViewCtx<'a>,
) -> Element<'a, HomeMessage> {
    let c = ctx.colors;
    container(
        column![
            container(
                row![
                    icon(Icon::AlertCircle, 18.0, c.danger),
                    text(error.message(ctx.language))
                        .size(theme::FONT_SIZE_BODY)
                        .color(c.text)
                        .width(Fill),
                ]
                .spacing(theme::SPACE_8)
                .align_y(Alignment::Center),
            )
            .width(Fill)
            .padding(theme::SPACE_12)
            .style(move |_theme| theme::error_banner(c)),
            button(vcenter(
                text(retry_label)
                    .size(theme::FONT_SIZE_CAPTION)
                    .font(FONT_SEMIBOLD),
            ))
            .on_press(retry)
            .height(32.0)
            .padding([0.0, 12.0])
            .style(move |_theme, status| theme::secondary_button(c, status)),
        ]
        .spacing(theme::SPACE_12),
    )
    .width(Fill)
    .padding([theme::SPACE_24, 0.0])
    .into()
}

fn empty_state<'a>(
    icon_kind: Icon,
    title: &'a str,
    caption: &'a str,
    ctx: &ViewCtx<'a>,
) -> Element<'a, HomeMessage> {
    let c = ctx.colors;
    container(
        column![
            icon(icon_kind, 32.0, theme::with_alpha(c.text_muted, 0.65)),
            text(title)
                .size(theme::FONT_SIZE_SUBTITLE)
                .font(FONT_SEMIBOLD)
                .color(c.text),
            text(caption)
                .size(theme::FONT_SIZE_BODY)
                .color(c.text_muted)
                .width(Fill)
                .align_x(Alignment::Center),
        ]
        .spacing(theme::SPACE_8)
        .align_x(Alignment::Center)
        .width(Fill),
    )
    .width(Fill)
    .padding([theme::SPACE_32, theme::SPACE_16])
    .into()
}

// ----------------------------------------------------------------- helpers

fn cover_handle<'a>(
    covers: &'a HashMap<String, image::Handle>,
    url: Option<&str>,
) -> Option<&'a image::Handle> {
    url.and_then(|url| covers.get(url))
}

fn shorten(text: String, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        text
    } else {
        let mut shortened: String = text.chars().take(max_chars.saturating_sub(1)).collect();
        shortened.push('…');
        shortened
    }
}

fn album_type_label(kind: &str, lang: Language) -> Option<&'static str> {
    match kind {
        "ALBUM" => Some(t(lang, "Album", "Album")),
        "SINGLE" => Some(t(lang, "Single", "Single")),
        "EP" => Some(t(lang, "EP", "EP")),
        _ => None,
    }
}

fn card_button_style(c: Colors, status: button::Status) -> button::Style {
    let background = match status {
        button::Status::Hovered => Some(c.hover.into()),
        button::Status::Pressed => Some(c.accent_soft.into()),
        _ => None,
    };
    button::Style {
        background,
        text_color: c.text,
        border: iced::Border {
            radius: theme::RADIUS_COVER.into(),
            ..Default::default()
        },
        shadow: iced::Shadow::default(),
        snap: false,
    }
}

fn row_button_style(c: Colors, status: button::Status) -> button::Style {
    let background = match status {
        button::Status::Hovered => Some(c.hover.into()),
        button::Status::Pressed => Some(c.accent_soft.into()),
        _ => None,
    };
    button::Style {
        background,
        text_color: c.text,
        border: iced::Border {
            radius: theme::RADIUS_CONTROL.into(),
            ..Default::default()
        },
        shadow: iced::Shadow::default(),
        snap: false,
    }
}
