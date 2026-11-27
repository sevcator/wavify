use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const CLIENT_ID: &str = "hqiIMkQLy7B8EFrfa2k0zxNdZKDnBe2s";
pub const CLIENT_ID_SPARE: &str = "SSdQ80vM8nLPhbDBylHl2JFK6ElhBr9B";
pub const CLIENT_ID_EXPIRING: &str = "IYLnKLLeT8InlOERwZ2GZMxocpW4gusY";
pub const CLIENT_ID_EXPIRING_SPARE: &str = "QOFuKCOeAXIph267vzqj3B1wb65cZVAQ";
pub const CLIENT_ID_POOL: &[&str] = &[
    CLIENT_ID,
    CLIENT_ID_SPARE,
    CLIENT_ID_EXPIRING,
    CLIENT_ID_EXPIRING_SPARE,
];
pub const CLIENT_SECRET: &str = "VJJYdzxTpcMx3FM81yA5BgGnzBXX7Yk3";

pub const AUTH_API: &str = "https://api-auth.soundcloud.com";
pub const V2_API: &str = "https://api-v2.soundcloud.com";
pub const MOBILE_API: &str = "https://api-mobile.soundcloud.com";
/// GraphQL endpoint of the mobile app (quick reactions and more).
pub const GRAPH_API: &str = "https://graph.soundcloud.com/graphql";
pub const USER_AGENT: &str = "SoundCloud/2026.06.03-release (Android 16; VK 358040)";
pub const APP_VERSION: &str = "2026.06.03-release";
/// Android's HttpHeaderInterceptor sends the numeric version code.
pub const MOBILE_APP_VERSION: &str = "358040";

/// Cycle to the next client ID in the pool if the current one is rate-limited or challenged.
pub fn rotate_client_id(current: &str) -> &'static str {
    let pos = CLIENT_ID_POOL
        .iter()
        .position(|&id| id == current)
        .unwrap_or(0);
    CLIENT_ID_POOL[(pos + 1) % CLIENT_ID_POOL.len()]
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Settings {
    /// Your own proxy, for everything Wavify loads:
    /// protocol://host:port or protocol://user:pass@host:port.
    #[serde(default)]
    pub proxy: Option<String>,
    #[serde(default)]
    pub client_id_override: Option<String>,
    /// Streaming quality: None (automatic), "highest" or "lowest".
    #[serde(default)]
    pub audio_quality: Option<String>,
    /// Downloads: "highest" (default) or "lowest".
    #[serde(default)]
    pub download_quality: Option<String>,
    #[serde(default)]
    pub hide_scrollbars: bool,
    /// Width of the Your Library sidebar, in logical pixels.
    #[serde(default = "default_library_width")]
    pub library_width: f32,
    /// Width of the Queue side panel, in logical pixels.
    #[serde(default = "default_queue_width")]
    pub queue_width: f32,
    #[serde(default)]
    pub offline_mode: bool,
    #[serde(default)]
    pub volume: Option<f32>,
    /// Listening activity: the playing track on your Discord profile.
    #[serde(default = "default_true")]
    pub discord_rpc: bool,
    #[serde(default, alias = "prefer_artist_from_name")]
    pub prefer_artist_from_metadata: bool,
    /// Unlock through a proxy: tracks unavailable in this country play
    /// through public proxies from elsewhere.
    #[serde(default)]
    pub bypass_unavailable: bool,
    /// Unlock through YouTube Music: tracks SoundCloud can't play in full
    /// (Go+, region-blocked) play in YouTube Music's own web player.
    #[serde(default = "default_true")]
    pub youtube_music: bool,
    /// Zoom level, 0.7 to 1.3.
    #[serde(default = "default_zoom")]
    pub zoom: f32,
    /// Private session expiration in ms since the epoch. `u64::MAX` means
    /// enabled until the user turns it off.
    #[serde(default)]
    pub private_until_ms: Option<u64>,
    /// Crossfade between tracks, seconds (0: off).
    #[serde(default)]
    pub crossfade_secs: u8,
    #[serde(default)]
    pub normalize_volume: bool,
    #[serde(default)]
    pub volume_level: VolumeLevel,
    #[serde(default)]
    pub mono_audio: bool,
    #[serde(default)]
    pub equalizer: bool,
    /// Hide comments throughout the app.
    #[serde(default)]
    pub disable_comments: bool,
    /// Hide waveform and story reactions throughout the app.
    #[serde(default)]
    pub disable_reactions: bool,
    /// Do not show the track artwork visual behind waveform bars.
    #[serde(default)]
    pub disable_wave_background: bool,
    /// Disable UI animations (wave cascading, pulsing glows, floating particles).
    #[serde(default)]
    pub disable_animations: bool,
    /// Gains of the equalizer's six bands, dB.
    #[serde(default)]
    pub eq_gains: [f32; 6],
    /// Keep playing similar tracks when the queue ends.
    #[serde(default = "default_true")]
    pub autoplay: bool,
    #[serde(default)]
    pub shuffle_style: ShuffleStyle,
    #[serde(default)]
    pub open_at_login: OpenAtLogin,
    /// The window's close button minimizes it instead of quitting.
    #[serde(default)]
    pub close_minimizes: bool,
    /// Hide the window to the Windows notification area on close.
    #[serde(default)]
    pub allow_system_tray: bool,
    #[serde(default)]
    pub compact_library: bool,
    /// Keep what's played on this computer: the audio, its cover and
    /// waveform banner, the waveform, comments and the track's details. Off,
    /// every track streams from SoundCloud (downloads stay either way).
    #[serde(default)]
    pub cache_tracks: bool,
    /// How Your Library orders followed artists.
    #[serde(default)]
    pub artist_sort: ArtistSort,
    /// Check the GitHub Releases feed on startup and from Settings.
    #[serde(default = "default_true")]
    pub check_updates: bool,
    /// Open a console and record detailed network diagnostics on next launch.
    #[serde(default)]
    pub debug_mode: bool,
    /// The release declined with "Remind me after new version" enabled.
    #[serde(default)]
    pub ignored_update_version: Option<String>,
}

