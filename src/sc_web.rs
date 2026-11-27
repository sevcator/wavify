//! SoundCloud write operations via direct HTTP.
//!
//! SoundCloud protects its mutating APIs (likes, follows, playlists,
//! comments) with DataDome bot-protection. We send requests directly with
//! a browser User-Agent and the stored session cookies (from the login
//! cookie jar). When DataDome still challenges a write (HTTP 403 +
//! captcha URL), a visible captcha window (`captcha_window.rs`) is opened
//! so the user can pass it, and the write goes again.
//!
//! There is no hidden WebView2 in this path at all: the "sc-bridge"
//! subprocess has been removed. Every write uses plain reqwest.

use crate::config::{config_dir, CLIENT_ID, V2_API};
use anyhow::{bail, Context, Result};
use std::path::PathBuf;

/// The persistent profile directory used for SoundCloud web session data
/// (DataDome cookies, login session). Also referenced by captcha_window.rs.
pub fn sc_profile_dir() -> PathBuf {
    let dir = config_dir().join("sc_web");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// A line in config/bridge.log (and the console): what refused writes got
/// back, and the checks shown. Kept small: past 256 KB it starts over.
pub fn blog(msg: &str) {
    crate::log!("sc_bridge: {msg}");
    let path = config_dir().join("bridge.log");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 256 * 1024) {
        let _ = std::fs::rename(&path, path.with_extension("log.old"));
    }
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let _ = writeln!(f, "[{ts}] {msg}");
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// BridgeResponse mirrors the old WebView bridge's response shape so callers
// don't need to change.
// ─────────────────────────────────────────────────────────────────────────────

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct BridgeResponse {
    pub id: u64,
    pub status: u16,
    pub ok: bool,
    pub data: Option<serde_json::Value>,
    pub error: Option<String>,
    #[serde(skip)]
    pub headers: reqwest::header::HeaderMap,
    #[serde(default)]
    pub body: String,
}

use std::io::Write;

// ─────────────────────────────────────────────────────────────────────────────
// ScBridge — direct HTTP implementation (no hidden WebView)
// ─────────────────────────────────────────────────────────────────────────────

/// A captcha is being shown: only one at a time.
static CAPTCHA_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Spawn `wavify.exe --sc-captcha <url>` (the visible DataDome captcha window)
/// and wait up to five minutes for the user. Returns true on exit code 0.
/// This mirrors `captcha_window::solve_captcha` but lives in the library crate
/// so `sc_web.rs` and `api.rs` don't need to cross into the binary crate.
pub async fn solve_captcha_window(url: &str) -> bool {
    if std::env::var("WAVIFY_NO_CAPTCHA_POPUP").is_ok() {
        crate::log!("captcha: WAVIFY_NO_CAPTCHA_POPUP is set, skipping popup");
        return false;
    }
    let started = std::time::Instant::now();
    let budget = std::time::Duration::from_secs(300);
    let Ok(_check) = tokio::time::timeout(budget, CAPTCHA_LOCK.lock()).await else {
        crate::log!("captcha: waiting for another browser check timed out");
        return false;
    };
    if crate::captcha::passed_recently() {
        return true;
    }
    let Ok(exe) = std::env::current_exe() else {
        crate::log!("captcha: cannot determine current_exe");
        return false;
    };
    let is_wavify = exe
        .file_name()
        .and_then(|n| n.to_str())
        .map(|n| n.eq_ignore_ascii_case("wavify.exe") || n.eq_ignore_ascii_case("wavify"))
        .unwrap_or(false);
    let exe = if is_wavify {
        exe
    } else {
        let sibling = exe.with_file_name("wavify.exe");
        if sibling.exists() {
            sibling
        } else {
            crate::log!(
                "captcha: current executable is {:?}, but wavify.exe not found; skipping popup",
                exe
            );
            return false;
        }
    };
    let url = url.to_string();
    let remaining = budget.saturating_sub(started.elapsed());
    match tokio::task::spawn_blocking(move || {
        let mut child = std::process::Command::new(&exe)
            .args(["--sc-captcha", &url])
            .spawn()?;
        wait_for_check(&mut child, remaining)
    })
    .await
    {
        Ok(Ok(passed)) => {
            if passed {
                crate::captcha::note_passed();
            }
            passed
        }
        Ok(Err(e)) => {
            crate::log!("captcha: failed to spawn --sc-captcha: {e}");
            false
        }
        Err(e) => {
            crate::log!("captcha: join error: {e}");
            false
        }
    }
}

fn wait_for_check(
    child: &mut std::process::Child,
    timeout: std::time::Duration,
) -> std::io::Result<bool> {
    let started = std::time::Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status.code() == Some(0));
        }
        if started.elapsed() >= timeout {
            // Only the child spawned for this check is terminated.
            if let Err(error) = child.kill() {
                if let Some(status) = child.try_wait()? {
                    return Ok(status.code() == Some(0));
                }
                return Err(error);
            }
            let _ = child.wait()?;
            crate::log!("captcha: browser check timed out; the action can be retried");
            return Ok(false);
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::wait_for_check;
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    use std::time::{Duration, Instant};

    #[test]
    fn browser_check_wait_distinguishes_success_from_cancellation() {
        for (code, passed) in [(0, true), (1, false)] {
            let mut child = Command::new("cmd.exe")
                .args(["/D", "/C", &format!("exit {code}")])
                .creation_flags(0x08000000)
                .spawn()
                .unwrap();
            assert_eq!(
                wait_for_check(&mut child, Duration::from_secs(5)).unwrap(),
                passed
            );
            assert!(child.try_wait().unwrap().is_some());
        }
    }

    #[test]
    fn browser_check_timeout_terminates_and_reaps_only_its_child() {
        let mut child = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "Start-Sleep -Seconds 60",
            ])
            .creation_flags(0x08000000)
            .spawn()
            .unwrap();
        let started = Instant::now();
        assert!(!wait_for_check(&mut child, Duration::from_millis(50)).unwrap());
        assert!(started.elapsed() < Duration::from_secs(5));
        assert!(child.try_wait().unwrap().is_some());
    }
}

