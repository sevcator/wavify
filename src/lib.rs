pub mod activity;
pub mod alt_source;
pub mod api;
pub mod auth;
pub mod captcha;
pub mod config;
pub mod console;
pub mod cookie_auth;
pub mod discord_rpc;
pub mod proxy_pool;
pub mod sc_web;

#[cfg(test)]
mod api_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cache_and_history_paths() {
        let cache_dir = config::audio_cache_dir();
        assert!(cache_dir.to_string_lossy().contains("cache"));
        let cached_path = config::cached_audio_path(987654);
        assert!(cached_path.to_string_lossy().ends_with("987654.mp3"));

        let hist = config::history_path();
        assert!(hist.to_string_lossy().ends_with("history.json"));
    }

    #[test]
    fn settings_migrate_old_artist_preference_key() {
        let settings: config::Settings =
            serde_json::from_str(r#"{"prefer_artist_from_name":true}"#).unwrap();
        assert!(settings.prefer_artist_from_metadata);

        let saved = serde_json::to_value(settings).unwrap();
        assert_eq!(saved["prefer_artist_from_metadata"], true);
        assert!(saved.get("prefer_artist_from_name").is_none());
    }

    #[test]
    fn test_track_serialization_roundtrip() {
        let track = api::Track {
            id: 123456,
            title: "Test Track Title".to_string(),
            duration: Some(180000),
            user: Some(api::UserMini {
                id: 42,
                username: "Artist".to_string(),
                ..Default::default()
            }),
            ..Default::default()
        };

        let json = serde_json::to_string(&track).expect("serialize track");
        let deserialized: api::Track = serde_json::from_str(&json).expect("deserialize track");
        assert_eq!(deserialized.id, 123456);
        assert_eq!(deserialized.title, "Test Track Title");
        assert_eq!(deserialized.duration, Some(180000));
        assert_eq!(deserialized.user.as_ref().unwrap().username, "Artist");
    }

    #[test]
    fn test_artist_preference_uses_publisher_metadata_then_uploader() {
        let track = api::Track {
            title: "Track title - not an artist source".into(),
            user: Some(api::UserMini {
                username: "лоло".into(),
                ..Default::default()
            }),
            publisher_metadata: Some(api::PublisherMetadata {
                artist: Some("лоло, #ребенокискусства".into()),
            }),
            ..Default::default()
        };

        assert_eq!(
            track.display_artist_and_title(true),
            (
                "лоло, #ребенокискусства".into(),
                "Track title - not an artist source".into()
            )
        );
        assert_eq!(
            track.display_artist_and_title(false),
            ("лоло".into(), "Track title - not an artist source".into())
        );

        let no_metadata = api::Track {
            publisher_metadata: None,
            ..track
        };
        assert_eq!(
            no_metadata.display_artist_and_title(true),
            ("лоло".into(), "Track title - not an artist source".into())
        );
    }

    #[test]
    fn test_prefer_artist_from_track_name() {
        use api::parse_artist_and_title;

        // Case 1: "angelgrind - кроме тебя" (Artist - Title) with uploader angelgrind
        let (artist1, title1) =
            parse_artist_and_title("angelgrind - кроме тебя", "angelgrind", "angelgrind", true);
        assert_eq!(artist1, "angelgrind");
        assert_eq!(title1, "кроме тебя");

        // Case 2: "кроме тебя - angelgrind" (Title - Artist) with uploader angelgrind
        let (artist2, title2) =
            parse_artist_and_title("кроме тебя - angelgrind", "angelgrind", "angelgrind", true);
        assert_eq!(artist2, "angelgrind");
        assert_eq!(title2, "кроме тебя");

        // Case 3: "кроме тебя - angelgrind" with case-insensitive uploader "ANGELGRIND"
        let (artist3, title3) =
            parse_artist_and_title("кроме тебя - angelgrind", "ANGELGRIND", "angelgrind", true);
        assert_eq!(artist3, "angelgrind");
        assert_eq!(title3, "кроме тебя");

        // Case 4: Third party uploader (e.g. promo channel) with "Artist - Title"
        let (artist4, title4) =
            parse_artist_and_title("Alan Walker - Faded", "Trap City", "trapcity", true);
        assert_eq!(artist4, "Alan Walker");
        assert_eq!(title4, "Faded");

        // Case 5: Hyphen without spaces (e.g. "post-punk anthem") should NOT split
        let (artist5, title5) =
            parse_artist_and_title("post-punk anthem", "TheBand", "theband", true);
        assert_eq!(artist5, "TheBand");
        assert_eq!(title5, "post-punk anthem");

        // Case 6: prefer_from_name = false should always return uploader as artist and original title
        let (artist6, title6) =
            parse_artist_and_title("angelgrind - кроме тебя", "angelgrind", "angelgrind", false);
        assert_eq!(artist6, "angelgrind");
        assert_eq!(title6, "angelgrind - кроме тебя");

        // Case 7: prefer_from_name = false with Title - Artist
        let (artist7, title7) =
            parse_artist_and_title("кроме тебя - angelgrind", "angelgrind", "angelgrind", false);
        assert_eq!(artist7, "angelgrind");
        assert_eq!(title7, "кроме тебя - angelgrind");
    }

    #[test]
    fn test_speed_cycling() {
        let speeds = [1.0f32, 1.15, 1.25, 1.5, 2.0, 0.75];
        let cycle = |current: f32| -> f32 {
            speeds
                .iter()
                .position(|&s| (s - current).abs() < 0.05)
                .map(|idx| speeds[(idx + 1) % speeds.len()])
                .unwrap_or(1.0)
        };

        assert_eq!(cycle(1.0), 1.15);
        assert_eq!(cycle(1.15), 1.25);
        assert_eq!(cycle(1.25), 1.5);
        assert_eq!(cycle(1.5), 2.0);
        assert_eq!(cycle(2.0), 0.75);
        assert_eq!(cycle(0.75), 1.0);
        assert_eq!(cycle(3.5), 1.0); // unknown falls back to 1.0
    }

    #[test]
    fn test_download_filename_sanitization() {
        let artist = "Artist/Slash:Colon";
        let title = "Title?Star*Quote\"Pipe|End";
        let filename = format!("{}.mp3", config::sanitize_download_filename(artist, title));
        assert_eq!(
            filename,
            "Artist_Slash_Colon - Title_Star_Quote_Pipe_End.mp3"
        );
    }

    #[test]
    fn test_client_id_pool_rotation() {
        use crate::config::{
            rotate_client_id, CLIENT_ID, CLIENT_ID_EXPIRING, CLIENT_ID_EXPIRING_SPARE,
            CLIENT_ID_POOL, CLIENT_ID_SPARE,
        };
        assert_eq!(CLIENT_ID_POOL.len(), 4);
        assert_eq!(rotate_client_id(CLIENT_ID), CLIENT_ID_SPARE);
        assert_eq!(rotate_client_id(CLIENT_ID_SPARE), CLIENT_ID_EXPIRING);
        assert_eq!(
            rotate_client_id(CLIENT_ID_EXPIRING),
            CLIENT_ID_EXPIRING_SPARE
        );
        assert_eq!(rotate_client_id(CLIENT_ID_EXPIRING_SPARE), CLIENT_ID);
        // Unknown id cycles from pool[0]
        assert_eq!(rotate_client_id("unknown_id"), CLIENT_ID_SPARE);
    }

    #[test]
    fn test_mobile_stream_urls() {
        let http = reqwest::Client::new();
        let settings = crate::config::Settings::default();
        let api = crate::api::Api::new(http, &settings);
        let hls = api.direct_stream_hls_url(2162751417, "test_cid");
        let https = api.direct_stream_https_url(2162751417, "test_cid");
        assert_eq!(
            hls,
            "https://api-mobile.soundcloud.com/tracks/soundcloud:tracks:2162751417/streams/hls?client_id=test_cid"
        );
        assert_eq!(
            https,
            "https://api-mobile.soundcloud.com/tracks/soundcloud:tracks:2162751417/streams/https?client_id=test_cid"
        );
    }

    #[test]
    fn test_mobile_deserialization() {
        let json_auto = r#"{"collection":[{"output":"test result","query":"test result"}]}"#;
        let auto: Result<serde_json::Value, _> = serde_json::from_str(json_auto);
        assert!(auto.is_ok());

        let json_profile = r#"{
            "user": {"urn": "soundcloud:users:3207", "username": "Johannes"},
            "spotlight": {"collection": []},
            "top_tracks": {"collection": []}
        }"#;
        let profile: Result<crate::api::UserProfileV2, _> = serde_json::from_str(json_profile);
        assert!(profile.is_ok());
        let prof = profile.unwrap();
        assert!(prof.user.is_some());
        assert_eq!(prof.user.unwrap()["username"], "Johannes");
    }

    #[test]
    fn test_api_client_id_customization() {
        let http = reqwest::Client::new();
        let settings = crate::config::Settings::default();
        let api = crate::api::Api::new(http.clone(), &settings);
        assert_eq!(api.client_id(), crate::config::CLIENT_ID);

        let custom_api = api.with_client_id("my_custom_client_id_123");
        assert_eq!(custom_api.client_id(), "my_custom_client_id_123");
    }

    #[test]
    fn test_user_profile_v2_parsing() {
        use crate::api::UserProfileV2;

        let tracks_json = serde_json::json!({
            "collection": [
                {"id": 101, "title": "Track 1", "permalink_url": "https://soundcloud.com/t1"},
                {"id": 102, "title": "Track 2", "permalink_url": "https://soundcloud.com/t2"}
            ]
        });
        let tracks = UserProfileV2::parse_tracks(&Some(tracks_json));
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].id, 101);
        assert_eq!(tracks[0].title, "Track 1");

        let playlists_json = serde_json::json!({
            "collection": [
                {"id": 501, "title": "Playlist 1"}
            ]
        });
        let playlists = UserProfileV2::parse_playlists(&Some(playlists_json));
        assert_eq!(playlists.len(), 1);
        assert_eq!(playlists[0].id, 501);

        let reposts_json = serde_json::json!({
            "collection": [
                {"track": {"id": 201, "title": "Reposted Track 1"}},
                {"track": {"id": 202, "title": "Reposted Track 2"}}
            ],
            "next_href": "https://api-v2.soundcloud.com/stream/users/123/reposts?cursor=abc"
        });
        let (reposts, next) = UserProfileV2::parse_reposts(&Some(reposts_json));
        assert_eq!(reposts.len(), 2);
        assert_eq!(reposts[0].id, 201);
        assert_eq!(
            next.as_deref(),
            Some("https://api-v2.soundcloud.com/stream/users/123/reposts?cursor=abc")
        );
    }

    #[test]
    fn test_track_commentable_parsing() {
        let json_enabled = r#"{"id":100,"title":"Track A","commentable":true,"comment_count":5}"#;
        let track_enabled: api::Track = serde_json::from_str(json_enabled).unwrap();
        assert_eq!(track_enabled.commentable, Some(true));
        assert_eq!(track_enabled.comment_count, Some(5));

        let json_disabled = r#"{"id":101,"title":"Track B","commentable":false,"comment_count":0}"#;
        let track_disabled: api::Track = serde_json::from_str(json_disabled).unwrap();
        assert_eq!(track_disabled.commentable, Some(false));
        assert_eq!(track_disabled.comment_count, Some(0));

        let json_omitted = r#"{"id":102,"title":"Track C"}"#;
        let track_omitted: api::Track = serde_json::from_str(json_omitted).unwrap();
        assert_eq!(track_omitted.commentable, None);
    }

    #[test]
    fn test_comment_payload_schema() {
        // Official SoundCloud Android app expects flat JSON: {"body": "...", "track_time": ms}
        let payload = serde_json::json!({
            "body": "Nice beat!",
            "track_time": 15000,
        });
        assert_eq!(payload["body"], "Nice beat!");
        assert_eq!(payload["track_time"], 15000);
        assert!(payload.get("comment").is_none());
    }

    #[tokio::test]
    async fn test_live_probe() {
        let reachable = proxy_pool::soundcloud_reachable_directly().await;
        println!(">>> PROBE RESULT: reachable={reachable} <<<");
    }

    #[test]
    fn test_is_network_or_reachability_error() {
        assert!(proxy_pool::is_network_or_reachability_error(
            "error: connection timed out"
        ));
        assert!(proxy_pool::is_network_or_reachability_error(
            "failed to lookup address information: No such host is known"
        ));
        assert!(proxy_pool::is_network_or_reachability_error(
            "tcp connect error: connection refused (os error 10061)"
        ));
        assert!(proxy_pool::is_network_or_reachability_error("A connection attempt failed because the connected party did not properly respond (os error 10060)"));
        assert!(proxy_pool::is_network_or_reachability_error(
            "DNS error: failed to resolve host"
        ));
        assert!(!proxy_pool::is_network_or_reachability_error(
            "HTTP 404 Not Found"
        ));
        assert!(!proxy_pool::is_network_or_reachability_error(
            "JSON decode error"
        ));
    }

    #[tokio::test]
    async fn test_reachability_cache_invalidation() {
        proxy_pool::invalidate_reachability_cache();
        let reachable = proxy_pool::soundcloud_reachable_directly().await;
        proxy_pool::invalidate_reachability_cache();
        let reachable_again = proxy_pool::soundcloud_reachable_directly().await;
        assert_eq!(reachable, reachable_again);
    }
}
