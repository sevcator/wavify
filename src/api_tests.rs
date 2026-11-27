use crate::api::{Api, Media, StreamSource, Track, Transcoding, TranscodingFormat};
use crate::config::{Settings, CLIENT_ID, MOBILE_APP_VERSION, USER_AGENT};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::thread;
use std::time::Duration;

#[tokio::test]
async fn reaction_writes_require_the_requested_target_confirmation() {
    for data in [
        json!({}),
        json!({"upsertInteraction":null}),
        json!({"upsertInteraction":{"targetUrn":"ts:99"}}),
    ] {
        let server = Server::new(vec![Reply::json(200, json!({"data":data}))]);
        assert!(server
            .api()
            .add_track_reaction("token", 7, 5, "1F525")
            .await
            .is_err());
        assert_eq!(server.seen().len(), 1);
    }
    let server = Server::new(vec![Reply::json(
        200,
        json!({"data":{"upsertInteraction":{"targetUrn":"ts:5"}}}),
    )]);
    server
        .api()
        .add_track_reaction("token", 7, 5, "1F525")
        .await
        .unwrap();
}

#[tokio::test]
async fn reaction_reads_require_a_collection_instead_of_silently_returning_empty() {
    let server = Server::new(vec![Reply::json(200, json!({"data":{}}))]);
    assert!(server
        .api()
        .track_reactions(Some("token"), 7, &[5], 1)
        .await
        .is_err());
}

async fn account_write(api: &Api, operation: &str, access: &str, id: i64) -> anyhow::Result<()> {
    match operation {
        "like" => api.like_track(access, 7, id).await,
        "unlike" => api.unlike_track(access, 7, id).await,
        "follow" => api.follow_user(access, id).await,
        "unfollow" => api.unfollow_user(access, id).await,
        "repost" => api.repost_track(access, 7, id).await,
        "unrepost" => api.unrepost_track(access, 7, id).await,
        "playlist like" => api.like_playlist(access, 7, id).await,
        "playlist unlike" => api.unlike_playlist(access, 7, id).await,
        "playlist add" => api.add_track_to_playlist(access, 7, id).await,
        "playlist remove" => api.remove_track_from_playlist(access, 7, id).await,
        "playlist delete" => api.delete_playlist(access, id).await,
        "comment" => api.post_comment(access, id, "test", 5).await.map(|_| ()),
        "comment delete" => api.delete_comment(access, id).await,
        _ => unreachable!(),
    }
}

const ACCOUNT_WRITES: [&str; 13] = [
    "like",
    "unlike",
    "follow",
    "unfollow",
    "repost",
    "unrepost",
    "playlist like",
    "playlist unlike",
    "playlist add",
    "playlist remove",
    "playlist delete",
    "comment",
    "comment delete",
];

#[tokio::test]
async fn every_account_write_accepts_confirmed_success_and_uses_current_credentials() {
    for operation in ACCOUNT_WRITES {
        let reply = if operation == "comment" {
            Reply::json(
                201,
                json!({"urn":"soundcloud:comments:99","body":"test","track_time":5}),
            )
        } else {
            Reply::text(204, "")
        };
        let server = Server::new(vec![reply]);
        account_write(&server.api(), operation, "current-token", 42)
            .await
            .unwrap();
        let seen = server.seen();
        assert_eq!(seen.len(), 1, "{operation}");
        assert!(
            seen[0]
                .headers
                .to_ascii_lowercase()
                .contains("authorization: oauth current-token"),
            "{operation}"
        );
    }
}

#[tokio::test]
async fn every_account_write_reports_refusal_from_both_mobile_and_web_routes() {
    for operation in ACCOUNT_WRITES {
        let server = Server::new(
            (0..6)
                .map(|_| Reply::text(403, "permission denied"))
                .collect(),
        );
        assert!(
            account_write(&server.api(), operation, "token", 42)
                .await
                .is_err(),
            "{operation}"
        );
        let writes = server
            .seen()
            .into_iter()
            .filter(|request| request.method != "GET")
            .collect::<Vec<_>>();
        assert!(!writes.is_empty() && writes.len() <= 2, "{operation}");
    }
}

#[tokio::test]
async fn account_writes_reject_empty_credentials_and_invalid_ids_before_network_access() {
    let server = Server::new(vec![]);
    let api = server.api();
    for operation in ACCOUNT_WRITES {
        assert!(
            account_write(&api, operation, "", 42).await.is_err(),
            "{operation}"
        );
        assert!(
            account_write(&api, operation, "token", 0).await.is_err(),
            "{operation}"
        );
    }
    assert!(api
        .create_playlist("", "Test", "private", None)
        .await
        .is_err());
    assert!(api.add_track_reaction("", 7, 5, "1F525").await.is_err());
    assert!(api
        .add_track_reaction("token", 0, 5, "1F525")
        .await
        .is_err());
    assert!(api.add_track_reaction("token", 7, 5, "").await.is_err());
    assert!(server.seen().is_empty());
}

#[tokio::test]
async fn every_account_write_reports_rate_limits_and_server_failures_without_resending() {
    for operation in ACCOUNT_WRITES {
        for status in [429, 500, 502] {
            let server = Server::new(vec![Reply::text(status, "refused")]);
            assert!(
                account_write(&server.api(), operation, "token", 42)
                    .await
                    .is_err(),
                "{operation}: {status}"
            );
            assert_eq!(server.seen().len(), 1, "{operation}: {status}");
        }
    }
}

#[tokio::test]
async fn follower_pages_preserve_relative_cursors_and_continue_past_fifty() {
    let server = Server::new(vec![
        Reply::json(
            200,
            json!({"collection": (1..=50).map(|id| json!({"id":id,"username":format!("User {id}")})).collect::<Vec<_>>(), "next_href":"?cursor=second%2Fpage&limit=50"}),
        ),
        Reply::json(
            200,
            json!({"collection":[{"id":51,"username":"User 51"}],"next_href":null}),
        ),
    ]);
    let api = server.api();
    let first = api
        .user_followers_page(7, "configured-cid", 50)
        .await
        .unwrap();
    assert_eq!(first.collection.len(), 50);
    let second = api
        .users_next(first.next_href.as_deref().unwrap(), "other-cid")
        .await
        .unwrap();
    assert_eq!(second.collection[0].id, 51);
    assert!(second.next_href.is_none());
    let seen = server.seen();
    assert_eq!(seen.len(), 2);
    let url = reqwest::Url::parse(&format!("{}{}", server.url, seen[1].target)).unwrap();
    assert_eq!(url.path(), "/web/users/7/followers");
    let pairs = url
        .query_pairs()
        .collect::<std::collections::HashMap<_, _>>();
    assert_eq!(pairs.get("client_id").unwrap(), "configured-cid");
    assert_eq!(pairs.get("cursor").unwrap(), "second/page");
}

#[tokio::test]
async fn following_pages_and_legacy_readers_keep_the_correct_routes() {
    let server = Server::new(vec![
        Reply::json(
            200,
            json!({"collection":[{"id":1}],"next_href":"/web/users/7/followings?cursor=next"}),
        ),
        Reply::json(200, json!({"collection":[{"id":2}],"next_href":""})),
        Reply::json(200, json!({"collection":[{"id":3}]})),
    ]);
    let api = server.api();
    let first = api.user_followings_page(7, "cid", 50).await.unwrap();
    let next = api
        .users_next(first.next_href.as_deref().unwrap(), "cid")
        .await
        .unwrap();
    assert_eq!(next.collection[0].id, 2);
    assert!(next.next_href.is_none());
    assert_eq!(api.user_followings(7, "cid", 10).await.unwrap()[0].id, 3);
    assert!(server
        .seen()
        .iter()
        .all(|request| request.method == "GET"
            && request.target.starts_with("/web/users/7/followings?")));
}

#[tokio::test]
async fn user_pages_reject_external_cursors_and_invalid_inputs_without_requesting_them() {
    let server = Server::new(vec![Reply::json(
        200,
        json!({"collection":[],"next_href":"https://untrusted.example/users?cursor=1"}),
    )]);
    let api = server.api();
    assert!(api.user_followers_page(0, "cid", 50).await.is_err());
    assert!(api.user_followers_page(7, "cid", 0).await.is_err());
    assert!(api.user_followings_page(-1, "cid", 50).await.is_err());
    assert!(api.user_followings_page(7, "cid", 201).await.is_err());
    assert!(api
        .users_next("https://untrusted.example/private", "cid")
        .await
        .is_err());
    assert!(api.users_next("", "cid").await.is_err());
    assert!(server.seen().is_empty());
    assert!(api.user_followers_page(7, "cid", 50).await.is_err());
    assert_eq!(server.seen().len(), 1);
}