/// Build a reqwest client configured like a browser.
fn browser_client() -> Result<reqwest::Client> {
    let mut builder = reqwest::Client::builder()
        .user_agent(
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) \
             AppleWebKit/537.36 (KHTML, like Gecko) \
             Chrome/138.0.0.0 Safari/537.36",
        )
        .timeout(std::time::Duration::from_secs(20));
    let settings = crate::config::Settings::load();
    if let Some(proxy) = settings
        .proxy
        .as_deref()
        .filter(|p| crate::proxy_pool::configured_proxy_is_verified(p))
    {
        if let Ok(p) = reqwest::Proxy::all(proxy) {
            builder = builder.proxy(p);
        }
    }
    Ok(builder.build()?)
}

pub struct ScBridge {
    http: reqwest::Client,
    base_v2: String,
    client_id: String,
    next_id: std::sync::atomic::AtomicU64,
}

use std::sync::atomic::Ordering;
use std::sync::Arc;

impl ScBridge {
    pub fn new() -> Arc<Self> {
        let settings = crate::config::Settings::load();
        Arc::new(Self {
            http: browser_client().unwrap_or_default(),
            base_v2: V2_API.to_string(),
            client_id: settings
                .client_id_override
                .filter(|id| !id.trim().is_empty())
                .unwrap_or_else(|| CLIENT_ID.to_string()),
            next_id: std::sync::atomic::AtomicU64::new(1),
        })
    }

    // ─── Core request ──────────────────────────────────────────────────────

    /// Send a write request directly via HTTP with browser headers and the
    /// stored session cookies. If DataDome challenges (403 + captcha URL),
    /// show the captcha window and retry once.
    pub async fn request(
        self: &Arc<Self>,
        url: &str,
        method: &str,
        body: Option<serde_json::Value>,
        access: Option<&str>,
    ) -> Result<BridgeResponse> {
        self.request_encoded(url, method, body, false, access).await
    }

