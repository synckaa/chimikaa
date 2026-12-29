use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ResourceKind {
    Track,
    Album,
    Playlist,
    Artist,
    Mix,
}

impl ResourceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Track => "track",
            Self::Album => "album",
            Self::Playlist => "playlist",
            Self::Artist => "artist",
            Self::Mix => "mix",
        }
    }

    fn from_segment(segment: &str) -> Option<Self> {
        match segment {
            "track" => Some(Self::Track),
            "album" => Some(Self::Album),
            "playlist" => Some(Self::Playlist),
            "artist" => Some(Self::Artist),
            "mix" => Some(Self::Mix),
            _ => None,
        }
    }

    fn requires_digits(self) -> bool {
        matches!(self, Self::Track | Self::Album | Self::Artist)
    }
}

impl fmt::Display for ResourceKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A reference to a Tidal resource, parsed from a Tidal URL or `kind/id` shorthand.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ResourceRef {
    pub kind: ResourceKind,
    pub id: String,
}

impl ResourceRef {
    pub fn new(kind: ResourceKind, id: impl Into<String>) -> Self {
        Self {
            kind,
            id: id.into(),
        }
    }

    pub fn key(&self) -> String {
        format!("{}:{}", self.kind.as_str(), self.id)
    }

    pub fn tidal_url(&self) -> String {
        format!(
            "https://tidal.com/browse/{}/{}",
            self.kind.as_str(),
            self.id
        )
    }

    pub fn parse(input: &str) -> Option<Self> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return None;
        }

        let segments: Vec<String> = if trimmed.contains("://") {
            let url = Url::parse(trimmed).ok()?;
            let host = url.host_str()?;
            if host != "tidal.com" && !host.ends_with(".tidal.com") {
                return None;
            }
            url.path_segments()?
                .filter(|part| !part.is_empty())
                .map(str::to_owned)
                .collect()
        } else {
            trimmed
                .split(['/', '?', '#'])
                .filter(|part| !part.is_empty())
                .map(str::to_owned)
                .collect()
        };

        let kind_index = segments
            .iter()
            .position(|segment| ResourceKind::from_segment(segment).is_some())?;
        let kind = ResourceKind::from_segment(&segments[kind_index])?;
        let id = segments.get(kind_index + 1)?.clone();

        if kind.requires_digits() && !id.chars().all(|character| character.is_ascii_digit()) {
            return None;
        }

        if matches!(kind, ResourceKind::Playlist | ResourceKind::Mix)
            && !id.chars().all(|character| {
                character.is_ascii_alphanumeric() || character == '-' || character == '_'
            })
        {
            return None;
        }

        Some(Self { kind, id })
    }
}

impl fmt::Display for ResourceRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.kind.as_str(), self.id)
    }
}

impl FromStr for ResourceRef {
    type Err = ();

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        Self::parse(input).ok_or(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_tidal_links() {
        let cases = [
            (
                "https://tidal.com/browse/album/12345",
                ResourceKind::Album,
                "12345",
            ),
            (
                "https://listen.tidal.com/track/987?u=abc",
                ResourceKind::Track,
                "987",
            ),
            (
                "https://www.tidal.com/browse/artist/42",
                ResourceKind::Artist,
                "42",
            ),
            (
                "https://tidal.com/playlist/3b9e4f78-3506-46f4-b7ba-570ff3520a00",
                ResourceKind::Playlist,
                "3b9e4f78-3506-46f4-b7ba-570ff3520a00",
            ),
            ("album/555", ResourceKind::Album, "555"),
        ];

        for (input, kind, id) in cases {
            let parsed = ResourceRef::parse(input).expect(input);
            assert_eq!(parsed.kind, kind);
            assert_eq!(parsed.id, id);
        }
    }

    #[test]
    fn rejects_non_tidal_links_and_bad_ids() {
        assert!(ResourceRef::parse("https://example.com/album/123").is_none());
        assert!(ResourceRef::parse("https://tidal.com/album/not-a-number").is_none());
        assert!(ResourceRef::parse("just some search words").is_none());
        assert!(ResourceRef::parse("https://tidal.com/browse/album").is_none());
    }
}