#[tokio::test]
async fn malformed_and_refused_user_pages_are_errors_instead_of_empty_successes() {
    let server = Server::new(vec![
        Reply::json(200, json!({"next_href":null})),
        Reply::text(429, "rate limited"),
    ]);
    let api = server.api();
    assert!(api.user_followers_page(7, "cid", 50).await.is_err());
    assert!(api
        .users_next(
            &format!("{}/web/users/7/followers?cursor=next", server.url),
            "cid"
        )
        .await
        .is_err());
    assert_eq!(server.seen().len(), 2);
}

#[derive(Clone, Debug)]
struct Request {
    method: String,
    target: String,
    headers: String,
    body: Value,
}

struct Reply {
    status: u16,
    body: String,
    headers: String,
}
impl Reply {
    fn json(status: u16, body: Value) -> Self {
        Self {
            status,
            body: body.to_string(),
            headers: String::new(),
        }
    }
    fn text(status: u16, body: &str) -> Self {
        Self {
            status,
            body: body.into(),
            headers: String::new(),
        }
    }
    fn retry(mut self, seconds: u64) -> Self {
        self.headers = format!("Retry-After: {seconds}\r\n");
        self
    }
}

struct Server {
    url: String,
    requests: Arc<Mutex<Vec<Request>>>,
    stop: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<()>>,
}
impl Server {
    fn new(replies: Vec<Reply>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        listener.set_nonblocking(true).unwrap();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let seen = requests.clone();
        let ending = stop.clone();
        let base = url.clone();
        let thread = thread::spawn(move || {
            let mut replies: VecDeque<_> = replies.into();
            while !ending.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        // Windows accepted sockets inherit nonblocking mode.
                        stream.set_nonblocking(false).unwrap();
                        stream
                            .set_read_timeout(Some(Duration::from_secs(3)))
                            .unwrap();
                        if let Some(request) = read_request(&mut stream) {
                            seen.lock().unwrap().push(request);
                            let reply = replies
                                .pop_front()
                                .unwrap_or_else(|| Reply::text(500, "unexpected request"));
                            let body = reply.body.replace("{{base}}", &base);
                            let response = format!("HTTP/1.1 {} Test\r\nContent-Length: {}\r\nContent-Type: application/json\r\n{}Connection: close\r\n\r\n{}", reply.status, body.len(), reply.headers, body);
                            stream.write_all(response.as_bytes()).unwrap();
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(2))
                    }
                    Err(e) => panic!("mock accept: {e}"),
                }
            }
        });
        Self {
            url,
            requests,
            stop,
            thread: Some(thread),
        }
    }
    fn api(&self) -> Api {
        let http = reqwest::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(3))
            .build()
            .unwrap();
        let mut api = Api::new(http, &Settings::default()).anonymous();
        api.base_mobile = format!("{}/mobile", self.url);
        api.base_v2 = format!("{}/web", self.url);
        api.base_graph = format!("{}/graphql", self.url);
        api
    }
    fn seen(&self) -> Vec<Request> {
        self.requests.lock().unwrap().clone()
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.thread.take().unwrap().join().unwrap();
    }
}

fn read_request(stream: &mut TcpStream) -> Option<Request> {
    let mut bytes = Vec::new();
    let mut buf = [0; 4096];
    let end = loop {
        let n = stream.read(&mut buf).ok()?;
        if n == 0 {
            return None;
        }
        bytes.extend_from_slice(&buf[..n]);
        if let Some(pos) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos + 4;
        }
    };
    let headers = String::from_utf8(bytes[..end].to_vec()).unwrap();
    let length = headers
        .lines()
        .find_map(|line| {
            line.to_ascii_lowercase()
                .strip_prefix("content-length:")
                .map(|n| n.trim().parse::<usize>().unwrap())
        })
        .unwrap_or(0);
    while bytes.len() < end + length {
        let n = stream.read(&mut buf).ok()?;
        if n == 0 {
            return None;
        }
        bytes.extend_from_slice(&buf[..n]);
    }
    let first: Vec<_> = headers.lines().next().unwrap().split_whitespace().collect();
    let body = serde_json::from_slice(&bytes[end..end + length]).unwrap_or(Value::Null);
    Some(Request {
        method: first[0].into(),
        target: first[1].into(),
        headers,
        body,
    })
}

#[tokio::test]
async fn android_likes_use_batched_urns_and_numeric_version() {
    let server = Server::new((0..4).map(|_| Reply::text(204, "")).collect());
    let api = server.api();
    api.like_track("token", 7, 42).await.unwrap();
    api.unlike_track("token", 7, 42).await.unwrap();
    api.like_playlist("token", 7, 9).await.unwrap();
    api.unlike_playlist("token", 7, 9).await.unwrap();
    let seen = server.seen();
    assert_eq!(seen.len(), 4);
    for (request, path, urn) in [
        (&seen[0], "tracks/create", "soundcloud:tracks:42"),
        (&seen[1], "tracks/delete", "soundcloud:tracks:42"),
        (&seen[2], "playlists/create", "soundcloud:playlists:9"),
        (&seen[3], "playlists/delete", "soundcloud:playlists:9"),
    ] {
        assert_eq!(request.method, "POST");
        assert_eq!(request.target, format!("/mobile/likes/{path}"));
        assert_eq!(request.body, json!({"likes":[{"target_urn":urn}]}));
        assert!(request
            .headers
            .to_ascii_lowercase()
            .contains(&format!("app-version: {MOBILE_APP_VERSION}")));
        assert!(request.headers.contains(USER_AGENT));
        assert!(request
            .headers
            .to_ascii_lowercase()
            .contains("authorization: oauth token"));
    }
}

#[tokio::test]
async fn android_social_writes_use_the_official_methods() {
    let server = Server::new((0..4).map(|_| Reply::text(204, "")).collect());
    let api = server.api();
    api.follow_user("token", 10).await.unwrap();
    api.unfollow_user("token", 10).await.unwrap();
    api.repost_track("token", 7, 42).await.unwrap();
    api.unrepost_track("token", 7, 42).await.unwrap();
    let seen = server.seen();
    assert_eq!(
        seen.iter()
            .map(|r| (r.method.as_str(), r.target.as_str()))
            .collect::<Vec<_>>(),
        vec![
            ("POST", "/mobile/follows/users/soundcloud:users:10"),
            ("DELETE", "/mobile/follows/users/soundcloud:users:10"),
            ("POST", "/mobile/reposts/tracks/soundcloud:tracks:42"),
            ("DELETE", "/mobile/reposts/tracks/soundcloud:tracks:42")
        ]
    );
}

#[tokio::test]
async fn playlist_creation_matches_apk_body_and_urn_response() {
    let server = Server::new(vec![
        Reply::json(
            201,
            json!({"urn":"soundcloud:playlists:9","title":"Private","user":{"urn":"soundcloud:users:7","username":"Owner"}}),
        ),
        Reply::json(201, json!({"id":10,"title":"Public"})),
    ]);
    let api = server.api();
    let playlist = api
        .create_playlist("token", "Private", "private", Some(42))
        .await
        .unwrap();
    assert_eq!(playlist.id, 9);
    assert_eq!(playlist.user.unwrap().id, 7);
    api.create_playlist("token", "Public", "public", None)
        .await
        .unwrap();
    let seen = server.seen();
    assert_eq!(
        seen[0].body,
        json!({"playlist":{"title":"Private","public":false},"track_urns":["soundcloud:tracks:42"]})
    );
    assert_eq!(
        seen[1].body,
        json!({"playlist":{"title":"Public","public":true},"track_urns":[]})
    );
}

#[tokio::test]
async fn web_fallback_uses_configured_base_and_client_even_with_bridge() {
    let server = Server::new(vec![
        Reply::text(401, "unsupported token"),
        Reply::text(204, ""),
    ]);
    let api = server
        .api()
        .with_client_id("custom-client")
        .with_bridge(Some(crate::sc_web::ScBridge::new()));
    api.like_track("token", 7, 42).await.unwrap();
    let seen = server.seen();
    assert_eq!(seen.len(), 2);
    assert_eq!(seen[0].target, "/mobile/likes/tracks/create");
    assert_eq!(seen[1].method, "PUT");
    assert!(seen[1].target.starts_with("/web/users/7/track_likes/42?"));
    assert!(seen[1].target.contains("client_id=custom-client"));
}

#[tokio::test]
async fn rate_limits_do_not_trigger_duplicate_writes() {
    for bridge in [false, true] {
        let server = Server::new(vec![
            Reply::text(401, "unsupported token"),
            Reply::text(429, "rate limit").retry(60),
        ]);
        let mut api = server.api();
        if bridge {
            api = api.with_bridge(Some(crate::sc_web::ScBridge::new()));
        }
        let error = api
            .like_track("token", 7, 42)
            .await
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("429") && error.contains("retry after 60"),
            "{error}"
        );
        assert_eq!(server.seen().len(), 2);
    }
    let server = Server::new(vec![Reply::text(429, "rate limit").retry(30)]);
    let error = server
        .api()
        .create_playlist("token", "Test", "private", None)
        .await
        .unwrap_err()
        .to_string();
    assert!(error.contains("retry after 30"));
    assert_eq!(server.seen().len(), 1);
}

