//! SoundCloud's notification contracts from NotificationsRepository in the APK.
use crate::api::{Track, UserMini};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ActivityFilter {
    #[default]
    All,
    Likes,
    Reposts,
    Comments,
    Follows,
    Reactions,
}

impl ActivityFilter {
    pub const ALL: [Self; 6] = [
        Self::All,
        Self::Likes,
        Self::Reposts,
        Self::Comments,
        Self::Follows,
        Self::Reactions,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Likes => "Likes",
            Self::Reposts => "Reposts",
            Self::Comments => "Comments",
            Self::Follows => "Follows",
            Self::Reactions => "Reactions",
        }
    }
    pub fn api_value(self) -> Option<&'static str> {
        match self {
            Self::All => None,
            Self::Likes => Some("LIKE"),
            Self::Reposts => Some("REPOST"),
            Self::Comments => Some("COMMENT"),
            Self::Follows => Some("FOLLOW"),
            Self::Reactions => Some("REACTION"),
        }
    }
    pub fn accepts(self, kind: ActivityKind) -> bool {
        match self {
            Self::All => true,
            Self::Likes => matches!(kind, ActivityKind::TrackLike | ActivityKind::PlaylistLike),
            Self::Reposts => matches!(
                kind,
                ActivityKind::TrackRepost | ActivityKind::PlaylistRepost
            ),
            Self::Comments => kind == ActivityKind::TrackComment,
            Self::Follows => kind == ActivityKind::UserFollow,
            Self::Reactions => kind == ActivityKind::TrackReaction,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub enum ActivityKind {
    #[serde(rename = "TrackLikeActivity")]
    TrackLike,
    #[serde(rename = "PlaylistLikeActivity")]
    PlaylistLike,
    #[serde(rename = "TrackRepostActivity")]
    TrackRepost,
    #[serde(rename = "PlaylistRepostActivity")]
    PlaylistRepost,
    #[serde(rename = "TrackCommentActivity")]
    TrackComment,
    #[serde(rename = "UserFollowActivity")]
    UserFollow,
    #[serde(rename = "TrackReactionActivity")]
    TrackReaction,
    #[default]
    #[serde(other)]
    Unknown,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityActor {
    #[serde(default)]
    pub urn: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub permalink: Option<String>,
    #[serde(default)]
    pub user_avatar_url_template: Option<String>,
}

pub fn urn_id(urn: &str, entity: &str) -> Option<i64> {
    urn.strip_prefix(&format!("soundcloud:{entity}:"))?
        .parse::<i64>()
        .ok()
        .filter(|id| *id > 0)
}

fn image_url(template: &Option<String>) -> Option<String> {
    template
        .as_deref()
        .filter(|url| !url.trim().is_empty())
        .map(|url| url.replace("{size}", "large"))
}

impl ActivityActor {
    pub fn user(&self) -> UserMini {
        UserMini {
            id: urn_id(&self.urn, "users").unwrap_or(0),
            username: self.username.clone(),
            avatar_url: image_url(&self.user_avatar_url_template),
            permalink: self.permalink.clone(),
            urn: Some(self.urn.clone()),
            ..Default::default()
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityTarget {
    #[serde(default)]
    pub urn: String,
    #[serde(default, alias = "playlistTitle")]
    pub title: String,
    #[serde(default)]
    pub artwork_url_template: Option<String>,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub track_time: Option<i64>,
    #[serde(default)]
    pub track: Option<Box<ActivityTarget>>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    #[serde(rename = "__typename")]
    pub kind: ActivityKind,
    pub created_at_timestamp: u64,
    #[serde(default)]
    pub actor: Option<ActivityActor>,
    #[serde(default)]
    pub target: Option<ActivityTarget>,
    #[serde(default)]
    pub comment_type: Option<String>,
    #[serde(default)]
    pub reaction: Option<String>,
}

impl Activity {
    pub fn identity(&self) -> String {
        format!(
            "{:?}:{}:{}:{}:{}",
            self.kind,
            self.created_at_timestamp,
            self.actor
                .as_ref()
                .map(|actor| actor.urn.as_str())
                .unwrap_or_default(),
            self.target
                .as_ref()
                .map(|target| target.urn.as_str())
                .unwrap_or_default(),
            self.reaction.as_deref().unwrap_or_default()
        )
    }
    pub fn action(&self) -> &'static str {
        match self.kind {
            ActivityKind::TrackLike => "liked your track",
            ActivityKind::PlaylistLike => "liked your playlist",
            ActivityKind::TrackRepost => "reposted your track",
            ActivityKind::PlaylistRepost => "reposted your playlist",
            ActivityKind::UserFollow => "followed you",
            ActivityKind::TrackReaction => "reacted to your track",
            ActivityKind::TrackComment => match self.comment_type.as_deref() {
                Some("MENTION") => "mentioned you in a comment",
                _ => "commented on your track",
            },
            ActivityKind::Unknown => "sent you an update",
        }
    }
    pub fn track(&self) -> Option<Track> {
        let target = self.target.as_ref()?;
        let target = target.track.as_deref().unwrap_or(target);
        let id = urn_id(&target.urn, "tracks")?;
        Some(Track {
            id,
            title: target.title.clone(),
            artwork_url: image_url(&target.artwork_url_template),
            urn: Some(target.urn.clone()),
            ..Default::default()
        })
    }
    pub fn playlist_urn(&self) -> Option<&str> {
        let target = self.target.as_ref()?;
        urn_id(&target.urn, "playlists")?;
        Some(&target.urn)
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityPage {
    pub activities: Vec<Activity>,
    pub page_info: ActivityPageInfo,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityPageInfo {
    #[serde(default)]
    pub start_cursor: Option<String>,
    #[serde(default)]
    pub end_cursor: Option<String>,
    pub has_next_page: bool,
}

impl ActivityPage {
    pub fn next_cursor(&self, requested: Option<&str>) -> anyhow::Result<Option<String>> {
        if !self.page_info.has_next_page {
            return Ok(None);
        }
        let cursor = self
            .page_info
            .end_cursor
            .as_deref()
            .filter(|cursor| !cursor.is_empty())
            .ok_or_else(|| anyhow::anyhow!("activity page has more items but no paging cursor"))?;
        if Some(cursor) == requested {
            anyhow::bail!("activity paging cursor repeated");
        }
        Ok(Some(cursor.to_string()))
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct ActivityAccount {
    pub seen_cursor: Option<String>,
    pub seen_at_ms: u64,
    pub latest_cursor: Option<String>,
    pub latest_at_ms: u64,
    pub cached: Vec<Activity>,
}

impl ActivityAccount {
    pub fn cache_page(&mut self, page: &ActivityPage, first: bool) {
        if first {
            self.cached.clear();
            if let Some(cursor) = page
                .page_info
                .start_cursor
                .as_ref()
                .filter(|cursor| !cursor.is_empty())
            {
                self.latest_cursor = Some(cursor.clone());
                self.latest_at_ms = page
                    .activities
                    .iter()
                    .map(|activity| activity.created_at_timestamp)
                    .max()
                    .unwrap_or(self.latest_at_ms);
            }
        }
        let mut known: HashSet<_> = self.cached.iter().map(Activity::identity).collect();
        self.cached.extend(
            page.activities
                .iter()
                .filter(|activity| known.insert(activity.identity()))
                .cloned(),
        );
        self.cached.truncate(200);
    }
    pub fn mark_seen(&mut self) -> bool {
        let Some(cursor) = self.latest_cursor.clone() else {
            return false;
        };
        if self.latest_at_ms < self.seen_at_ms {
            return false;
        }
        self.seen_cursor = Some(cursor);
        self.seen_at_ms = self.latest_at_ms;
        true
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct ActivityStore {
    pub accounts: HashMap<i64, ActivityAccount>,
}

impl ActivityStore {
    pub fn load() -> Self {
        std::fs::read(crate::config::activity_store_path())
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn notification_targets_handle_track_comments_playlists_and_avatar_templates() {
        let activity: Activity = serde_json::from_value(json!({"__typename":"TrackCommentActivity","createdAtTimestamp":1000,"actor":{"urn":"soundcloud:users:7","username":"Artist","userAvatarUrlTemplate":"https://i1.sndcdn.com/avatar-{size}.jpg"},"target":{"urn":"soundcloud:comments:8","body":"Hello","trackTime":1234,"track":{"urn":"soundcloud:tracks:42","title":"Song","artworkUrlTemplate":"https://i1.sndcdn.com/art-{size}.jpg"}}})).unwrap();
        assert_eq!(activity.actor.as_ref().unwrap().user().id, 7);
        assert_eq!(
            activity
                .actor
                .as_ref()
                .unwrap()
                .user()
                .avatar_url
                .as_deref(),
            Some("https://i1.sndcdn.com/avatar-large.jpg")
        );
        assert_eq!(activity.track().unwrap().id, 42);
        assert_eq!(
            activity.track().unwrap().artwork_url.as_deref(),
            Some("https://i1.sndcdn.com/art-large.jpg")
        );
        let playlist: Activity = serde_json::from_value(json!({"__typename":"PlaylistLikeActivity","createdAtTimestamp":1000,"target":{"urn":"soundcloud:playlists:9","playlistTitle":"Mix"}})).unwrap();
        assert_eq!(playlist.playlist_urn(), Some("soundcloud:playlists:9"));
        assert_eq!(playlist.target.unwrap().title, "Mix");
    }

    #[test]
    fn unknown_notification_types_and_deleted_actors_remain_readable() {
        let activity: Activity = serde_json::from_value(json!({"__typename":"FutureActivity","createdAtTimestamp":1000,"actor":null,"target":null})).unwrap();
        assert_eq!(activity.kind, ActivityKind::Unknown);
        assert!(activity.track().is_none());
        assert!(activity.playlist_urn().is_none());
        assert!(urn_id("soundcloud:playlists:9", "tracks").is_none());
        assert!(urn_id("soundcloud:users:0", "users").is_none());
    }

    #[test]
    fn activity_read_markers_are_per_account_and_never_move_backwards() {
        let mut store = ActivityStore::default();
        let first = store.accounts.entry(7).or_default();
        first.latest_cursor = Some("newer".into());
        first.latest_at_ms = 2000;
        assert!(first.mark_seen());
        first.latest_cursor = Some("older".into());
        first.latest_at_ms = 1000;
        assert!(!first.mark_seen());
        assert_eq!(first.seen_cursor.as_deref(), Some("newer"));
        assert!(store.accounts.entry(8).or_default().seen_cursor.is_none());
        let restored: ActivityStore =
            serde_json::from_slice(&serde_json::to_vec(&store).unwrap()).unwrap();
        assert_eq!(restored.accounts[&7].seen_at_ms, 2000);
        assert!(restored.accounts[&8].seen_cursor.is_none());
        assert!(serde_json::from_str::<ActivityStore>("{}")
            .unwrap()
            .accounts
            .is_empty());
    }

    #[test]
    fn cached_notifications_are_bounded_and_duplicate_pages_are_merged() {
        let mut account = ActivityAccount::default();
        let page = ActivityPage {
            activities: (1..=250)
                .map(|id| Activity {
                    created_at_timestamp: id,
                    ..Default::default()
                })
                .collect(),
            page_info: ActivityPageInfo {
                start_cursor: Some("latest".into()),
                ..Default::default()
            },
        };
        account.cache_page(&page, true);
        account.cache_page(&page, false);
        assert_eq!(account.cached.len(), 200);
        assert_eq!(account.latest_at_ms, 250);
        assert!(account.seen_cursor.is_none());
        account.cache_page(
            &ActivityPage {
                activities: vec![],
                page_info: ActivityPageInfo::default(),
            },
            true,
        );
        assert!(account.cached.is_empty());
        assert_eq!(account.latest_cursor.as_deref(), Some("latest"));
    }

    #[test]
    fn activity_filters_use_the_apks_input_values_and_entity_groups() {
        assert_eq!(ActivityFilter::Reposts.api_value(), Some("REPOST"));
        assert!(ActivityFilter::All.api_value().is_none());
        assert!(ActivityFilter::Likes.accepts(ActivityKind::PlaylistLike));
        assert!(!ActivityFilter::Likes.accepts(ActivityKind::UserFollow));
        assert!(ActivityFilter::Reposts.accepts(ActivityKind::PlaylistRepost));
    }
}