    /// Form-encoded write.
    pub async fn request_form(
        self: &Arc<Self>,
        url: &str,
        method: &str,
        fields: &[(&str, &str)],
        access: Option<&str>,
    ) -> Result<BridgeResponse> {
        let body = fields
            .iter()
            .map(|(key, value)| {
                (
                    (*key).to_string(),
                    serde_json::Value::String((*value).to_string()),
                )
            })
            .collect::<serde_json::Map<_, _>>();
        self.request_encoded(
            url,
            method,
            Some(serde_json::Value::Object(body)),
            true,
            access,
        )
        .await
    }

    async fn request_encoded(
        self: &Arc<Self>,
        url: &str,
        method: &str,
        body: Option<serde_json::Value>,
        form: bool,
        access: Option<&str>,
    ) -> Result<BridgeResponse> {
        let resp = self
            .request_once(url, method, body.clone(), form, access)
            .await?;

        if !resp.ok {
            let path = url.split('?').next().unwrap_or(url);
            let what = resp
                .error
                .clone()
                .or_else(|| resp.data.as_ref().map(|d| d.to_string()))
                .unwrap_or_default();
            blog(&format!(
                "{method} {path} -> {}: {}",
                resp.status,
                what.chars().take(300).collect::<String>()
            ));
        }

        if resp.status != 403 {
            return Ok(resp);
        }

        let text = match &resp.data {
            Some(serde_json::Value::String(s)) => s.clone(),
            Some(v) => v.to_string(),
            None => String::new(),
        };
        let Some(check_url) =
            crate::captcha::url_in(&text).filter(|u| !crate::captcha::is_block(u))
        else {
            return Ok(resp);
        };

        crate::log!("sc_bridge: DataDome wants a check, showing captcha window");
        crate::captcha::note_challenge();

        // solve_captcha_window coordinates checks across mobile and web writes.
        if crate::captcha::passed_recently() {
            // Another task already solved a captcha: retry straight away
        } else {
            blog(&format!(
                "showing SoundCloud's check ({})",
                check_url.chars().take(80).collect::<String>()
            ));
            let passed = solve_captcha_window(&check_url).await;
            if passed {
                crate::captcha::note_passed();
                blog("check passed");
            } else {
                blog("check closed without passing");
                return Ok(resp); // return the original 403
            }
        }

        // Retry the write after the check
        self.request_once(url, method, body, form, access).await
    }

    async fn request_once(
        self: &Arc<Self>,
        url: &str,
        method: &str,
        body: Option<serde_json::Value>,
        form: bool,
        access: Option<&str>,
    ) -> Result<BridgeResponse> {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        crate::console::http_request(method, url, body.as_ref());

        // Build the reqwest request
        let m = reqwest::Method::from_bytes(method.as_bytes())?;
        let mut req = self.http.request(m, url);

        req = req
            .header("Accept", "application/json, text/javascript, */*; q=0.01")
            .header("Accept-Language", "en-US,en;q=0.9,ru;q=0.8")
            .header(
                "sec-ch-ua",
                "\"Chromium\";v=\"138\", \"Not?A_Brand\";v=\"24\", \"Google Chrome\";v=\"138\"",
            )
            .header("sec-ch-ua-mobile", "?0")
            .header("sec-ch-ua-platform", "\"Windows\"")
            .header("sec-fetch-dest", "empty")
            .header("sec-fetch-mode", "cors")
            .header("sec-fetch-site", "same-site");

        if let Some(token) = access {
            req = req.header("Authorization", format!("OAuth {token}"));
        }

        let cookie_str = crate::cookie_auth::cookies_with_access(
            &crate::cookie_auth::load_cookies().unwrap_or_default(),
            access,
        );
        if !cookie_str.is_empty() {
            req = req.header("Cookie", cookie_str);
        }
        if let Some(b) = &body {
            if form {
                req = req
                    .header(
                        "Content-Type",
                        "application/x-www-form-urlencoded; charset=UTF-8",
                    )
                    .body(
                        b.as_object()
                            .map(|o| {
                                o.iter()
                                    .map(|(k, v)| {
                                        let val = v.as_str().unwrap_or("").to_string();
                                        format!(
                                            "{}={}",
                                            urlencoding_simple(k),
                                            urlencoding_simple(&val)
                                        )
                                    })
                                    .collect::<Vec<_>>()
                                    .join("&")
                            })
                            .unwrap_or_default(),
                    );
            } else {
                req = req.header("Content-Type", "application/json").json(b);
            }
        }

        req = req
            .header("Origin", "https://soundcloud.com")
            .header("Referer", "https://soundcloud.com/");

        let raw = req.send().await?;
        let status = raw.status().as_u16();
        let ok = raw.status().is_success();

        // Update the DataDome cookie from the response
        for val in raw.headers().get_all("set-cookie") {
            if let Ok(s) = val.to_str() {
                crate::cookie_auth::update_datadome_cookie(s);
            }
        }

        let headers = raw.headers().clone();
        let body_bytes = raw.bytes().await?;
        let body_str = String::from_utf8_lossy(&body_bytes);
        let data: Option<serde_json::Value> = serde_json::from_str(&body_str).ok().or_else(|| {
            if body_str.is_empty() {
                None
            } else {
                Some(serde_json::Value::String(body_str.to_string()))
            }
        });

        crate::console::http_response(method, url, status, &body_bytes);

        Ok(BridgeResponse {
            id,
            status,
            ok,
            data,
            error: None,
            headers,
            body: body_str.into_owned(),
        })
    }

