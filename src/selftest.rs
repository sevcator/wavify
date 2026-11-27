use crate::api::*;
use crate::config::*;
use anyhow::Result;

#[derive(Default)]
struct SelfTestReport {
    passed: usize,
    failed: usize,
}

impl SelfTestReport {
    fn record(&mut self, message: String) {
        if message.starts_with("[FAIL]") {
            self.failed += 1;
        } else if message.starts_with("[PASS]") {
            self.passed += 1;
        }
        crate::log!("{message}");
    }

    fn finish(&self) -> Result<()> {
        crate::log!(
            "selftest checks: {} passed, {} failed",
            self.passed,
            self.failed
        );
        if self.failed != 0 {
            anyhow::bail!("{} selftest checks failed", self.failed);
        }
        Ok(())
    }
}

/// Hidden selftest mode: exercises the API through the same code paths the
/// UI uses and logs PASS/FAIL for each. Run: wavify.exe --selftest, reads
/// only. Extra flags:
///   --like-check    like a track, see it in the likes, unlike it again
///   --auth-check    swap the browser session for an app token (in memory)
///   --bypass-check  resolve a track through a public proxy
///   --full-check    find full versions of some Go+ (preview-only) tracks,
///                   elsewhere and on YouTube Music
///   --writes        reposts, comments, follows (visible to other people)
pub async fn run() -> Result<()> {
    let mut report = SelfTestReport::default();
    macro_rules! report {
        ($($args:tt)*) => { report.record(format!($($args)*)) };
    }
    report!("=== wavify selftest ===");
    let settings = Settings::load();
    let auth = crate::auth::Auth::new(&settings)?;
    let access = auth.access().await?;
    let api = Api::new(auth.http().clone(), &settings).with_access(Some(access.clone()));
    let cid = api.client_id().to_string();

    let me = api.me(&access).await?;
    report!("[PASS] me: id={} username={}", me.id, me.username);
    // A successful read verifies authentication, not write permission.
    report!(
        "[INFO] mobile authentication accepted: {}",
        if api.mobile_accepts(&access).await {
            "yes"
        } else {
            "no (request rejected or unavailable)"
        }
    );
    let me_id = me.id;

    match api.user_profile_v2(me_id, &cid).await {
        Ok(profile) if profile.user.is_some() => report!("[PASS] mobile profile/v2"),
        Ok(_) => report!("[FAIL] mobile profile/v2: missing user"),
        Err(e) => report!("[FAIL] mobile profile/v2: {e}"),
    }
    match api.search_autocomplete("travis scott", 5, &cid).await {
        Ok(suggestions) => report!("[PASS] autocomplete: {} suggestions", suggestions.len()),
        Err(e) => report!("[FAIL] autocomplete: {e}"),
    }
    match api.activities_count(&cid).await {
        Ok(_) => report!("[PASS] activity count"),
        Err(e) => report!("[FAIL] activity count: {e}"),
    }

    let seen_cursor = wavify::activity::ActivityStore::load()
        .accounts
        .get(&me_id)
        .and_then(|account| account.seen_cursor.clone());
    match api
        .notifications_count(&access, seen_cursor.as_deref())
        .await
    {
        Ok(count) => report!("[PASS] notification unread count: {count}"),
        Err(error) => report!("[FAIL] notification unread count: {error}"),
    }
    let mut next_activity = None;
    for filter in wavify::activity::ActivityFilter::ALL {
        match api.my_activities(&access, 3, None, filter).await {
            Ok(page) => {
                if filter == wavify::activity::ActivityFilter::All {
                    next_activity = page.next_cursor(None)?;
                }
                report!(
                    "[PASS] notifications ({}): {} items",
                    filter.label(),
                    page.activities.len()
                );
            }
            Err(error) => report!("[FAIL] notifications ({}): {error}", filter.label()),
        }
    }
    if let Some(cursor) = next_activity {
        match api
            .my_activities(
                &access,
                3,
                Some(&cursor),
                wavify::activity::ActivityFilter::All,
            )
            .await
        {
            Ok(page) => report!(
                "[PASS] notification pagination: {} items",
                page.activities.len()
            ),
            Err(error) => report!("[FAIL] notification pagination: {error}"),
        }
    }
    if let Ok(playlists) = api.user_playlists_posted(me_id, &cid, 1).await {
        if let Some(playlist) = playlists.iter().find(|playlist| {
            playlist
                .user
                .as_ref()
                .is_some_and(|owner| owner.id == me_id)
        }) {
            match api.playlist_metadata(playlist.id, &cid).await {
                Ok(metadata)
                    if metadata.visibility().is_some()
                        && metadata
                            .user
                            .as_ref()
                            .is_some_and(|owner| owner.id == me_id) =>
                {
                    report!("[PASS] own playlist editor metadata")
                }
                Ok(_) => {
                    report!("[FAIL] own playlist editor metadata: missing owner or visibility")
                }
                Err(error) => report!("[FAIL] own playlist editor metadata: {error}"),
            }
        } else {
            report!("[SKIP] editor metadata: no own playlist is available");
        }
    }

    // Profile social lists must retain their continuation URLs.
    for (name, result) in [
        ("followers", api.user_followers_page(3685019, &cid, 5).await),
        ("following", api.user_followings_page(me_id, &cid, 5).await),
    ] {
        match result {
            Ok(page) => {
                report!(
                    "[PASS] profile {name} page: {} users",
                    page.collection.len()
                );
                if let Some(cursor) = page.next_href {
                    match api.users_next(&cursor, &cid).await {
                        Ok(next) => report!(
                            "[PASS] profile {name} pagination: {} users",
                            next.collection.len()
                        ),
                        Err(error) => report!("[FAIL] profile {name} pagination: {error}"),
                    }
                } else {
                    report!("[SKIP] profile {name} pagination: no second page is available");
                }
            }
            Err(error) => report!("[FAIL] profile {name} page: {error}"),
        }
    }

    // --- READS ---
    match api.mixed_selections(&cid).await {
        Ok(v) => {
            let n = v
                .get("collection")
                .and_then(|c| c.as_array())
                .map(|a| a.len())
                .unwrap_or(0);
            report!("[PASS] mixed-selections: {} sections", n);
        }
        Err(e) => report!("[FAIL] mixed-selections: {e}"),
    }
    for tag in ["Hip-Hop & Rap", "digicore"] {
        match api.search_tracks_tagged(tag, &cid, 10).await {
            Ok(l) => {
                let tagged = l
                    .collection
                    .iter()
                    .filter(|t| {
                        let low = tag.to_lowercase();
                        t.genre.as_deref().is_some_and(|g| g.to_lowercase() == low)
                            || t.tag_list
                                .as_deref()
                                .is_some_and(|g| g.to_lowercase().contains(&low))
                    })
                    .count();
                report!(
                    "[PASS] tag search \"{tag}\": {} tracks, {tagged} carry the tag",
                    l.collection.len()
                );
            }
            Err(e) => report!("[FAIL] tag search \"{tag}\": {e}"),
        }
    }
    match api.search_tracks("travis scott", &cid, 5).await {
        Ok(l) => {
            let first = list_collection_track_id(&l);
            report!(
                "[PASS] search: {} results (first id {})",
                l.collection.len(),
                first
            );
        }
        Err(e) => report!("[FAIL] search: {e}"),
    }
    match api.all_user_likes(me_id, &cid, 200).await {
        Ok(v) => report!("[PASS] my likes: {} tracks", v.len()),
        Err(e) => report!("[FAIL] my likes: {e}"),
    }
    match api.user_likes(me_id, &cid, 20).await {
        Ok(v) => report!("[PASS] other-user likes list: {} items", v.len()),
        Err(e) => report!("[FAIL] other-user likes: {e}"),
    }
    match api.user_top_tracks(3685019, &cid).await {
        Ok(v) => report!("[PASS] user top-tracks: {} items", v.len()),
        Err(e) => report!("[FAIL] user top-tracks: {e}"),
    }
    match api.user_playlists_posted(3685019, &cid, 1).await {
        Ok(v) => report!("[PASS] user playlists posted: {} items", v.len()),
        Err(e) => report!("[FAIL] user playlists posted: {e}"),
    }
    match api.user_liked_playlists(me_id, &cid).await {
        Ok(v) => report!("[PASS] liked playlists: {} items", v.len()),
        Err(e) => report!("[FAIL] liked playlists: {e}"),
    }
    match api.my_following_ids(&access, me_id).await {
        Ok(s) => report!("[PASS] my following ids: {} users", s.len()),
        Err(e) => report!("[FAIL] my following ids: {e}"),
    }
    match api.related(2162751417, &cid).await {
        Ok(l) => report!("[PASS] related: {} tracks", l.collection.len()),
        Err(e) => report!("[FAIL] related: {e}"),
    }
    match api.waveform(2162751417, &cid).await {
        Ok(s) => report!("[PASS] waveform: {} samples", s.len()),
        Err(e) => report!("[FAIL] waveform: {e}"),
    }
    match api.comments(2162751417, &cid, 5).await {
        Ok((list, next)) => report!(
            "[PASS] comments: {} items, more={}",
            list.len(),
            next.is_some()
        ),
        Err(e) => report!("[FAIL] comments: {e}"),
    }
    match api.station_for_track(2162751417, &cid).await {
        Ok((tracks, _)) => report!("[PASS] track radio: {} tracks", tracks.len()),
        Err(e) => report!("[FAIL] track radio: {e}"),
    }
    match api.station_for_artist(3685019, &cid).await {
        Ok((tracks, _)) => report!("[PASS] artist radio: {} tracks", tracks.len()),
        Err(e) => report!("[FAIL] artist radio: {e}"),
    }
    match api.user_reposts(3685019, &cid).await {
        Ok(v) => report!("[PASS] user reposts: {} tracks", v.len()),
        Err(e) => report!("[FAIL] user reposts: {e}"),
    }
    match api.my_liked_playlist_ids(&access, me_id).await {
        Ok(ids) => report!("[PASS] my liked playlist ids: {} entries", ids.len()),
        Err(e) => report!("[FAIL] my liked playlist ids: {e}"),
    }
    match api.user_liked_playlists(me_id, &cid).await {
        Ok(v) => report!("[PASS] liked playlists list: {} items", v.len()),
        Err(e) => report!("[FAIL] liked playlists list: {e}"),
    }
    match api
        .search_tracks_next("https://api-v2.soundcloud.com/search/tracks?q=test&limit=5&offset=0")
        .await
    {
        Ok(l) => report!("[PASS] search next: {} tracks", l.collection.len()),
        Err(e) => report!("[FAIL] search next: {e}"),
    }
    match api.tracks_by_ids(&[2162751417, 2111714670], &cid).await {
        Ok(v) => report!("[PASS] tracks_by_ids: {} tracks", v.len()),
        Err(e) => report!("[FAIL] tracks_by_ids: {e}"),
    }
    match api.playlist(1780168458, &cid).await {
        Ok(p) => report!(
            "[PASS] playlist detail: \"{}\" ({} tracks)",
            p.title,
            p.tracks.as_ref().map(|t| t.len()).unwrap_or(0)
        ),
        Err(e) => report!("[FAIL] playlist detail: {e}"),
    }
    // --bypass-check: find a working public proxy and resolve a track
    // through it (anonymously), as "Bypass unavailability" does.
    if std::env::args().any(|a| a == "--bypass-check") {
        let started = std::time::Instant::now();
        match crate::proxy_pool::resolve_via_proxies(2162751417, "hls").await {
            Ok((src, proxy)) => report!(
                "[PASS] bypass: resolved via {proxy} in {:.1}s: {}",
                started.elapsed().as_secs_f32(),
                src.describe()
            ),
            Err(e) => report!(
                "[FAIL] bypass: {e} ({:.1}s)",
                started.elapsed().as_secs_f32()
            ),
        }
    }
    if std::env::args().any(|a| a == "--full-check") {
        let mut go_plus: Vec<Track> = Vec::new();
        for q in [
            "The Weeknd Blinding Lights",
            "Dua Lipa Levitating",
            "Ed Sheeran Shape of You",
            "Porter Robinson Language",
            "Skrillex Bangarang",
            "Rick Astley Never Gonna Give You Up",
            "Imagine Dragons Believer",
            "Daft Punk Get Lucky",
            "Coldplay Viva La Vida",
            "Linkin Park Numb",
        ] {
            if let Ok(l) = api.search_tracks(q, &cid, 10).await {
                if let Some(t) = l
                    .collection
                    .into_iter()
                    .find(crate::alt_source::is_preview_only)
                {
                    go_plus.push(t);
                }
            }
        }
        report!("full-check: {} Go+ tracks", go_plus.len());
        let mut found = 0;
        for t in &go_plus {
            let started = std::time::Instant::now();
            match crate::alt_source::find_on_youtube_music(t).await {
                Ok(song) => {
                    found += 1;
                    report!(
                        "[PASS] youtube music for \"{}\": {} ({}s, video {}) in {:.1}s",
                        t.title,
                        song.label,
                        song.duration_ms / 1000,
                        song.video_id,
                        started.elapsed().as_secs_f32()
                    );
                }
                Err(e) => report!("[MISS] \"{}\": youtube music: {e}", t.title),
            }
        }
        report!("full-check: {found} of {} found", go_plus.len());
    }
    // quick reactions (GraphQL), the first two minutes of a popular track
    let secs: Vec<u64> = (0..120).collect();
    for per_second in [1, 5] {
        match api
            .track_reactions(Some(&access), 2162751417, &secs, per_second)
            .await
        {
            Ok(v) => {
                let mut per: std::collections::BTreeMap<u64, usize> = Default::default();
                for r in &v {
                    *per.entry(r.second).or_default() += 1;
                }
                report!(
                    "[PASS] reactions (up to {per_second}/s): {} in 0-120s, at most {} in one second",
                    v.len(),
                    per.values().max().copied().unwrap_or(0),
                )
            }
            Err(e) => report!("[FAIL] reactions (up to {per_second}/s): {e}"),
        }
    }
    match api.resolve_stream(2162751417, &cid, "hls").await {
        Ok(ref s) => report!("[PASS] stream resolve: {}", s.describe()),
        Err(e) => report!("[FAIL] stream resolve: {e}"),
    }

    // --- WRITES (safe toggles, restore state) ---
    // --like-check: the smallest write round trip. Likes a track that isn't
    // liked yet, confirms it shows in the likes, and unlikes it again.
    // --auth-check: dry run of the cookie -> android token swap. The new
    // token lives only in memory here; token.json is not touched.
    let (api, access) = if std::env::args().any(|a| a == "--auth-check") {
        let cookies = crate::cookie_auth::load_cookies().unwrap_or_default();
        match tokio::task::spawn_blocking(move || {
            crate::cookie_auth::android_token_from_cookies(&cookies)
        })
        .await?
        {
            Ok((tok, refresh, _)) => {
                report!(
                    "[PASS] android token from cookies (refresh token: {})",
                    refresh.is_some()
                );
                (
                    Api::new(auth.http().clone(), &settings).with_access(Some(tok.clone())),
                    tok,
                )
            }
            Err(e) => {
                report!("[FAIL] android token from cookies: {e}");
                (api, access)
            }
        }
    } else {
        (api, access)
    };
    if std::env::args().any(|a| a == "--like-check") {
        let tid = 2162751417;
        let liked = |v: &Vec<Track>| v.iter().any(|t| t.id == tid);
        let before = api.user_likes(me_id, &cid, 50).await.unwrap_or_default();
        if liked(&before) {
            report!("[SKIP] like check: track {tid} is already liked");
        } else {
            match api.like_track(&access, me_id, tid).await {
                Ok(()) => report!("[PASS] like"),
                Err(e) => report!("[FAIL] like: {e}"),
            }
            let after = api.user_likes(me_id, &cid, 50).await.unwrap_or_default();
            report!(
                "[{}] like visible in likes",
                if liked(&after) { "PASS" } else { "FAIL" }
            );
            match api.unlike_track(&access, me_id, tid).await {
                Ok(()) => report!("[PASS] unlike"),
                Err(e) => report!("[FAIL] unlike: {e}"),
            }
            let restored = api.user_likes(me_id, &cid, 50).await.unwrap_or_default();
            report!(
                "[{}] like removed again",
                if liked(&restored) { "FAIL" } else { "PASS" }
            );
        }
    }
    // Reposts, comments and follows are visible to other people (feeds,
    // notifications), so they only run when asked for with --writes.
    if !std::env::args().any(|a| a == "--writes") {
        report!("[SKIP] write tests (pass --writes to run them)");
        report!("=== selftest done ===");
        return report.finish();
    }
    // 1. repost toggle on a random recent track
    let test_track = api.track(2162751417, &cid).await?;
    report!(
        "--- write tests on track {} (\"{}\") ---",
        test_track.id,
        test_track.title
    );

    match api.repost_track(&access, me_id, test_track.id).await {
        Ok(()) => report!("[PASS] repost"),
        Err(e) => report!("[FAIL] repost: {e}"),
    }
    match api.unrepost_track(&access, me_id, test_track.id).await {
        Ok(()) => report!("[PASS] unrepost"),
        Err(e) => report!("[FAIL] unrepost: {e}"),
    }

    // 2. like toggle (test on a track NOT already liked)
    let was_liked = api
        .user_likes(me_id, &cid, 200)
        .await
        .map(|l| l.iter().any(|t| t.id == test_track.id))
        .unwrap_or(false);
    if !was_liked {
        match api.like_track(&access, me_id, test_track.id).await {
            Ok(()) => report!("[PASS] like"),
            Err(e) => report!("[FAIL] like: {e}"),
        }
        match api.unlike_track(&access, me_id, test_track.id).await {
            Ok(()) => report!("[PASS] unlike"),
            Err(e) => report!("[FAIL] unlike: {e}"),
        }
    } else {
        report!("[SKIP] like toggle (track already liked, testing unlike+relike)");
        match api.unlike_track(&access, me_id, test_track.id).await {
            Ok(()) => report!("[PASS] unlike"),
            Err(e) => report!("[FAIL] unlike: {e}"),
        }
        match api.like_track(&access, me_id, test_track.id).await {
            Ok(()) => report!("[PASS] relike"),
            Err(e) => report!("[FAIL] relike: {e}"),
        }
    }

    // 3. comment post + delete
    match api
        .post_comment(&access, test_track.id, "wavify selftest", 7777)
        .await
    {
        Ok(c) => {
            report!("[PASS] comment posted id={}", c.id);
            match api.delete_comment(&access, c.id).await {
                Ok(()) => report!("[PASS] comment deleted"),
                Err(e) => report!("[FAIL] comment delete: {e}"),
            }
        }
        Err(e) => report!("[FAIL] comment post: {e}"),
    }

    // 4. follow / unfollow (use a big artist account)
    let follow_target = 3685019;
    let already = api.is_following(&access, me_id, follow_target).await?;
    report!(
        "follow check (GET /users/{}/followings/ids) returned {}",
        me_id,
        already
    );
    if already {
        match api.unfollow_user(&access, follow_target).await {
            Ok(()) => report!("[PASS] unfollow"),
            Err(e) => report!("[FAIL] unfollow: {e}"),
        }
        match api.follow_user(&access, follow_target).await {
            Ok(()) => report!("[PASS] follow"),
            Err(e) => report!("[FAIL] follow: {e}"),
        }
    } else {
        match api.follow_user(&access, follow_target).await {
            Ok(()) => report!("[PASS] follow"),
            Err(e) => report!("[FAIL] follow: {e}"),
        }
        match api.unfollow_user(&access, follow_target).await {
            Ok(()) => report!("[PASS] unfollow"),
            Err(e) => report!("[FAIL] unfollow: {e}"),
        }
    }

    // 5. playlist like toggle
    if let Ok(list) = api.user_liked_playlists(me_id, &cid).await {
        report!("liked playlists right now: {}", list.len());
        // test on any playlist from top playlists
        if let Ok(v) = api.mixed_selections(&cid).await {
            // find first playlist id in payload
            let pid = find_first_playlist_id(&v);
            if let Some(pid) = pid {
                match api.like_playlist(&access, me_id, pid).await {
                    Ok(()) => report!("[PASS] playlist like (id {pid})"),
                    Err(e) => report!("[FAIL] playlist like: {e}"),
                }
                match api.unlike_playlist(&access, me_id, pid).await {
                    Ok(()) => report!("[PASS] playlist unlike"),
                    Err(e) => report!("[FAIL] playlist unlike: {e}"),
                }
            }
        }
    }

    // 6. artist radio station
    match api.station_for_artist(3685019, &cid).await {
        Ok((tracks, _)) => report!("[PASS] artist station: {} tracks", tracks.len()),
        Err(e) => report!("[FAIL] artist station: {e}"),
    }

    report!("=== selftest done ===");
    report.finish()
}

