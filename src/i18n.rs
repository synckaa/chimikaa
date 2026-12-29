use chrono::{DateTime, Datelike, Utc};

use crate::domain::{Language, Quality, ResourceKind, SectionKey, ThemePreference};

/// Pick the Indonesian or English literal.
pub fn t(lang: Language, id: &'static str, en: &'static str) -> &'static str {
    match lang {
        Language::Indonesian => id,
        Language::English => en,
    }
}

pub fn section_title(key: SectionKey, fallback: &str, lang: Language) -> String {
    match key {
        SectionKey::Api => fallback.to_owned(),
        SectionKey::MyMixes => t(lang, "Mix Saya", "My Mixes").to_owned(),
        SectionKey::MyPlaylists => t(lang, "Playlist Saya", "My Playlists").to_owned(),
        SectionKey::FavoriteAlbums => t(lang, "Album Favorit", "Favorite Albums").to_owned(),
        SectionKey::FavoriteTracks => t(lang, "Lagu Favorit", "Favorite Tracks").to_owned(),
        SectionKey::FavoritePlaylists => {
            t(lang, "Playlist Favorit", "Favorite Playlists").to_owned()
        }
        SectionKey::FavoriteArtists => t(lang, "Artis Favorit", "Favorite Artists").to_owned(),
        SectionKey::FavoriteMixes => t(lang, "Mix Favorit", "Favorite Mixes").to_owned(),
        SectionKey::ArtistAlbums => t(lang, "Album", "Albums").to_owned(),
        SectionKey::ArtistSingles => t(lang, "Single & EP", "Singles & EPs").to_owned(),
    }
}

pub fn kind_label(kind: ResourceKind, lang: Language) -> &'static str {
    match (kind, lang) {
        (ResourceKind::Track, Language::Indonesian) => "Lagu",
        (ResourceKind::Track, Language::English) => "Track",
        (ResourceKind::Album, Language::Indonesian) => "Album",
        (ResourceKind::Album, Language::English) => "Album",
        (ResourceKind::Playlist, Language::Indonesian) => "Playlist",
        (ResourceKind::Playlist, Language::English) => "Playlist",
        (ResourceKind::Artist, Language::Indonesian) => "Artis",
        (ResourceKind::Artist, Language::English) => "Artist",
        (ResourceKind::Mix, Language::Indonesian) => "Mix",
        (ResourceKind::Mix, Language::English) => "Mix",
    }
}

pub fn quality_name(quality: Quality) -> &'static str {
    match quality {
        Quality::Low => "Low",
        Quality::Normal => "Normal",
        Quality::High => "High",
        Quality::Max => "Max",
    }
}

pub fn quality_detail(quality: Quality) -> &'static str {
    quality.codec_hint()
}

pub fn theme_label(preference: ThemePreference, lang: Language) -> &'static str {
    match (preference, lang) {
        (ThemePreference::System, Language::Indonesian) => "Ikuti sistem",
        (ThemePreference::System, Language::English) => "Match system",
        (ThemePreference::Light, Language::Indonesian) => "Terang",
        (ThemePreference::Light, Language::English) => "Light",
        (ThemePreference::Dark, Language::Indonesian) => "Gelap",
        (ThemePreference::Dark, Language::English) => "Dark",
    }
}

pub fn format_date(timestamp: i64, lang: Language) -> String {
    let Some(datetime) = DateTime::<Utc>::from_timestamp(timestamp, 0) else {
        return String::new();
    };
    match lang {
        Language::Indonesian => format!(
            "{} {} {}",
            datetime.day(),
            month_id(datetime.month()),
            datetime.year()
        ),
        Language::English => format!(
            "{} {} {}",
            month_en(datetime.month()),
            datetime.day(),
            datetime.year()
        ),
    }
}

fn month_id(month: u32) -> &'static str {
    match month {
        1 => "Jan",
        2 => "Feb",
        3 => "Mar",
        4 => "Apr",
        5 => "Mei",
        6 => "Jun",
        7 => "Jul",
        8 => "Agu",
        9 => "Sep",
        10 => "Okt",
        11 => "Nov",
        12 => "Des",
        _ => "",
    }
}

fn month_en(month: u32) -> &'static str {
    match month {
        1 => "Jan",
        2 => "Feb",
        3 => "Mar",
        4 => "Apr",
        5 => "May",
        6 => "Jun",
        7 => "Jul",
        8 => "Aug",
        9 => "Sep",
        10 => "Oct",
        11 => "Nov",
        12 => "Dec",
        _ => "",
    }
}

pub fn progress_text(
    lang: Language,
    done_tracks: u32,
    total_tracks: u32,
    current_track: Option<&str>,
) -> String {
    let base = match lang {
        Language::Indonesian => format!("{done_tracks} dari {total_tracks} lagu"),
        Language::English => format!("{done_tracks} of {total_tracks} tracks"),
    };
    match current_track.filter(|name| !name.trim().is_empty()) {
        Some(name) => format!("{base} · {name}"),
        None => base,
    }
}

pub fn failed_tracks_text(lang: Language, failed: u32, total: u32) -> String {
    match lang {
        Language::Indonesian => format!("{failed} dari {total} lagu gagal diunduh."),
        Language::English => format!("{failed} of {total} tracks failed to download."),
    }
}

pub fn duration_text(seconds: u64) -> String {
    let minutes = seconds / 60;
    let seconds = seconds % 60;
    format!("{minutes}:{seconds:02}")
}

pub fn track_count(lang: Language, count: usize) -> String {
    match lang {
        Language::Indonesian => format!("{count} lagu"),
        Language::English => format!("{count} tracks"),
    }
}

pub fn album_count(lang: Language, count: usize) -> String {
    match lang {
        Language::Indonesian => format!("{count} album"),
        Language::English => format!("{count} albums"),
    }
}

pub fn single_count(lang: Language, count: usize) -> String {
    match lang {
        Language::Indonesian => format!("{count} single & EP"),
        Language::English => format!("{count} singles & EPs"),
    }
}