    // ─────────────────────────────────────────────────────────────────────────
    // High-level mutation methods (same signatures as before)
    // ─────────────────────────────────────────────────────────────────────────

    pub async fn like_track(
        self: &Arc<Self>,
        access: &str,
        me_id: i64,
        track_id: i64,
        liked: bool,
    ) -> Result<()> {
        let method = if liked { "DELETE" } else { "PUT" };
        let url = format!(
            "{base}/users/{me_id}/track_likes/{track_id}?client_id={client_id}",
            base = self.base_v2,
            client_id = self.client_id
        );
        let resp = self.request(&url, method, None, Some(access)).await?;
        if resp.ok || (liked && resp.status == 404) {
            Ok(())
        } else {
            bail!(
                "like_track failed (HTTP {}): {:?}",
                resp.status,
                resp.error.or_else(|| resp.data.map(|d| d.to_string()))
            )
        }
    }

    pub async fn follow_user(
        self: &Arc<Self>,
        access: &str,
        user_id: i64,
        follow: bool,
    ) -> Result<()> {
        let method = if follow { "DELETE" } else { "POST" };
        let url = format!(
            "{base}/me/followings/{user_id}?client_id={client_id}",
            base = self.base_v2,
            client_id = self.client_id
        );
        let resp = self.request(&url, method, None, Some(access)).await?;
        if resp.ok || (follow && resp.status == 404) {
            Ok(())
        } else {
            bail!(
                "follow_user failed (HTTP {}): {:?}",
                resp.status,
                resp.error.or_else(|| resp.data.map(|d| d.to_string()))
            )
        }
    }

    pub async fn create_playlist(
        self: &Arc<Self>,
        access: &str,
        title: &str,
        sharing: &str,
        track_id: Option<i64>,
    ) -> Result<crate::api::Playlist> {
        let mut pl_map = serde_json::Map::new();
        pl_map.insert("title".to_string(), serde_json::json!(title));
        pl_map.insert("sharing".to_string(), serde_json::json!(sharing));
        if let Some(tid) = track_id {
            pl_map.insert("tracks".to_string(), serde_json::json!([{"id": tid}]));
        }
        let body = serde_json::json!({ "playlist": pl_map });
        let url = format!(
            "{base}/playlists?client_id={client_id}",
            base = self.base_v2,
            client_id = self.client_id
        );
        let resp = self.request(&url, "POST", Some(body), Some(access)).await?;
        if resp.ok {
            if let Some(data) = resp.data {
                let pl: crate::api::Playlist = serde_json::from_value(data)?;
                if pl.id <= 0 {
                    bail!("playlist response contains no ID");
                }
                return Ok(pl);
            }
        }
        bail!(
            "create_playlist failed (HTTP {}): {:?}",
            resp.status,
            resp.error.or_else(|| resp.data.map(|d| d.to_string()))
        )
    }