#[tokio::test]
async fn uncertain_playlist_creates_are_not_repeated() {
    for reply in [
        Reply::text(500, "server failure"),
        Reply::text(201, "invalid JSON"),
    ] {
        let server = Server::new(vec![reply]);
        assert!(server
            .api()
            .create_playlist("token", "Test", "private", None)
            .await
            .is_err());
        assert_eq!(server.seen().len(), 1);
    }
}

#[tokio::test]
async fn web_playlist_creation_uses_a_separate_payload() {
    let server = Server::new(vec![
        Reply::text(405, "unsupported route"),
        Reply::json(201, json!({"id":9,"title":"Test"})),
    ]);
    server
        .api()
        .create_playlist("token", "Test", "private", Some(42))
        .await
        .unwrap();
    assert_eq!(
        server.seen()[1].body,
        json!({"playlist":{"title":"Test","sharing":"private","tracks":[{"id":42}]}})
    );
}

#[tokio::test]
async fn atomic_playlist_edits_do_not_replace_track_lists() {
    let server = Server::new(vec![
        Reply::text(204, ""),
        Reply::text(204, ""),
        Reply::text(204, ""),
    ]);
    let api = server.api();
    api.add_track_to_playlist("token", 9, 42).await.unwrap();
    api.remove_track_from_playlist("token", 9, 42)
        .await
        .unwrap();
    api.delete_playlist("token", 9).await.unwrap();
    let seen = server.seen();
    assert_eq!(seen.len(), 3);
    assert_eq!(
        seen[0].target,
        "/mobile/playlists/soundcloud:playlists:9/tracks"
    );
    assert_eq!(seen[0].body, json!({"urn":"soundcloud:tracks:42"}));
    assert_eq!(
        seen[1].target,
        "/mobile/playlists/soundcloud:playlists:9/tracks/soundcloud:tracks:42"
    );
    assert_eq!(seen[2].target, "/mobile/playlists/soundcloud:playlists:9");
}

#[tokio::test]
async fn incomplete_playlist_responses_never_reach_the_write_bridge() {
    for playlist in [
        json!({"id":9,"track_count":2,"tracks":[{"id":1}]}),
        json!({"id":9,"tracks":[{"id":1}]}),
    ] {
        let server = Server::new(vec![
            Reply::text(405, "unsupported route"),
            Reply::json(200, playlist),
        ]);
        let api = server
            .api()
            .with_bridge(Some(crate::sc_web::ScBridge::new()));
        assert!(api.add_track_to_playlist("token", 9, 42).await.is_err());
        assert_eq!(server.seen().len(), 2);
        assert_eq!(server.seen()[1].method, "GET");
    }
}

#[tokio::test]
async fn web_playlist_edit_preserves_unhydrated_private_track_ids() {
    let server = Server::new(vec![
        Reply::text(405, "unsupported route"),
        Reply::json(
            200,
            json!({"id":9,"track_count":2,"tracks":[{"id":1},{"id":2}]}),
        ),
        Reply::text(204, ""),
    ]);
    server
        .api()
        .add_track_to_playlist("token", 9, 42)
        .await
        .unwrap();
    let seen = server.seen();
    assert_eq!(seen.len(), 3);
    assert_eq!(seen[2].method, "PUT");
    assert!(seen[1]
        .headers
        .to_lowercase()
        .contains("authorization: oauth token"));
    assert_eq!(
        seen[2].body,
        json!({"playlist":{"tracks":[{"id":1},{"id":2},{"id":42}]}})
    );
}

#[tokio::test]
async fn rejected_history_writes_are_not_reported_as_saved() {
    let server = Server::new(vec![
        Reply::text(405, "unsupported route"),
        Reply::text(403, "forbidden"),
    ]);
    assert!(server
        .api()
        .record_listening_history("token", 42, 1000)
        .await
        .is_err());
    let server = Server::new(vec![
        Reply::text(405, "unsupported route"),
        Reply::text(403, "forbidden"),
    ]);
    let error = server
        .api()
        .sync_history_batch(
            "token",
            &[Track {
                id: 42,
                ..Default::default()
            }],
        )
        .await
        .unwrap_err();
    assert!(format!("{error:#}").contains("saving 0 of 1"));
}

#[tokio::test]
async fn history_preserves_full_tracks_urn_stubs_and_order() {
    let server = Server::new(vec![
        Reply::json(
            200,
            json!({"collection":[
                {"track":{"id":2,"title":"Second"}}, {"urn":"soundcloud:tracks:3","played_at":20},
                {"track":{"id":1}}, {"urn":"soundcloud:tracks:2"}, {"urn":"soundcloud:users:99"}
            ]}),
        ),
        Reply::json(
            200,
            json!([{"id":1,"title":"First"},{"id":3,"title":"Third"}]),
        ),
    ]);
    let tracks = server
        .api()
        .fetch_listening_history("token", "cid", 10)
        .await
        .unwrap();
    assert_eq!(
        tracks.iter().map(|t| t.id).collect::<Vec<_>>(),
        vec![2, 3, 1]
    );
    assert_eq!(server.seen().len(), 2);
}

#[tokio::test]
async fn failed_history_and_hydration_are_not_empty_successes() {
    let server = Server::new(vec![
        Reply::text(401, "invalid token"),
        Reply::text(403, "forbidden"),
    ]);
    assert!(server
        .api()
        .fetch_listening_history("token", "cid", 10)
        .await
        .is_err());
    let server = Server::new(vec![Reply::text(500, "server failure")]);
    assert!(server.api().tracks_by_ids(&[42], "cid").await.is_err());
}

#[tokio::test]
async fn graphql_rejects_invalid_json_missing_data_and_errors() {
    for body in [
        "not JSON",
        r#"{"data":null}"#,
        r#"{"errors":[{"message":"Denied"}]}"#,
    ] {
        let server = Server::new(vec![Reply::text(200, body)]);
        let error = server
            .api()
            .add_track_reaction("token", 42, 5, "1F525")
            .await
            .unwrap_err();
        assert_eq!(server.seen().len(), 1, "{error:#}");
    }
}

#[tokio::test]
async fn client_id_rotation_skips_the_id_that_already_failed() {
    let server = Server::new(vec![
        Reply::text(401, "invalid client_id"),
        Reply::json(200, json!({"id":42,"title":"Track"})),
    ]);
    server.api().track(42, CLIENT_ID).await.unwrap();
    let seen = server.seen();
    assert_eq!(seen.len(), 2);
    assert!(seen[0].target.contains(&format!("client_id={CLIENT_ID}")));
    assert!(!seen[1].target.contains(&format!("client_id={CLIENT_ID}")));
}

#[tokio::test]
async fn get_rate_limit_is_returned_without_rotating_client_ids() {
    let server = Server::new(vec![Reply::text(429, "rate limit").retry(10)]);
    let error = server
        .api()
        .track(42, CLIENT_ID)
        .await
        .unwrap_err()
        .to_string();
    assert!(error.contains("retry after 10"));
    assert_eq!(server.seen().len(), 1);
}

#[tokio::test]
async fn external_cursor_is_rejected_before_sending_a_request() {
    let origin = Server::new(vec![]);
    let external = Server::new(vec![Reply::json(200, json!({"collection":[]}))]);
    origin
        .api()
        .with_access(Some("private-token".into()))
        .search_tracks_next(&format!("{}/page?client_id=cid", external.url))
        .await
        .unwrap_err();
    assert!(external.seen().is_empty());
    assert!(origin.seen().is_empty());
}

#[tokio::test]
async fn profile_pages_normalize_relative_cursors_and_restore_client_ids() {
    let server = Server::new(vec![
        Reply::json(
            200,
            json!({"collection":[{"track":{"id":42,"title":"One"}}],"next_href":"?page=2"}),
        ),
        Reply::json(
            200,
            json!({"collection":[{"track":{"id":43,"title":"Two"}}],"next_href":""}),
        ),
        Reply::json(200, json!({"collection":[],"next_href":"?page=2"})),
        Reply::json(200, json!({"collection":[],"next_href":null})),
    ]);
    let api = server.api();
    let first = api.user_liked_tracks_page(7, "custom", 20).await.unwrap();
    let next = first.next_href.unwrap();
    assert!(
        next.starts_with(&format!("{}/web/users/7/likes?", server.url)),
        "{next}"
    );
    assert!(next.contains("client_id=custom"), "{next}");
    let second = api.user_liked_tracks_next(&next, "custom").await.unwrap();
    assert_eq!(second.collection[0].id, 43);
    assert!(second.next_href.is_none());
    let first = api.user_reposts_page(7, "custom", 20).await.unwrap();
    let next = first.next_href.unwrap();
    assert!(next.contains("/web/stream/users/7/reposts?"), "{next}");
    api.user_reposts_next(&next, "custom").await.unwrap();
    assert_eq!(server.seen().len(), 4);
}

