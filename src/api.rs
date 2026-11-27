use crate::config::*;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// The HTTP client for SoundCloud, one per proxy setting: its clones share
/// one connection pool, so requests reuse connections instead of paying a
/// new TLS handshake each (a client used to be built per request).
pub fn build_http(settings: &Settings) -> Result<reqwest::Client> {
    static CLIENT: std::sync::Mutex<Option<(String, reqwest::Client)>> =
        std::sync::Mutex::new(None);
    let configured_proxy = settings.proxy.as_deref().unwrap_or_default();
    let proxy = if !configured_proxy.is_empty()
        && crate::proxy_pool::configured_proxy_is_verified(configured_proxy)
    {
        configured_proxy.to_string()
    } else {
        String::new()
    };
    if let Ok(guard) = CLIENT.lock() {
        if let Some((_, client)) = guard.as_ref().filter(|(key, _)| *key == proxy) {
            return Ok(client.clone());
        }
    }
    let mut builder = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(30))
        .connect_timeout(Duration::from_secs(10))
        .pool_idle_timeout(Duration::from_secs(90));
    if !proxy.is_empty() {
        builder = builder.proxy(reqwest::Proxy::all(&proxy)?);
    }
    let client = builder.build()?;
    if let Ok(mut guard) = CLIENT.lock() {
        *guard = Some((proxy, client.clone()));
    }
    Ok(client)
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct ApiList<T> {
    pub collection: Vec<T>,
    #[serde(default)]
    pub next_href: Option<String>,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchSuggestion {
    #[serde(default)]
    pub output: String,
    #[serde(default)]
    pub query: String,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
struct SearchAutocompleteResponse {
    #[serde(default)]
    pub collection: Vec<SearchSuggestion>,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct UserProfileV2 {
    #[serde(default)]
    pub user: Option<serde_json::Value>,
    #[serde(default)]
    pub spotlight: Option<serde_json::Value>,
    #[serde(default)]
    pub playlists: Option<serde_json::Value>,
    #[serde(default)]
    pub albums: Option<serde_json::Value>,
    #[serde(default)]
    pub reposts: Option<serde_json::Value>,
    #[serde(default)]
    pub likes: Option<serde_json::Value>,
    #[serde(default)]
    pub tracks: Option<serde_json::Value>,
    #[serde(default)]
    pub top_tracks: Option<serde_json::Value>,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct UserMini {
    pub id: i64,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub permalink: Option<String>,
    #[serde(default)]
    pub urn: Option<String>,
    #[serde(default)]
    pub track_count: Option<u64>,
    #[serde(default)]
    pub followers_count: Option<u64>,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct Transcoding {
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub preset: Option<String>,
    #[serde(default)]
    pub format: Option<TranscodingFormat>,
    #[serde(default)]
    pub duration: Option<u64>,
    #[serde(default)]
    pub quality: Option<String>,
    /// Only a preview (Go+ track without a subscription).
    #[serde(default)]
    pub snipped: Option<bool>,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct TranscodingFormat {
    #[serde(default)]
    pub protocol: Option<String>,
    #[serde(default)]
    pub mime_type: Option<String>,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct Media {
    #[serde(default)]
    pub transcodings: Vec<Transcoding>,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct Track {
    pub id: i64,
    #[serde(default)]
    pub media: Option<Media>,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub artwork_url: Option<String>,
    #[serde(default)]
    pub user: Option<UserMini>,
    #[serde(default)]
    pub duration: Option<u64>,
    #[serde(default)]
    pub full_duration: Option<u64>,
    #[serde(default)]
    pub waveform_url: Option<String>,
    #[serde(default)]
    pub comment_count: Option<u64>,
    #[serde(default)]
    pub commentable: Option<bool>,
    #[serde(default)]
    pub permalink_url: Option<String>,
    #[serde(default)]
    pub playback_count: Option<u64>,
    #[serde(default)]
    pub likes_count: Option<u64>,
    #[serde(default)]
    pub streamable: Option<bool>,
    #[serde(default)]
    pub policy: Option<String>,
    #[serde(default)]
    pub urn: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub genre: Option<String>,
    #[serde(default)]
    pub tag_list: Option<String>,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub reposts_count: Option<u64>,
    /// Label data of released music: "artist" is the real artist name when
    /// the uploader is an account like "coldplayofficial".
    #[serde(default)]
    pub publisher_metadata: Option<PublisherMetadata>,
    /// SoundCloud's "visuals": the banner an artist can set behind the
    /// waveform. `None` when the response didn't say (older caches, other
    /// APIs), `Some(None)` for a track without one (the API sends `null`).
    #[serde(
        default,
        deserialize_with = "deserialize_visuals",
        skip_serializing_if = "Option::is_none"
    )]
    pub visuals: Option<Option<Visuals>>,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct PublisherMetadata {
    #[serde(default)]
    pub artist: Option<String>,
}

/// `{"enabled": true, "visuals": [{"visual_url": "…-original.jpg", …}]}`
#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct Visuals {
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub visuals: Option<Vec<Visual>>,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct Visual {
    #[serde(default)]
    pub visual_url: Option<String>,
}

/// A present `visuals` key, whatever it holds: an unexpected shape reads as
/// "no visual" instead of failing the whole track.
fn deserialize_visuals<'de, D>(
    deserializer: D,
) -> std::result::Result<Option<Option<Visuals>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let v = serde_json::Value::deserialize(deserializer)?;
    Ok(Some(serde_json::from_value(v).ok()))
}

impl Track {
    /// The banner to draw behind the waveform: `None` when unknown (fetch
    /// the track to find out), `Some(None)` when it has none.
    pub fn visual_url(&self) -> Option<Option<&str>> {
        let visuals = self.visuals.as_ref()?;
        Some(
            visuals
                .as_ref()
                .filter(|v| v.enabled != Some(false))
                .and_then(|v| v.visuals.as_deref())
                .and_then(|list| {
                    list.iter()
                        .find_map(|x| x.visual_url.as_deref().filter(|u| !u.is_empty()))
                }),
        )
    }

    pub fn artwork_or_avatar(&self) -> Option<&str> {
        self.artwork_url
            .as_deref()
            .filter(|s| !s.is_empty())
            .or_else(|| {
                self.user
                    .as_ref()
                    .and_then(|u| u.avatar_url.as_deref())
                    .filter(|s| !s.is_empty())
            })
    }

    pub fn display_artist_and_title(&self, prefer_from_metadata: bool) -> (String, String) {
        let uploader = self
            .user
            .as_ref()
            .map(|u| u.username.as_str())
            .unwrap_or("");
        let artist = if prefer_from_metadata {
            self.publisher_metadata
                .as_ref()
                .and_then(|metadata| metadata.artist.as_deref())
                .map(str::trim)
                .filter(|artist| !artist.is_empty())
                .unwrap_or_else(|| uploader.trim())
        } else {
            uploader.trim()
        };
        (
            if artist.is_empty() { "Unknown" } else { artist }.to_string(),
            self.title.trim().to_string(),
        )
    }
}

/// Extracts artist and track title based on user preference.
/// When `prefer_from_name` is true, parses patterns like `Artist - Title` or `Title - Artist`
/// checking for two spaces around the hyphen (" - ").
pub fn parse_artist_and_title(
    raw_title: &str,
    uploader: &str,
    uploader_permalink: &str,
    prefer_from_name: bool,
) -> (String, String) {
    let fallback_artist = if !uploader.trim().is_empty() {
        uploader.trim().to_string()
    } else {
        "Unknown".to_string()
    };
    let fallback_title = raw_title.trim().to_string();

    if !prefer_from_name {
        return (fallback_artist, fallback_title);
    }

    // Check that there is a hyphen surrounded by spaces (" - ")
    if !raw_title.contains(" - ") {
        return (fallback_artist, fallback_title);
    }

    let parts: Vec<&str> = raw_title
        .split(" - ")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();

    if parts.len() < 2 {
        return (fallback_artist, fallback_title);
    }

    let first = parts[0];
    let last = parts[parts.len() - 1];

    let u_clean = uploader.trim().to_lowercase();
    let p_clean = uploader_permalink.trim().to_lowercase();
    let first_clean = first.to_lowercase();
    let last_clean = last.to_lowercase();

    let matches_user = |segment_clean: &str| -> bool {
        if segment_clean.is_empty() {
            return false;
        }
        if !u_clean.is_empty()
            && (segment_clean == u_clean
                || (segment_clean.len() >= 3 && u_clean.contains(segment_clean))
                || (u_clean.len() >= 3 && segment_clean.contains(&u_clean)))
        {
            return true;
        }
        if !p_clean.is_empty()
            && (segment_clean == p_clean
                || (segment_clean.len() >= 3 && p_clean.contains(segment_clean))
                || (p_clean.len() >= 3 && segment_clean.contains(&p_clean)))
        {
            return true;
        }
        false
    };

    let first_matches = matches_user(&first_clean);
    let last_matches = matches_user(&last_clean);

    if last_matches && !first_matches {
        // "Title - Artist" format, e.g. "кроме тебя - angelgrind"
        let artist = last.to_string();
        let title = parts[..parts.len() - 1].join(" - ");
        (artist, title)
    } else if first_matches && !last_matches {
        // "Artist - Title" format, e.g. "angelgrind - кроме тебя"
        let artist = first.to_string();
        let title = parts[1..].join(" - ");
        (artist, title)
    } else {
        // Neither matches uploader (third party channel / reupload) or both match.
        // Standard music convention is "Artist - Title".
        let artist = first.to_string();
        let title = parts[1..].join(" - ");
        (artist, title)
    }
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct Comment {
    #[serde(default, deserialize_with = "deserialize_id_lenient")]
    pub id: i64,
    #[serde(default)]
    pub body: String,
    /// ms from track start; can be negative for pre-track comments
    #[serde(default, alias = "track_time")]
    pub timestamp: Option<i64>,
    #[serde(default, alias = "commenter")]
    pub user: Option<UserMini>,
}

impl Comment {
    pub fn author(&self) -> &str {
        self.user
            .as_ref()
            .map(|u| u.username.as_str())
            .unwrap_or("unknown")
    }
}

fn deserialize_id_lenient<'de, D>(deserializer: D) -> std::result::Result<i64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let v = serde_json::Value::deserialize(deserializer)?;
    match v {
        serde_json::Value::Number(n) => Ok(n.as_i64().unwrap_or(0)),
        serde_json::Value::String(s) => Ok(s.parse::<i64>().unwrap_or(0)),
        _ => Ok(0),
    }
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct Playlist {
    #[serde(default, deserialize_with = "deserialize_id_lenient")]
    pub id: i64,
    #[serde(default)]
    pub urn: Option<String>,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub sharing: Option<String>,
    #[serde(default)]
    pub public: Option<bool>,
    #[serde(default)]
    pub artwork_url: Option<String>,
    #[serde(default)]
    pub calculated_artwork_url: Option<String>,
    #[serde(default)]
    pub user: Option<UserMini>,
    #[serde(default)]
    pub track_count: Option<u64>,
    #[serde(default)]
    pub is_album: Option<bool>,
    #[serde(default)]
    pub permalink_url: Option<String>,
    #[serde(default)]
    pub tracks: Option<Vec<Track>>,
}

impl Playlist {
    pub fn visibility(&self) -> Option<&'static str> {
        match self.sharing.as_deref() {
            Some("public") => Some("public"),
            Some("private") => Some("private"),
            _ => self
                .public
                .map(|public| if public { "public" } else { "private" }),
        }
    }
    pub fn id_or_urn(&self) -> String {
        if let Some(urn) = &self.urn {
            if !urn.is_empty() {
                return urn.clone();
            }
        }
        if self.id != 0 {
            return self.id.to_string();
        }
        String::new()
    }

    pub fn artwork(&self) -> Option<&str> {
        self.artwork_url
            .as_deref()
            .or(self.calculated_artwork_url.as_deref())
    }

    pub fn artwork_or_avatar(&self) -> Option<&str> {
        self.artwork()
            .filter(|s| !s.is_empty())
            .or_else(|| {
                self.tracks
                    .as_ref()
                    .and_then(|ts| ts.first())
                    .and_then(|t| t.artwork_or_avatar())
            })
            .or_else(|| {
                self.user
                    .as_ref()
                    .and_then(|u| u.avatar_url.as_deref())
                    .filter(|s| !s.is_empty())
            })
    }
}

#[derive(Debug, Clone)]
pub enum ResolvedEntity {
    Track(Box<Track>),
    User(UserMini),
    Playlist(Box<Playlist>),
    Unknown(serde_json::Value),
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct WebProfile {
    #[serde(default, deserialize_with = "deserialize_id_lenient")]
    pub id: i64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub service: Option<String>,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct Me {
    pub id: i64,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub urn: Option<String>,
    #[serde(default)]
    pub permalink: Option<String>,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct PlayHistoryItem {
    pub urn: String,
    #[serde(default)]
    pub played_at: u64,
}

#[derive(Deserialize, Clone, Debug)]
pub struct TranscodingUrl {
    pub url: String,
}

/// What the player should play: either one direct URL (Range-streamable)
/// or an ordered list of HLS chunks (optionally with an fMP4 init segment).
#[derive(Clone, Debug)]
pub enum StreamSource {
    Single(String),
    Chunks {
        init: Option<String>,
        chunks: Vec<String>,
    },
}

impl StreamSource {
    pub fn describe(&self) -> String {
        match self {
            StreamSource::Single(u) => format!("single {}", &u[..u.len().min(60)]),
            StreamSource::Chunks { init, chunks } => {
                format!("chunks={} init={}", chunks.len(), init.is_some())
            }
        }
    }
}

/// Like collection item: `{ "track": { ... } }` or bare track.
#[derive(Deserialize, Clone, Debug, Default)]
pub struct LikeItem {
    #[serde(default)]
    pub track: Option<Track>,
    #[serde(flatten)]
    pub bare: Option<Track>,
}

impl LikeItem {
    pub fn into_track(self) -> Option<Track> {
        self.track.or(self.bare).filter(|track| track.id > 0)
    }
}

fn deserialize_id_as_string<'de, D>(deserializer: D) -> std::result::Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let v = serde_json::Value::deserialize(deserializer)?;
    match v {
        serde_json::Value::String(s) => Ok(s),
        serde_json::Value::Number(n) => Ok(n.to_string()),
        _ => Ok(String::new()),
    }
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct ConversationUser {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub urn: String,
    #[serde(default, alias = "permalink")]
    pub username: String,
    #[serde(default, alias = "avatarUrl", alias = "userAvatarUrlTemplate")]
    pub avatar_url: Option<String>,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct ConversationLastMessage {
    #[serde(default, alias = "body", alias = "message")]
    pub content: String,
    #[serde(default, alias = "senderUrn", alias = "sender_id")]
    pub sender_urn: Option<String>,
    #[serde(default, alias = "createdAt", alias = "created_at", alias = "timestamp")]
    pub sent_at: Option<String>,
}

/// An item in a SoundCloud chart (top or trending).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct ChartItem {
    #[serde(default)]
    pub track: Track,
    #[serde(default)]
    pub score: Option<f64>,
}

/// A page of SoundCloud chart results.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct ChartResponse {
    #[serde(default)]
    pub collection: Vec<ChartItem>,
    #[serde(default)]
    pub next_href: Option<String>,
    #[serde(default)]
    pub query_urn: Option<String>,
}

impl ChartResponse {
    pub fn tracks(&self) -> Vec<Track> {
        self.collection
            .iter()
            .map(|item| item.track.clone())
            .filter(|t| t.id > 0)
            .collect()
    }
}

/// Extended creator bio and stats from SoundCloud.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct UserExtended {
    pub id: i64,
    #[serde(default)]
    pub urn: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub full_name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub city: Option<String>,
    #[serde(default)]
    pub country_code: Option<String>,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub permalink_url: Option<String>,
    #[serde(default)]
    pub followers_count: Option<u64>,
    #[serde(default)]
    pub followings_count: Option<u64>,
    #[serde(default)]
    pub track_count: Option<u64>,
    #[serde(default)]
    pub playlist_count: Option<u64>,
    #[serde(default)]
    pub public_favorites_count: Option<u64>,
    #[serde(default)]
    pub reposts_count: Option<u64>,
    #[serde(default)]
    pub station_urn: Option<String>,
    #[serde(default)]
    pub station_permalink: Option<String>,
    #[serde(default)]
    pub verified: bool,
}

impl UserExtended {
    pub fn display_name(&self) -> &str {
        if let Some(ref name) = self.full_name {
            let trimmed = name.trim();
            if !trimmed.is_empty() {
                return trimmed;
            }
        }
        &self.username
    }
}

/// A search suggestion item from SoundCloud queries.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct SearchSuggestionItem {
    pub query: String,
    #[serde(default)]
    pub highlight: Option<String>,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct ConversationItem {
    #[serde(default, deserialize_with = "deserialize_id_as_string")]
    pub id: String,
    #[serde(default, alias = "lastMessage")]
    pub last_message: Option<ConversationLastMessage>,
    #[serde(default)]
    pub unread: bool,
    #[serde(default, alias = "participants")]
    pub users: Vec<ConversationUser>,
}

impl ConversationItem {
    pub fn peer_user(&self, my_id: i64) -> Option<&ConversationUser> {
        self.users.iter().find(|u| u.id != my_id).or_else(|| self.users.first())
    }
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct DirectMessageSender {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub urn: String,
    #[serde(default, alias = "permalink")]
    pub username: String,
    #[serde(default, alias = "avatarUrl", alias = "userAvatarUrlTemplate")]
    pub avatar_url: Option<String>,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct DirectMessageItem {
    #[serde(default, alias = "id", deserialize_with = "deserialize_id_as_string")]
    pub urn: String,
    #[serde(default, alias = "body", alias = "message")]
    pub content: String,
    #[serde(default, alias = "user", alias = "author")]
    pub sender: Option<DirectMessageSender>,
    #[serde(default, alias = "createdAt", alias = "created_at", alias = "timestamp")]
    pub sent_at: Option<String>,
}

pub fn parse_user_reposts_page(value: serde_json::Value) -> ApiList<Track> {
    let mut seen = std::collections::HashSet::new();
    let collection = value
        .get("collection")
        .and_then(|items| items.as_array())
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let track = item
                .get("track")
                .or_else(|| item.get("playlist").is_none().then_some(item))?;
            serde_json::from_value::<Track>(track.clone()).ok()
        })
        .filter(|track| track.id != 0 && !track.title.is_empty() && seen.insert(track.id))
        .collect();
    let next_href = value
        .get("next_href")
        .and_then(|href| href.as_str())
        .filter(|href| !href.is_empty())
        .map(str::to_string);
    ApiList {
        collection,
        next_href,
    }
}

impl UserProfileV2 {
    pub fn parse_tracks(value_opt: &Option<serde_json::Value>) -> Vec<Track> {
        let Some(val) = value_opt else {
            return Vec::new();
        };
        if let Ok(list) = serde_json::from_value::<ApiList<Track>>(val.clone()) {
            return list.collection;
        }
        if let Some(arr) = val.get("collection").and_then(|c| c.as_array()) {
            return arr
                .iter()
                .filter_map(|item| {
                    let track = item.get("track").unwrap_or(item);
                    serde_json::from_value::<Track>(track.clone()).ok()
                })
                .collect();
        }
        if let Ok(tracks) = serde_json::from_value::<Vec<Track>>(val.clone()) {
            return tracks;
        }
        Vec::new()
    }

    pub fn parse_playlists(value_opt: &Option<serde_json::Value>) -> Vec<Playlist> {
        let Some(val) = value_opt else {
            return Vec::new();
        };
        if let Ok(list) = serde_json::from_value::<ApiList<Playlist>>(val.clone()) {
            return list.collection;
        }
        if let Some(arr) = val.get("collection").and_then(|c| c.as_array()) {
            return arr
                .iter()
                .filter_map(|item| {
                    let pl = item.get("playlist").unwrap_or(item);
                    serde_json::from_value::<Playlist>(pl.clone()).ok()
                })
                .collect();
        }
        if let Ok(playlists) = serde_json::from_value::<Vec<Playlist>>(val.clone()) {
            return playlists;
        }
        Vec::new()
    }

    pub fn parse_reposts(value_opt: &Option<serde_json::Value>) -> (Vec<Track>, Option<String>) {
        let Some(val) = value_opt else {
            return (Vec::new(), None);
        };
        let parsed = parse_user_reposts_page(val.clone());
        (parsed.collection, parsed.next_href)
    }

    pub fn parse_spotlight(value_opt: &Option<serde_json::Value>) -> (Vec<Track>, Vec<Playlist>) {
        let Some(val) = value_opt else {
            return (Vec::new(), Vec::new());
        };
        let items: Vec<serde_json::Value> = if let Some(arr) = val.get("collection").and_then(|c| c.as_array()) {
            arr.clone()
        } else if let Some(arr) = val.as_array() {
            arr.clone()
        } else {
            vec![]
        };

        let mut tracks = Vec::new();
        let mut playlists = Vec::new();
        for mut item in items {
            normalize_entity_ids(&mut item);
            let kind = item.get("kind").and_then(|k| k.as_str()).unwrap_or("");
            match kind {
                "track" => {
                    if let Ok(t) = serde_json::from_value::<Track>(item) {
                        if t.id > 0 {
                            tracks.push(t);
                        }
                    }
                }
                "playlist" | "album" => {
                    if let Ok(p) = serde_json::from_value::<Playlist>(item) {
                        if p.id > 0 {
                            playlists.push(p);
                        }
                    }
                }
                _ => {}
            }
        }
        (tracks, playlists)
    }
}

pub struct Api {
    http: reqwest::Client,
    pub base_v2: String,
    pub base_mobile: String,
    pub base_graph: String,
    client_id: String,
    access: Option<String>,
    use_cookies: bool,
    bridge: Option<std::sync::Arc<crate::sc_web::ScBridge>>,
}

impl Api {
    pub fn new(http: reqwest::Client, settings: &Settings) -> Api {
        let cid = settings
            .client_id_override
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(CLIENT_ID)
            .to_string();
        Api {
            http,
            base_v2: V2_API.to_string(),
            base_mobile: MOBILE_API.to_string(),
            base_graph: GRAPH_API.to_string(),
            client_id: cid,
            access: None,
            use_cookies: true,
            bridge: None,
        }
    }

    /// No OAuth token and no session cookies: for requests that go through
    /// a stranger's machine (a public proxy, see proxy_pool).
    pub fn anonymous(mut self) -> Self {
        self.access = None;
        self.use_cookies = false;
        self
    }

    pub fn with_access(mut self, access: Option<String>) -> Self {
        self.access = access.filter(|s| !s.is_empty());
        self
    }

    pub fn with_bridge(mut self, bridge: Option<std::sync::Arc<crate::sc_web::ScBridge>>) -> Self {
        self.bridge = bridge;
        self
    }

    pub fn with_client_id(mut self, client_id: &str) -> Self {
        if !client_id.trim().is_empty() {
            self.client_id = client_id.trim().to_string();
        }
        self
    }

    pub fn client_id(&self) -> &str {
        &self.client_id
    }

    /// Load the browser session-cookies (if the user authorized via cookie paste)
    /// — required for DataDome-passing write requests.
    fn cookie_header_for(&self, access: Option<&str>) -> Option<String> {
        if !self.use_cookies {
            return None;
        }
        let raw = crate::cookie_auth::load_cookies().unwrap_or_default();
        let cookies = crate::cookie_auth::cookies_with_access(&raw, access);
        (!cookies.is_empty()).then_some(cookies)
    }
    fn locale(&self) -> String {
        settings_region().unwrap_or_else(|| "en".to_string())
    }

    fn v2_url(&self, path_and_query: &str, cid: &str) -> String {
        let sep = if path_and_query.contains('?') {
            '&'
        } else {
            '?'
        };
        format!(
            "{}{}{}client_id={}&app_version={}&app_locale={}",
            self.base_v2,
            path_and_query,
            sep,
            cid,
            APP_VERSION,
            self.locale()
        )
    }

    fn trusted_api_url(&self, url: &reqwest::Url) -> bool {
        [&self.base_v2, &self.base_mobile]
            .iter()
            .filter_map(|base| reqwest::Url::parse(base).ok())
            .any(|base| base.origin() == url.origin())
    }

    /// Resolve cursors against the page that returned them, retaining its
    /// client ID. A cursor is an API request, never a CDN or arbitrary URL.
    fn collection_cursor(&self, base: &str, next: &str, cid: &str) -> Result<String> {
        let mut url = reqwest::Url::parse(base)?.join(next)?;
        if !self.trusted_api_url(&url) || !url.username().is_empty() || url.password().is_some() {
            anyhow::bail!("refusing external API collection cursor");
        }
        url.set_fragment(None);
        if !url.query_pairs().any(|(key, _)| key == "client_id") {
            url.query_pairs_mut().append_pair("client_id", cid);
        }
        if !url.query_pairs().any(|(key, _)| key == "app_locale") {
            url.query_pairs_mut()
                .append_pair("app_locale", &self.locale());
        }
        Ok(url.to_string())
    }

    fn normalize_cursors(
        &self,
        value: &mut serde_json::Value,
        base: &str,
        cid: &str,
    ) -> Result<()> {
        match value {
            serde_json::Value::Object(object) => {
                if let Some(next) = object.get_mut("next_href") {
                    if let Some(href) = next.as_str() {
                        *next = if href.trim().is_empty() {
                            serde_json::Value::Null
                        } else {
                            serde_json::Value::String(self.collection_cursor(base, href, cid)?)
                        };
                    }
                }
                for child in object.values_mut() {
                    self.normalize_cursors(child, base, cid)?;
                }
            }
            serde_json::Value::Array(items) => {
                for child in items {
                    self.normalize_cursors(child, base, cid)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    async fn get_json<T: for<'de> Deserialize<'de>>(&self, url: &str) -> Result<T> {
        self.get_json_with_access(url, self.access.as_deref()).await
    }

    async fn get_json_with_access<T: for<'de> Deserialize<'de>>(
        &self,
        url: &str,
        access: Option<&str>,
    ) -> Result<T> {
        let mut url = reqwest::Url::parse(url)?;
        let trusted = self.trusted_api_url(&url);
        let mut tried: std::collections::HashSet<String> = url
            .query_pairs()
            .filter(|(key, _)| key == "client_id")
            .map(|(_, value)| value.into_owned())
            .collect();
        loop {
            crate::console::http_request("GET", url.as_str(), None);
            let mut req = self
                .http
                .get(url.clone())
                .header("Accept", "application/json; charset=utf-8")
                .header("User-Agent", USER_AGENT)
                .header("App-Version", MOBILE_APP_VERSION);
            // CDN/transcoding URLs and server cursors must not receive account
            // credentials when they point outside the configured API origins.
            if trusted {
                if let Some(tok) = access {
                    req = req.header("Authorization", format!("OAuth {tok}"));
                }
                if let Some(cookies) = self.cookie_header_for(access) {
                    req = req.header("Cookie", cookies);
                }
            }
            let resp = req.send().await?;
            if trusted {
                self.handle_resp_cookie(&resp);
            }
            let status = resp.status();
            let headers = resp.headers().clone();
            let bytes = resp.bytes().await?;
            crate::console::http_response("GET", url.as_str(), status, &bytes);
            if status.is_success() {
                let mut value = entity_json(&bytes)?;
                if trusted {
                    let cid = url
                        .query_pairs()
                        .find(|(key, _)| key == "client_id")
                        .map(|(_, value)| value.into_owned())
                        .unwrap_or_else(|| self.client_id().to_string());
                    self.normalize_cursors(&mut value, url.as_str(), &cid)?;
                }
                return serde_json::from_value(value).with_context(|| {
                    format!("invalid JSON from {}", crate::console::redact(url.as_str()))
                });
            }
            let body = String::from_utf8_lossy(&bytes);
            let client_rejected = trusted
                && matches!(status.as_u16(), 401 | 403)
                && (access.is_none() || body.to_ascii_lowercase().contains("client_id"))
                && crate::captcha::url_in(&body).is_none()
                && url.query_pairs().any(|(key, _)| key == "client_id");
            if client_rejected {
                if let Some(&candidate) = CLIENT_ID_POOL.iter().find(|&&id| !tried.contains(id)) {
                    tried.insert(candidate.to_string());
                    let pairs: Vec<_> = url
                        .query_pairs()
                        .filter(|(key, _)| key != "client_id")
                        .map(|(key, value)| (key.into_owned(), value.into_owned()))
                        .collect();
                    url.set_query(None);
                    url.query_pairs_mut()
                        .extend_pairs(pairs)
                        .append_pair("client_id", candidate);
                    continue;
                }
            }
            let retry = headers
                .get(reqwest::header::RETRY_AFTER)
                .and_then(|v| v.to_str().ok())
                .map(|v| format!("; retry after {v}"))
                .unwrap_or_default();
            anyhow::bail!(
                "HTTP {status}{retry} for {}: {}",
                crate::console::redact(url.as_str()),
                crate::console::redact(&body)
                    .chars()
                    .take(180)
                    .collect::<String>()
            );
        }
    }
    pub async fn track(&self, id: i64, cid: &str) -> Result<Track> {
        let u = self.v2_url(&format!("/tracks/{id}"), cid);
        self.get_json(&u).await
    }

    pub async fn search_tracks(&self, q: &str, cid: &str, limit: usize) -> Result<ApiList<Track>> {
        let u = self.v2_url(
            &format!("/search/tracks?q={}&limit={}", urlencoding_lite(q), limit),
            cid,
        );
        self.get_json(&u).await
    }

    /// Mobile search autocomplete endpoint for instant search suggestions.
    pub async fn search_autocomplete(
        &self,
        query: &str,
        limit: usize,
        cid: &str,
    ) -> Result<Vec<SearchSuggestion>> {
        let q = urlencoding_lite(query);
        let url = format!(
            "{}/search/autocomplete?query={q}&limit={limit}&client_id={cid}&app_version={}&app_locale={}",
            self.base_mobile,
            APP_VERSION,
            self.locale()
        );
        let resp: SearchAutocompleteResponse = self.get_json(&url).await?;
        Ok(resp.collection)
    }

    /// Tracks with a genre or tag, as soundcloud.com's tag pages list them
    /// ("Hip-Hop & Rap", "digicore").
    pub async fn search_tracks_tagged(
        &self,
        tag: &str,
        cid: &str,
        limit: usize,
    ) -> Result<ApiList<Track>> {
        let u = self.v2_url(
            &format!(
                "/search/tracks?q=*&filter.genre_or_tag={}&limit={}",
                // the filter matches lowercase only ("Hip-Hop & Rap" finds nothing)
                urlencoding_lite(&tag.to_lowercase()),
                limit
            ),
            cid,
        );
        self.get_json(&u).await
    }

    pub async fn search_users(
        &self,
        q: &str,
        cid: &str,
        limit: usize,
    ) -> Result<ApiList<UserMini>> {
        let u = self.v2_url(
            &format!("/search/users?q={}&limit={}", urlencoding_lite(q), limit),
            cid,
        );
        self.get_json(&u).await
    }

    pub async fn search_playlists(
        &self,
        q: &str,
        cid: &str,
        limit: usize,
    ) -> Result<ApiList<Playlist>> {
        let u = self.v2_url(
            &format!(
                "/search/playlists?q={}&limit={}",
                urlencoding_lite(q),
                limit
            ),
            cid,
        );
        self.get_json(&u).await
    }

    pub async fn user_likes(&self, user_id: i64, cid: &str, limit: usize) -> Result<Vec<Track>> {
        let mut failures = Vec::new();
        for path in [
            format!("/users/{user_id}/likes?limit={limit}&linked_partitioning=1"),
            format!("/users/{user_id}/track_likes?limit={limit}&linked_partitioning=1"),
        ] {
            match self
                .get_json::<ApiList<LikeItem>>(&self.v2_url(&path, cid))
                .await
            {
                Ok(list) => {
                    return Ok(list
                        .collection
                        .into_iter()
                        .filter_map(|item| item.into_track())
                        .filter(|t| t.id > 0)
                        .collect())
                }
                Err(e) => {
                    let message = e.to_string();
                    if ![401, 403, 404, 405]
                        .iter()
                        .any(|status| message.starts_with(&format!("HTTP {status}")))
                        || crate::captcha::url_in(&message).is_some()
                    {
                        return Err(e);
                    }
                    failures.push(message);
                }
            }
        }
        anyhow::bail!("fetch likes failed: {}", failures.join("; "))
    }
    /// One page of a user's liked tracks, preserving the server cursor for
    /// demand-driven pagination in profile views.
    pub async fn user_liked_tracks_page(
        &self,
        user_id: i64,
        cid: &str,
        limit: usize,
    ) -> Result<ApiList<Track>> {
        let u = self.v2_url(
            &format!("/users/{user_id}/likes?limit={limit}&linked_partitioning=1"),
            cid,
        );
        let page: ApiList<LikeItem> = self.get_json(&u).await?;
        Ok(ApiList {
            collection: page
                .collection
                .into_iter()
                .filter_map(|item| item.into_track())
                .filter(|track| track.id != 0)
                .collect(),
            next_href: page.next_href.filter(|href| !href.is_empty()),
        })
    }

    pub async fn user_liked_tracks_next(
        &self,
        next_href: &str,
        cid: &str,
    ) -> Result<ApiList<Track>> {
        let url = self.collection_cursor(&format!("{}/", self.base_v2), next_href, cid)?;
        let page: ApiList<LikeItem> = self.get_json(&url).await?;
        Ok(ApiList {
            collection: page
                .collection
                .into_iter()
                .filter_map(|item| item.into_track())
                .filter(|track| track.id != 0)
                .collect(),
            next_href: page.next_href.filter(|href| !href.is_empty()),
        })
    }

    /// Hydrate stub track objects (id-only) returned by mixed-selections.
    pub async fn tracks_by_ids(&self, ids: &[i64], cid: &str) -> Result<Vec<Track>> {
        if ids.is_empty() {
            return Ok(vec![]);
        }
        let mut out = Vec::with_capacity(ids.len());
        for chunk in ids.chunks(50) {
            let joined = chunk
                .iter()
                .map(|id| id.to_string())
                .collect::<Vec<_>>()
                .join(",");
            let u = self.v2_url(&format!("/tracks?ids={joined}"), cid);
            // API returns a bare JSON array
            let batch: Vec<Track> = self.get_json(&u).await.context("track hydration failed")?;
            out.extend(
                batch
                    .into_iter()
                    .filter(|t| t.id != 0 && !t.title.is_empty()),
            );
        }
        Ok(out)
    }

    pub async fn playlist(&self, id: i64, cid: &str) -> Result<Playlist> {
        self.fetch_playlist_any(&id.to_string(), cid).await
    }

    /// Read details without hydrating or filtering track stubs.
    pub async fn playlist_metadata(&self, id: i64, cid: &str) -> Result<Playlist> {
        if id <= 0 {
            anyhow::bail!("invalid playlist ID");
        }
        self.get_json(&self.v2_url(&format!("/playlists/{id}"), cid))
            .await
    }

    /// Metadata-only updates preserve private and unavailable track entries.
    pub async fn update_playlist_details(
        &self,
        access: &str,
        playlist_id: i64,
        title: &str,
        description: &str,
        sharing: &str,
    ) -> Result<()> {
        if access.trim().is_empty()
            || playlist_id <= 0
            || title.trim().is_empty()
            || !matches!(sharing, "public" | "private")
        {
            anyhow::bail!("invalid playlist details or authentication");
        }
        let body = serde_json::json!({"playlist": {"title": title.trim(), "description": description, "sharing": sharing}});
        let response = self
            .web_write(
                access,
                reqwest::Method::PUT,
                &format!("/playlists/{playlist_id}"),
                Some(&body),
            )
            .await?;
        Self::check_write("edit playlist", response, false).await?;
        Ok(())
    }

    pub async fn fetch_playlist_any(&self, id_or_urn: &str, cid: &str) -> Result<Playlist> {
        let path = if id_or_urn.starts_with("soundcloud:system-playlists:") {
            format!("/system-playlists/{id_or_urn}")
        } else {
            format!("/playlists/{id_or_urn}")
        };
        let u = self.v2_url(&path, cid);
        let mut p: Playlist = self.get_json(&u).await?;
        if let Some(tracks) = &mut p.tracks {
            let stub_ids: Vec<i64> = tracks
                .iter()
                .filter(|t| t.title.is_empty() && t.id != 0)
                .map(|t| t.id)
                .collect();
            if !stub_ids.is_empty() {
                if let Ok(hydrated) = self.tracks_by_ids(&stub_ids, cid).await {
                    let map: std::collections::HashMap<i64, Track> =
                        hydrated.into_iter().map(|t| (t.id, t)).collect();
                    for t in tracks.iter_mut() {
                        if t.title.is_empty() {
                            if let Some(full) = map.get(&t.id) {
                                *t = full.clone();
                            }
                        }
                    }
                }
            }
            // Stubs still without a title are tracks the API wouldn't return
            // (private or removed): drop them rather than show blank
            // "Unknown / 0:00" rows. Playlist writes read their ids through
            // playlist_ids_for_write, so this can't drop tracks from a PUT.
            tracks.retain(|t| !t.title.is_empty());
        }
        Ok(p)
    }

    pub async fn related(&self, track_id: i64, cid: &str) -> Result<ApiList<Track>> {
        let u = self.v2_url(&format!("/tracks/{track_id}/related"), cid);
        self.get_json(&u).await
    }

    pub async fn mixed_selections(&self, cid: &str) -> Result<serde_json::Value> {
        let u = self.v2_url("/mixed-selections?limit=6", cid);
        self.get_json(&u).await
    }

    /// Follow-feed stream (posts and reposts of followed artists) — fallback
    /// data source for the stories module when artist shortcuts are missing.
    pub async fn stream_feed(&self, cid: &str, limit: usize) -> Result<serde_json::Value> {
        let u = self.v2_url(&format!("/stream?limit={limit}"), cid);
        self.get_json(&u).await
    }

    async fn get_mobile_json(&self, access: &str, path: &str) -> Result<serde_json::Value> {
        let url = format!("{}{}", self.base_mobile, path);
        self.get_json_with_access(&url, Some(access)).await
    }
    /// Artist shortcuts strip (SoundCloud stories): the followed artists that
    /// posted updates, with server-side read state.
    /// GET /you/artist_shortcuts → { "items": [{ user_urn, unread_update_at,
    /// has_read, user }] }
    pub async fn artist_shortcuts(&self, access: &str) -> Result<serde_json::Value> {
        self.get_mobile_json(access, "/you/artist_shortcuts").await
    }

    /// Stories of one artist shortcut.
    /// GET /you/artist_shortcuts/stories/{user_urn} → { artist_urn,
    /// last_read_story_timestamp, stories: [{ track_post | track_repost |
    /// playlist_post | playlist_repost }] }
    pub async fn artist_shortcut_stories(
        &self,
        access: &str,
        user_urn: &str,
    ) -> Result<serde_json::Value> {
        // URNs ("soundcloud:users:123") go into the path verbatim — colons are
        // legal in path segments and the official client does not escape them.
        self.get_mobile_json(access, &format!("/you/artist_shortcuts/stories/{user_urn}"))
            .await
    }

    /// Mark an artist's stories as read, exactly like the official client:
    /// POST /users/{urn}/updates/read_receipts with
    /// {"read_receipts":[{"artist": urn, "last_update_read": "yyyy/MM/dd HH:mm:ss +0000"}]}
    pub async fn artist_shortcut_mark_read(
        &self,
        access: &str,
        user_urn: &str,
        last_update_read: &str,
    ) -> Result<()> {
        let body = serde_json::json!({
            "read_receipts": [{
                "artist": user_urn,
                "last_update_read": last_update_read,
            }]
        });
        let url = format!(
            "{}/users/{user_urn}/updates/read_receipts",
            self.base_mobile
        );
        crate::console::http_request("POST", &url, Some(&body));
        let resp = self
            .http
            .post(&url)
            .header("Authorization", format!("OAuth {access}"))
            .header("Accept", "application/json; charset=utf-8")
            .header("Content-Type", "application/json; charset=utf-8")
            .header("User-Agent", USER_AGENT)
            .header("App-Version", MOBILE_APP_VERSION)
            .json(&body)
            .send()
            .await?;
        let status = resp.status();
        let response_url = resp.url().to_string();
        let response_body = resp.bytes().await?;
        crate::console::http_response("POST", &response_url, status, &response_body);
        if !status.is_success() {
            anyhow::bail!("HTTP {status} for read_receipts");
        }
        Ok(())
    }

    /// Record history using the existing mobile/web compatibility routes.
    /// The APK confirms reads, not these POSTs; only a successful response
    /// counts as a saved history entry.
    pub async fn record_listening_history(
        &self,
        access: &str,
        track_id: i64,
        played_at_ms: u64,
    ) -> Result<()> {
        if track_id <= 0 {
            anyhow::bail!("invalid track id for listening history: {track_id}");
        }
        self.write_with_fallback("record listening history", access,
            (reqwest::Method::POST, "/recently-played/tracks", Some(serde_json::json!({
                "collection": [{"played_at": played_at_ms, "urn": format!("soundcloud:tracks:{track_id}")}]
            }))),
            (reqwest::Method::POST, "/me/play-history", Some(serde_json::json!({"track_urn": format!("soundcloud:tracks:{track_id}")}))), false).await?;
        Ok(())
    }

    /// Sync unique local tracks; report a partial failure instead of claiming
    /// that every attempted entry was saved. This format has no timestamps,
    /// so ordering is represented with decreasing timestamps as before.
    pub async fn sync_history_batch(&self, access: &str, tracks: &[Track]) -> Result<usize> {
        let mut seen = std::collections::HashSet::new();
        let ids: Vec<_> = tracks
            .iter()
            .map(|t| t.id)
            .filter(|id| *id > 0 && seen.insert(*id))
            .collect();
        let mut saved = 0;
        let now = now_ms();
        for chunk in ids.chunks(50) {
            let collection: Vec<_> = chunk
                .iter()
                .enumerate()
                .map(|(i, id)| {
                    serde_json::json!({
                        "played_at": now.saturating_sub(((saved + i) as u64) * 60_000),
                        "urn": format!("soundcloud:tracks:{id}")
                    })
                })
                .collect();
            let body = serde_json::json!({"collection": collection});
            let resp = self
                .mobile_write(
                    reqwest::Method::POST,
                    access,
                    "/recently-played/tracks",
                    Some(&body),
                )
                .await
                .with_context(|| {
                    format!(
                        "history sync stopped after saving {saved} of {} tracks",
                        ids.len()
                    )
                })?;
            if resp.status().is_success() {
                saved += chunk.len();
                continue;
            }
            let status = resp.status();
            let headers = resp.headers().clone();
            let text = resp.text().await?;
            if !can_use_web_fallback(status, &text) {
                Self::check_write(
                    "sync listening history",
                    response_with_body(status, headers, text)?,
                    false,
                )
                .await
                .with_context(|| {
                    format!(
                        "history sync stopped after saving {saved} of {} tracks",
                        ids.len()
                    )
                })?;
            }
            for id in chunk {
                let body = serde_json::json!({"track_urn": format!("soundcloud:tracks:{id}")});
                let resp = self
                    .web_write(
                        access,
                        reqwest::Method::POST,
                        "/me/play-history",
                        Some(&body),
                    )
                    .await?;
                Self::check_write("sync listening history", resp, false)
                    .await
                    .with_context(|| {
                        format!(
                            "history sync stopped after saving {saved} of {} tracks",
                            ids.len()
                        )
                    })?;
                saved += 1;
            }
        }
        Ok(saved)
    }

    /// Combine full tracks and URN-only entries without dropping either or
    /// changing the server's order. Hydrate only incomplete track records.
    async fn history_tracks(
        &self,
        value: serde_json::Value,
        cid: &str,
        limit: usize,
    ) -> Result<Vec<Track>> {
        let collection = value
            .get("collection")
            .and_then(|v| v.as_array())
            .context("history response is missing collection")?;
        let mut order = Vec::new();
        let mut tracks = std::collections::HashMap::new();
        for item in collection {
            let value = item.get("track").unwrap_or(item);
            let track = serde_json::from_value::<Track>(value.clone())
                .ok()
                .filter(|t| t.id > 0);
            let id = track.as_ref().map(|t| t.id).or_else(|| {
                value
                    .get("track_urn")
                    .or_else(|| value.get("urn"))
                    .and_then(|v| v.as_str())
                    .and_then(|urn| urn.strip_prefix("soundcloud:tracks:"))
                    .and_then(|id| id.parse::<i64>().ok())
                    .filter(|id| *id > 0)
            });
            if let Some(id) = id {
                if !order.contains(&id) && order.len() < limit {
                    order.push(id);
                }
                if let Some(track) = track.filter(|t| !t.title.is_empty()) {
                    tracks.entry(id).or_insert(track);
                }
            }
        }
        let missing: Vec<_> = order
            .iter()
            .copied()
            .filter(|id| !tracks.contains_key(id))
            .collect();
        if !missing.is_empty() {
            for track in self.tracks_by_ids(&missing, cid).await? {
                tracks.insert(track.id, track);
            }
        }
        Ok(order
            .into_iter()
            .filter_map(|id| tracks.remove(&id))
            .collect())
    }

    /// Android's confirmed history endpoint is primary. Preserve real errors
    /// when neither API returned a valid collection.
    pub async fn fetch_listening_history(
        &self,
        access: &str,
        cid: &str,
        limit: usize,
    ) -> Result<Vec<Track>> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let mobile = self
            .get_mobile_json(access, &format!("/recently-played/tracks?limit={limit}"))
            .await;
        let mut failures = Vec::new();
        let mut valid_empty = false;
        match mobile {
            Ok(value) => {
                let tracks = self.history_tracks(value, cid, limit).await?;
                if !tracks.is_empty() {
                    return Ok(tracks);
                }
                valid_empty = true;
            }
            Err(e) => failures.push(format!("mobile: {e}")),
        }
        let url = self.v2_url(&format!("/me/play-history/tracks?limit={limit}"), cid);
        match self.get_json_with_access(&url, Some(access)).await {
            Ok(value) => match self.history_tracks(value, cid, limit).await {
                Ok(tracks) => return Ok(tracks),
                Err(e) => failures.push(format!("web: {e}")),
            },
            Err(e) => failures.push(format!("web: {e}")),
        }
        if valid_empty {
            return Ok(Vec::new());
        }
        anyhow::bail!("fetch listening history failed: {}", failures.join("; "))
    }
    /// Clear remote listening history and recently-played contexts like the Android app:
    /// DELETE /recently-played/tracks/all and DELETE /recently-played/contexts/all
    pub async fn clear_listening_history(&self, access: &str) -> Result<()> {
        let contexts = self
            .mobile_write_ok(
                "clear recently played contexts",
                reqwest::Method::DELETE,
                access,
                "/recently-played/contexts/all",
                None,
            )
            .await;
        let tracks = self
            .mobile_write_ok(
                "clear listening history tracks",
                reqwest::Method::DELETE,
                access,
                "/recently-played/tracks/all",
                None,
            )
            .await;
        match (contexts, tracks) {
            (Ok(()), Ok(())) => Ok(()),
            (Err(contexts), Ok(())) => {
                anyhow::bail!("tracks cleared, but contexts failed: {contexts}")
            }
            (Ok(()), Err(tracks)) => anyhow::bail!("contexts cleared, but tracks failed: {tracks}"),
            (Err(contexts), Err(tracks)) => {
                anyhow::bail!("history not cleared: {contexts}; {tracks}")
            }
        }
    }
    /// Check mobile authentication with read-only endpoints.
    pub async fn mobile_accepts(&self, access: &str) -> bool {
        self.get_mobile_json(access, "/me?treating=1").await.is_ok()
            || self
                .get_mobile_json(access, "/you/followings?limit=1")
                .await
                .is_ok()
    }

    pub async fn me(&self, access: &str) -> Result<Me> {
        if let Ok(value) = self.get_mobile_json(access, "/me?treating=1").await {
            let user = value.get("user").unwrap_or(&value);
            if let Ok(me) = serde_json::from_value::<Me>(user.clone()) {
                if me.id > 0 {
                    return Ok(me);
                }
            }
        }
        let url = self.v2_url("/me", self.client_id());
        let resp = self
            .http
            .get(&url)
            .header("Authorization", format!("OAuth {access}"))
            .header("Accept", "application/json")
            .send()
            .await?;
        let resp = Self::check_write("fetch current user", resp, false).await?;
        let value = entity_json(&resp.bytes().await?)?;
        let me: Me = serde_json::from_value(value.get("user").unwrap_or(&value).clone())?;
        if me.id <= 0 {
            anyhow::bail!("current user response contains no user ID");
        }
        Ok(me)
    }
    /// Write-request common headers (browser-like: origin + cookies) — DataDome
    /// expects these for anything that mutates state.
    fn browser_headers(&self, req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        let access = req
            .try_clone()
            .and_then(|request| request.build().ok())
            .and_then(|request| {
                request
                    .headers()
                    .get(reqwest::header::AUTHORIZATION)
                    .and_then(|value| value.to_str().ok())
                    .and_then(|value| value.strip_prefix("OAuth "))
                    .map(str::to_string)
            });
        let mut r = req
            .header(
                "User-Agent",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/138.0.0.0 Safari/537.36",
            )
            .header("Origin", "https://soundcloud.com")
            .header("Referer", "https://soundcloud.com/")
            .header("Accept", "application/json, text/javascript, */*; q=0.01")
            .header("Accept-Language", "en-US,en;q=0.9,ru;q=0.8")
            .header("sec-ch-ua", "\"Chromium\";v=\"138\", \"Not?A_Brand\";v=\"24\", \"Google Chrome\";v=\"138\"")
            .header("sec-ch-ua-mobile", "?0")
            .header("sec-ch-ua-platform", "\"Windows\"")
            .header("sec-fetch-dest", "empty")
            .header("sec-fetch-mode", "cors")
            .header("sec-fetch-site", "same-site");
        if let Some(ck) = self.cookie_header_for(access.as_deref().or(self.access.as_deref())) {
            r = r.header("Cookie", ck);
        }
        r
    }

    /// DataDome answered a write with its check: shown in a visible captcha
    /// window (wavify.exe --sc-captcha). True once passed (the write is to
    /// go again), or when a check was just passed and this is still refused
    /// (no second check then).
    async fn try_check(&self, body: &str) -> bool {
        let Some(url) = crate::captcha::url_in(body).filter(|u| !crate::captcha::is_block(u))
        else {
            return false;
        };
        if crate::captcha::passed_recently() {
            return true;
        }
        if crate::sc_web::solve_captcha_window(&url).await {
            crate::captcha::note_passed();
            true
        } else {
            false
        }
    }

    fn handle_resp_cookie(&self, resp: &reqwest::Response) {
        for val in resp.headers().get_all("set-cookie") {
            if let Ok(s) = val.to_str() {
                crate::cookie_auth::update_datadome_cookie(s);
            }
        }
    }

    /// A write the way the Android app sends it: api-mobile.soundcloud.com,
    /// the Android User-Agent, OAuth header, and stored session cookies.
    /// Both api-v2 and api-mobile sit behind DataDome protection.
    async fn mobile_write(
        &self,
        method: reqwest::Method,
        access: &str,
        path: &str,
        body: Option<&serde_json::Value>,
    ) -> Result<reqwest::Response> {
        validate_account_write(access, &[])?;
        if crate::captcha::backing_off() {
            return Ok(refused_response(
                reqwest::StatusCode::FORBIDDEN,
                BROWSER_CHECK,
            ));
        }
        let url = format!("{}{}", self.base_mobile, path);
        for attempt in 0..2 {
            crate::console::http_request(method.as_str(), &url, body);
            let mut req = self
                .http
                .request(method.clone(), &url)
                .header("Authorization", format!("OAuth {access}"))
                .header("Accept", "application/json; charset=utf-8")
                .header("User-Agent", USER_AGENT)
                .header("App-Version", MOBILE_APP_VERSION);
            if let Some(cookies) = self.cookie_header_for(Some(access)) {
                req = req.header("Cookie", cookies);
            }
            if let Some(body) = body {
                req = req.json(body);
            }
            let resp = req.send().await?;
            self.handle_resp_cookie(&resp);
            let status = resp.status();
            let headers = resp.headers().clone();
            let bytes = resp.bytes().await?;
            crate::console::http_response(method.as_str(), &url, status, &bytes);
            let text = String::from_utf8_lossy(&bytes).into_owned();
            if status == reqwest::StatusCode::FORBIDDEN {
                if attempt == 0 && self.try_check(&text).await {
                    continue;
                }
                if crate::captcha::url_in(&text).is_some() {
                    crate::captcha::note_challenge();
                    return Ok(refused_response(status, BROWSER_CHECK));
                }
            }
            return response_with_body(status, headers, text);
        }
        unreachable!("a write is retried at most once after a browser check")
    }

    async fn mobile_write_ok(
        &self,
        what: &str,
        method: reqwest::Method,
        access: &str,
        path: &str,
        body: Option<serde_json::Value>,
    ) -> Result<()> {
        let resp = self
            .mobile_write(method, access, path, body.as_ref())
            .await?;
        Self::check_write(what, resp, false).await?;
        Ok(())
    }
    /// POST a GraphQL document to graph.soundcloud.com like the Android app
    /// ({query, variables}); returns `data`, or the first GraphQL error.
    async fn graphql(
        &self,
        access: Option<&str>,
        query: &str,
        variables: serde_json::Value,
    ) -> Result<serde_json::Value> {
        let access = access
            .or(self.access.as_deref())
            .filter(|token| !token.is_empty());
        let payload = serde_json::json!({"query": query, "variables": variables});
        for attempt in 0..2 {
            crate::console::http_request("POST", &self.base_graph, Some(&payload));
            let mut req = self
                .http
                .post(&self.base_graph)
                .header("Accept", "application/json; charset=utf-8")
                .header("User-Agent", USER_AGENT)
                .header("App-Version", MOBILE_APP_VERSION)
                .json(&payload);
            if let Some(token) = access.filter(|token| !token.is_empty()) {
                req = req.header("Authorization", format!("OAuth {token}"));
            }
            if let Some(cookies) = self.cookie_header_for(access) {
                req = req.header("Cookie", cookies);
            }
            let resp = req.send().await?;
            self.handle_resp_cookie(&resp);
            let status = resp.status();
            let headers = resp.headers().clone();
            let bytes = resp.bytes().await?;
            crate::console::http_response("POST", &self.base_graph, status, &bytes);
            let body = String::from_utf8_lossy(&bytes);
            if status == reqwest::StatusCode::FORBIDDEN
                && attempt == 0
                && self.try_check(&body).await
            {
                continue;
            }
            if !status.is_success() {
                Self::check_write(
                    "graphql",
                    response_with_body(status, headers, body.into_owned())?,
                    false,
                )
                .await?;
            }
            let value: serde_json::Value =
                serde_json::from_slice(&bytes).context("invalid GraphQL JSON response")?;
            if let Some(errors) = value
                .get("errors")
                .and_then(|value| value.as_array())
                .filter(|errors| !errors.is_empty())
            {
                anyhow::bail!(
                    "graphql: {}",
                    errors
                        .iter()
                        .map(|error| error
                            .get("message")
                            .and_then(|message| message.as_str())
                            .unwrap_or("unknown error"))
                        .collect::<Vec<_>>()
                        .join("; ")
                );
            }
            return value
                .get("data")
                .filter(|data| !data.is_null())
                .cloned()
                .context("GraphQL response is missing data");
        }
        unreachable!("GraphQL is retried at most once after a browser check")
    }
    /// Waveform reactions of a track at the given seconds, as the Android
    /// app polls them (ReactionsPerTarget): targets are "ts:<second>" under
    /// the track, up to `per_second` reactions each.
    pub async fn track_reactions(
        &self,
        access: Option<&str>,
        track_id: i64,
        seconds: &[u64],
        per_second: usize,
    ) -> Result<Vec<WaveReaction>> {
        const QUERY: &str =
            "query ReactionsPerTarget($interactionTypeUrn: String!, $limitPerTarget: Int!, \
            $parentUrn: String!, $targetUrns: [String!]!) { targetInteractions(interactionTypeUrn: \
            $interactionTypeUrn, parentUrn: $parentUrn, limitPerTarget: $limitPerTarget, \
            targetUrns: $targetUrns) { userInteraction targetUrn } }";
        // SoundCloud refuses a request over 200 (targets x limit): split
        const MAX_PER_REQUEST: usize = 200;
        let per_second = per_second.clamp(1, MAX_PER_REQUEST);
        let mut list = Vec::new();
        for chunk in seconds.chunks(MAX_PER_REQUEST / per_second) {
            let targets: Vec<String> = chunk.iter().map(|s| format!("ts:{s}")).collect();
            let data = self
                .graphql(
                    access,
                    QUERY,
                    serde_json::json!({
                        "interactionTypeUrn": TRACK_REACTION_TYPE,
                        "limitPerTarget": per_second,
                        "parentUrn": format!("soundcloud:tracks:{track_id}"),
                        "targetUrns": targets,
                    }),
                )
                .await?;
            let items = data
                .get("targetInteractions")
                .and_then(|l| l.as_array())
                .context("reaction response is missing its collection")?;
            list.extend(items.iter().cloned());
        }
        Ok(list
            .iter()
            .filter_map(|it| {
                let second = it
                    .get("targetUrn")?
                    .as_str()?
                    .rsplit(':')
                    .next()?
                    .parse()
                    .ok()?;
                let value = it.get("userInteraction")?.as_str()?;
                let codepoint = value
                    .strip_prefix(REACTION_VALUE_PREFIX)
                    .unwrap_or(value)
                    .to_string();
                Some(WaveReaction { second, codepoint })
            })
            .collect())
    }

    /// React at a second of a track (UpsertInteraction), as the Android
    /// app's quick-reaction bar does.
    pub async fn add_track_reaction(
        &self,
        access: &str,
        track_id: i64,
        second: u64,
        codepoint: &str,
    ) -> Result<()> {
        validate_account_write(access, &[track_id])?;
        if codepoint.trim().is_empty() {
            anyhow::bail!("missing reaction value");
        }
        const MUTATION: &str = "mutation UpsertInteraction($input: InteractionInput!) { \
            upsertInteraction(input: $input) { targetUrn } }";
        let data = self
            .graphql(
                Some(access),
                MUTATION,
                serde_json::json!({
                    "input": {
                        "targetUrn": format!("ts:{second}"),
                        "parentUrn": format!("soundcloud:tracks:{track_id}"),
                        "interactionTypeUrn": TRACK_REACTION_TYPE,
                        "interactionTypeValueUrn": format!("{REACTION_VALUE_PREFIX}{codepoint}"),
                    }
                }),
            )
            .await?;
        let expected = format!("ts:{second}");
        if data
            .get("upsertInteraction")
            .and_then(|value| value.get("targetUrn"))
            .and_then(|value| value.as_str())
            != Some(expected.as_str())
        {
            anyhow::bail!("reaction write was not confirmed for the requested target");
        }
        Ok(())
    }

    async fn send_browser_write<F>(&self, build_req: F) -> Result<reqwest::Response>
    where
        F: Fn() -> reqwest::RequestBuilder,
    {
        if crate::captcha::backing_off() {
            return Ok(refused_response(
                reqwest::StatusCode::FORBIDDEN,
                BROWSER_CHECK,
            ));
        }
        for attempt in 0..2 {
            let request = self.browser_headers(build_req()).build()?;
            let method = request.method().to_string();
            let url = request.url().to_string();
            crate::console::http_request_raw(
                &method,
                &url,
                request.body().and_then(reqwest::Body::as_bytes),
            );
            let resp = self.http.execute(request).await?;
            self.handle_resp_cookie(&resp);
            let status = resp.status();
            let headers = resp.headers().clone();
            let bytes = resp.bytes().await?;
            crate::console::http_response(&method, &url, status, &bytes);
            let body = String::from_utf8_lossy(&bytes).into_owned();
            if status == reqwest::StatusCode::FORBIDDEN {
                if attempt == 0 && self.try_check(&body).await {
                    continue;
                }
                if let Some(url) = crate::captcha::url_in(&body) {
                    crate::captcha::note_challenge();
                    return Ok(refused_response(
                        status,
                        if crate::captcha::is_block(&url) {
                            NETWORK_BLOCKED
                        } else {
                            BROWSER_CHECK
                        },
                    ));
                }
            }
            return response_with_body(status, headers, body);
        }
        unreachable!("a write is retried at most once after a browser check")
    }

    /// Send one web request with this API's base URL and configured client ID.
    async fn web_write(
        &self,
        access: &str,
        method: reqwest::Method,
        path: &str,
        body: Option<&serde_json::Value>,
    ) -> Result<reqwest::Response> {
        validate_account_write(access, &[])?;
        let url = self.v2_url(path, self.client_id());
        if let Some(bridge) = &self.bridge {
            let resp = bridge
                .request(&url, method.as_str(), body.cloned(), Some(access))
                .await?;
            return response_with_body(
                reqwest::StatusCode::from_u16(resp.status)?,
                resp.headers,
                resp.body,
            );
        }
        self.send_browser_write(|| {
            let req = self
                .http
                .request(method.clone(), &url)
                .header("Authorization", format!("OAuth {access}"));
            if let Some(body) = body {
                req.json(body)
            } else {
                req
            }
        })
        .await
    }

    async fn check_write(
        what: &str,
        resp: reqwest::Response,
        missing_ok: bool,
    ) -> Result<reqwest::Response> {
        let status = resp.status();
        if status.is_success() || (missing_ok && status == reqwest::StatusCode::NOT_FOUND) {
            return Ok(resp);
        }
        let retry_after = resp
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|v| v.to_str().ok())
            .map(|v| format!("; retry after {v}"))
            .unwrap_or_default();
        let body = resp.text().await?;
        anyhow::bail!(
            "{what} failed: HTTP {status}{retry_after}: {}",
            crate::console::redact(&body)
                .chars()
                .take(240)
                .collect::<String>()
        )
    }

    /// Use Android's route first. Only a rejected/unsupported route may fall
    /// back to the web API. A timeout or server failure can follow a completed
    /// write, and retrying it on another route can create duplicate objects.
    async fn write_with_fallback(
        &self,
        what: &str,
        access: &str,
        mobile: (reqwest::Method, &str, Option<serde_json::Value>),
        web: (reqwest::Method, &str, Option<serde_json::Value>),
        missing_ok: bool,
    ) -> Result<reqwest::Response> {
        let resp = self
            .mobile_write(mobile.0, access, mobile.1, mobile.2.as_ref())
            .await?;
        let status = resp.status();
        if status.is_success() {
            return Ok(resp);
        }
        let headers = resp.headers().clone();
        let body = resp.text().await?;
        if !can_use_web_fallback(status, &body) {
            return Self::check_write(what, response_with_body(status, headers, body)?, false)
                .await;
        }
        crate::dlog!("{what}: mobile HTTP {status}; trying web route once");
        let resp = self.web_write(access, web.0, web.1, web.2.as_ref()).await?;
        Self::check_write(what, resp, missing_ok).await
    }
    /// Android likes are batched URNs; the web route uses numeric IDs.
    pub async fn like_track(&self, access: &str, me_id: i64, track_id: i64) -> Result<()> {
        validate_account_write(access, &[me_id, track_id])?;
        self.write_with_fallback("like track", access,
            (reqwest::Method::POST, "/likes/tracks/create", Some(serde_json::json!({"likes": [{"target_urn": format!("soundcloud:tracks:{track_id}")}]}))),
            (reqwest::Method::PUT, &format!("/users/{me_id}/track_likes/{track_id}"), None), false).await?;
        Ok(())
    }

    pub async fn unlike_track(&self, access: &str, me_id: i64, track_id: i64) -> Result<()> {
        validate_account_write(access, &[me_id, track_id])?;
        self.write_with_fallback("unlike track", access,
            (reqwest::Method::POST, "/likes/tracks/delete", Some(serde_json::json!({"likes": [{"target_urn": format!("soundcloud:tracks:{track_id}")}]}))),
            (reqwest::Method::DELETE, &format!("/users/{me_id}/track_likes/{track_id}"), None), true).await?;
        Ok(())
    }

    pub async fn repost_track(&self, access: &str, _me_id: i64, track_id: i64) -> Result<()> {
        validate_account_write(access, &[track_id])?;
        self.write_with_fallback(
            "repost track",
            access,
            (
                reqwest::Method::POST,
                &format!("/reposts/tracks/soundcloud:tracks:{track_id}"),
                None,
            ),
            (
                reqwest::Method::PUT,
                &format!("/me/track_reposts/{track_id}"),
                None,
            ),
            false,
        )
        .await?;
        Ok(())
    }

    pub async fn unrepost_track(&self, access: &str, _me_id: i64, track_id: i64) -> Result<()> {
        validate_account_write(access, &[track_id])?;
        self.write_with_fallback(
            "unrepost track",
            access,
            (
                reqwest::Method::DELETE,
                &format!("/reposts/tracks/soundcloud:tracks:{track_id}"),
                None,
            ),
            (
                reqwest::Method::DELETE,
                &format!("/me/track_reposts/{track_id}"),
                None,
            ),
            true,
        )
        .await?;
        Ok(())
    }

    pub async fn follow_user(&self, access: &str, user_id: i64) -> Result<()> {
        validate_account_write(access, &[user_id])?;
        self.write_with_fallback(
            "follow user",
            access,
            (
                reqwest::Method::POST,
                &format!("/follows/users/soundcloud:users:{user_id}"),
                None,
            ),
            (
                reqwest::Method::POST,
                &format!("/me/followings/{user_id}"),
                None,
            ),
            false,
        )
        .await?;
        Ok(())
    }

    pub async fn unfollow_user(&self, access: &str, user_id: i64) -> Result<()> {
        validate_account_write(access, &[user_id])?;
        self.write_with_fallback(
            "unfollow user",
            access,
            (
                reqwest::Method::DELETE,
                &format!("/follows/users/soundcloud:users:{user_id}"),
                None,
            ),
            (
                reqwest::Method::DELETE,
                &format!("/me/followings/{user_id}"),
                None,
            ),
            true,
        )
        .await?;
        Ok(())
    }
    /// Fetch an entire collection without turning a failed page into an empty
    /// or truncated library. Authenticated cursors stay on our API origins.
    async fn collection_pages(
        &self,
        url: &str,
        access: Option<&str>,
        max_pages: usize,
    ) -> Result<Vec<serde_json::Value>> {
        let mut url = reqwest::Url::parse(url)?;
        let cid = url
            .query_pairs()
            .find(|(key, _)| key == "client_id")
            .map(|(_, value)| value.into_owned());
        let mut visited = std::collections::HashSet::new();
        let mut out = Vec::new();
        for _ in 0..max_pages {
            if !self.trusted_api_url(&url) {
                anyhow::bail!("refusing external API collection cursor");
            }
            if !visited.insert(url.to_string()) {
                anyhow::bail!("API collection cursor repeated");
            }
            let value: serde_json::Value = self.get_json_with_access(url.as_str(), access).await?;
            let items = value
                .get("collection")
                .and_then(|v| v.as_array())
                .or_else(|| value.as_array())
                .context("API response has no collection")?;
            out.extend(items.iter().cloned());
            let Some(next) = value
                .get("next_href")
                .and_then(|v| v.as_str())
                .filter(|next| !next.trim().is_empty())
            else {
                return Ok(out);
            };
            url = url.join(next)?;
            if !url.query_pairs().any(|(key, _)| key == "client_id") {
                if let Some(cid) = &cid {
                    url.query_pairs_mut().append_pair("client_id", cid);
                }
            }
        }
        anyhow::bail!("API collection exceeds {max_pages} pages; refusing a partial library")
    }

    pub async fn is_following(&self, access: &str, me_id: i64, user_id: i64) -> Result<bool> {
        Ok(self
            .my_following_ids(access, me_id)
            .await?
            .contains(&user_id))
    }

    /// IDs of users I follow. Errors leave the UI's cached state intact.
    pub async fn my_following_ids(
        &self,
        access: &str,
        me_id: i64,
    ) -> Result<std::collections::HashSet<i64>> {
        let url = self.v2_url(
            &format!("/users/{me_id}/followings/ids?limit=200&linked_partitioning=1"),
            self.client_id(),
        );
        self.collection_pages(&url, Some(access), 100)
            .await?
            .iter()
            .map(|item| membership_id(item, "soundcloud:users:").context("invalid following ID"))
            .collect()
    }

    /// SoundCloud mixes and stations saved in the user's library, by URN.
    pub async fn my_liked_system_playlists(
        &self,
        access: &str,
    ) -> Result<std::collections::HashSet<String>> {
        let url = self.v2_url("/me/system_playlist_likes/urns?limit=200", self.client_id());
        self.collection_pages(&url, Some(access), 100)
            .await?
            .iter()
            .map(|item| {
                item.as_str()
                    .or_else(|| item.get("urn").and_then(|v| v.as_str()))
                    .filter(|urn| urn.starts_with("soundcloud:system-playlists:"))
                    .map(str::to_string)
                    .context("invalid saved system-playlist URN")
            })
            .collect()
    }
    /// Save (or remove) a mix or station in the user's library.
    pub async fn like_system_playlist(
        &self,
        access: &str,
        me_id: i64,
        urn: &str,
        liked: bool,
    ) -> Result<()> {
        let method = if liked {
            reqwest::Method::DELETE
        } else {
            reqwest::Method::PUT
        };
        let resp = self
            .web_write(
                access,
                method,
                &format!("/users/{me_id}/system_playlist_likes/{urn}"),
                None,
            )
            .await?;
        Self::check_write("save station/mix", resp, liked).await?;
        Ok(())
    }
    /// IDs of tracks I reposted.
    pub async fn my_repost_ids(&self, access: &str) -> Result<std::collections::HashSet<i64>> {
        let url = self.v2_url(
            "/me/track_reposts/ids?limit=200&linked_partitioning=1",
            self.client_id(),
        );
        self.collection_pages(&url, Some(access), 100)
            .await?
            .iter()
            .map(|item| {
                membership_id(item, "soundcloud:tracks:").context("invalid reposted-track ID")
            })
            .collect()
    }
    /// Post a comment at `track_time` (ms) with body text.
    pub async fn post_comment(
        &self,
        access: &str,
        track_id: i64,
        body_text: &str,
        track_time_ms: u64,
    ) -> Result<Comment> {
        validate_account_write(access, &[track_id])?;
        if track_id <= 0 || body_text.trim().is_empty() {
            anyhow::bail!("invalid comment track or empty body");
        }
        let payload = serde_json::json!({"body": body_text, "track_time": track_time_ms});
        let mobile_path = format!("/tracks/soundcloud:tracks:{track_id}/comments");
        let mobile = self
            .mobile_write(reqwest::Method::POST, access, &mobile_path, Some(&payload))
            .await?;
        let resp = if mobile.status().is_success() {
            mobile
        } else {
            let status = mobile.status();
            let headers = mobile.headers().clone();
            let body = mobile.text().await?;
            if !can_use_web_fallback(status, &body) {
                return Err(Self::check_write(
                    "post comment",
                    response_with_body(status, headers, body)?,
                    false,
                )
                .await
                .unwrap_err());
            }
            let url = self.v2_url(&format!("/tracks/{track_id}/comments"), self.client_id());
            let timestamp = track_time_ms.to_string();
            let fields = [
                ("comment[body]", body_text),
                ("comment[timestamp]", timestamp.as_str()),
            ];
            let web = if let Some(bridge) = &self.bridge {
                let reply = bridge
                    .request_form(&url, "POST", &fields, Some(access))
                    .await?;
                response_with_body(
                    reqwest::StatusCode::from_u16(reply.status)?,
                    reply.headers,
                    reply.body,
                )?
            } else {
                self.send_browser_write(|| {
                    self.http
                        .post(&url)
                        .header("Authorization", format!("OAuth {access}"))
                        .form(&fields)
                })
                .await?
            };
            Self::check_write("post comment", web, false).await?
        };
        let value: serde_json::Value = resp
            .json()
            .await
            .context("comment was posted but its response could not be decoded")?;
        let comment = comment_from_json(value.get("comment").unwrap_or(&value));
        if comment.id <= 0 {
            anyhow::bail!("comment post succeeded but returned no comment ID");
        }
        Ok(comment)
    }

    pub async fn delete_comment(&self, access: &str, comment_id: i64) -> Result<()> {
        validate_account_write(access, &[comment_id])?;
        self.write_with_fallback(
            "delete comment",
            access,
            (
                reqwest::Method::DELETE,
                &format!("/comments/soundcloud:comments:{comment_id}"),
                None,
            ),
            (
                reqwest::Method::DELETE,
                &format!("/comments/{comment_id}"),
                None,
            ),
            true,
        )
        .await?;
        Ok(())
    }
    /// Radio: tracks from a track-station. Station URN derives from the track:
    /// soundcloud:system-playlists:track-stations:{id} — served via system-playlists.
    /// SoundCloud returns 50 stub track IDs that must be hydrated via tracks_by_ids.
    /// The original station order is strictly preserved via HashMap lookup.
    /// The seed track is guaranteed to be at index 0.
    /// If the system station playlist is empty or missing, falls back to seed track + related tracks.
    pub async fn station_for_track(
        &self,
        track_id: i64,
        cid: &str,
    ) -> Result<(Vec<Track>, Option<String>)> {
        let urn = format!("soundcloud:system-playlists:track-stations:{track_id}");
        let u = self.v2_url(&format!("/system-playlists/{urn}"), cid);
        let mut artwork_url = None;
        if let Ok(v) = self.get_json::<serde_json::Value>(&u).await {
            artwork_url = v
                .get("artwork_url")
                .and_then(serde_json::Value::as_str)
                .filter(|url| !url.is_empty())
                .map(str::to_string);
            let raw_tracks = v
                .get("tracks")
                .and_then(|t| t.as_array())
                .cloned()
                .unwrap_or_default();
            let ids: Vec<i64> = raw_tracks
                .iter()
                .filter_map(|t| t.get("id").and_then(|i| i.as_i64()))
                .filter(|id| *id != 0)
                .collect();
            if !ids.is_empty() {
                if let Ok(hydrated) = self.tracks_by_ids(&ids, cid).await {
                    let map: std::collections::HashMap<i64, Track> =
                        hydrated.into_iter().map(|t| (t.id, t)).collect();
                    let mut ordered: Vec<Track> =
                        ids.iter().filter_map(|id| map.get(id).cloned()).collect();
                    if !ordered.is_empty() {
                        // Ensure track_id is at index 0 if present in station, or if missing, fetch and prepend it
                        if let Some(pos) = ordered.iter().position(|t| t.id == track_id) {
                            if pos > 0 {
                                let seed = ordered.remove(pos);
                                ordered.insert(0, seed);
                            }
                        } else if let Ok(seed) = self.track(track_id, cid).await {
                            ordered.insert(0, seed);
                        }
                        return Ok((ordered, artwork_url));
                    }
                }
            }
        }
        // Fallback: seed track + related tracks
        let mut result = Vec::new();
        if let Ok(seed) = self.track(track_id, cid).await {
            result.push(seed);
        }
        if let Ok(rel) = self.related(track_id, cid).await {
            for t in rel.collection {
                if t.id != track_id && !result.iter().any(|r| r.id == t.id) {
                    result.push(t);
                }
            }
        }
        if !result.is_empty() {
            Ok((result, artwork_url))
        } else {
            anyhow::bail!("No station tracks found for track {}", track_id)
        }
    }

    /// Artist radio station. Hydrates stub track IDs and preserves station order.
    /// Falls back to user top tracks and related artists if station playlist is unavailable.
    pub async fn station_for_artist(
        &self,
        user_id: i64,
        cid: &str,
    ) -> Result<(Vec<Track>, Option<String>)> {
        let urn = format!("soundcloud:system-playlists:artist-stations:{user_id}");
        let u = self.v2_url(&format!("/system-playlists/{urn}"), cid);
        let mut artwork_url = None;
        if let Ok(v) = self.get_json::<serde_json::Value>(&u).await {
            artwork_url = v
                .get("artwork_url")
                .and_then(serde_json::Value::as_str)
                .filter(|url| !url.is_empty())
                .map(str::to_string);
            let raw_tracks = v
                .get("tracks")
                .and_then(|t| t.as_array())
                .cloned()
                .unwrap_or_default();
            let ids: Vec<i64> = raw_tracks
                .iter()
                .filter_map(|t| t.get("id").and_then(|i| i.as_i64()))
                .filter(|id| *id != 0)
                .collect();
            if !ids.is_empty() {
                if let Ok(hydrated) = self.tracks_by_ids(&ids, cid).await {
                    let map: std::collections::HashMap<i64, Track> =
                        hydrated.into_iter().map(|t| (t.id, t)).collect();
                    let ordered: Vec<Track> =
                        ids.iter().filter_map(|id| map.get(id).cloned()).collect();
                    if !ordered.is_empty() {
                        return Ok((ordered, artwork_url));
                    }
                }
            }
        }
        // Fallback: Artist top tracks (or all tracks) + related artists' top tracks
        let mut result = self.user_top_tracks(user_id, cid).await.unwrap_or_default();
        if result.is_empty() {
            result = self
                .user_all_tracks(user_id, cid, 20)
                .await
                .unwrap_or_default();
        }
        if let Ok(rel_artists) = self.user_related_artists(user_id, cid).await {
            for a in rel_artists.iter().take(5) {
                if result.len() >= 40 {
                    break;
                }
                if let Ok(a_tracks) = self.user_top_tracks(a.id, cid).await {
                    for t in a_tracks {
                        if !result.iter().any(|r| r.id == t.id) {
                            result.push(t);
                        }
                    }
                }
            }
        }
        if !result.is_empty() {
            Ok((result, artwork_url))
        } else {
            anyhow::bail!("No station tracks found for artist {}", user_id)
        }
    }

    /// Top tracks — web form first, then the mobile client's route if needed.
    pub async fn user_top_tracks(&self, user_id: i64, cid: &str) -> Result<Vec<Track>> {
        let u = self.v2_url(
            &format!("/users/{user_id}/toptracks?limit=10&offset=0&linked_partitioning=1"),
            cid,
        );
        match self.get_json::<ApiList<Track>>(&u).await {
            Ok(list) => Ok(list.collection),
            Err(web_error) => {
                let Some(access) = self.access.as_deref() else {
                    return Err(web_error);
                };
                let value = self
                    .get_mobile_json(access, &format!("/users/{user_id}/top-tracks"))
                    .await
                    .with_context(|| format!("web top-tracks request failed: {web_error}"))?;
                let list: ApiList<Track> = serde_json::from_value(value)
                    .context("mobile top-tracks response had an unexpected shape")?;
                Ok(list.collection)
            }
        }
    }

    /// All posted tracks for a profile (long pagination).
    pub async fn user_all_tracks(
        &self,
        user_id: i64,
        cid: &str,
        limit: usize,
    ) -> Result<Vec<Track>> {
        let u = self.v2_url(
            &format!(
                "/users/{user_id}/tracks?representation=&limit={limit}&offset=0&linked_partitioning=1"
            ),
            cid,
        );
        let list: ApiList<Track> = self.get_json(&u).await?;
        Ok(list.collection)
    }

    /// Followers list.
    pub async fn user_followers(
        &self,
        user_id: i64,
        cid: &str,
        limit: usize,
    ) -> Result<Vec<UserMini>> {
        Ok(self
            .user_followers_page(user_id, cid, limit)
            .await?
            .collection)
    }

    /// A followers page with its normalized continuation URL.
    pub async fn user_followers_page(
        &self,
        user_id: i64,
        cid: &str,
        limit: usize,
    ) -> Result<ApiList<UserMini>> {
        if user_id <= 0 || !(1..=200).contains(&limit) {
            anyhow::bail!("invalid user ID or followers page size");
        }
        let u = self.v2_url(
            &format!("/users/{user_id}/followers?limit={limit}&offset=0&linked_partitioning=1"),
            cid,
        );
        self.get_json(&u).await
    }

    /// Followings list.
    pub async fn user_followings(
        &self,
        user_id: i64,
        cid: &str,
        limit: usize,
    ) -> Result<Vec<UserMini>> {
        Ok(self
            .user_followings_page(user_id, cid, limit)
            .await?
            .collection)
    }

    /// A following-users page with its normalized continuation URL.
    pub async fn user_followings_page(
        &self,
        user_id: i64,
        cid: &str,
        limit: usize,
    ) -> Result<ApiList<UserMini>> {
        if user_id <= 0 || !(1..=200).contains(&limit) {
            anyhow::bail!("invalid user ID or followings page size");
        }
        let u = self.v2_url(
            &format!("/users/{user_id}/followings?limit={limit}&offset=0&linked_partitioning=1"),
            cid,
        );
        self.get_json(&u).await
    }

    pub async fn users_next(&self, next_href: &str, cid: &str) -> Result<ApiList<UserMini>> {
        if next_href.trim().is_empty() {
            anyhow::bail!("missing user collection cursor");
        }
        let url = self.collection_cursor(&format!("{}/", self.base_v2), next_href, cid)?;
        self.get_json(&url).await
    }

    /// Track likers / favoriters (users who liked the track).
    pub async fn track_favoriters(
        &self,
        track_id: i64,
        cid: &str,
        limit: usize,
    ) -> Result<Vec<UserMini>> {
        let u = self.v2_url(
            &format!("/tracks/{track_id}/likers?limit={limit}&offset=0&linked_partitioning=1"),
            cid,
        );
        let list: ApiList<UserMini> = self.get_json(&u).await?;
        Ok(list.collection)
    }

    /// Track reposters (users who reposted the track).
    pub async fn track_reposters(
        &self,
        track_id: i64,
        cid: &str,
        limit: usize,
    ) -> Result<Vec<UserMini>> {
        let u = self.v2_url(
            &format!("/tracks/{track_id}/reposters?limit={limit}&offset=0&linked_partitioning=1"),
            cid,
        );
        let list: ApiList<UserMini> = self.get_json(&u).await?;
        Ok(list.collection)
    }

    /// User's liked tracks (paginated single page).
    pub async fn user_liked_tracks(
        &self,
        user_id: i64,
        cid: &str,
        limit: usize,
    ) -> Result<Vec<Track>> {
        let u = self.v2_url(
            &format!("/users/{user_id}/likes?limit={limit}&linked_partitioning=1"),
            cid,
        );
        let list: ApiList<LikeItem> = self.get_json(&u).await?;
        let tracks = list
            .collection
            .into_iter()
            .filter_map(|it| it.into_track())
            .collect();
        Ok(tracks)
    }

    /// Related artists suggestions for the profile page.
    pub async fn user_related_artists(&self, user_id: i64, cid: &str) -> Result<Vec<UserMini>> {
        let u = self.v2_url(
            &format!(
                "/users/{user_id}/relatedartists?creators_only=false&page_size=12&limit=12&offset=0&linked_partitioning=1"
            ),
            cid,
        );
        let list: ApiList<UserMini> = self.get_json(&u).await?;
        Ok(list.collection)
    }

    pub async fn user_albums(&self, user_id: i64, cid: &str) -> Result<Vec<Playlist>> {
        let u = self.v2_url(&format!("/users/{user_id}/albums?limit=20"), cid);
        let list: ApiList<Playlist> = self.get_json(&u).await?;
        Ok(list.collection)
    }

    /// User's posted playlists (handles direct playlists and {playlist: {...}} wrappers).
    /// A user's playlists, 50 per page, following next_href for up to
    /// `max_pages` pages. When more than one page is wanted a failed later
    /// page is an error, not a silently shorter list.
    pub async fn user_playlists_posted(
        &self,
        user_id: i64,
        cid: &str,
        max_pages: usize,
    ) -> Result<Vec<Playlist>> {
        let first = self.v2_url(
            &format!("/users/{user_id}/playlists_without_albums?limit=50&linked_partitioning=1"),
            cid,
        );
        let mut v: serde_json::Value = match self.get_json(&first).await {
            Ok(v) => v,
            Err(_) => {
                let u2 = self.v2_url(
                    &format!("/users/{user_id}/playlists?limit=50&linked_partitioning=1"),
                    cid,
                );
                self.get_json(&u2).await?
            }
        };
        let mut out: Vec<Playlist> = Vec::new();
        let mut pages = 1;
        loop {
            if let Some(col) = v.get("collection").and_then(|c| c.as_array()) {
                for item in col {
                    let pl = item.get("playlist").cloned().or_else(|| Some(item.clone()));
                    if let Some(pl) = pl {
                        if let Ok(p) = serde_json::from_value::<Playlist>(pl) {
                            if p.id != 0 && !out.iter().any(|o| o.id == p.id) {
                                out.push(p);
                            }
                        }
                    }
                }
            }
            let next = v
                .get("next_href")
                .and_then(|n| n.as_str())
                .filter(|n| !n.is_empty())
                .map(str::to_string);
            let Some(next) = next else { break };
            if pages >= max_pages.max(1) {
                break;
            }
            pages += 1;
            let url = if next.contains("client_id=") {
                next
            } else {
                let sep = if next.contains('?') { '&' } else { '?' };
                format!("{next}{sep}client_id={cid}")
            };
            v = self.get_json(&url).await?;
        }
        Ok(out)
    }

    /// Tracks a user reposted — /users/{id}/reposts (wrappers {track}).
    pub async fn user_reposts(&self, user_id: i64, cid: &str) -> Result<Vec<Track>> {
        Ok(self.user_reposts_page(user_id, cid, 40).await?.collection)
    }

    /// One page of reposted tracks plus SoundCloud's cursor for the next page.
    pub async fn user_reposts_page(
        &self,
        user_id: i64,
        cid: &str,
        limit: usize,
    ) -> Result<ApiList<Track>> {
        let url = self.v2_url(
            &format!("/stream/users/{user_id}/reposts?limit={limit}&linked_partitioning=1"),
            cid,
        );
        let value: serde_json::Value = self.get_json(&url).await?;
        Ok(parse_user_reposts_page(value))
    }

    pub async fn user_reposts_next(&self, next_href: &str, cid: &str) -> Result<ApiList<Track>> {
        let url = self.collection_cursor(&format!("{}/", self.base_v2), next_href, cid)?;
        let value: serde_json::Value = self.get_json(&url).await?;
        Ok(parse_user_reposts_page(value))
    }

    /// Reposted tracks and playlists from one paginated stream request.
    pub async fn user_repost_items(
        &self,
        user_id: i64,
        cid: &str,
    ) -> Result<(Vec<Track>, Vec<Playlist>)> {
        let url = self.v2_url(
            &format!("/stream/users/{user_id}/reposts?limit=200&linked_partitioning=1"),
            cid,
        );
        let mut tracks = Vec::new();
        let mut playlists = Vec::new();
        let mut seen_tracks = std::collections::HashSet::new();
        let mut seen_playlists = std::collections::HashSet::new();
        for item in self
            .collection_pages(&url, self.access.as_deref(), 1000)
            .await?
        {
            let track_value = item
                .get("track")
                .or_else(|| item.get("playlist").is_none().then_some(&item));
            if let Some(t) = track_value {
                if let Ok(tr) = serde_json::from_value::<Track>(t.clone()) {
                    if tr.id != 0 && !tr.title.is_empty() && seen_tracks.insert(tr.id) {
                        tracks.push(tr);
                    }
                }
            }
            if let Some(value) = item.get("playlist") {
                if let Ok(playlist) = serde_json::from_value::<Playlist>(value.clone()) {
                    let key = playlist.id_or_urn();
                    if !key.is_empty() && !playlist.title.is_empty() && seen_playlists.insert(key) {
                        playlists.push(playlist);
                    }
                }
            }
        }
        Ok((tracks, playlists))
    }

    /// Playlists reposted by a user. The stream endpoint mixes repostable
    /// entity types in one collection; playlist reposts are wrapped as
    /// `{ playlist: ... }` (some responses use `track` only).
    pub async fn user_reposted_playlists(&self, user_id: i64, cid: &str) -> Result<Vec<Playlist>> {
        Ok(self.user_repost_items(user_id, cid).await?.1)
    }

    /// Next page for a search (follows next_href).
    pub async fn search_tracks_next(&self, next_href: &str) -> Result<ApiList<Track>> {
        let u =
            self.collection_cursor(&format!("{}/", self.base_v2), next_href, self.client_id())?;
        self.get_json(&u).await
    }

    /// Liked playlists, including every page. Never return a partial list on failure.
    pub async fn user_liked_playlists(&self, user_id: i64, cid: &str) -> Result<Vec<Playlist>> {
        self.liked_playlists_with_access(user_id, cid, self.access.as_deref())
            .await
    }

    async fn liked_playlists_with_access(
        &self,
        user_id: i64,
        cid: &str,
        access: Option<&str>,
    ) -> Result<Vec<Playlist>> {
        let url = self.v2_url(
            &format!("/users/{user_id}/playlist_likes?limit=200&linked_partitioning=1"),
            cid,
        );
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::new();
        for item in self.collection_pages(&url, access, 100).await? {
            let playlist: Playlist =
                serde_json::from_value(item.get("playlist").unwrap_or(&item).clone())?;
            if playlist.id <= 0 {
                anyhow::bail!("liked playlist has no ID");
            }
            if seen.insert(playlist.id) {
                out.push(playlist);
            }
        }
        Ok(out)
    }
    pub async fn like_playlist(&self, access: &str, me_id: i64, playlist_id: i64) -> Result<()> {
        validate_account_write(access, &[me_id, playlist_id])?;
        self.write_with_fallback("like playlist", access,
            (reqwest::Method::POST, "/likes/playlists/create", Some(serde_json::json!({"likes": [{"target_urn": format!("soundcloud:playlists:{playlist_id}")}]}))),
            (reqwest::Method::PUT, &format!("/users/{me_id}/playlist_likes/{playlist_id}"), None), false).await?;
        Ok(())
    }

    pub async fn unlike_playlist(&self, access: &str, me_id: i64, playlist_id: i64) -> Result<()> {
        validate_account_write(access, &[me_id, playlist_id])?;
        self.write_with_fallback("unlike playlist", access,
            (reqwest::Method::POST, "/likes/playlists/delete", Some(serde_json::json!({"likes": [{"target_urn": format!("soundcloud:playlists:{playlist_id}")}]}))),
            (reqwest::Method::DELETE, &format!("/users/{me_id}/playlist_likes/{playlist_id}"), None), true).await?;
        Ok(())
    }
    /// Full user record (followers, followings counts, description, verified).
    pub async fn user_full(&self, user_id: i64, cid: &str) -> Result<serde_json::Value> {
        let u = self.v2_url(&format!("/users/{user_id}"), cid);
        self.get_json(&u).await
    }

    /// Resolve a canonical SoundCloud URL (track, user, playlist) via /resolve
    pub async fn resolve_url(&self, url: &str, cid: &str) -> Result<serde_json::Value> {
        let clean_url = url.trim();
        let canonical_url =
            if !clean_url.starts_with("http://") && !clean_url.starts_with("https://") {
                format!("https://{clean_url}")
            } else {
                clean_url.to_string()
            };
        let encoded = urlencoding_lite(&canonical_url);
        let u = format!("{}/resolve?url={encoded}&client_id={cid}", self.base_v2);
        self.get_json(&u).await
    }

    pub async fn resolve(&self, url: &str, cid: &str) -> Result<ResolvedEntity> {
        let v = self.resolve_url(url, cid).await?;
        let kind = v.get("kind").and_then(|k| k.as_str()).unwrap_or("");
        match kind {
            "track" => {
                let t: Track = serde_json::from_value(v)?;
                Ok(ResolvedEntity::Track(Box::new(t)))
            }
            "user" => {
                let u: UserMini = serde_json::from_value(v)?;
                Ok(ResolvedEntity::User(u))
            }
            "playlist" => {
                let p: Playlist = serde_json::from_value(v)?;
                Ok(ResolvedEntity::Playlist(Box::new(p)))
            }
            _ => Ok(ResolvedEntity::Unknown(v)),
        }
    }

    /// My reposted-track ids come via /me/track_reposts/ids; liked playlist ids:
    pub async fn my_liked_playlist_ids(
        &self,
        access: &str,
        me_id: i64,
    ) -> Result<std::collections::HashSet<i64>> {
        Ok(self
            .liked_playlists_with_access(me_id, self.client_id(), Some(access))
            .await?
            .into_iter()
            .map(|p| p.id)
            .collect())
    }

    /// IDs of tracks I liked, following continuation cursors.
    pub async fn my_liked_track_ids(
        &self,
        access: &str,
        me_id: i64,
    ) -> Result<std::collections::HashSet<i64>> {
        let url = self.v2_url(
            &format!("/users/{me_id}/track_likes/ids?limit=200&linked_partitioning=1"),
            self.client_id(),
        );
        match self.collection_pages(&url, Some(access), 100).await {
            Ok(pages) => Ok(pages
                .iter()
                .filter_map(|item| membership_id(item, "soundcloud:tracks:"))
                .collect()),
            Err(_) => {
                let fallback = self.v2_url(
                    &format!("/users/{me_id}/likes/ids?limit=200&linked_partitioning=1"),
                    self.client_id(),
                );
                Ok(self
                    .collection_pages(&fallback, Some(access), 100)
                    .await?
                    .iter()
                    .filter_map(|item| membership_id(item, "soundcloud:tracks:"))
                    .collect())
            }
        }
    }

    /// Reorder a playlist's tracks using the authenticated web endpoint.
    pub async fn reorder_playlist_tracks(
        &self,
        access: &str,
        playlist_id: i64,
        ordered_track_ids: &[i64],
    ) -> Result<()> {
        validate_account_write(access, &[playlist_id])?;
        if ordered_track_ids.is_empty() {
            anyhow::bail!("cannot reorder an empty track list");
        }
        let tracks_payload: Vec<_> = ordered_track_ids
            .iter()
            .map(|id| serde_json::json!({"id": id}))
            .collect();
        let body = serde_json::json!({
            "playlist": {
                "tracks": tracks_payload
            }
        });
        let resp = self
            .web_write(
                access,
                reqwest::Method::PUT,
                &format!("/playlists/{playlist_id}"),
                Some(&body),
            )
            .await?;
        Self::check_write("reorder playlist tracks", resp, false).await?;
        Ok(())
    }
    /// Direct mobile HLS stream URL (returns M3U8 playlist directly without transcoding hop).
    pub fn direct_stream_hls_url(&self, track_id: i64, cid: &str) -> String {
        format!(
            "{}/tracks/soundcloud:tracks:{track_id}/streams/hls?client_id={cid}",
            self.base_mobile
        )
    }

    /// Direct mobile progressive HTTPS stream URL (returns raw audio stream directly).
    pub fn direct_stream_https_url(&self, track_id: i64, cid: &str) -> String {
        format!(
            "{}/tracks/soundcloud:tracks:{track_id}/streams/https?client_id={cid}",
            self.base_mobile
        )
    }

    /// Direct mobile HLS snippet preview URL (returns M3U8 for preview clips directly).
    pub fn direct_stream_hls_snippet_url(&self, track_id: i64, cid: &str) -> String {
        format!(
            "{}/tracks/soundcloud:tracks:{track_id}/streams/hls/snippet?client_id={cid}",
            self.base_mobile
        )
    }

    /// Progressive CDN URL, or HLS resolved into the FULL ordered list of
    /// media chunk URLs (so the player can stream the whole track, chunk by
    /// chunk, without downloading it upfront).
    pub async fn resolve_stream(
        &self,
        track_id: i64,
        cid: &str,
        quality: &str,
    ) -> Result<StreamSource> {
        match self.track(track_id, cid).await {
            Ok(t) => self.resolve_stream_track(&t, cid, quality).await,
            Err(e) => {
                crate::log!("track fetch failed ({e}), attempting direct mobile stream fallback");
                let hls_direct = self.direct_stream_hls_url(track_id, cid);
                if let Ok(s) = self.resolve_hls(&hls_direct).await {
                    return Ok(s);
                }
                let https_direct = self.direct_stream_https_url(track_id, cid);
                Ok(StreamSource::Single(https_direct))
            }
        }
    }

    /// Resolve stream directly from an existing Track object (skipping GET /tracks/{id}).
    pub async fn resolve_stream_track(
        &self,
        t: &Track,
        cid: &str,
        quality: &str,
    ) -> Result<StreamSource> {
        match self.resolve_transcoding_source(t, cid, quality).await {
            Ok((url, hls)) => {
                if hls {
                    match self.resolve_hls(&url).await {
                        Ok(s) => return Ok(s),
                        Err(e) => {
                            crate::log!("hls resolution failed ({e}), falling back to progressive");
                            if let Ok(prog_url) =
                                self.resolve_transcoding(t, cid, "progressive").await
                            {
                                return Ok(StreamSource::Single(prog_url));
                            }
                            return self.resolve_mobile_stream(t.id, cid).await;
                        }
                    }
                }
                Ok(StreamSource::Single(url))
            }
            Err(e) => {
                crate::log!(
                    "resolve_transcoding failed ({e}), attempting direct mobile stream fallback"
                );
                self.resolve_mobile_stream(t.id, cid).await
            }
        }
    }

    /// Same as resolve_stream but reuses an already fetched Track (no HLS resolution).
    pub async fn resolve_transcoding(&self, t: &Track, cid: &str, quality: &str) -> Result<String> {
        Ok(self.resolve_transcoding_source(t, cid, quality).await?.0)
    }

    async fn resolve_mobile_stream(&self, track_id: i64, cid: &str) -> Result<StreamSource> {
        let hls_direct = self.direct_stream_hls_url(track_id, cid);
        if let Ok(source) = self.resolve_hls(&hls_direct).await {
            return Ok(source);
        }
        Ok(StreamSource::Single(
            self.direct_stream_https_url(track_id, cid),
        ))
    }

    async fn resolve_transcoding_source(
        &self,
        t: &Track,
        cid: &str,
        quality: &str,
    ) -> Result<(String, bool)> {
        let media = t.media.clone().unwrap_or_default();
        let score = |tr: &Transcoding| -> i32 {
            let proto = tr
                .format
                .as_ref()
                .and_then(|f| f.protocol.clone())
                .unwrap_or_default();
            let preset = tr.preset.clone().unwrap_or_default();
            let is_highest = quality == "highest" || quality == "hls" || quality == "hq";
            let is_lowest = quality == "lowest";
            let is_hq = preset.contains("hq") || preset.contains("256") || preset.contains("high");
            let is_mp3 = preset.contains("mp3");
            let is_aac = preset.contains("aac");
            let is_opus = preset.contains("opus");

            if is_highest {
                if is_hq && is_aac {
                    120
                } else if is_hq {
                    110
                } else if is_mp3 && proto == "progressive" {
                    100
                } else if is_mp3 && proto == "hls" {
                    90
                } else if is_aac {
                    80
                } else {
                    30
                }
            } else if is_lowest {
                if is_opus {
                    100
                } else if is_mp3 && proto == "progressive" {
                    80
                } else if is_mp3 && proto == "hls" {
                    70
                } else {
                    40
                }
            } else {
                if is_mp3 && proto == "progressive" {
                    100
                } else if is_mp3 && proto == "hls" {
                    90
                } else if is_aac {
                    70
                } else {
                    30
                }
            }
        };
        let mut transcodings: Vec<&Transcoding> = media
            .transcodings
            .iter()
            .filter(|tr| tr.url.is_some())
            .filter(|tr| {
                quality != "progressive"
                    || tr.format.as_ref().and_then(|f| f.protocol.as_deref()) == Some("progressive")
            })
            .collect();
        transcodings.sort_by_key(|tr| std::cmp::Reverse(score(tr)));

        for tr in transcodings {
            if let Some(url) = &tr.url {
                let sep = if url.contains('?') { '&' } else { '?' };
                if let Ok(resolved) = self
                    .get_json::<TranscodingUrl>(&format!("{url}{sep}client_id={cid}"))
                    .await
                {
                    if !resolved.url.is_empty() {
                        let hls = tr.format.as_ref().and_then(|f| f.protocol.as_deref())
                            == Some("hls")
                            || reqwest::Url::parse(&resolved.url)
                                .is_ok_and(|url| url.path().ends_with(".m3u8"));
                        return Ok((resolved.url, hls));
                    }
                }
            }
        }
        anyhow::bail!("no stream for track (quality={quality})")
    }
    /// Resolve master playlists and relative media/init URLs through the URL
    /// parser, including root-relative paths and parent directory references.
    async fn resolve_hls(&self, m3u8_url: &str) -> Result<StreamSource> {
        let mut url = reqwest::Url::parse(m3u8_url)?;
        for _ in 0..4 {
            crate::console::http_request("GET", url.as_str(), None);
            let trusted = self.trusted_api_url(&url);
            let mut request = self.http.get(url.clone()).header("Accept", "*/*");
            if trusted {
                request = request
                    .header("User-Agent", USER_AGENT)
                    .header("App-Version", MOBILE_APP_VERSION);
                if let Some(access) = self.access.as_deref() {
                    request = request.header("Authorization", format!("OAuth {access}"));
                }
                if let Some(cookies) = self.cookie_header_for(self.access.as_deref()) {
                    request = request.header("Cookie", cookies);
                }
            }
            let resp = request.send().await?;
            if trusted {
                self.handle_resp_cookie(&resp);
            }
            let status = resp.status();
            let response_url = resp.url().clone();
            let bytes = resp.bytes().await?;
            crate::console::http_response("GET", response_url.as_str(), status, &bytes);
            if !status.is_success() {
                anyhow::bail!("HLS playlist request failed: HTTP {status}");
            }
            let body = String::from_utf8_lossy(&bytes);
            if !body
                .trim_start_matches('\u{feff}')
                .trim_start()
                .starts_with("#EXTM3U")
            {
                anyhow::bail!("invalid HLS playlist");
            }
            let mut init = None;
            let mut chunks = Vec::new();
            let mut variant = None;
            let mut variant_pending = false;
            for line in body.lines().map(str::trim).filter(|line| !line.is_empty()) {
                if line.starts_with("#EXT-X-STREAM-INF:") {
                    variant_pending = true;
                    continue;
                }
                if let Some(attrs) = line.strip_prefix("#EXT-X-MAP:") {
                    if let Some((_, rest)) = attrs.split_once("URI=\"") {
                        let uri = rest.split('"').next().context("missing HLS init URI")?;
                        init = Some(response_url.join(uri)?.to_string());
                    }
                    continue;
                }
                if line.starts_with('#') {
                    continue;
                }
                let media = response_url.join(line)?.to_string();
                if variant_pending {
                    if variant.is_none() {
                        variant = Some(media);
                    }
                    variant_pending = false;
                } else {
                    chunks.push(media);
                }
            }
            if let Some(master) = variant {
                url = reqwest::Url::parse(&master)?;
                continue;
            }
            if chunks.is_empty() {
                anyhow::bail!("HLS playlist has no chunks");
            }
            return Ok(StreamSource::Chunks { init, chunks });
        }
        anyhow::bail!("HLS master playlist nesting exceeds the supported depth")
    }
    /// Waveform peak samples: JSON at waveform_url → 0..~140 amplitude per pixel.
    pub async fn waveform(&self, track_id: i64, cid: &str) -> Result<Vec<u8>> {
        let t = self.track(track_id, cid).await?;
        let wf_url = match t.waveform_url {
            Some(u) if !u.is_empty() => u,
            _ => anyhow::bail!("no waveform_url for track {track_id}"),
        };
        // Clean URL: wave.sndcdn.com is a static CDN asset and does not accept or need client_id
        let clean_url = if wf_url.contains("sndcdn.com") {
            wf_url.split('?').next().unwrap_or(&wf_url).to_string()
        } else if wf_url.contains('?') {
            wf_url
        } else {
            format!("{wf_url}?client_id={cid}")
        };

        let fetch_res: Result<serde_json::Value> = match self.get_json(&clean_url).await {
            Ok(v) => Ok(v),
            Err(e) => {
                crate::log!("fetching waveform via main http failed: {e}; trying direct reqwest");
                // Direct reqwest without proxy with 5s timeout
                match reqwest::Client::builder()
                    .timeout(std::time::Duration::from_secs(5))
                    .build()
                {
                    Ok(client) => match client.get(&clean_url).send().await {
                        Ok(resp) if resp.status().is_success() => {
                            resp.json::<serde_json::Value>().await.map_err(Into::into)
                        }
                        _ => Err(e),
                    },
                    Err(_) => Err(e),
                }
            }
        };

        match fetch_res {
            Ok(v) => {
                let samples = v
                    .get("samples")
                    .and_then(|s| s.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|x| x.as_u64().map(|n| n.min(255) as u8))
                            .collect::<Vec<u8>>()
                    })
                    .unwrap_or_default();
                if !samples.is_empty() {
                    return Ok(samples);
                }
            }
            Err(e) => {
                crate::log!("waveform fetch failed ({e}); using synthetic fallback peaks");
            }
        }

        // Synthetic fallback peaks: 100 samples simulating a musical waveform (40..110 amp)
        let fallback: Vec<u8> = (0..100)
            .map(|i| {
                let angle = (i as f32) * 0.15;
                (60.0 + 35.0 * angle.sin().abs()) as u8
            })
            .collect();
        Ok(fallback)
    }

    /// Paginated comments for a track (timestamp in ms from track start).
    pub async fn comments(
        &self,
        track_id: i64,
        cid: &str,
        limit: usize,
    ) -> Result<(Vec<Comment>, Option<String>)> {
        let u = self.v2_url(
            &format!("/tracks/{track_id}/comments?limit={limit}&threaded=0"),
            cid,
        );
        let list: ApiList<Comment> = self.get_json(&u).await?;
        Ok((list.collection, list.next_href))
    }

    pub async fn comments_next(&self, next_href: &str) -> Result<(Vec<Comment>, Option<String>)> {
        let u =
            self.collection_cursor(&format!("{}/", self.base_v2), next_href, self.client_id())?;
        let list: ApiList<Comment> = self.get_json(&u).await?;
        Ok((list.collection, list.next_href))
    }

    /// Full liked-tracks list with pagination (follows next_href until exhausted).
    pub async fn all_user_likes(
        &self,
        user_id: i64,
        cid: &str,
        limit: usize,
    ) -> Result<Vec<Track>> {
        let url = self.v2_url(
            &format!("/users/{user_id}/likes?limit={limit}&linked_partitioning=1"),
            cid,
        );
        let mut out = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for value in self
            .collection_pages(&url, self.access.as_deref(), 1000)
            .await?
        {
            let item: LikeItem = serde_json::from_value(value)?;
            if let Some(track) = item.into_track() {
                if seen.insert(track.id) {
                    out.push(track);
                }
            }
        }
        crate::log!("likes done: {} total", out.len());
        Ok(out)
    }
    /// User's external web profiles (Instagram, Twitter, YouTube, Spotify, website, etc.)
    pub async fn user_web_profiles(&self, user_id: i64, cid: &str) -> Result<Vec<WebProfile>> {
        let u = self.v2_url(
            &format!("/users/soundcloud:users:{user_id}/web-profiles"),
            cid,
        );
        if let Ok(profiles) = self.get_json::<Vec<WebProfile>>(&u).await {
            return Ok(profiles);
        }
        let list: ApiList<WebProfile> = self.get_json(&u).await?;
        Ok(list.collection)
    }

    /// Comprehensive user profile from the mobile API: returns user info,
    /// spotlight, playlists, albums, reposts, likes, tracks, and top_tracks in one call.
    pub async fn user_profile_v2(&self, user_id: i64, cid: &str) -> Result<UserProfileV2> {
        let url = format!(
            "{}/users/soundcloud:users:{user_id}/profile/v2?client_id={cid}&linked_partitioning=1&app_version={}&app_locale={}",
            self.base_mobile,
            APP_VERSION,
            self.locale()
        );
        self.get_json(&url).await
    }

    /// Fetch the available activity count from the initial timeline cursor.
    pub async fn activities_count(&self, cid: &str) -> Result<serde_json::Value> {
        self.activities_count_since(cid, "0").await
    }

    /// Count activities after a notification timeline's last viewed cursor.
    pub async fn activities_count_since(
        &self,
        cid: &str,
        cursor: &str,
    ) -> Result<serde_json::Value> {
        if cursor.trim().is_empty() {
            anyhow::bail!("activity count requires a cursor");
        }
        let url = format!(
            "{}/activities-count?cursor={}&client_id={cid}&app_version={}&app_locale={}",
            self.base_mobile,
            urlencoding_lite(cursor),
            APP_VERSION,
            self.locale()
        );
        self.get_json(&url).await
    }

    /// NotificationsRepository.a: the Android app's paginated notification feed.
    pub async fn my_activities(
        &self,
        access: &str,
        limit: usize,
        after: Option<&str>,
        filter: crate::activity::ActivityFilter,
    ) -> Result<crate::activity::ActivityPage> {
        if access.trim().is_empty()
            || !(1..=100).contains(&limit)
            || after.is_some_and(|cursor| cursor.is_empty())
        {
            anyhow::bail!("invalid activity authentication, page size, or cursor");
        }
        let mut input = serde_json::json!({"first": limit});
        if let Some(after) = after {
            input["after"] = after.into();
        }
        if let Some(filter) = filter.api_value() {
            input["typeFilter"] = filter.into();
        }
        let data = self
            .graphql(
                Some(access),
                include_str!("api/activities.graphql"),
                serde_json::json!({"input": input}),
            )
            .await?;
        let page: crate::activity::ActivityPage = serde_json::from_value(
            data.get("myActivities")
                .filter(|value| !value.is_null())
                .context("activity response is missing myActivities")?
                .clone(),
        )
        .context("invalid activity page")?;
        page.next_cursor(after)?;
        Ok(page)
    }

    /// NotificationsRepository.b counts activity newer than a viewed start cursor.
    pub async fn notifications_count(
        &self,
        access: &str,
        seen_cursor: Option<&str>,
    ) -> Result<u64> {
        if access.trim().is_empty() || seen_cursor.is_some_and(|cursor| cursor.is_empty()) {
            anyhow::bail!("invalid activity authentication or viewed cursor");
        }
        let mut input = serde_json::json!({"first": 200});
        if let Some(cursor) = seen_cursor {
            input["after"] = cursor.into();
        }
        let data = self.graphql(Some(access), "query getActivitiesCount($input: ActivitiesCountInput) { activitiesCount(input: $input) }", serde_json::json!({"input": input})).await?;
        data.get("activitiesCount")
            .and_then(|value| value.as_u64())
            .context("activity count response is missing a valid count")
    }

    /// Recommended tracks to add to a playlist.
    pub async fn playlist_recommended_tracks(
        &self,
        playlist_id: i64,
        limit: usize,
        cid: &str,
    ) -> Result<ApiList<Track>> {
        let url = format!(
            "{}/playlists/soundcloud:playlists:{playlist_id}/recommended_tracks?client_id={cid}&limit={limit}&app_version={}&app_locale={}",
            self.base_mobile,
            APP_VERSION,
            self.locale()
        );
        self.get_json(&url).await
    }

    /// Create a new playlist (optionally containing an initial track).
    pub async fn create_playlist(
        &self,
        access: &str,
        title: &str,
        sharing: &str,
        track_id: Option<i64>,
    ) -> Result<Playlist> {
        if title.trim().is_empty()
            || !matches!(sharing, "public" | "private")
            || track_id.is_some_and(|id| id <= 0)
        {
            anyhow::bail!("invalid playlist title, sharing, or track ID");
        }
        // DefaultPlaylistOperations.c keeps track_urns outside playlist.
        let mobile_body = serde_json::json!({
            "playlist": {"title": title, "public": sharing == "public"},
            "track_urns": track_id.into_iter().map(|id| format!("soundcloud:tracks:{id}")).collect::<Vec<_>>()
        });
        let web_body = serde_json::json!({
            "playlist": {"title": title, "sharing": sharing,
                "tracks": track_id.into_iter().map(|id| serde_json::json!({"id": id})).collect::<Vec<_>>()}
        });
        let resp = self
            .write_with_fallback(
                "create playlist",
                access,
                (reqwest::Method::POST, "/playlists", Some(mobile_body)),
                (reqwest::Method::POST, "/playlists", Some(web_body)),
                false,
            )
            .await?;
        let value = entity_json(&resp.bytes().await?)
            .context("playlist was created but its response could not be decoded")?;
        let mut playlist: Playlist =
            serde_json::from_value(value.get("playlist").unwrap_or(&value).clone())?;
        if playlist.id == 0 {
            playlist.id = playlist
                .urn
                .as_deref()
                .and_then(|urn| urn.strip_prefix("soundcloud:playlists:"))
                .and_then(|id| id.parse().ok())
                .unwrap_or(0);
        }
        if playlist.id <= 0 {
            anyhow::bail!("playlist create succeeded but returned no playlist ID");
        }
        Ok(playlist)
    }
    /// A playlist's track ids exactly as stored (stubs included, nothing
    /// hydrated) and its track_count: the input of a whole-list PUT. Skipping
    /// hydration keeps the read-to-PUT window short.
    async fn playlist_ids_for_write(
        &self,
        access: &str,
        playlist_id: i64,
    ) -> Result<(Vec<i64>, usize)> {
        let u = self.v2_url(&format!("/playlists/{playlist_id}"), self.client_id());
        let pl: Playlist = self.get_json_with_access(&u, Some(access)).await?;
        let expected = pl
            .track_count
            .context("playlist response is missing track_count; cannot safely replace its tracks")?
            as usize;
        let ids = pl
            .tracks
            .unwrap_or_default()
            .into_iter()
            .map(|t| t.id)
            .filter(|id| *id != 0)
            .collect();
        Ok((ids, expected))
    }

    /// Add or remove one track through Android's atomic endpoints. Only an
    /// unsupported/rejected route falls back to a complete, guarded web PUT.
    async fn change_playlist_track(
        &self,
        access: &str,
        playlist_id: i64,
        track_id: i64,
        add: bool,
    ) -> Result<()> {
        validate_account_write(access, &[playlist_id, track_id])?;
        if playlist_id <= 0 || track_id <= 0 {
            anyhow::bail!("invalid playlist or track ID");
        }
        static WRITES: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
        let _write = WRITES.lock().await;
        let (method, path, body) = if add {
            (
                reqwest::Method::POST,
                format!("/playlists/soundcloud:playlists:{playlist_id}/tracks"),
                Some(serde_json::json!({"urn": format!("soundcloud:tracks:{track_id}")})),
            )
        } else {
            (reqwest::Method::DELETE, format!("/playlists/soundcloud:playlists:{playlist_id}/tracks/soundcloud:tracks:{track_id}"), None)
        };
        let what = if add {
            "add to playlist"
        } else {
            "remove from playlist"
        };
        let resp = self
            .mobile_write(method, access, &path, body.as_ref())
            .await?;
        if resp.status().is_success() {
            return Ok(());
        }
        let status = resp.status();
        let headers = resp.headers().clone();
        let text = resp.text().await?;
        if !can_use_web_fallback(status, &text) {
            Self::check_write(what, response_with_body(status, headers, text)?, false).await?;
            return Ok(());
        }
        let (mut ids, expected) = self.playlist_ids_for_write(access, playlist_id).await?;
        if ids.len() != expected {
            anyhow::bail!(
                "playlist returned {} of {expected} tracks; cannot safely replace the track list",
                ids.len()
            );
        }
        if add {
            if ids.contains(&track_id) {
                return Ok(());
            }
            ids.push(track_id);
        } else {
            if !ids.contains(&track_id) {
                return Ok(());
            }
            ids.retain(|id| *id != track_id);
        }
        let body = serde_json::json!({"playlist": {"tracks": ids.into_iter().map(|id| serde_json::json!({"id": id})).collect::<Vec<_>>()}});
        let resp = self
            .web_write(
                access,
                reqwest::Method::PUT,
                &format!("/playlists/{playlist_id}"),
                Some(&body),
            )
            .await?;
        Self::check_write(what, resp, false).await?;
        Ok(())
    }

    pub async fn add_track_to_playlist(
        &self,
        access: &str,
        playlist_id: i64,
        track_id: i64,
    ) -> Result<()> {
        self.change_playlist_track(access, playlist_id, track_id, true)
            .await
    }

    pub async fn remove_track_from_playlist(
        &self,
        access: &str,
        playlist_id: i64,
        track_id: i64,
    ) -> Result<()> {
        self.change_playlist_track(access, playlist_id, track_id, false)
            .await
    }

    pub async fn delete_playlist(&self, access: &str, playlist_id: i64) -> Result<()> {
        validate_account_write(access, &[playlist_id])?;
        self.write_with_fallback(
            "delete playlist",
            access,
            (
                reqwest::Method::DELETE,
                &format!("/playlists/soundcloud:playlists:{playlist_id}"),
                None,
            ),
            (
                reqwest::Method::DELETE,
                &format!("/playlists/{playlist_id}"),
                None,
            ),
            true,
        )
        .await?;
        Ok(())
    }

    pub async fn fetch_conversations(&self, access: &str, limit: usize) -> Result<Vec<ConversationItem>> {
        // Try mobile endpoint first with mobile headers and cookies
        let mobile_url = format!("{}/conversations?limit={limit}", self.base_mobile);
        let mut req = self
            .http
            .get(&mobile_url)
            .header("Authorization", format!("OAuth {access}"))
            .header("Accept", "application/json; charset=utf-8")
            .header("User-Agent", USER_AGENT)
            .header("App-Version", MOBILE_APP_VERSION);
        if let Some(cookies) = self.cookie_header_for(Some(access)) {
            req = req.header("Cookie", cookies);
        }
        let resp = match req.send().await {
            Ok(r) if r.status().is_success() => Some(r),
            _ => None,
        };

        let resp = if let Some(r) = resp {
            r
        } else {
            let url = self.v2_url(&format!("/conversations?limit={limit}"), self.client_id());
            let mut req2 = self
                .http
                .get(&url)
                .header("Authorization", format!("OAuth {access}"))
                .header("Accept", "application/json; charset=utf-8")
                .header("User-Agent", USER_AGENT);
            if let Some(cookies) = self.cookie_header_for(Some(access)) {
                req2 = req2.header("Cookie", cookies);
            }
            let r2 = req2.send().await?;
            Self::check_write("fetch conversations", r2, false).await?
        };

        let val: serde_json::Value = serde_json::from_slice(&resp.bytes().await?)?;
        if let Some(col) = val.get("collection") {
            let items: Vec<ConversationItem> = serde_json::from_value(col.clone()).unwrap_or_default();
            return Ok(items);
        }
        let items: Vec<ConversationItem> = serde_json::from_value(val).unwrap_or_default();
        Ok(items)
    }

    pub async fn fetch_conversation_messages(
        &self,
        access: &str,
        conversation_id: &str,
        limit: usize,
    ) -> Result<Vec<DirectMessageItem>> {
        let mobile_url = format!(
            "{}/conversations/{conversation_id}/messages?limit={limit}",
            self.base_mobile
        );
        let mut req = self
            .http
            .get(&mobile_url)
            .header("Authorization", format!("OAuth {access}"))
            .header("Accept", "application/json; charset=utf-8")
            .header("User-Agent", USER_AGENT)
            .header("App-Version", MOBILE_APP_VERSION);
        if let Some(cookies) = self.cookie_header_for(Some(access)) {
            req = req.header("Cookie", cookies);
        }
        let resp = match req.send().await {
            Ok(r) if r.status().is_success() => Some(r),
            _ => None,
        };

        let resp = if let Some(r) = resp {
            r
        } else {
            let url = self.v2_url(
                &format!("/conversations/{conversation_id}/messages?limit={limit}"),
                self.client_id(),
            );
            let mut req2 = self
                .http
                .get(&url)
                .header("Authorization", format!("OAuth {access}"))
                .header("Accept", "application/json; charset=utf-8")
                .header("User-Agent", USER_AGENT);
            if let Some(cookies) = self.cookie_header_for(Some(access)) {
                req2 = req2.header("Cookie", cookies);
            }
            let r2 = req2.send().await?;
            Self::check_write("fetch conversation messages", r2, false).await?
        };

        let val: serde_json::Value = serde_json::from_slice(&resp.bytes().await?)?;
        if let Some(col) = val.get("collection") {
            let items: Vec<DirectMessageItem> = serde_json::from_value(col.clone()).unwrap_or_default();
            return Ok(items);
        }
        let items: Vec<DirectMessageItem> = serde_json::from_value(val).unwrap_or_default();
        Ok(items)
    }

    pub async fn send_direct_message(
        &self,
        access: &str,
        conversation_id: &str,
        content: &str,
    ) -> Result<DirectMessageItem> {
        let payload = serde_json::json!({
            "content": content,
            "message": content,
            "body": content
        });
        let mobile_url = format!("{}/conversations/{conversation_id}", self.base_mobile);
        let mut req = self
            .http
            .post(&mobile_url)
            .header("Authorization", format!("OAuth {access}"))
            .header("Content-Type", "application/json")
            .header("Accept", "application/json; charset=utf-8")
            .header("User-Agent", USER_AGENT)
            .header("App-Version", MOBILE_APP_VERSION)
            .json(&payload);
        if let Some(cookies) = self.cookie_header_for(Some(access)) {
            req = req.header("Cookie", cookies);
        }
        let resp = match req.send().await {
            Ok(r) if r.status().is_success() => Some(r),
            _ => None,
        };

        let resp = if let Some(r) = resp {
            r
        } else {
            let url = self.v2_url(&format!("/conversations/{conversation_id}/messages"), self.client_id());
            let mut req2 = self
                .http
                .post(&url)
                .header("Authorization", format!("OAuth {access}"))
                .header("Content-Type", "application/json")
                .header("Accept", "application/json; charset=utf-8")
                .header("User-Agent", USER_AGENT)
                .json(&payload);
            if let Some(cookies) = self.cookie_header_for(Some(access)) {
                req2 = req2.header("Cookie", cookies);
            }
            let r2 = req2.send().await?;
            Self::check_write("send direct message", r2, false).await?
        };

        let val: serde_json::Value = serde_json::from_slice(&resp.bytes().await?)?;
        let msg: DirectMessageItem = serde_json::from_value(val)?;
        Ok(msg)
    }

    pub async fn start_conversation(
        &self,
        access: &str,
        recipient_id: i64,
        content: &str,
    ) -> Result<ConversationItem> {
        let payload = serde_json::json!({
            "recipient_id": recipient_id,
            "content": content,
            "message": content,
            "body": content
        });
        let mobile_url = format!("{}/conversations", self.base_mobile);
        let mut req = self
            .http
            .post(&mobile_url)
            .header("Authorization", format!("OAuth {access}"))
            .header("Content-Type", "application/json")
            .header("Accept", "application/json; charset=utf-8")
            .header("User-Agent", USER_AGENT)
            .header("App-Version", MOBILE_APP_VERSION)
            .json(&payload);
        if let Some(cookies) = self.cookie_header_for(Some(access)) {
            req = req.header("Cookie", cookies);
        }
        let resp = match req.send().await {
            Ok(r) if r.status().is_success() => Some(r),
            _ => None,
        };

        let resp = if let Some(r) = resp {
            r
        } else {
            let url = self.v2_url("/conversations", self.client_id());
            let mut req2 = self
                .http
                .post(&url)
                .header("Authorization", format!("OAuth {access}"))
                .header("Content-Type", "application/json")
                .header("Accept", "application/json; charset=utf-8")
                .header("User-Agent", USER_AGENT)
                .json(&payload);
            if let Some(cookies) = self.cookie_header_for(Some(access)) {
                req2 = req2.header("Cookie", cookies);
            }
            let r2 = req2.send().await?;
            Self::check_write("start conversation", r2, false).await?
        };

        let val: serde_json::Value = serde_json::from_slice(&resp.bytes().await?)?;
        let conv: ConversationItem = serde_json::from_value(val)?;
        Ok(conv)
    }

    pub async fn mark_conversation_read(&self, access: &str, conversation_id: &str) -> Result<()> {
        let mobile_url = format!("{}/conversations/{conversation_id}/status", self.base_mobile);
        let payload = serde_json::json!({ "read": true });
        let mut req = self
            .http
            .put(&mobile_url)
            .header("Authorization", format!("OAuth {access}"))
            .header("Content-Type", "application/json")
            .header("Accept", "application/json; charset=utf-8")
            .header("User-Agent", USER_AGENT)
            .header("App-Version", MOBILE_APP_VERSION)
            .json(&payload);
        if let Some(cookies) = self.cookie_header_for(Some(access)) {
            req = req.header("Cookie", cookies);
        }
        if let Ok(r) = req.send().await {
            if r.status().is_success() {
                return Ok(());
            }
        }

        let url = self.v2_url(
            &format!("/conversations/{conversation_id}/status"),
            self.client_id(),
        );
        let mut req2 = self
            .http
            .put(&url)
            .header("Authorization", format!("OAuth {access}"))
            .header("Content-Type", "application/json")
            .header("Accept", "application/json; charset=utf-8")
            .header("User-Agent", USER_AGENT)
            .json(&payload);
        if let Some(cookies) = self.cookie_header_for(Some(access)) {
            req2 = req2.header("Cookie", cookies);
        }
        let _ = req2.send().await;
        Ok(())
    }

    /// Track radio station URN.
    pub fn track_station_urn(track_id: i64) -> String {
        format!("soundcloud:system-playlists:track-stations:{track_id}")
    }

    /// Artist radio station URN.
    pub fn artist_station_urn(artist_id: i64) -> String {
        format!("soundcloud:system-playlists:artist-stations:{artist_id}")
    }

    /// SoundCloud Charts API (Top 50 and Trending by genre).
    pub async fn fetch_charts(
        &self,
        kind: &str,
        genre: &str,
        cid: &str,
        limit: usize,
    ) -> Result<ChartResponse> {
        let normalized_genre = if genre.starts_with("soundcloud:genres:") {
            genre.to_string()
        } else {
            format!("soundcloud:genres:{genre}")
        };
        let g = urlencoding_lite(&normalized_genre);
        let k = urlencoding_lite(kind);
        let u = self.v2_url(
            &format!("/charts?kind={k}&genre={g}&limit={limit}"),
            cid,
        );
        self.get_json(&u).await
    }

    /// Fetch next page of chart results.
    pub async fn fetch_charts_next(&self, next_href: &str, cid: &str) -> Result<ChartResponse> {
        let url = self.collection_cursor(&format!("{}/", self.base_v2), next_href, cid)?;
        self.get_json(&url).await
    }

    /// Fetch user spotlight items (pinned tracks and playlists).
    pub async fn user_spotlight(
        &self,
        user_id: i64,
        cid: &str,
    ) -> Result<(Vec<Track>, Vec<Playlist>)> {
        let u = self.v2_url(&format!("/users/{user_id}/spotlight"), cid);
        let val: serde_json::Value = self.get_json(&u).await?;
        let items: Vec<serde_json::Value> = if let Some(arr) = val.get("collection").and_then(|c| c.as_array()) {
            arr.clone()
        } else if let Some(arr) = val.as_array() {
            arr.clone()
        } else {
            vec![]
        };

        let mut tracks = Vec::new();
        let mut playlists = Vec::new();

        for mut item in items {
            normalize_entity_ids(&mut item);
            let kind = item.get("kind").and_then(|k| k.as_str()).unwrap_or("");
            if kind == "playlist" || item.get("tracks").is_some() || item.get("is_album").is_some() {
                if let Ok(pl) = serde_json::from_value::<Playlist>(item) {
                    if pl.id > 0 {
                        playlists.push(pl);
                    }
                }
            } else if let Ok(tr) = serde_json::from_value::<Track>(item) {
                if tr.id > 0 {
                    tracks.push(tr);
                }
            }
        }

        Ok((tracks, playlists))
    }

    /// Extended profile data for a user (bio description, location, counts, verified).
    pub async fn user_extended(&self, user_id: i64, cid: &str) -> Result<UserExtended> {
        let u = self.v2_url(&format!("/users/{user_id}"), cid);
        let mut val = self.get_json::<serde_json::Value>(&u).await?;
        normalize_entity_ids(&mut val);
        let user: UserExtended = serde_json::from_value(val)?;
        Ok(user)
    }

    /// Search queries auto-completion suggestions.
    pub async fn search_suggestions(
        &self,
        query: &str,
        cid: &str,
        limit: usize,
    ) -> Result<Vec<SearchSuggestionItem>> {
        let q = urlencoding_lite(query);
        let u = self.v2_url(&format!("/search/queries?q={q}&limit={limit}"), cid);
        let val: serde_json::Value = self.get_json(&u).await?;
        if let Some(col) = val.get("collection") {
            let items: Vec<SearchSuggestionItem> = serde_json::from_value(col.clone()).unwrap_or_default();
            Ok(items)
        } else {
            let items: Vec<SearchSuggestionItem> = serde_json::from_value(val).unwrap_or_default();
            Ok(items)
        }
    }

    /// SoundCloud Discover feed with server-driven modules and playlists.
    pub async fn discover_feed(&self, cid: &str, limit: usize) -> Result<serde_json::Value> {
        let u = self.v2_url(&format!("/discover?limit={limit}"), cid);
        self.get_json(&u).await
    }

    /// SoundCloud Universal Search (/search/universal).
    /// Retrieves a heterogeneous collection of tracks, users, and playlists in a single request.
    pub async fn search_universal(
        &self,
        query: &str,
        cid: &str,
        limit: usize,
    ) -> Result<UniversalSearchResult> {
        let q = urlencoding_lite(query);
        let u = self.v2_url(
            &format!("/search/universal?q={q}&top_results=v2&limit={limit}"),
            cid,
        );
        let val: serde_json::Value = self.get_json(&u).await?;
        let items: Vec<serde_json::Value> = if let Some(arr) = val.get("collection").and_then(|c| c.as_array()) {
            arr.clone()
        } else if let Some(arr) = val.as_array() {
            arr.clone()
        } else {
            vec![]
        };

        let mut result = UniversalSearchResult::default();
        for mut item in items {
            normalize_entity_ids(&mut item);
            let kind = item.get("kind").and_then(|k| k.as_str()).unwrap_or("");
            match kind {
                "track" => {
                    if let Ok(t) = serde_json::from_value::<Track>(item) {
                        if t.id > 0 {
                            result.tracks.push(t);
                        }
                    }
                }
                "user" => {
                    if let Ok(u) = serde_json::from_value::<UserMini>(item) {
                        if u.id > 0 {
                            result.users.push(u);
                        }
                    }
                }
                "playlist" | "album" => {
                    if let Ok(p) = serde_json::from_value::<Playlist>(item) {
                        if p.id > 0 {
                            result.playlists.push(p);
                        }
                    }
                }
                _ => {}
            }
        }

        Ok(result)
    }

    fn mobile_req(&self, mut req: reqwest::RequestBuilder, access: &str) -> reqwest::RequestBuilder {
        req = req
            .header("Authorization", format!("OAuth {access}"))
            .header("Accept", "application/json; charset=utf-8")
            .header("User-Agent", USER_AGENT)
            .header("App-Version", MOBILE_APP_VERSION);
        if let Some(cookies) = self.cookie_header_for(Some(access)) {
            req = req.header("Cookie", cookies);
        }
        req
    }

    /// Check whether the logged-in user can send messages to a recipient (/conversations/{id}/can-send).
    pub async fn can_send_message(
        &self,
        access: &str,
        recipient_id_or_urn: &str,
    ) -> Result<CanSendMessageResponse> {
        let urn = if recipient_id_or_urn.starts_with("soundcloud:") {
            recipient_id_or_urn.to_string()
        } else {
            format!("soundcloud:users:{recipient_id_or_urn}")
        };
        let u = format!("{}/conversations/{urn}/can-send", self.base_mobile);
        let req = self.mobile_req(self.http.get(&u), access);
        let resp = req.send().await?;
        let resp = Self::check_write("check can send message", resp, false).await?;
        let parsed = resp.json::<CanSendMessageResponse>().await?;
        Ok(parsed)
    }

    /// Fetch unread conversations collection from mobile API (/conversations/unread).
    pub async fn fetch_unread_conversations(
        &self,
        access: &str,
    ) -> Result<Vec<ConversationItem>> {
        let u = format!("{}/conversations/unread", self.base_mobile);
        let req = self.mobile_req(self.http.get(&u), access);
        let resp = req.send().await?;
        let resp = Self::check_write("fetch unread conversations", resp, false).await?;
        let val: serde_json::Value = resp.json().await?;
        let items: Vec<ConversationItem> = if let Some(arr) = val.get("collection") {
            serde_json::from_value(arr.clone()).unwrap_or_default()
        } else {
            serde_json::from_value(val).unwrap_or_default()
        };
        Ok(items)
    }

    /// Bulk like tracks via mobile batch endpoint (/likes/tracks/create).
    pub async fn batch_like_tracks(&self, access: &str, track_ids: &[i64]) -> Result<()> {
        if track_ids.is_empty() {
            return Ok(());
        }
        let likes_payload: Vec<serde_json::Value> = track_ids
            .iter()
            .map(|id| serde_json::json!({ "target_urn": format!("soundcloud:tracks:{id}") }))
            .collect();
        let body = serde_json::json!({ "likes": likes_payload });
        let u = self.v2_url("/likes/tracks/create", self.client_id());
        let req = self.mobile_req(self.http.post(&u).json(&body), access);
        let resp = req.send().await?;
        Self::check_write("batch like tracks", resp, false).await?;
        Ok(())
    }

    /// Bulk unlike tracks via mobile batch endpoint (/likes/tracks/delete).
    pub async fn batch_unlike_tracks(&self, access: &str, track_ids: &[i64]) -> Result<()> {
        if track_ids.is_empty() {
            return Ok(());
        }
        let likes_payload: Vec<serde_json::Value> = track_ids
            .iter()
            .map(|id| serde_json::json!({ "target_urn": format!("soundcloud:tracks:{id}") }))
            .collect();
        let body = serde_json::json!({ "likes": likes_payload });
        let u = self.v2_url("/likes/tracks/delete", self.client_id());
        let req = self.mobile_req(self.http.post(&u).json(&body), access);
        let resp = req.send().await?;
        Self::check_write("batch unlike tracks", resp, false).await?;
        Ok(())
    }

    /// Bulk like playlists via mobile batch endpoint (/likes/playlists/create).
    pub async fn batch_like_playlists(&self, access: &str, playlist_ids: &[i64]) -> Result<()> {
        if playlist_ids.is_empty() {
            return Ok(());
        }
        let likes_payload: Vec<serde_json::Value> = playlist_ids
            .iter()
            .map(|id| serde_json::json!({ "target_urn": format!("soundcloud:playlists:{id}") }))
            .collect();
        let body = serde_json::json!({ "likes": likes_payload });
        let u = self.v2_url("/likes/playlists/create", self.client_id());
        let req = self.mobile_req(self.http.post(&u).json(&body), access);
        let resp = req.send().await?;
        Self::check_write("batch like playlists", resp, false).await?;
        Ok(())
    }

    /// Bulk unlike playlists via mobile batch endpoint (/likes/playlists/delete).
    pub async fn batch_unlike_playlists(&self, access: &str, playlist_ids: &[i64]) -> Result<()> {
        if playlist_ids.is_empty() {
            return Ok(());
        }
        let likes_payload: Vec<serde_json::Value> = playlist_ids
            .iter()
            .map(|id| serde_json::json!({ "target_urn": format!("soundcloud:playlists:{id}") }))
            .collect();
        let body = serde_json::json!({ "likes": likes_payload });
        let u = self.v2_url("/likes/playlists/delete", self.client_id());
        let req = self.mobile_req(self.http.post(&u).json(&body), access);
        let resp = req.send().await?;
        Self::check_write("batch unlike playlists", resp, false).await?;
        Ok(())
    }

    /// Extended profile info (/users/{user_id}/profile/info).
    pub async fn user_profile_info(&self, user_id: i64, cid: &str) -> Result<UserProfileInfo> {
        let u = self.v2_url(&format!("/users/{user_id}/profile/info"), cid);
        let mut val = self.get_json::<serde_json::Value>(&u).await?;
        normalize_entity_ids(&mut val);
        let info: UserProfileInfo = serde_json::from_value(val)?;
        Ok(info)
    }

    /// Clear recently played contexts (/recently-played/contexts/all).
    pub async fn clear_recently_played_contexts(&self, access: &str) -> Result<()> {
        let u = self.v2_url("/recently-played/contexts/all", self.client_id());
        let req = self.mobile_req(self.http.delete(&u), access);
        let resp = req.send().await?;
        Self::check_write("clear recently played contexts", resp, false).await?;
        Ok(())
    }
}

/// Official SoundCloud Mobile Android Client ID reverse-engineered from APK resources.
pub const SOUNDCLOUD_MOBILE_CLIENT_ID: &str = "SSdQ80vM8nLPhbDBylHl2JFK6ElhBr9B";

/// Official SoundCloud Mobile Android Application ID.
pub const SOUNDCLOUD_MOBILE_APP_ID: &str = "com.soundcloud.android";

/// Deobfuscates SoundCloud Android secrets using the XOR cipher extracted from `Obfuscator`.
pub fn deobfuscate_soundcloud_secret(obfuscated_b64: &str) -> Option<String> {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    const XOR_KEY: &[u8] = b"VkIjYfvMq2U4v0IdSD1vtjuncSVbXnhZtOloUMiR773TMhx1yeYhN8YLnkrx";
    let decoded = STANDARD.decode(obfuscated_b64).ok()?;
    let mut out = String::with_capacity(decoded.len());
    for (b, &k) in decoded.iter().zip(XOR_KEY.iter().cycle()) {
        out.push((*b ^ k) as char);
    }
    Some(out)
}

/// Heterogeneous result collection returned by Universal Search (/search/universal).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UniversalSearchResult {
    #[serde(default)]
    pub tracks: Vec<Track>,
    #[serde(default)]
    pub users: Vec<UserMini>,
    #[serde(default)]
    pub playlists: Vec<Playlist>,
}

/// Response payload from /conversations/{id}/can-send.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CanSendMessageResponse {
    #[serde(default, rename = "isSendAllowed")]
    pub is_send_allowed: bool,
    #[serde(default)]
    pub reason: Option<String>,
}

/// Extended profile metadata from /users/{id}/profile/info.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UserProfileInfo {
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub city: Option<String>,
    #[serde(default)]
    pub country: Option<String>,
    #[serde(default)]
    pub country_code: Option<String>,
    #[serde(default)]
    pub followers_count: i64,
    #[serde(default)]
    pub followings_count: i64,
    #[serde(default)]
    pub track_count: i64,
    #[serde(default)]
    pub playlist_count: i64,
    #[serde(default)]
    pub verified: bool,
}

pub fn track_station_urn(track_id: i64) -> String {
    Api::track_station_urn(track_id)
}

pub fn artist_station_urn(artist_id: i64) -> String {
    Api::artist_station_urn(artist_id)
}
fn membership_id(value: &serde_json::Value, prefix: &str) -> Option<i64> {
    value
        .as_i64()
        .or_else(|| value.get("id").and_then(|id| id.as_i64()))
        .or_else(|| {
            value
                .as_str()
                .or_else(|| value.get("urn").and_then(|urn| urn.as_str()))
                .and_then(|text| text.strip_prefix(prefix).unwrap_or(text).parse().ok())
        })
        .filter(|id| *id > 0)
}

fn normalize_entity_ids(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Array(items) => items.iter_mut().for_each(normalize_entity_ids),
        serde_json::Value::Object(object) => {
            if !object.contains_key("id") {
                if let Some(id) = object
                    .get("urn")
                    .and_then(|urn| urn.as_str())
                    .and_then(|urn| {
                        [
                            "soundcloud:tracks:",
                            "soundcloud:users:",
                            "soundcloud:playlists:",
                            "soundcloud:comments:",
                        ]
                        .iter()
                        .find_map(|prefix| urn.strip_prefix(prefix))
                    })
                    .and_then(|id| id.parse::<i64>().ok())
                    .filter(|id| *id > 0)
                {
                    object.insert("id".into(), serde_json::json!(id));
                }
            }
            object.values_mut().for_each(normalize_entity_ids);
        }
        _ => {}
    }
}

fn entity_json(bytes: &[u8]) -> Result<serde_json::Value> {
    let mut value = serde_json::from_slice(bytes)?;
    normalize_entity_ids(&mut value);
    Ok(value)
}

fn validate_account_write(access: &str, ids: &[i64]) -> Result<()> {
    if access.trim().is_empty() || ids.iter().any(|id| *id <= 0) {
        anyhow::bail!("missing account authentication or invalid entity ID");
    }
    Ok(())
}

fn can_use_web_fallback(status: reqwest::StatusCode, body: &str) -> bool {
    matches!(status.as_u16(), 401 | 403 | 404 | 405)
        && crate::captcha::url_in(body).is_none()
        && !body.contains(BROWSER_CHECK)
        && !body.contains(NETWORK_BLOCKED)
}

/// A refused answer, rebuilt after its body was read (or never sent).
fn refused_response(status: reqwest::StatusCode, body: &str) -> reqwest::Response {
    http::Response::builder()
        .status(status)
        .body(body.to_string())
        .map(reqwest::Response::from)
        .expect("a status and a text body")
}

/// Rebuild a consumed JSON write response so callers retain its status,
/// headers and body after the debug logger has recorded the full payload.
fn response_with_body(
    status: reqwest::StatusCode,
    headers: http::HeaderMap,
    body: String,
) -> Result<reqwest::Response> {
    let mut response = http::Response::builder().status(status).body(body)?;
    *response.headers_mut() = headers;
    Ok(reqwest::Response::from(response))
}

/// "POST" / "DELETE" ... of a request about to go (for the debug log).
/// The error text of a web-API write DataDome answers with a captcha: a
/// browser check Wavify's own requests can't pass.
pub const BROWSER_CHECK: &str = "SoundCloud's bot protection wants a browser check for this";

/// The error text of a write refused again right after SoundCloud's check
/// was passed: the write is retried once (see the ui's `after_check`), and
/// this is what's left when that fails too.
pub const CHECK_PASSED: &str = "SoundCloud's check was passed, but it still refused this";

/// The error text of a web-API write DataDome refuses from this network
/// outright (a block, no captcha to solve).
pub const NETWORK_BLOCKED: &str = "SoundCloud's bot protection is blocking this network for now";

/// The quick reactions the Android app offers, in its order: fire, clap,
/// pleading face. The API names a reaction by its emoji codepoint.
pub const QUICK_REACTIONS: [(&str, &str); 3] = [("1f525", "🔥"), ("1f44f", "👏"), ("1f979", "🥹")];

/// Interaction type of a waveform reaction (sc:interactiontype:trackreaction).
const TRACK_REACTION_TYPE: &str = "sc:interactiontype:trackreaction";
const REACTION_VALUE_PREFIX: &str = "sc:interactiontypevalue:";

pub fn is_reaction_emoji(c: char) -> bool {
    matches!(c as u32,
        0x1F300..=0x1FAFF |
        0x2600..=0x26FF   |
        0x2700..=0x27BF
    )
}

pub fn extract_reactions_from_text(text: &str) -> Vec<String> {
    let mut codepoints = Vec::new();
    for c in text.chars() {
        if is_reaction_emoji(c) {
            let cp = format!("{:x}", c as u32);
            if !codepoints.contains(&cp) {
                codepoints.push(cp);
                if codepoints.len() >= 3 {
                    break;
                }
            }
        }
    }
    codepoints
}

/// One reaction pinned to a second of a track.
#[derive(Debug, Clone)]
pub struct WaveReaction {
    pub second: u64,
    /// Emoji codepoint in hex ("1f525").
    pub codepoint: String,
}

impl WaveReaction {
    /// The emoji itself, from the codepoint ("1f525" -> 🔥).
    pub fn emoji(&self) -> String {
        u32::from_str_radix(&self.codepoint, 16)
            .ok()
            .and_then(char::from_u32)
            .map(String::from)
            .unwrap_or_default()
    }
}

/// A posted comment from either API: v2 answers with a numeric `id`, the
/// mobile API with an `urn` ("soundcloud:comments:123").
pub fn comment_from_json(v: &serde_json::Value) -> Comment {
    let mut value = v.clone();
    normalize_entity_ids(&mut value);
    let mut c: Comment = serde_json::from_value(value).unwrap_or_default();
    if c.id == 0 {
        c.id = v
            .get("urn")
            .and_then(|u| u.as_str())
            .and_then(|u| u.rsplit(':').next())
            .and_then(|n| n.parse().ok())
            .unwrap_or(0);
    }
    c
}

pub fn urlencoding_lite(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char)
            }
            &0x20 => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}