    pub async fn delete_playlist(self: &Arc<Self>, access: &str, playlist_id: i64) -> Result<()> {
        let url = format!(
            "{base}/playlists/{playlist_id}?client_id={client_id}",
            base = self.base_v2,
            client_id = self.client_id
        );
        let resp = self.request(&url, "DELETE", None, Some(access)).await?;
        if resp.ok || resp.status == 404 {
            Ok(())
        } else {
            bail!(
                "delete_playlist failed (HTTP {}): {:?}",
                resp.status,
                resp.error.or_else(|| resp.data.map(|d| d.to_string()))
            )
        }
    }

    /// Legacy entry points share the guarded Android-first implementation.
    /// A caller-supplied (possibly truncated) track list must never drive a PUT.
    fn authenticated_api(self: &Arc<Self>, access: &str) -> crate::api::Api {
        let mut api = crate::api::Api::new(self.http.clone(), &crate::config::Settings::load())
            .with_client_id(&self.client_id)
            .with_access(Some(access.to_string()))
            .with_bridge(Some(self.clone()));
        api.base_v2 = self.base_v2.clone();
        api
    }

    pub async fn add_track_to_playlist(
        self: &Arc<Self>,
        access: &str,
        playlist_id: i64,
        track_id: i64,
        _existing_tracks: Vec<i64>,
    ) -> Result<()> {
        self.authenticated_api(access)
            .add_track_to_playlist(access, playlist_id, track_id)
            .await
    }

    pub async fn remove_track_from_playlist(
        self: &Arc<Self>,
        access: &str,
        playlist_id: i64,
        track_id: i64,
        _existing_tracks: Vec<i64>,
    ) -> Result<()> {
        self.authenticated_api(access)
            .remove_track_from_playlist(access, playlist_id, track_id)
            .await
    }
    pub async fn like_playlist(
        self: &Arc<Self>,
        access: &str,
        me_id: i64,
        playlist_id: i64,
        liked: bool,
    ) -> Result<()> {
        let method = if liked { "DELETE" } else { "PUT" };
        let url = format!(
            "{base}/users/{me_id}/playlist_likes/{playlist_id}?client_id={client_id}",
            base = self.base_v2,
            client_id = self.client_id
        );
        let resp = self.request(&url, method, None, Some(access)).await?;
        if resp.ok || (liked && resp.status == 404) {
            Ok(())
        } else {
            bail!(
                "like_playlist failed (HTTP {}): {:?}",
                resp.status,
                resp.error.or_else(|| resp.data.map(|d| d.to_string()))
            )
        }
    }

    /// Save (or remove) one of SoundCloud's own playlists, a mix or a
    /// station, in Your Library: the web app's system_playlist_likes.
    pub async fn like_system_playlist(
        self: &Arc<Self>,
        access: &str,
        me_id: i64,
        urn: &str,
        liked: bool,
    ) -> Result<()> {
        let method = if liked { "DELETE" } else { "PUT" };
        let url = format!(
            "{base}/users/{me_id}/system_playlist_likes/{urn}?client_id={client_id}",
            base = self.base_v2,
            client_id = self.client_id
        );
        let resp = self.request(&url, method, None, Some(access)).await?;
        if resp.ok || (liked && resp.status == 404) {
            Ok(())
        } else {
            bail!(
                "like_system_playlist failed (HTTP {}): {:?}",
                resp.status,
                resp.error.or_else(|| resp.data.map(|d| d.to_string()))
            )
        }
    }