#[tokio::test]
async fn search_and_comment_cursors_keep_credentials_and_do_not_duplicate_locale() {
    let server = Server::new(vec![
        Reply::json(200, json!({"collection":[],"next_href":"?page=2"})),
        Reply::json(200, json!({"collection":[]})),
        Reply::json(200, json!({"collection":[]})),
    ]);
    let api = server.api().with_client_id("custom");
    let first = api.search_tracks("test", "custom", 20).await.unwrap();
    api.search_tracks_next(first.next_href.as_deref().unwrap())
        .await
        .unwrap();
    api.comments_next(&format!(
        "{}/web/tracks/42/comments?page=2&app_locale=en",
        server.url
    ))
    .await
    .unwrap();
    let requests = server.seen();
    for request in &requests[1..] {
        assert!(
            request.target.contains("client_id=custom"),
            "{}",
            request.target
        );
        assert_eq!(request.target.matches("app_locale=").count(), 1);
    }
}

#[tokio::test]
async fn complete_reposts_follow_relative_cursors_and_reject_cycles_or_malformed_pages() {
    let server = Server::new(vec![
        Reply::json(
            200,
            json!({"collection":[{"track":{"id":42,"title":"One"}}],"next_href":"?page=2"}),
        ),
        Reply::json(
            200,
            json!({"collection":[{"playlist":{"id":9,"title":"Mix"}}]}),
        ),
    ]);
    let (tracks, playlists) = server.api().user_repost_items(7, "cid").await.unwrap();
    assert_eq!(tracks[0].id, 42);
    assert_eq!(playlists[0].id, 9);
    let server = Server::new(vec![
        Reply::json(200, json!({"collection":[],"next_href":"?page=2"})),
        Reply::json(200, json!({"collection":[],"next_href":"?page=2"})),
    ]);
    let error = server
        .api()
        .user_repost_items(7, "cid")
        .await
        .unwrap_err()
        .to_string();
    assert!(error.contains("repeated"), "{error}");
    assert_eq!(server.seen().len(), 2);
    let server = Server::new(vec![Reply::json(
        200,
        json!({"message":"not a collection"}),
    )]);
    assert!(server.api().user_repost_items(7, "cid").await.is_err());
}

fn hls_test_track(server: &Server, progressive: bool) -> Track {
    let mut transcodings = vec![Transcoding {
        url: Some(format!("{}/web/media/hls", server.url)),
        preset: Some("aac_hq".into()),
        format: Some(TranscodingFormat {
            protocol: Some("hls".into()),
            ..Default::default()
        }),
        ..Default::default()
    }];
    if progressive {
        transcodings.push(Transcoding {
            url: Some(format!("{}/web/media/progressive", server.url)),
            preset: Some("mp3".into()),
            format: Some(TranscodingFormat {
                protocol: Some("progressive".into()),
                ..Default::default()
            }),
            ..Default::default()
        });
    }
    Track {
        id: 42,
        media: Some(Media { transcodings }),
        ..Default::default()
    }
}

#[tokio::test]
async fn hls_protocol_resolves_playlists_without_a_filename_extension() {
    let server = Server::new(vec![
        Reply::json(200, json!({"url":"{{base}}/hls/manifest?signature=abc"})),
        Reply::text(200, "#EXTM3U\n#EXTINF:5,\nsegment.mp3\n"),
    ]);
    let source = server
        .api()
        .resolve_stream_track(&hls_test_track(&server, false), "cid", "highest")
        .await
        .unwrap();
    match source {
        StreamSource::Chunks { chunks, .. } => {
            assert_eq!(chunks, vec![format!("{}/hls/segment.mp3", server.url)])
        }
        _ => panic!("HLS manifest must not be sent to the audio decoder"),
    }
}

#[tokio::test]
async fn failed_hls_uses_only_progressive_transcodings_for_its_fallback() {
    let server = Server::new(vec![
        Reply::json(200, json!({"url":"{{base}}/hls/audio.m3u8"})),
        Reply::text(503, "unavailable"),
        Reply::json(200, json!({"url":"{{base}}/audio.mp3"})),
    ]);
    let source = server
        .api()
        .resolve_stream_track(&hls_test_track(&server, true), "cid", "highest")
        .await
        .unwrap();
    assert!(
        matches!(source, StreamSource::Single(url) if url == format!("{}/audio.mp3", server.url))
    );
    assert!(server.seen()[2]
        .target
        .starts_with("/web/media/progressive?"));
}

#[tokio::test]
async fn direct_mobile_hls_receives_auth_but_cdn_playlists_do_not() {
    let server = Server::new(vec![Reply::text(200, "#EXTM3U\n#EXTINF:5,\nsegment.mp3\n")]);
    let api = server.api().with_access(Some("current".into()));
    let source = api
        .resolve_stream_track(
            &Track {
                id: 42,
                ..Default::default()
            },
            "cid",
            "highest",
        )
        .await
        .unwrap();
    assert!(matches!(source, StreamSource::Chunks { .. }));
    assert!(server.seen()[0]
        .headers
        .to_ascii_lowercase()
        .contains("authorization: oauth current"));
    let cdn = Server::new(vec![Reply::text(200, "#EXTM3U\n#EXTINF:5,\nsegment.mp3\n")]);
    let server = Server::new(vec![Reply::json(
        200,
        json!({"url":format!("{}/audio.m3u8", cdn.url)}),
    )]);
    let api = server.api().with_access(Some("current".into()));
    api.resolve_stream_track(&hls_test_track(&server, false), "cid", "highest")
        .await
        .unwrap();
    let headers = cdn.seen()[0].headers.to_ascii_lowercase();
    assert!(!headers.contains("authorization:") && !headers.contains("cookie:"));
}

#[tokio::test]
async fn mobile_comments_use_track_urns_and_decode_commenter() {
    let server = Server::new(vec![Reply::json(
        201,
        json!({"urn":"soundcloud:comments:12","body":"Hello","track_time":15000,"commenter":{"urn":"soundcloud:users:7","username":"Author"}}),
    )]);
    let comment = server
        .api()
        .post_comment("token", 42, "Hello", 15000)
        .await
        .unwrap();
    assert_eq!(comment.id, 12);
    assert_eq!(comment.timestamp, Some(15000));
    assert_eq!(comment.author(), "Author");
    let seen = server.seen();
    assert_eq!(
        seen[0].target,
        "/mobile/tracks/soundcloud:tracks:42/comments"
    );
    assert_eq!(seen[0].body, json!({"body":"Hello","track_time":15000}));
}

#[tokio::test]
async fn mobile_me_accepts_urn_only_identity() {
    let server = Server::new(vec![Reply::json(
        200,
        json!({"user":{"urn":"soundcloud:users:7","username":"Owner"}}),
    )]);
    assert_eq!(server.api().me("token").await.unwrap().id, 7);
    assert_eq!(server.seen().len(), 1);
}

#[tokio::test]
async fn malformed_collections_are_not_empty_libraries() {
    let server = Server::new(vec![Reply::json(
        200,
        json!({"message":"not a collection"}),
    )]);
    assert!(server.api().user_likes(7, "cid", 20).await.is_err());
    assert_eq!(server.seen().len(), 1);
}

#[tokio::test]
async fn complete_likes_follow_relative_cursors_deduplicate_and_stop_at_empty_href() {
    let server = Server::new(vec![
        Reply::json(
            200,
            json!({"collection":[{"track":{"id":42,"title":"One"}}],"next_href":"?page=2"}),
        ),
        Reply::json(
            200,
            json!({"collection":[{"id":42,"title":"One"},{"id":43,"title":"Two"}],"next_href":""}),
        ),
    ]);
    let tracks = server.api().all_user_likes(7, "cid", 20).await.unwrap();
    assert_eq!(
        tracks.iter().map(|track| track.id).collect::<Vec<_>>(),
        vec![42, 43]
    );
    assert_eq!(server.seen().len(), 2);
}

#[test]
fn cookies_keep_the_current_oauth_token_and_challenge_cookie() {
    let raw = "datadome=challenge; oauth_token=expired; foo=1; oauth_token=older";
    assert_eq!(
        crate::cookie_auth::cookies_with_access(raw, Some("current")),
        "oauth_token=current; datadome=challenge; foo=1"
    );
    assert_eq!(crate::cookie_auth::cookies_with_access(raw, None), raw);
    assert_eq!(
        crate::cookie_auth::cookies_with_access("not_oauth_token=value", Some("current")),
        "oauth_token=current; not_oauth_token=value"
    );
}