/// Your Library's order of followed artists.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ArtistSort {
    /// Most followers first.
    Subscribers,
    /// By name.
    Alphabet,
    /// Most tracks first.
    #[default]
    Tracks,
}

/// Normalization's target loudness.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum VolumeLevel {
    Loud,
    #[default]
    Normal,
    Quiet,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ShuffleStyle {
    /// Tracks by one artist are kept apart.
    #[default]
    FewerRepeats,
    Standard,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum OpenAtLogin {
    #[default]
    No,
    Minimized,
    Yes,
}

fn default_true() -> bool {
    true
}

fn default_zoom() -> f32 {
    1.0
}

fn default_library_width() -> f32 {
    260.0
}

fn default_queue_width() -> f32 {
    280.0
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            proxy: None,
            client_id_override: None,
            audio_quality: None,
            download_quality: None,
            hide_scrollbars: false,
            library_width: default_library_width(),
            queue_width: default_queue_width(),
            offline_mode: false,
            volume: None,
            discord_rpc: true,
            prefer_artist_from_metadata: false,
            bypass_unavailable: false,
            youtube_music: true,
            zoom: 1.0,
            private_until_ms: None,
            crossfade_secs: 0,
            normalize_volume: false,
            volume_level: VolumeLevel::Normal,
            mono_audio: false,
            equalizer: false,
            disable_comments: false,
            disable_reactions: false,
            disable_wave_background: false,
            disable_animations: false,
            eq_gains: [0.0; 6],
            autoplay: true,
            shuffle_style: ShuffleStyle::FewerRepeats,
            open_at_login: OpenAtLogin::No,
            close_minimizes: false,
            allow_system_tray: false,
            compact_library: false,
            cache_tracks: false,
            artist_sort: ArtistSort::Tracks,
            check_updates: true,
            debug_mode: false,
            ignored_update_version: None,
        }
    }
}

impl Settings {
    /// Whether private listening is enabled.
    pub fn private_session(&self) -> bool {
        self.private_until_ms
            .is_some_and(|until| until == u64::MAX || now_ms() < until)
    }
}

/// Is this a proxy URL Wavify can use: http, https, socks5 or socks5h,
/// a host and a port, optionally user:pass@?
pub fn valid_proxy(s: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(s.trim()) else {
        return false;
    };
    if !matches!(url.scheme(), "http" | "https" | "socks5" | "socks5h") {
        return false;
    }
    if url.host_str().is_none_or(|h| h.is_empty()) {
        return false;
    }
    if url.port().is_some() {
        return true;
    }
    // In url::Url, explicit default ports (e.g. :80 for http or :443 for https) return None from url.port().
    let trimmed = s.trim().trim_end_matches('/');
    if let Some((_, port_str)) = trimmed.rsplit_once(':') {
        port_str.parse::<u16>().is_ok()
    } else {
        false
    }
}