    pub async fn repost_track(
        self: &Arc<Self>,
        access: &str,
        track_id: i64,
        reposted: bool,
    ) -> Result<()> {
        let method = if reposted { "DELETE" } else { "PUT" };
        let url = format!(
            "{base}/me/track_reposts/{track_id}?client_id={client_id}",
            base = self.base_v2,
            client_id = self.client_id
        );
        let resp = self.request(&url, method, None, Some(access)).await?;
        if resp.ok || (reposted && resp.status == 404) {
            Ok(())
        } else {
            bail!(
                "repost_track failed (HTTP {}): {:?}",
                resp.status,
                resp.error.or_else(|| resp.data.map(|d| d.to_string()))
            )
        }
    }

    pub async fn post_comment(
        self: &Arc<Self>,
        access: &str,
        track_id: i64,
        text: &str,
        track_time_ms: u64,
        client_id: &str,
    ) -> Result<crate::api::Comment> {
        let cid = if client_id.is_empty() {
            self.client_id.as_str()
        } else {
            client_id
        };
        let url = format!(
            "{}/tracks/{track_id}/comments?client_id={cid}",
            self.base_v2
        );
        let timestamp = track_time_ms.to_string();
        let fields = [
            ("comment[body]", text),
            ("comment[timestamp]", timestamp.as_str()),
        ];
        let resp = self
            .request_form(&url, "POST", &fields, Some(access))
            .await?;
        if resp.ok {
            if let Some(data) = resp.data {
                let comment = crate::api::comment_from_json(&data);
                if comment.id <= 0 {
                    bail!("comment response contains no ID");
                }
                return Ok(comment);
            }
        }
        bail!(
            "post_comment failed (HTTP {}): {:?}",
            resp.status,
            resp.error.or_else(|| resp.data.map(|d| d.to_string()))
        )
    }

    pub async fn add_track_reaction(
        self: &Arc<Self>,
        access: &str,
        track_id: i64,
        second: u64,
        codepoint: &str,
    ) -> Result<()> {
        const MUTATION: &str = "mutation UpsertInteraction($input: InteractionInput!) { \
            upsertInteraction(input: $input) { targetUrn } }";
        let body = serde_json::json!({
            "query": MUTATION,
            "variables": {
                "input": {
                    "targetUrn": format!("ts:{second}"),
                    "parentUrn": format!("soundcloud:tracks:{track_id}"),
                    "interactionTypeUrn": "sc:interactiontype:trackreaction",
                    "interactionTypeValueUrn": format!("sc:interactiontypevalue:{codepoint}"),
                }
            }
        });
        let resp = self
            .request(crate::config::GRAPH_API, "POST", Some(body), Some(access))
            .await?;
        if resp.ok {
            let data = resp
                .data
                .as_ref()
                .context("invalid GraphQL JSON response")?;
            if data
                .get("errors")
                .and_then(|errors| errors.as_array())
                .is_some_and(|errors| !errors.is_empty())
            {
                bail!(
                    "GraphQL reaction failed: {}",
                    crate::console::redact(&data.to_string())
                );
            }
            if data.get("data").is_none_or(|data| data.is_null()) {
                bail!("GraphQL response is missing data");
            }
            Ok(())
        } else {
            bail!(
                "add_track_reaction failed (HTTP {}): {:?}",
                resp.status,
                resp.error.or_else(|| resp.data.map(|d| d.to_string()))
            )
        }
    }

    pub async fn delete_comment(self: &Arc<Self>, access: &str, comment_id: i64) -> Result<()> {
        let url = format!(
            "{base}/comments/{comment_id}?client_id={client_id}",
            base = self.base_v2,
            client_id = self.client_id
        );
        let resp = self.request(&url, "DELETE", None, Some(access)).await?;
        if resp.ok || resp.status == 404 {
            Ok(())
        } else {
            bail!(
                "delete_comment failed (HTTP {}): {:?}",
                resp.status,
                resp.error.or_else(|| resp.data.map(|d| d.to_string()))
            )
        }
    }
}

// ─── Helpers ─────────────────────────────────────────────────────────────────

/// Minimal percent-encoder for form values (no external dependency).
fn urlencoding_simple(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}