#[tokio::test]
async fn liked_tracks_accept_bare_and_wrapped_mobile_entities() {
    let server = Server::new(vec![Reply::json(
        200,
        json!({"collection":[
            {"urn":"soundcloud:tracks:42","title":"Bare","duration":1000,"user":{"urn":"soundcloud:users:7"}},
            {"track":{"id":43,"title":"Wrapped"}},
            {"playlist":{"id":9,"title":"Not a track"}}
        ]}),
    )]);
    let tracks = server.api().user_likes(7, "cid", 20).await.unwrap();
    assert_eq!(
        tracks.iter().map(|track| track.id).collect::<Vec<_>>(),
        vec![42, 43]
    );
    assert_eq!(tracks[0].duration, Some(1000));
    assert_eq!(tracks[0].user.as_ref().unwrap().id, 7);
    assert_eq!(server.seen().len(), 1);
}

#[tokio::test]
async fn likes_rate_limits_are_not_retried_as_another_route() {
    let server = Server::new(vec![Reply::text(429, "too many requests").retry(30)]);
    let error = server
        .api()
        .user_likes(7, "cid", 20)
        .await
        .unwrap_err()
        .to_string();
    assert!(error.contains("retry after 30"), "{error}");
    assert_eq!(server.seen().len(), 1);
}

#[tokio::test]
async fn following_ids_read_all_pages_and_use_the_explicit_access_token() {
    let server = Server::new(vec![
        Reply::json(
            200,
            json!({"collection":[1,"2","soundcloud:users:3"],"next_href":"?page=2"}),
        ),
        Reply::json(
            200,
            json!({"collection":[2,{"urn":"soundcloud:users:4"}],"next_href":""}),
        ),
    ]);
    let api = server.api().with_access(Some("stale".into()));
    let ids = api.my_following_ids("fresh", 7).await.unwrap();
    assert_eq!(ids, [1, 2, 3, 4].into_iter().collect());
    let seen = server.seen();
    assert_eq!(seen.len(), 2);
    assert!(seen.iter().all(|request| request
        .headers
        .to_lowercase()
        .contains("authorization: oauth fresh")));
    assert!(seen[1].target.contains("client_id="));
    assert!(seen[0].target.contains("limit=200&"));
}

#[tokio::test]
async fn repost_ids_use_an_accepted_page_size_and_read_every_page() {
    let server = Server::new(vec![
        Reply::json(200, json!({"collection":[42],"next_href":"?cursor=next"})),
        Reply::json(200, json!({"collection":[43],"next_href":null})),
    ]);
    let ids = server.api().my_repost_ids("token").await.unwrap();
    assert_eq!(ids, [42, 43].into_iter().collect());
    let seen = server.seen();
    assert!(seen[0]
        .target
        .starts_with("/web/me/track_reposts/ids?limit=200&linked_partitioning=1&"));
    assert_eq!(seen.len(), 2);
}

#[tokio::test]
async fn progressive_only_resolution_never_returns_an_hls_manifest() {
    let server = Server::new(vec![]);
    assert!(server
        .api()
        .resolve_transcoding(&hls_test_track(&server, false), "cid", "progressive")
        .await
        .is_err());
    assert!(server.seen().is_empty());
}

#[tokio::test]
async fn activity_counts_send_the_required_cursor_and_encode_timeline_cursors() {
    let server = Server::new(vec![
        Reply::json(200, json!({"count":8})),
        Reply::json(200, json!({"count":2})),
    ]);
    let api = server.api();
    assert_eq!(api.activities_count("cid").await.unwrap()["count"], 8);
    assert_eq!(
        api.activities_count_since("cid", "2026-10-11T00:00:00+07:00")
            .await
            .unwrap()["count"],
        2
    );
    let seen = server.seen();
    assert!(seen[0]
        .target
        .starts_with("/mobile/activities-count?cursor=0&"));
    assert!(seen[1]
        .target
        .contains("cursor=2026-10-11T00%3A00%3A00%2B07%3A00&"));
    assert!(api.activities_count_since("cid", "").await.is_err());
    assert_eq!(server.seen().len(), 2);
}

#[tokio::test]
async fn notifications_use_the_apk_graphql_schema_filters_and_navigation_models() {
    let server = Server::new(vec![Reply::json(
        200,
        json!({"data":{"myActivities":{"activities":[{"__typename":"TrackCommentActivity","createdAtTimestamp":1000,"actor":{"urn":"soundcloud:users:7","username":"Artist","userAvatarUrlTemplate":"https://i1.sndcdn.com/avatar-{size}.jpg"},"target":{"urn":"soundcloud:comments:8","body":"Hello","trackTime":5000,"track":{"urn":"soundcloud:tracks:42","title":"Song"}}}],"pageInfo":{"startCursor":"latest","endCursor":"next==","hasNextPage":true}}}}),
    )]);
    let page = server
        .api()
        .my_activities(
            "current",
            20,
            None,
            crate::activity::ActivityFilter::Comments,
        )
        .await
        .unwrap();
    assert_eq!(page.activities[0].track().unwrap().id, 42);
    assert_eq!(page.activities[0].actor.as_ref().unwrap().user().id, 7);
    assert_eq!(page.next_cursor(None).unwrap().as_deref(), Some("next=="));
    let seen = server.seen();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].method, "POST");
    assert_eq!(seen[0].target, "/graphql");
    assert_eq!(
        seen[0].body["variables"]["input"],
        json!({"first":20,"typeFilter":"COMMENT"})
    );
    assert!(seen[0].body["query"]
        .as_str()
        .unwrap()
        .contains("query myActivities($input: MyActivitiesInput)"));
    assert!(seen[0]
        .headers
        .to_ascii_lowercase()
        .contains("authorization: oauth current"));
}

#[tokio::test]
async fn notification_paging_and_unread_counts_keep_opaque_cursors_intact() {
    let server = Server::new(vec![
        Reply::json(
            200,
            json!({"data":{"myActivities":{"activities":[],"pageInfo":{"startCursor":null,"endCursor":null,"hasNextPage":false}}}}),
        ),
        Reply::json(200, json!({"data":{"activitiesCount":3}})),
    ]);
    let api = server.api();
    api.my_activities(
        "token",
        20,
        Some("opaque+cursor/=="),
        crate::activity::ActivityFilter::All,
    )
    .await
    .unwrap();
    assert_eq!(
        api.notifications_count("token", Some("last-viewed+cursor/=="))
            .await
            .unwrap(),
        3
    );
    let seen = server.seen();
    assert_eq!(
        seen[0].body["variables"]["input"],
        json!({"first":20,"after":"opaque+cursor/=="})
    );
    assert_eq!(
        seen[1].body["variables"]["input"]["after"],
        "last-viewed+cursor/=="
    );
}

#[tokio::test]
async fn malformed_notification_pages_and_counts_are_errors_not_empty_successes() {
    let server = Server::new(vec![
        Reply::json(200, json!({"data":{"myActivities":null}})),
        Reply::json(
            200,
            json!({"data":{"myActivities":{"activities":[],"pageInfo":{"hasNextPage":true}}}}),
        ),
        Reply::json(
            200,
            json!({"data":{"myActivities":{"activities":[],"pageInfo":{"endCursor":"same","hasNextPage":true}}}}),
        ),
        Reply::json(200, json!({"data":{"activitiesCount":"zero"}})),
        Reply::json(200, json!({"data":{"activitiesCount":-1}})),
    ]);
    let api = server.api();
    assert!(api
        .my_activities("token", 20, None, crate::activity::ActivityFilter::All)
        .await
        .is_err());
    assert!(api
        .my_activities("token", 20, None, crate::activity::ActivityFilter::All)
        .await
        .is_err());
    assert!(api
        .my_activities(
            "token",
            20,
            Some("same"),
            crate::activity::ActivityFilter::All
        )
        .await
        .unwrap_err()
        .to_string()
        .contains("repeated"));
    assert!(api.notifications_count("token", None).await.is_err());
    assert!(api.notifications_count("token", None).await.is_err());
    assert_eq!(server.seen().len(), 5);
}

#[tokio::test]
async fn invalid_notification_inputs_never_send_requests() {
    let server = Server::new(vec![]);
    let api = server.api();
    assert!(api
        .my_activities("", 20, None, crate::activity::ActivityFilter::All)
        .await
        .is_err());
    assert!(api
        .my_activities("token", 0, None, crate::activity::ActivityFilter::All)
        .await
        .is_err());
    assert!(api
        .my_activities("token", 20, Some(""), crate::activity::ActivityFilter::All)
        .await
        .is_err());
    assert!(api.notifications_count("token", Some("")).await.is_err());
    assert!(server.seen().is_empty());
}

#[tokio::test]
async fn playlist_metadata_edit_is_one_partial_write_without_track_replacement() {
    let server = Server::new(vec![Reply::text(204, "")]);
    let api = server
        .api()
        .with_client_id("custom")
        .with_access(Some("stale".into()));
    api.update_playlist_details(
        "current",
        9,
        " New title ",
        "First line\nSecond line",
        "private",
    )
    .await
    .unwrap();
    let seen = server.seen();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].method, "PUT");
    assert!(seen[0]
        .target
        .starts_with("/web/playlists/9?client_id=custom&"));
    assert_eq!(
        seen[0].body,
        json!({"playlist":{"title":"New title","description":"First line\nSecond line","sharing":"private"}})
    );
    assert!(seen[0]
        .headers
        .to_ascii_lowercase()
        .contains("authorization: oauth current"));
    assert!(seen[0].body["playlist"].get("tracks").is_none());
}