/// "Open Wavify automatically after you log into the computer": the
/// Windows Run entry (HKCU, no admin rights needed).
#[cfg(windows)]
pub fn set_open_at_login(mode: OpenAtLogin) -> std::io::Result<()> {
    use winreg::enums::*;
    use winreg::RegKey;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (run, _) = hkcu.create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")?;
    match mode {
        OpenAtLogin::No => match run.delete_value("Wavify") {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        },
        OpenAtLogin::Minimized | OpenAtLogin::Yes => {
            let exe = std::env::current_exe()?;
            let flag = if mode == OpenAtLogin::Minimized {
                " --minimized"
            } else {
                ""
            };
            run.set_value("Wavify", &format!("\"{}\"{flag}", exe.to_string_lossy()))
        }
    }
}

#[cfg(not(windows))]
pub fn set_open_at_login(_mode: OpenAtLogin) -> std::io::Result<()> {
    Ok(())
}

/// The app's own folder of a kind (config or cache). The first run as
/// Wavify moves the LiteCloud folder over, so settings, sign-in, history and
/// downloads carry on. While a LiteCloud still runs its folder is in use and
/// can't move: then it keeps being used, and moves on a later start.
fn app_dir(kind: fn(&directories::ProjectDirs) -> &std::path::Path) -> PathBuf {
    let new = directories::ProjectDirs::from("com", "wavify", "Wavify")
        .map(|d| kind(&d).to_path_buf())
        .expect("no home dir");
    if !new.exists() {
        if let Some(old) = directories::ProjectDirs::from("com", "litecloud", "LiteCloud")
            .map(|d| kind(&d).to_path_buf())
            .filter(|o| o.exists())
        {
            if let Some(parent) = new.parent() {
                std::fs::create_dir_all(parent).ok();
            }
            if std::fs::rename(&old, &new).is_err() {
                return old;
            }
        }
    }
    std::fs::create_dir_all(&new).ok();
    new
}

pub fn config_dir() -> PathBuf {
    // decided once per run: every settings read comes through here
    static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DIR.get_or_init(|| app_dir(directories::ProjectDirs::config_dir))
        .clone()
}

pub fn token_path() -> PathBuf {
    config_dir().join("token.json")
}

pub fn cookies_path() -> PathBuf {
    config_dir().join("session_cookies.json")
}

pub fn auth_error_path() -> PathBuf {
    config_dir().join("auth_error.json")
}

pub fn auth_pending_path() -> PathBuf {
    config_dir().join("auth_pending.json")
}

pub fn history_path() -> PathBuf {
    config_dir().join("history.json")
}

pub fn activity_store_path() -> PathBuf {
    config_dir().join("activities.json")
}

pub fn playback_path() -> PathBuf {
    config_dir().join("playback.json")
}

pub fn stories_path() -> PathBuf {
    config_dir().join("stories.json")
}

pub fn stories_read_path() -> PathBuf {
    config_dir().join("stories_read.json")
}

pub fn offline_playlists_path() -> PathBuf {
    config_dir().join("offline_playlists.json")
}

/// Metadata of downloaded tracks/playlists (see ui::OfflineStore).
pub fn offline_store_path() -> PathBuf {
    config_dir().join("offline_store.json")
}

/// Go+ tracks whose cached audio is a full version from another source.
pub fn full_versions_path() -> PathBuf {
    config_dir().join("full_versions.json")
}

/// Last loaded Liked Tracks, so the library opens without a network.
pub fn library_cache_path() -> PathBuf {
    config_dir().join("library_cache.json")
}

/// Playback speed per track id, for tracks not played at 1.0x.
pub fn track_speeds_path() -> PathBuf {
    config_dir().join("track_speeds.json")
}

pub fn cache_dir() -> PathBuf {
    static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DIR.get_or_init(|| app_dir(directories::ProjectDirs::cache_dir))
        .clone()
}

