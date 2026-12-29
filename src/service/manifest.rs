use base64::Engine;
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE_NO_PAD};
use serde::Deserialize;

use crate::error::AppError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedManifest {
    pub urls: Vec<String>,
    pub codecs: String,
}

#[derive(Debug, Deserialize)]
struct BtsManifest {
    #[serde(default)]
    codecs: String,
    urls: Vec<String>,
}

/// Parse a `TrackStream.manifest` (base64-encoded BTS JSON or DASH XML).
pub fn parse_track_manifest(
    mime_type: &str,
    manifest_base64: &str,
) -> Result<ParsedManifest, AppError> {
    let decoded = decode_base64(manifest_base64.trim())?;
    let xml = String::from_utf8(decoded)
        .map_err(|error| AppError::Other(format!("manifest is not UTF-8: {error}")))?;

    match mime_type {
        "application/vnd.tidal.bts" => parse_bts(&xml),
        "application/dash+xml" => parse_dash(&xml),
        other => Err(AppError::Other(format!(
            "unsupported manifest type: {other}"
        ))),
    }
}

fn decode_base64(input: &str) -> Result<Vec<u8>, AppError> {
    let trimmed = input.trim();
    STANDARD
        .decode(trimmed)
        .or_else(|_| STANDARD_NO_PAD.decode(trimmed.trim_end_matches('=')))
        .or_else(|_| URL_SAFE_NO_PAD.decode(trimmed.trim_end_matches('=')))
        .map_err(|error| AppError::Other(format!("could not decode manifest: {error}")))
}

fn parse_bts(json: &str) -> Result<ParsedManifest, AppError> {
    let manifest: BtsManifest = serde_json::from_str(json)
        .map_err(|error| AppError::Other(format!("invalid BTS manifest: {error}")))?;
    if manifest.urls.is_empty() {
        return Err(AppError::Other("BTS manifest has no urls".into()));
    }
    Ok(ParsedManifest {
        urls: manifest.urls,
        codecs: manifest.codecs,
    })
}

fn parse_dash(xml: &str) -> Result<ParsedManifest, AppError> {
    let document = roxmltree::Document::parse(xml)
        .map_err(|error| AppError::Other(format!("invalid DASH manifest: {error}")))?;

    for representation in document
        .descendants()
        .filter(|node| node.is_element() && node.tag_name().name() == "Representation")
    {
        let codecs = representation
            .attribute("codecs")
            .unwrap_or_default()
            .to_owned();
        let Some(template) = representation
            .children()
            .find(|node| node.is_element() && node.tag_name().name() == "SegmentTemplate")
        else {
            continue;
        };
        let Some(media) = template.attribute("media") else {
            continue;
        };
        let start_number: u64 = template
            .attribute("startNumber")
            .and_then(|value| value.parse().ok())
            .unwrap_or(1);

        let timeline = template
            .children()
            .find(|node| node.is_element() && node.tag_name().name() == "SegmentTimeline");
        let segments: u64 = if let Some(timeline) = timeline {
            timeline
                .children()
                .filter(|node| node.is_element() && node.tag_name().name() == "S")
                .map(|segment| {
                    segment
                        .attribute("r")
                        .and_then(|value| value.parse::<u64>().ok())
                        .map(|repeat| repeat + 1)
                        .unwrap_or(1)
                })
                .sum()
        } else {
            // A static SegmentTemplate without a timeline usually has one segment.
            1
        };

        if segments == 0 {
            continue;
        }

        // Tidal's fMP4 streams start with an init segment that carries the
        // track headers (moov/tfhd); ffmpeg needs it before the media segments.
        let mut urls = Vec::new();
        if let Some(initialization) = template.attribute("initialization") {
            let representation_id = representation.attribute("id").unwrap_or_default();
            urls.push(initialization.replace("$RepresentationID$", representation_id));
        }
        urls.extend(
            (start_number..start_number + segments)
                .map(|number| media.replace("$Number$", &number.to_string())),
        );
        return Ok(ParsedManifest { urls, codecs });
    }

    Err(AppError::Other(
        "DASH manifest has no usable Representation/SegmentTemplate".into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode(text: &str) -> String {
        STANDARD.encode(text.as_bytes())
    }

    #[test]
    fn parses_bts_manifest() {
        let json = r#"{"mimeType":"audio/mp4","codecs":"mp4a.40.2","encryptionType":"NONE","urls":["https://a/1","https://a/2"]}"#;
        let parsed = parse_track_manifest("application/vnd.tidal.bts", &encode(json)).unwrap();
        assert_eq!(parsed.codecs, "mp4a.40.2");
        assert_eq!(parsed.urls, vec!["https://a/1", "https://a/2"]);
    }

    #[test]
    fn parses_dash_manifest_with_start_number_and_repeats() {
        let xml = r#"<?xml version="1.0"?>
<MPD xmlns="urn:mpeg:dash:schema:mpd:2011">
  <Period>
    <AdaptationSet>
      <Representation codecs="flac" id="1">
        <SegmentTemplate media="https://cdn/$Number$.mp4" startNumber="1">
          <SegmentTimeline>
            <S t="0" d="100" r="2"/>
            <S t="300" d="100"/>
          </SegmentTimeline>
        </SegmentTemplate>
      </Representation>
    </AdaptationSet>
  </Period>
</MPD>"#;
        let parsed = parse_track_manifest("application/dash+xml", &encode(xml)).unwrap();
        assert_eq!(parsed.codecs, "flac");
        assert_eq!(
            parsed.urls,
            vec![
                "https://cdn/1.mp4",
                "https://cdn/2.mp4",
                "https://cdn/3.mp4",
                "https://cdn/4.mp4"
            ]
        );
    }

    #[test]
    fn parses_zero_based_dash_manifest() {
        let xml = r#"<MPD><Period><AdaptationSet><Representation codecs="flac">
<SegmentTemplate media="https://cdn/$Number$.mp4" startNumber="0">
<SegmentTimeline><S r="1"/></SegmentTimeline></SegmentTemplate>
</Representation></AdaptationSet></Period></MPD>"#;
        let parsed = parse_track_manifest("application/dash+xml", &encode(xml)).unwrap();
        assert_eq!(parsed.urls, vec!["https://cdn/0.mp4", "https://cdn/1.mp4"]);
    }

    #[test]
    fn prepends_dash_initialization_segment() {
        let xml = r#"<MPD><Period><AdaptationSet><Representation id="FLAC" codecs="flac">
<SegmentTemplate initialization="https://cdn/$RepresentationID$/init.mp4" media="https://cdn/$Number$.mp4" startNumber="1">
<SegmentTimeline><S r="1"/></SegmentTimeline></SegmentTemplate>
</Representation></AdaptationSet></Period></MPD>"#;
        let parsed = parse_track_manifest("application/dash+xml", &encode(xml)).unwrap();
        assert_eq!(
            parsed.urls,
            vec![
                "https://cdn/FLAC/init.mp4",
                "https://cdn/1.mp4",
                "https://cdn/2.mp4"
            ]
        );
    }

    #[test]
    fn rejects_unknown_manifest_type() {
        assert!(parse_track_manifest("text/plain", &encode("{}")).is_err());
    }
}
