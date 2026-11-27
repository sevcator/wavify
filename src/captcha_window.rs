//! Standalone DataDome captcha window (wry/WebView2): shown when a write
//! operation is answered with DataDome's captcha challenge instead of being
//! executed. The user solves it; once the datadome cookie updates the window
//! closes and the write is retried. Only browser for captchas — satisfies
//! the "no hidden webview" rule because this window is always user-visible.
//!
//! Parent side: `solve_captcha(url)` spawns `wavify.exe --sc-captcha <url>`
//! and waits for exit 0 (passed) or 1 (closed/timeout).
//!
//! Child side: `run_captcha(url)` opens the DataDome page and polls the
//! datadome cookie; exits 0 when it changes (passed), 1 if the user closes.

// ─── Child process (runs as `wavify.exe --sc-captcha <url>`) ──────────────

/// The page runs inside Edge; this script detects when DataDome passes
/// the check (its cookie changes) and reports it over IPC.
const CAPTCHA_SCRIPT: &str = r#"
(() => {
  if (window.__wavifyCaptcha) return;
  window.__wavifyCaptcha = true;
  const ddCookie = () =>
    (document.cookie.match(/(?:^|; )datadome=([^;]*)/) || [])[1] || '';
  const before = ddCookie();
  // DataDome's captcha iframe posts a message with the new cookie when passed
  window.addEventListener('message', (e) => {
    let d = e.data;
    try { if (typeof d === 'string') d = JSON.parse(d); } catch (_) {}
    if (!d) return;
    if (typeof d.cookie === 'string' && d.cookie.indexOf('datadome=') >= 0) {
      document.cookie = d.cookie;
      window.ipc.postMessage('passed:' + d.cookie);
    } else if (d.action === 'captcha_solved' || d.action === 'pass') {
      const now = ddCookie();
      if (now) {
        window.ipc.postMessage('passed:datadome=' + now);
      } else {
        window.ipc.postMessage('passed');
      }
    }
  });
  // also poll: some DataDome integrations update the cookie directly
  setInterval(() => {
    const now = ddCookie();
    if (now && now !== before) {
      window.ipc.postMessage('passed:datadome=' + now);
    }
  }, 300);
})();
"#;

/// Runs as `wavify.exe --sc-captcha <url>`.
/// Opens a visible window at `url` (DataDome's captcha page).
/// Exits 0 once the check is passed, 1 if the user closes early.
pub fn run_captcha(url: &str) -> ! {
    use std::sync::{Arc, Mutex};
    use wry::application::event::{Event, WindowEvent};
    use wry::application::event_loop::{ControlFlow, EventLoop};
    use wry::application::platform::windows::EventLoopExtWindows;
    use wry::application::window::WindowBuilder;
    use wry::webview::{WebContext, WebViewBuilder};

    // Guard: only accept DataDome captcha delivery URLs
    let safe_url = if url.starts_with("https://geo.captcha-delivery.com/captcha/")
        || url.starts_with("https://ct.captcha-delivery.com/")
        || url.starts_with("https://cdn.captcha-delivery.com/")
    {
        url.to_string()
    } else {
        crate::log!(
            "captcha_window: rejected non-DataDome URL: {}",
            crate::console::redact(url)
        );
        std::process::exit(1);
    };

    let passed = Arc::new(Mutex::new(false));
    let passed2 = passed.clone();
    let passed3 = passed.clone();

    let event_loop: EventLoop<()> = EventLoop::new_any_thread();
    let window = WindowBuilder::new()
        .with_title("Security check — Wavify")
        .with_inner_size(wry::application::dpi::LogicalSize::new(480.0, 600.0))
        .with_window_icon(crate::ui::webview_window_icon())
        .build(&event_loop)
        .expect("captcha window");

    // Use the SC web profile so DataDome recognises the session
    let profile = wavify::sc_web::sc_profile_dir();
    let mut context = WebContext::new(Some(profile));

    let _webview = WebViewBuilder::new(window)
        .expect("webview builder")
        .with_web_context(&mut context)
        .with_initialization_script(CAPTCHA_SCRIPT)
        .with_ipc_handler(move |_, msg| {
            let msg = msg.trim();
            if let Some(cookie) = msg.strip_prefix("passed:") {
                let cookie = cookie.trim();
                if !cookie.is_empty() {
                    wavify::cookie_auth::update_datadome_cookie(cookie);
                }
                if let Ok(mut p) = passed2.lock() {
                    *p = true;
                }
            } else if msg == "passed" {
                if let Ok(mut p) = passed2.lock() {
                    *p = true;
                }
            }
        })
        .with_navigation_handler(move |url| {
            if url.starts_with("https://soundcloud.com")
                || url.starts_with("https://api-v2.soundcloud.com")
                || url.starts_with("https://secure.soundcloud.com")
            {
                if let Ok(mut p) = passed3.lock() {
                    *p = true;
                }
                return false;
            }
            true
        })
        .with_url(&safe_url)
        .expect("captcha url")
        .build()
        .expect("captcha webview");

    event_loop.run(move |event, _, control_flow| {
        let _ = &_webview;
        *control_flow = ControlFlow::WaitUntil(
            std::time::Instant::now() + std::time::Duration::from_millis(200),
        );

        if passed.lock().map(|p| *p).unwrap_or(false) {
            *control_flow = ControlFlow::ExitWithCode(0);
            return;
        }

        if let Event::WindowEvent {
            event: WindowEvent::CloseRequested,
            ..
        } = event
        {
            *control_flow = ControlFlow::ExitWithCode(1);
        }
    })
}

// ─── Parent side: spawn --sc-captcha and wait ─────────────────────────────

/// Spawn `wavify.exe --sc-captcha <url>` and wait up to five minutes for the
/// user to pass the check. Returns true if exit code 0 (passed).
#[allow(dead_code)]
pub async fn solve_captcha(url: &str) -> bool {
    wavify::sc_web::solve_captcha_window(url).await
}