fn list_collection_track_id(list: &ApiList<Track>) -> i64 {
    list.collection
        .iter()
        .find(|track| track.id > 0)
        .map(|track| track.id)
        .unwrap_or(0)
}

fn find_first_playlist_id(v: &serde_json::Value) -> Option<i64> {
    // search for a playlist object anywhere
    let mut stack = vec![v];
    while let Some(node) = stack.pop() {
        if let Some(obj) = node.as_object() {
            if let Some(id) = obj.get("id").and_then(|i| i.as_i64()) {
                if obj.get("kind").and_then(|k| k.as_str()) == Some("playlist") && id != 0 {
                    return Some(id);
                }
            }
            for (_, val) in obj {
                if val.is_object() || val.is_array() {
                    stack.push(val);
                }
            }
        } else if let Some(arr) = node.as_array() {
            for item in arr {
                stack.push(item);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selftest_failure_after_successes_cannot_exit_successfully() {
        let mut report = SelfTestReport::default();
        report.record("[PASS] successful request".into());
        report.record("[FAIL] failed request".into());
        report.record("[SKIP] writes".into());
        assert!(report.finish().is_err());
        assert_eq!((report.passed, report.failed), (1, 1));
    }

    #[test]
    fn successful_selftest_reports_and_actual_search_ids_are_preserved() {
        let mut report = SelfTestReport::default();
        report.record("[PASS] successful request".into());
        report.record("[SKIP] writes".into());
        assert!(report.finish().is_ok());
        let list = ApiList {
            collection: vec![
                Track::default(),
                Track {
                    id: 42,
                    ..Default::default()
                },
            ],
            next_href: None,
        };
        assert_eq!(list_collection_track_id(&list), 42);
    }
}