/// A subfolder of the cache, created on first use. These paths are asked
/// for per row and per frame, so the folder is made once, not every time.
fn cache_subdir(cell: &'static std::sync::OnceLock<PathBuf>, name: &str) -> PathBuf {
    cell.get_or_init(|| {
        let dir = cache_dir().join(name);
        std::fs::create_dir_all(&dir).ok();
        dir
    })
    .clone()
}

pub fn audio_cache_dir() -> PathBuf {
    static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    cache_subdir(&DIR, "audio")
}

pub fn cached_audio_path(track_id: i64) -> PathBuf {
    audio_cache_dir().join(format!("{track_id}.mp3"))
}

pub fn waveform_cache_dir() -> PathBuf {
    static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    cache_subdir(&DIR, "waveforms")
}

pub fn cached_waveform_path(track_id: i64) -> PathBuf {
    waveform_cache_dir().join(format!("{track_id}.bin"))
}

pub fn comments_cache_dir() -> PathBuf {
    static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    cache_subdir(&DIR, "comments")
}

pub fn cached_comments_path(track_id: i64) -> PathBuf {
    comments_cache_dir().join(format!("{track_id}.json"))
}

/// A played track's details, kept with its audio (Cache tracks locally).
pub fn track_info_dir() -> PathBuf {
    static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    cache_subdir(&DIR, "tracks")
}

pub fn cached_track_info_path(track_id: i64) -> PathBuf {
    track_info_dir().join(format!("{track_id}.json"))
}

pub fn artwork_cache_dir() -> PathBuf {
    static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    cache_subdir(&DIR, "artwork")
}

pub fn cached_artwork_path(url: &str) -> PathBuf {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(url.as_bytes());
    let hash = hex::encode(hasher.finalize());
    artwork_cache_dir().join(format!("{hash}.img"))
}

/// Register sc:// protocol handler (HKCU, no admin required).
#[cfg(windows)]
pub fn register_sc_protocol() -> std::io::Result<()> {
    use winreg::enums::*;
    use winreg::RegKey;
    let exe = std::env::current_exe()?;
    let exe_str = exe.to_string_lossy().to_string();
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (key, _) = hkcu.create_subkey(r"Software\Classes\sc")?;
    key.set_value("", &"URL:SoundCloud Auth")?;
    key.set_value("URL Protocol", &"")?;
    let (cmd, _) = hkcu.create_subkey(r"Software\Classes\sc\shell\open\command")?;
    cmd.set_value("", &format!("\"{}\" \"%1\"", exe_str))?;
    Ok(())
}

#[cfg(not(windows))]
pub fn register_sc_protocol() -> std::io::Result<()> {
    Ok(())
}

pub const REDIRECT_URI: &str = "https://soundcloud.com/auth_mobile_callback";
pub const APP_REDIRECT_URI: &str = "sc://auth";

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Token {
    pub access_token: String,
    pub refresh_token: String,
    pub scope: String,
    pub expires_at_ms: u64,
}

impl Token {
    pub fn from_oauth(resp: &OAuthTokenResponse) -> Token {
        Token {
            access_token: resp.access_token.clone(),
            refresh_token: resp.refresh_token.clone().unwrap_or_default(),
            scope: resp.scope.clone().unwrap_or_default(),
            expires_at_ms: now_ms() + resp.expires_in.unwrap_or(2159999) * 1000,
        }
    }