#[tokio::test]
async fn refused_metadata_edits_never_retry_or_report_success() {
    for reply in [
        Reply::text(429, "limited").retry(60),
        Reply::text(503, "unavailable"),
        Reply::text(403, "denied"),
    ] {
        let server = Server::new(vec![reply]);
        assert!(server
            .api()
            .update_playlist_details("token", 9, "Title", "", "public")
            .await
            .is_err());
        assert_eq!(server.seen().len(), 1);
    }
    let server = Server::new(vec![]);
    assert!(server
        .api()
        .update_playlist_details("token", 9, " ", "", "private")
        .await
        .is_err());
    assert!(server
        .api()
        .update_playlist_details("token", 9, "Title", "", "unknown")
        .await
        .is_err());
    assert!(server.seen().is_empty());
}

#[tokio::test]
async fn raw_playlist_metadata_keeps_private_stubs_and_android_visibility() {
    let server = Server::new(vec![Reply::json(
        200,
        json!({"id":9,"title":"Private","public":false,"tracks":[{"id":42}],"track_count":1,"user":{"urn":"soundcloud:users:7"}}),
    )]);
    let playlist = server.api().playlist_metadata(9, "cid").await.unwrap();
    assert_eq!(playlist.visibility(), Some("private"));
    assert_eq!(playlist.user.unwrap().id, 7);
    assert_eq!(playlist.tracks.unwrap()[0].id, 42);
    assert_eq!(server.seen().len(), 1);
}

#[tokio::test]
async fn failed_membership_reads_are_errors_not_empty_or_partial_sets() {
    let server = Server::new(vec![Reply::text(429, "limited").retry(60)]);
    let error = server
        .api()
        .my_repost_ids("token")
        .await
        .unwrap_err()
        .to_string();
    assert!(error.contains("retry after 60"), "{error}");
    assert_eq!(server.seen().len(), 1);

    let server = Server::new(vec![
        Reply::json(200, json!({"collection":[1],"next_href":"?page=2"})),
        Reply::text(503, "unavailable"),
    ]);
    assert!(server.api().my_following_ids("token", 7).await.is_err());
    assert_eq!(server.seen().len(), 2);
}

#[tokio::test]
async fn library_cursors_reject_external_origins_and_cycles() {
    let external = Server::new(vec![]);
    let server = Server::new(vec![Reply::json(
        200,
        json!({
            "collection":[42],"next_href":format!("{}/steal", external.url)
        }),
    )]);
    let error = server
        .api()
        .my_repost_ids("secret")
        .await
        .unwrap_err()
        .to_string();
    assert!(error.contains("external"), "{error}");
    assert!(external.seen().is_empty());

    let server = Server::new(vec![
        Reply::json(200, json!({"collection":[42],"next_href":"?page=2"})),
        Reply::json(200, json!({"collection":[42],"next_href":"?page=2"})),
    ]);
    let error = server
        .api()
        .my_repost_ids("token")
        .await
        .unwrap_err()
        .to_string();
    assert!(error.contains("repeated"), "{error}");
    assert_eq!(server.seen().len(), 2);
}

#[tokio::test]
async fn liked_playlist_state_never_silently_uses_a_partial_list() {
    let server = Server::new(vec![
        Reply::json(
            200,
            json!({"collection":[{"playlist":{"urn":"soundcloud:playlists:9"}}],"next_href":"?page=2"}),
        ),
        Reply::text(500, "failed second page"),
    ]);
    assert!(server
        .api()
        .my_liked_playlist_ids("token", 7)
        .await
        .is_err());
    assert_eq!(server.seen().len(), 2);
}

#[tokio::test]
async fn mobile_authentication_probe_does_not_create_a_playlist() {
    let server = Server::new(vec![
        Reply::text(401, "not accepted"),
        Reply::json(200, json!({"collection":[]})),
    ]);
    assert!(server.api().mobile_accepts("token").await);
    let seen = server.seen();
    assert_eq!(seen.len(), 2);
    assert!(seen.iter().all(|request| request.method == "GET"));
}

#[tokio::test]
async fn history_clear_attempts_both_collections_and_reports_partial_failure() {
    let server = Server::new(vec![
        Reply::text(403, "contexts denied"),
        Reply::text(204, ""),
    ]);
    let error = server
        .api()
        .clear_listening_history("token")
        .await
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("tracks cleared, but contexts failed"),
        "{error}"
    );
    let seen = server.seen();
    assert_eq!(seen.len(), 2);
    assert_eq!(seen[0].target, "/mobile/recently-played/contexts/all");
    assert_eq!(seen[1].target, "/mobile/recently-played/tracks/all");
}

#[tokio::test]
async fn confirmed_empty_mobile_history_survives_an_invalid_optional_web_fallback() {
    let server = Server::new(vec![
        Reply::json(200, json!({"collection":[]})),
        Reply::text(200, "not JSON"),
    ]);
    assert!(server
        .api()
        .fetch_listening_history("token", "cid", 20)
        .await
        .unwrap()
        .is_empty());
}

#[tokio::test]
async fn hls_resolves_master_relative_init_and_media_paths() {
    let server = Server::new(vec![
        Reply::json(200, json!({"url":"{{base}}/hls/master.m3u8"})),
        Reply::text(200, "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=128000\nvariants/media.m3u8\n"),
        Reply::text(200, "#EXTM3U\n#EXT-X-MAP:BYTERANGE=\"100\",URI=\"../init.mp4?sig=1\"\n#EXTINF:5,\n/segments/1.m4s\n#EXTINF:5,\n./2.m4s\n"),
    ]);
    let track = Track {
        id: 42,
        title: "Track".into(),
        media: Some(Media {
            transcodings: vec![Transcoding {
                url: Some(format!("{}/web/media/42", server.url)),
                format: Some(TranscodingFormat {
                    protocol: Some("hls".into()),
                    ..Default::default()
                }),
                ..Default::default()
            }],
        }),
        ..Default::default()
    };
    let source = server
        .api()
        .resolve_stream_track(&track, "cid", "hls")
        .await
        .unwrap();
    match source {
        StreamSource::Chunks { init, chunks } => {
            assert_eq!(init, Some(format!("{}/hls/init.mp4?sig=1", server.url)));
            assert_eq!(
                chunks,
                vec![
                    format!("{}/segments/1.m4s", server.url),
                    format!("{}/hls/variants/2.m4s", server.url)
                ]
            );
        }
        _ => panic!("expected decoded HLS chunks"),
    }
    assert_eq!(server.seen().len(), 3);
}

#[tokio::test]
async fn reorder_playlist_tracks_validates_and_updates() {
    let server = Server::new(vec![
        Reply::json(200, json!({"id": 42})),
    ]);
    let api = server.api();

    // Reorder with empty tracks list fails immediately without network
    assert!(api.reorder_playlist_tracks("token", 42, &[]).await.is_err());
    assert_eq!(server.seen().len(), 0);

    // Reorder with 2 tracks succeeds with a single PUT request
    api.reorder_playlist_tracks("token", 42, &[20, 10])
        .await
        .unwrap();

    let seen = server.seen();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].method, "PUT");
    assert!(seen[0].target.starts_with("/web/playlists/42"));
    assert_eq!(
        seen[0].body,
        json!({
            "playlist": {
                "tracks": [{"id": 20}, {"id": 10}]
            }
        })
    );
}

#[tokio::test]
async fn my_liked_track_ids_fetches_and_parses_collection() {
    let server = Server::new(vec![Reply::json(
        200,
        json!({
            "collection": [
                "soundcloud:tracks:101",
                "soundcloud:tracks:102",
                {"urn": "soundcloud:tracks:103"}
            ]
        }),
    )]);
    let api = server.api();
    let ids = api.my_liked_track_ids("token", 7).await.unwrap();
    assert_eq!(ids.len(), 3);
    assert!(ids.contains(&101));
    assert!(ids.contains(&102));
    assert!(ids.contains(&103));
}

#[test]
fn conversation_and_message_deserialization_handles_both_integer_and_string_ids() {
    let json_conv = serde_json::json!({
        "id": 9876543,
        "unread": true,
        "lastMessage": {
            "body": "Yo what track is this?",
            "senderUrn": "soundcloud:users:12345",
            "createdAt": "2026-11-21T12:00:00Z"
        },
        "participants": [
            {
                "id": 12345,
                "urn": "soundcloud:users:12345",
                "username": "producer1",
                "avatarUrl": "https://i1.sndcdn.com/avatars-1.jpg"
            }
        ]
    });
    let conv: crate::api::ConversationItem = serde_json::from_value(json_conv).unwrap();
    assert_eq!(conv.id, "9876543");
    assert!(conv.unread);
    assert_eq!(conv.last_message.as_ref().unwrap().content, "Yo what track is this?");
    assert_eq!(conv.users.len(), 1);
    assert_eq!(conv.users[0].username, "producer1");

    let json_msg = serde_json::json!({
        "id": 11223344,
        "message": "Here is the link 🔥",
        "user": {
            "id": 12345,
            "urn": "soundcloud:users:12345",
            "username": "producer1"
        },
        "created_at": "2026-11-21T12:05:00Z"
    });
    let msg: crate::api::DirectMessageItem = serde_json::from_value(json_msg).unwrap();
    assert_eq!(msg.urn, "11223344");
    assert_eq!(msg.content, "Here is the link 🔥");
    assert_eq!(msg.sender.as_ref().unwrap().id, 12345);
}

#[test]
fn reactions_extracted_from_text_parses_emojis_and_codepoints() {
    use crate::api::extract_reactions_from_text;
    let cps1 = extract_reactions_from_text("🔥🔥🔥 this drop goes crazy!");
    assert_eq!(cps1, vec!["1f525".to_string()]);

    let cps2 = extract_reactions_from_text("GOAT 🐐👏 love it ❤️");
    assert_eq!(cps2, vec!["1f410".to_string(), "1f44f".to_string(), "2764".to_string()]);

    let cps_empty = extract_reactions_from_text("no emojis in this comment at all");
    assert!(cps_empty.is_empty());
}

#[tokio::test]
async fn fetch_conversations_reads_list_and_handles_deserialization() {
    let convs_payload = json!({
        "collection": [
            {
                "id": "conv_99",
                "unread": true,
                "lastMessage": {
                    "body": "Checking out your tracks!",
                    "senderUrn": "soundcloud:users:555",
                    "createdAt": "2026-11-21T10:00:00Z"
                },
                "participants": [
                    {
                        "id": 555,
                        "urn": "soundcloud:users:555",
                        "username": "Artist555"
                    }
                ]
            }
        ]
    });
    let server = Server::new(vec![Reply::json(200, convs_payload)]);
    let convs = server.api().fetch_conversations("token", 20).await.unwrap();
    assert_eq!(convs.len(), 1);
    assert_eq!(convs[0].id, "conv_99");
    assert!(convs[0].unread);
    assert_eq!(convs[0].users[0].username, "Artist555");
    assert_eq!(
        convs[0].last_message.as_ref().unwrap().content,
        "Checking out your tracks!"
    );
}

#[tokio::test]
async fn fetch_conversation_messages_reads_stream_and_senders() {
    let msgs_payload = json!({
        "collection": [
            {
                "id": "msg_1",
                "content": "Hey there!",
                "user": {
                    "id": 555,
                    "urn": "soundcloud:users:555",
                    "username": "Artist555"
                },
                "created_at": "2026-11-21T10:00:00Z"
            },
            {
                "id": "msg_2",
                "message": "Thanks for listening!",
                "author": {
                    "id": 777,
                    "urn": "soundcloud:users:777",
                    "username": "Me777"
                },
                "createdAt": "2026-11-21T10:02:00Z"
            }
        ]
    });
    let server = Server::new(vec![Reply::json(200, msgs_payload)]);
    let msgs = server
        .api()
        .fetch_conversation_messages("token", "conv_99", 50)
        .await
        .unwrap();
    assert_eq!(msgs.len(), 2);
    assert_eq!(msgs[0].urn, "msg_1");
    assert_eq!(msgs[0].content, "Hey there!");
    assert_eq!(msgs[0].sender.as_ref().unwrap().username, "Artist555");
    assert_eq!(msgs[1].urn, "msg_2");
    assert_eq!(msgs[1].content, "Thanks for listening!");
    assert_eq!(msgs[1].sender.as_ref().unwrap().username, "Me777");
}

#[tokio::test]
async fn send_direct_message_posts_payload_and_returns_item() {
    let sent_reply = json!({
        "id": "msg_100",
        "body": "Awesome release!",
        "sender": {
            "id": 777,
            "urn": "soundcloud:users:777",
            "username": "Me777"
        },
        "createdAt": "2026-11-21T10:05:00Z"
    });
    let server = Server::new(vec![Reply::json(200, sent_reply)]);
    let msg = server
        .api()
        .send_direct_message("token", "conv_99", "Awesome release!")
        .await
        .unwrap();
    assert_eq!(msg.urn, "msg_100");
    assert_eq!(msg.content, "Awesome release!");
    assert_eq!(msg.sender.as_ref().unwrap().id, 777);
    assert_eq!(server.seen().len(), 1);
    assert_eq!(server.seen()[0].method, "POST");
}

#[tokio::test]
async fn start_conversation_creates_new_chat_with_recipient() {
    let conv_reply = json!({
        "id": "conv_new_42",
        "unread": false,
        "users": [
            {
                "id": 888,
                "urn": "soundcloud:users:888",
                "username": "TargetArtist"
            }
        ]
    });
    let server = Server::new(vec![Reply::json(200, conv_reply)]);
    let conv = server
        .api()
        .start_conversation("token", 888, "Hello from Wavify!")
        .await
        .unwrap();
    assert_eq!(conv.id, "conv_new_42");
    assert_eq!(conv.users.len(), 1);
    assert_eq!(conv.users[0].id, 888);
    assert_eq!(server.seen().len(), 1);
    assert_eq!(server.seen()[0].method, "POST");
}

#[tokio::test]
async fn mark_conversation_read_sends_status_put() {
    let server = Server::new(vec![Reply::json(200, json!({"read": true}))]);
    let res = server.api().mark_conversation_read("token", "conv_99").await;
    assert!(res.is_ok());
    assert_eq!(server.seen().len(), 1);
    assert_eq!(server.seen()[0].method, "PUT");
}

#[test]
fn test_track_and_artist_station_urns() {
    assert_eq!(
        Api::track_station_urn(12345),
        "soundcloud:system-playlists:track-stations:12345"
    );
    assert_eq!(
        Api::artist_station_urn(67890),
        "soundcloud:system-playlists:artist-stations:67890"
    );
    assert_eq!(
        crate::api::track_station_urn(12345),
        "soundcloud:system-playlists:track-stations:12345"
    );
    assert_eq!(
        crate::api::artist_station_urn(67890),
        "soundcloud:system-playlists:artist-stations:67890"
    );
}

#[tokio::test]
async fn fetch_charts_reads_top_and_trending_collections() {
    let chart_payload = json!({
        "collection": [
            {
                "track": {
                    "id": 1001,
                    "title": "Chart Hit 1",
                    "duration": 210000
                },
                "score": 98765.4
            },
            {
                "track": {
                    "id": 1002,
                    "title": "Chart Hit 2",
                    "duration": 195000
                },
                "score": 87654.3
            }
        ],
        "next_href": "?offset=20",
        "query_urn": "soundcloud:charts:top:all-music"
    });
    let server = Server::new(vec![Reply::json(200, chart_payload)]);
    let res = server
        .api()
        .fetch_charts("top", "all-music", "cid_test", 20)
        .await
        .unwrap();

    assert_eq!(res.collection.len(), 2);
    assert_eq!(res.tracks().len(), 2);
    assert_eq!(res.collection[0].track.title, "Chart Hit 1");
    assert_eq!(res.collection[0].score, Some(98765.4));
    assert!(res
        .next_href
        .as_deref()
        .unwrap()
        .contains("offset=20"));
    assert_eq!(server.seen().len(), 1);
    assert!(server.seen()[0].target.contains("kind=top"));
    assert!(server.seen()[0]
        .target
        .contains("genre=soundcloud%3Agenres%3Aall-music"));
}

#[tokio::test]
async fn fetch_charts_next_paginates_with_cursor() {
    let chart_page_2 = json!({
        "collection": [
            {
                "track": {
                    "id": 1003,
                    "title": "Chart Hit 3"
                },
                "score": 76543.2
            }
        ],
        "next_href": null
    });
    let server = Server::new(vec![Reply::json(200, chart_page_2)]);
    let res = server
        .api()
        .fetch_charts_next("/charts?offset=20", "cid_test")
        .await
        .unwrap();

    assert_eq!(res.collection.len(), 1);
    assert_eq!(res.collection[0].track.id, 1003);
    assert_eq!(server.seen().len(), 1);
    assert!(server.seen()[0].target.contains("client_id=cid_test"));
}