    pub fn expired(&self) -> bool {
        now_ms() > self.expires_at_ms.saturating_sub(60_000)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct OAuthTokenResponse {
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub scope: Option<String>,
    #[serde(default)]
    pub expires_in: Option<u64>,
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Region sent as app_locale. A RwLock, not a OnceLock: Settings > Save
/// changes or clears it while the app runs.
static SETTINGS_REGION: std::sync::RwLock<Option<String>> = std::sync::RwLock::new(None);

pub fn set_settings_region(region: Option<String>) {
    if let Ok(mut r) = SETTINGS_REGION.write() {
        *r = region;
    }
}

pub fn settings_region() -> Option<String> {
    SETTINGS_REGION.read().ok().and_then(|r| r.clone())
}

pub fn save_settings(s: &Settings) {
    if let Ok(j) = serde_json::to_string_pretty(s) {
        // Write a temp file and rename it over: background tasks load
        // settings.json at any time, and a truncate-then-write could hand
        // them an empty file (= default settings, no proxy).
        let path = config_dir().join("settings.json");
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, &j).is_err() || std::fs::rename(&tmp, &path).is_err() {
            let _ = std::fs::remove_file(&tmp);
            let _ = std::fs::write(&path, j);
        }
    }
}

impl Settings {
    pub fn load() -> Settings {
        let p = config_dir().join("settings.json");
        let mut settings = if let Ok(s) = std::fs::read_to_string(&p) {
            serde_json::from_str(&s).unwrap_or_default()
        } else {
            Settings::default()
        };

        // Older releases stored a six-hour deadline. Preserve a still-active
        // session as indefinite, but clear an already-expired one.
        if let Some(until) = settings.private_until_ms {
            if until != u64::MAX {
                settings.private_until_ms = (until > now_ms()).then_some(u64::MAX);
                settings.save();
            }
        }
        settings
    }

    pub fn save(&self) {
        save_settings(self)
    }
}

/// Creates a clean, safe filename from track artist and title for disk downloads.
/// Removes path separators, illegal OS characters, Windows reserved device names,
/// and trailing dots/spaces, ensuring safe filesystem operations on Windows, macOS, and Linux.
pub fn sanitize_download_filename(artist: &str, title: &str) -> String {
    const FORBIDDEN_CHARS: [char; 9] = ['/', '\\', ':', '*', '?', '"', '<', '>', '|'];
    const RESERVED_NAMES: &[&str] = &[
        "CON", "PRN", "AUX", "NUL",
        "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9",
        "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];

    let clean = |s: &str| -> String {
        let mut out = String::with_capacity(s.len());
        for c in s.chars() {
            if FORBIDDEN_CHARS.contains(&c) || c.is_control() {
                out.push('_');
            } else {
                out.push(c);
            }
        }
        let trimmed = out.trim().trim_end_matches('.').trim();
        trimmed.to_string()
    };

    let a = clean(artist);
    let t = clean(title);
    let safe_artist = if a.is_empty() { "Unknown Artist" } else { &a };
    let safe_title = if t.is_empty() { "Untitled Track" } else { &t };

    let mut base = format!("{safe_artist} - {safe_title}");
    if RESERVED_NAMES.iter().any(|&r| base.eq_ignore_ascii_case(r)) {
        base = format!("_{base}");
    }
    // Cap base name to prevent exceeding Windows MAX_PATH
    if base.len() > 180 {
        base.truncate(180);
        base = base.trim_end().trim_end_matches('.').to_string();
    }
    base
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_valid_proxy_checks() {
        assert!(valid_proxy("http://127.0.0.1:8080"));
        assert!(valid_proxy("https://proxy.example.com:443"));
        assert!(valid_proxy("socks5://10.0.0.1:1080"));
        assert!(valid_proxy("socks5h://user:pass@192.168.1.1:9050"));
        // Trimmed whitespace
        assert!(valid_proxy("  http://127.0.0.1:8080  \n"));

        // Invalid schemes
        assert!(!valid_proxy("ftp://127.0.0.1:21"));
        assert!(!valid_proxy("ws://127.0.0.1:8080"));
        // Missing port
        assert!(!valid_proxy("http://127.0.0.1"));
        assert!(!valid_proxy("https://example.com"));
        // Missing host
        assert!(!valid_proxy("http://:8080"));
        // Not a URL
        assert!(!valid_proxy("not_a_url"));
        assert!(!valid_proxy(""));
    }

    #[test]
    fn test_sanitize_download_filename_rules() {
        // Standard clean name
        assert_eq!(
            sanitize_download_filename("Skrillex", "Bangarang"),
            "Skrillex - Bangarang"
        );
        // Forbidden characters replaced with '_'
        assert_eq!(
            sanitize_download_filename("Artist/Slash:Colon", "Title?Star*Quote\"Pipe|End"),
            "Artist_Slash_Colon - Title_Star_Quote_Pipe_End"
        );
        // Backslashes and angle brackets
        assert_eq!(
            sanitize_download_filename("<Band>", "Track\\1"),
            "_Band_ - Track_1"
        );
        // Empty inputs fall back safely
        assert_eq!(
            sanitize_download_filename("", ""),
            "Unknown Artist - Untitled Track"
        );
        assert_eq!(
            sanitize_download_filename("   ", "   ..."),
            "Unknown Artist - Untitled Track"
        );
        // Trailing dots and spaces stripped
        assert_eq!(
            sanitize_download_filename("Artist...", "Track Name... "),
            "Artist - Track Name"
        );
        // Windows reserved name handling
        let res = sanitize_download_filename("CON", "AUX");
        assert_eq!(res, "CON - AUX");
        let single_con = sanitize_download_filename("", "CON");
        assert!(!single_con.eq_ignore_ascii_case("CON"));
    }

    #[test]
    fn test_settings_default_values() {
        let s = Settings::default();
        assert_eq!(s.library_width, 260.0);
        assert_eq!(s.queue_width, 280.0);
        assert_eq!(s.zoom, 1.0);
        assert!(s.discord_rpc);
        assert!(s.youtube_music);
        assert!(s.autoplay);
        assert!(!s.offline_mode);
        assert!(!s.equalizer);
        assert!(!s.mono_audio);
        assert!(!s.normalize_volume);
        assert_eq!(s.volume_level, VolumeLevel::Normal);
        assert_eq!(s.shuffle_style, ShuffleStyle::FewerRepeats);
        assert_eq!(s.open_at_login, OpenAtLogin::No);
    }

    #[test]
    fn test_settings_json_serialization_roundtrip() {
        let s = Settings {
            zoom: 1.15,
            crossfade_secs: 5,
            mono_audio: true,
            volume_level: VolumeLevel::Loud,
            shuffle_style: ShuffleStyle::Standard,
            open_at_login: OpenAtLogin::Minimized,
            eq_gains: [1.5, -2.0, 3.0, 0.0, -1.0, 4.5],
            ..Default::default()
        };

        let json = serde_json::to_string_pretty(&s).expect("serialize settings");
        let restored: Settings = serde_json::from_str(&json).expect("deserialize settings");

        assert_eq!(restored.zoom, 1.15);
        assert_eq!(restored.crossfade_secs, 5);
        assert!(restored.mono_audio);
        assert_eq!(restored.volume_level, VolumeLevel::Loud);
        assert_eq!(restored.shuffle_style, ShuffleStyle::Standard);
        assert_eq!(restored.open_at_login, OpenAtLogin::Minimized);
        assert_eq!(restored.eq_gains, [1.5, -2.0, 3.0, 0.0, -1.0, 4.5]);
    }

    #[test]
    fn test_private_session_check() {
        let mut s = Settings::default();
        assert!(!s.private_session());

        s.private_until_ms = Some(u64::MAX);
        assert!(s.private_session());

        s.private_until_ms = Some(now_ms() + 60_000);
        assert!(s.private_session());

        s.private_until_ms = Some(now_ms().saturating_sub(60_000));
        assert!(!s.private_session());
    }

    #[test]
    fn test_token_expiration_logic() {
        let current = now_ms();
        let valid_token = Token {
            access_token: "test_tok".into(),
            refresh_token: "ref_tok".into(),
            scope: "all".into(),
            expires_at_ms: current + 120_000,
        };
        assert!(!valid_token.expired());

        // Within 60 seconds buffer
        let expiring_soon = Token {
            expires_at_ms: current + 30_000,
            ..valid_token.clone()
        };
        assert!(expiring_soon.expired());

        // Already expired
        let expired_token = Token {
            expires_at_ms: current.saturating_sub(10_000),
            ..valid_token
        };
        assert!(expired_token.expired());
    }

    #[test]
    fn test_enums_serde_values() {
        assert_eq!(
            serde_json::to_string(&VolumeLevel::Loud).unwrap(),
            "\"loud\""
        );
        assert_eq!(
            serde_json::to_string(&VolumeLevel::Normal).unwrap(),
            "\"normal\""
        );
        assert_eq!(
            serde_json::to_string(&VolumeLevel::Quiet).unwrap(),
            "\"quiet\""
        );

        assert_eq!(
            serde_json::to_string(&ShuffleStyle::FewerRepeats).unwrap(),
            "\"fewer_repeats\""
        );
        assert_eq!(
            serde_json::to_string(&ShuffleStyle::Standard).unwrap(),
            "\"standard\""
        );

        assert_eq!(
            serde_json::to_string(&ArtistSort::Tracks).unwrap(),
            "\"tracks\""
        );
        assert_eq!(
            serde_json::to_string(&ArtistSort::Subscribers).unwrap(),
            "\"subscribers\""
        );
        assert_eq!(
            serde_json::to_string(&ArtistSort::Alphabet).unwrap(),
            "\"alphabet\""
        );
    }
}