#[tokio::test]
async fn user_spotlight_parses_tracks_and_playlists() {
    let spotlight_payload = json!({
        "collection": [
            {
                "kind": "track",
                "id": 501,
                "title": "Spotlight Pinned Single",
                "duration": 180000
            },
            {
                "kind": "playlist",
                "id": 701,
                "title": "Spotlight Pinned EP",
                "track_count": 5
            }
        ]
    });
    let server = Server::new(vec![Reply::json(200, spotlight_payload)]);
    let (tracks, playlists) = server.api().user_spotlight(42, "cid_test").await.unwrap();

    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].id, 501);
    assert_eq!(tracks[0].title, "Spotlight Pinned Single");

    assert_eq!(playlists.len(), 1);
    assert_eq!(playlists[0].id, 701);
    assert_eq!(playlists[0].title, "Spotlight Pinned EP");
    assert_eq!(server.seen().len(), 1);
}

#[tokio::test]
async fn user_extended_parses_full_profile_and_stats() {
    let user_payload = json!({
        "id": 42,
        "urn": "soundcloud:users:42",
        "username": "Skrillex",
        "full_name": "Sonny Moore",
        "description": "Producer & DJ based in LA",
        "city": "Los Angeles",
        "country_code": "US",
        "followers_count": 5000000,
        "followings_count": 120,
        "track_count": 85,
        "playlist_count": 12,
        "verified": true,
        "avatar_url": "https://i1.sndcdn.com/avatars-001.jpg",
        "permalink_url": "https://soundcloud.com/skrillex"
    });
    let server = Server::new(vec![Reply::json(200, user_payload)]);
    let user = server.api().user_extended(42, "cid_test").await.unwrap();

    assert_eq!(user.id, 42);
    assert_eq!(user.username, "Skrillex");
    assert_eq!(user.display_name(), "Sonny Moore");
    assert_eq!(user.city.as_deref(), Some("Los Angeles"));
    assert_eq!(user.country_code.as_deref(), Some("US"));
    assert_eq!(user.followers_count, Some(5000000));
    assert!(user.verified);
    assert_eq!(server.seen().len(), 1);
}

#[tokio::test]
async fn search_suggestions_reads_queries_and_highlights() {
    let sugg_payload = json!({
        "collection": [
            {
                "query": "daft punk",
                "highlight": "daft"
            },
            {
                "query": "daft punk alive",
                "highlight": "daft"
            }
        ]
    });
    let server = Server::new(vec![Reply::json(200, sugg_payload)]);
    let suggestions = server
        .api()
        .search_suggestions("daft", "cid_test", 5)
        .await
        .unwrap();

    assert_eq!(suggestions.len(), 2);
    assert_eq!(suggestions[0].query, "daft punk");
    assert_eq!(suggestions[0].highlight.as_deref(), Some("daft"));
    assert_eq!(suggestions[1].query, "daft punk alive");
    assert_eq!(server.seen().len(), 1);
}

#[tokio::test]
async fn discover_feed_loads_modules() {
    let discover_payload = json!({
        "collection": [
            {
                "urn": "soundcloud:selections:charts",
                "title": "Top 50 & Trending"
            }
        ]
    });
    let server = Server::new(vec![Reply::json(200, discover_payload)]);
    let feed = server.api().discover_feed("cid_test", 10).await.unwrap();

    assert_eq!(
        feed["collection"][0]["title"].as_str(),
        Some("Top 50 & Trending")
    );
    assert_eq!(server.seen().len(), 1);
}

#[test]
fn test_deobfuscate_soundcloud_secret() {
    let obfuscated = "Pg0bIiANHi88RxlgQWAnFAcyAR4kMgYlMGMYL20eMGs=";
    let deobfuscated = crate::api::deobfuscate_soundcloud_secret(obfuscated).unwrap();
    assert_eq!(deobfuscated, "hfRHykhbMuLT7PnpTv0hPXsKS0NM5pX1");
    assert_eq!(crate::api::SOUNDCLOUD_MOBILE_CLIENT_ID, "SSdQ80vM8nLPhbDBylHl2JFK6ElhBr9B");
}

#[tokio::test]
async fn search_universal_parses_heterogeneous_items() {
    let payload = json!({
        "collection": [
            {
                "kind": "track",
                "id": 101,
                "title": "Universal Track",
                "permalink_url": "https://soundcloud.com/artist/track",
                "duration": 180000,
                "user": {
                    "id": 501,
                    "username": "Artist One"
                }
            },
            {
                "kind": "user",
                "id": 501,
                "username": "Artist One",
                "permalink_url": "https://soundcloud.com/artist"
            },
            {
                "kind": "playlist",
                "id": 901,
                "title": "Universal Playlist",
                "permalink_url": "https://soundcloud.com/artist/sets/pl",
                "user": {
                    "id": 501,
                    "username": "Artist One"
                }
            }
        ]
    });
    let server = Server::new(vec![Reply::json(200, payload)]);
    let results = server
        .api()
        .search_universal("daft", "cid_test", 10)
        .await
        .unwrap();

    assert_eq!(results.tracks.len(), 1);
    assert_eq!(results.tracks[0].title, "Universal Track");
    assert_eq!(results.users.len(), 1);
    assert_eq!(results.users[0].username, "Artist One");
    assert_eq!(results.playlists.len(), 1);
    assert_eq!(results.playlists[0].title, "Universal Playlist");
    assert_eq!(server.seen().len(), 1);
}

#[tokio::test]
async fn can_send_message_parses_status() {
    let payload = json!({
        "isSendAllowed": true,
        "reason": null
    });
    let server = Server::new(vec![Reply::json(200, payload)]);
    let api = server.api();

    let res = api.can_send_message("token_123", "soundcloud:users:555").await.unwrap();
    assert!(res.is_send_allowed);
    assert!(res.reason.is_none());
    assert_eq!(server.seen().len(), 1);
}

#[tokio::test]
async fn fetch_unread_conversations_parses_collection() {
    let payload = json!({
        "collection": [
            {
                "id": "conv_unread_1",
                "read": false,
                "last_message": {
                    "id": "msg_1",
                    "content": "Hey there!",
                    "sent_at": "2026-11-20T10:00:00Z",
                    "sender": {
                        "id": 999,
                        "username": "Friend"
                    }
                }
            }
        ]
    });
    let server = Server::new(vec![Reply::json(200, payload)]);
    let api = server.api();

    let convs = api.fetch_unread_conversations("token_123").await.unwrap();
    assert_eq!(convs.len(), 1);
    assert_eq!(convs[0].id, "conv_unread_1");
    assert_eq!(server.seen().len(), 1);
}

#[tokio::test]
async fn batch_like_and_unlike_tracks_sends_payload() {
    let server = Server::new(vec![
        Reply::json(200, json!({ "status": "ok" })),
        Reply::json(200, json!({ "status": "ok" }))
    ]);
    let api = server.api();

    api.batch_like_tracks("token_123", &[111, 222]).await.unwrap();
    api.batch_unlike_tracks("token_123", &[111, 222]).await.unwrap();

    let seen = server.seen();
    assert_eq!(seen.len(), 2);
    assert!(seen[0].target.contains("/likes/tracks/create"));
    assert!(seen[1].target.contains("/likes/tracks/delete"));
}

#[tokio::test]
async fn user_profile_info_parses_bio_and_stats() {
    let payload = json!({
        "description": "Electronic music producer from Berlin",
        "city": "Berlin",
        "country": "Germany",
        "followers_count": 42000,
        "followings_count": 150,
        "track_count": 35,
        "playlist_count": 4,
        "verified": true
    });
    let server = Server::new(vec![Reply::json(200, payload)]);
    let info = server
        .api()
        .user_profile_info(12345, "cid_test")
        .await
        .unwrap();

    assert_eq!(info.city.as_deref(), Some("Berlin"));
    assert_eq!(info.country.as_deref(), Some("Germany"));
    assert_eq!(info.followers_count, 42000);
    assert!(info.verified);
    assert_eq!(server.seen().len(), 1);
}

#[tokio::test]
async fn clear_recently_played_contexts_dispatches_delete() {
    let server = Server::new(vec![Reply::json(200, json!({ "status": "ok" }))]);
    let api = server.api();

    api.clear_recently_played_contexts("token_123").await.unwrap();

    let seen = server.seen();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].method, "DELETE");
    assert!(seen[0].target.contains("/recently-played/contexts/all"));
}

#[test]
fn user_profile_v2_parse_spotlight_extracts_tracks_and_playlists() {
    let payload = json!({
        "collection": [
            {
                "kind": "track",
                "id": 9991,
                "title": "Spotlight Track 1",
                "urn": "soundcloud:tracks:9991"
            },
            {
                "kind": "playlist",
                "id": 8881,
                "title": "Spotlight Playlist 1",
                "urn": "soundcloud:playlists:8881"
            }
        ]
    });
    let (tracks, playlists) = crate::api::UserProfileV2::parse_spotlight(&Some(payload));
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].id, 9991);
    assert_eq!(playlists.len(), 1);
    assert_eq!(playlists[0].id, 8881);

    let (empty_t, empty_p) = crate::api::UserProfileV2::parse_spotlight(&None);
    assert!(empty_t.is_empty());
    assert!(empty_p.is_empty());
}
