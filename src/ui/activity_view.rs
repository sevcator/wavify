use super::*;
use iced::widget::{column, row, stack};
use std::collections::HashSet;
use wavify::activity::{Activity, ActivityFilter, ActivityKind, ActivityPage};

#[derive(Debug, Default)]
pub(super) struct ActivityCenter {
    pub owner: Option<i64>,
    pub filter: ActivityFilter,
    pub generation: u64,
    pub items: Vec<Activity>,
    pub next: Option<String>,
    pub loading: bool,
    pub error: Option<String>,
    hide_comments: bool,
    hide_reactions: bool,
    pending_after: Option<String>,
    visited: HashSet<String>,
}

impl ActivityCenter {
    fn set_visibility(&mut self, hide_comments: bool, hide_reactions: bool) {
        self.hide_comments = hide_comments;
        self.hide_reactions = hide_reactions;
        self.items.retain(|activity| {
            !(hide_comments && activity.kind == ActivityKind::TrackComment)
                && !(hide_reactions && activity.kind == ActivityKind::TrackReaction)
        });
    }
    pub(super) fn reset(&mut self, owner: Option<i64>) {
        let generation = self.generation.wrapping_add(1);
        *self = Self {
            owner,
            generation,
            ..Default::default()
        };
    }

    fn begin(&mut self, filter: ActivityFilter, cached: Vec<Activity>, offline: bool) {
        let owner = self.owner;
        self.reset(owner);
        self.filter = filter;
        self.items = cached
            .into_iter()
            .filter(|activity| filter.accepts(activity.kind))
            .collect();
        self.loading = !offline;
    }

    pub(super) fn apply(
        &mut self,
        owner: i64,
        generation: u64,
        after: Option<String>,
        result: Result<ActivityPage, String>,
    ) -> Option<ActivityPage> {
        if self.owner != Some(owner)
            || self.generation != generation
            || !self.loading
            || self.pending_after != after
        {
            return None;
        }
        self.loading = false;
        match result {
            Err(error) => {
                crate::log!("notification page failed: {error}");
                if let Some(cursor) = after {
                    self.visited.remove(&cursor);
                    self.next = Some(cursor);
                }
                self.error = Some(
                    if error.contains("429") {
                        "SoundCloud is limiting requests. Please wait before trying again."
                    } else if error.contains("401")
                        || error.contains("403")
                        || error.contains("unauthenticated")
                    {
                        "Check your SoundCloud sign-in in Settings, then refresh notifications."
                    } else if error.contains("account changed") {
                        "Your account changed. Reopen notifications after signing in."
                    } else {
                        "Couldn't load notifications. Check your connection and try again."
                    }
                    .into(),
                );
                None
            }
            Ok(page) => {
                let next = match page.next_cursor(after.as_deref()) {
                    Ok(next) => next,
                    Err(error) => {
                        self.error = Some(error.to_string());
                        self.next = None;
                        return None;
                    }
                };
                if next
                    .as_ref()
                    .is_some_and(|cursor| self.visited.contains(cursor))
                {
                    self.error = Some(
                        "SoundCloud repeated a notification page. Refresh to try again.".into(),
                    );
                    self.next = None;
                    return None;
                }
                if after.is_none() {
                    self.items.clear();
                }
                let mut known: HashSet<_> = self.items.iter().map(Activity::identity).collect();
                self.items.extend(
                    page.activities
                        .iter()
                        .filter(|activity| {
                            !(self.hide_comments && activity.kind == ActivityKind::TrackComment)
                                && !(self.hide_reactions
                                    && activity.kind == ActivityKind::TrackReaction)
                        })
                        .filter(|activity| known.insert(activity.identity()))
                        .cloned(),
                );
                self.next = next;
                self.error = None;
                Some(page)
            }
        }
    }
}

async fn fetch_activity_page(
    owner: i64,
    filter: ActivityFilter,
    after: Option<String>,
) -> Result<ActivityPage> {
    let (api, _, auth) = make_api().await?;
    let access = auth.access().await?;
    if api.me(&access).await?.id != owner {
        anyhow::bail!("SoundCloud account changed; refresh notifications");
    }
    api.my_activities(&access, 20, after.as_deref(), filter)
        .await
}

async fn fetch_notification_count(owner: i64, cursor: Option<String>) -> Result<u64> {
    let (api, _, auth) = make_api().await?;
    let access = auth.access().await?;
    if api.me(&access).await?.id != owner {
        anyhow::bail!("SoundCloud account changed; refresh notifications");
    }
    api.notifications_count(&access, cursor.as_deref()).await
}

fn day_group_label(ms: u64) -> &'static str {
    if ms == 0 {
        return "Earlier";
    }
    let now = match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        Ok(d) => d.as_millis() as u64,
        Err(_) => return "Earlier",
    };
    let s = now.saturating_sub(ms) / 1000;
    if s < 86_400 {
        "Today"
    } else if s < 172_800 {
        "Yesterday"
    } else if s < 7 * 86_400 {
        "This Week"
    } else {
        "Earlier"
    }
}

impl App {
    pub(super) fn prepare_activity_account(&mut self) {
        let owner = self.state.me.as_ref().map(|me| me.id).filter(|id| *id > 0);
        if self.activity.owner != owner {
            self.activity.reset(owner);
            self.activity_count_gen = self.activity_count_gen.wrapping_add(1);
            self.unread_activities = None;
            if let Some(account) = owner.and_then(|id| self.activity_store.accounts.get(&id)) {
                self.activity.items = account.cached.clone();
            }
            self.activity.set_visibility(
                self.settings.disable_comments,
                self.settings.disable_reactions,
            );
        }
    }

    pub(super) fn refresh_activity_count(&mut self) -> Task<Message> {
        self.prepare_activity_account();
        let Some(owner) = self
            .activity
            .owner
            .filter(|_| self.state.authenticated && !self.settings.offline_mode)
        else {
            return Task::none();
        };
        self.activity_count_gen = self.activity_count_gen.wrapping_add(1);
        let generation = self.activity_count_gen;
        let cursor = self
            .activity_store
            .accounts
            .get(&owner)
            .and_then(|account| account.seen_cursor.clone());
        Task::perform(fetch_notification_count(owner, cursor), move |result| {
            Message::ActivitiesCountLoaded(
                owner,
                generation,
                result.map_err(|error| error.to_string()),
            )
        })
    }

    pub(super) fn load_activities(&mut self, filter: ActivityFilter) -> Task<Message> {
        let filter = if (filter == ActivityFilter::Comments && self.settings.disable_comments)
            || (filter == ActivityFilter::Reactions && self.settings.disable_reactions)
        {
            ActivityFilter::All
        } else {
            filter
        };
        self.prepare_activity_account();
        let Some(owner) = self.activity.owner else {
            self.activity.error = Some("Sign in to see your notifications.".into());
            return Task::none();
        };
        let cached = self
            .activity_store
            .accounts
            .get(&owner)
            .map(|account| account.cached.clone())
            .unwrap_or_default();
        self.activity
            .begin(filter, cached, self.settings.offline_mode);
        self.activity.set_visibility(
            self.settings.disable_comments,
            self.settings.disable_reactions,
        );
        self.list_windows.remove(&ListKey::Activity);
        if self.settings.offline_mode {
            return scrollable::snap_to(
                main_content_scroll_id(),
                scrollable::RelativeOffset::START,
            );
        }
        let generation = self.activity.generation;
        Task::batch([
            Task::perform(fetch_activity_page(owner, filter, None), move |result| {
                Message::ActivityLoaded(
                    owner,
                    generation,
                    None,
                    result.map_err(|error| error.to_string()),
                )
            }),
            scrollable::snap_to(main_content_scroll_id(), scrollable::RelativeOffset::START),
        ])
    }

    pub(super) fn more_activities(&mut self) -> Task<Message> {
        if self.tab != Tab::Activity
            || self.settings.offline_mode
            || self.activity.loading
            || !self.state.authenticated
        {
            return Task::none();
        }
        let (Some(owner), Some(after)) = (self.activity.owner, self.activity.next.take()) else {
            return Task::none();
        };
        self.activity.loading = true;
        self.activity.error = None;
        self.activity.pending_after = Some(after.clone());
        self.activity.visited.insert(after.clone());
        let generation = self.activity.generation;
        let filter = self.activity.filter;
        Task::perform(
            fetch_activity_page(owner, filter, Some(after.clone())),
            move |result| {
                Message::ActivityLoaded(
                    owner,
                    generation,
                    Some(after.clone()),
                    result.map_err(|error| error.to_string()),
                )
            },
        )
    }

    pub(super) fn save_activity_store(&self) {
        let store = self.activity_store.clone();
        save_in_background(crate::config::activity_store_path(), move || {
            serde_json::to_vec(&store).ok()
        });
    }

    pub(super) fn accept_activity_page(
        &mut self,
        owner: i64,
        generation: u64,
        after: Option<String>,
        result: Result<ActivityPage, String>,
    ) -> Task<Message> {
        if self.state.me.as_ref().map(|me| me.id) != Some(owner) {
            return Task::none();
        }
        let first = after.is_none();
        let Some(page) = self.activity.apply(owner, generation, after, result) else {
            return Task::none();
        };
        if self.activity.filter == ActivityFilter::All {
            self.activity_store
                .accounts
                .entry(owner)
                .or_default()
                .cache_page(&page, first);
            self.save_activity_store();
        }
        let urls = page
            .activities
            .iter()
            .filter_map(|activity| activity.actor.as_ref())
            .filter_map(|actor| actor.user().avatar_url)
            .collect();
        Task::perform(fetch_artwork(urls), Message::ArtworkLoaded)
    }

    pub(super) fn mark_activity_seen(&mut self) -> Task<Message> {
        let Some(owner) = self.activity.owner else {
            return Task::none();
        };
        if self
            .activity_store
            .accounts
            .get_mut(&owner)
            .is_some_and(|account| account.mark_seen())
        {
            self.activity_count_gen = self.activity_count_gen.wrapping_add(1);
            self.unread_activities = Some(0);
            self.save_activity_store();
            // Cached or filtered views may omit newer events. Recount from the
            // saved cursor so those notifications keep their unread badge.
            return self.refresh_activity_count();
        }
        Task::none()
    }

    pub(super) fn open_activity_item(&mut self, activity: Activity) -> Task<Message> {
        if let Some(track) = activity.track() {
            return self.update(Message::OpenTrackPage(Box::new(track)));
        }
        if let Some(urn) = activity.playlist_urn() {
            return self.update(Message::OpenPlaylist(urn.into()));
        }
        if let Some(id) = activity
            .actor
            .as_ref()
            .and_then(|actor| wavify::activity::urn_id(&actor.urn, "users"))
        {
            return self.update(Message::OpenProfile(id));
        }
        Task::none()
    }

    pub(super) fn view_activity_chip(&self) -> Element<'_, Message> {
        let has_unread = self.unread_activities.is_some_and(|count| count > 0);
        let label = match self.unread_activities {
            Some(count) if count > 0 => format!("Notifications ({count})"),
            _ => "Notifications".into(),
        };
        let glyph = text(icons::BELL).font(FA_SOLID).size(16).style(move |_| {
            t_color(if has_unread {
                design_system::ACCENT_ORANGE
            } else {
                design_system::TEXT_SECONDARY
            })
        });
        header_tooltip(
            button(container(glyph).center_x(32).center_y(32))
                .on_press(Message::OpenActivity)
                .padding(0)
                .style(move |_, status| design_system::circle_ctrl_btn_style(true, has_unread, status)),
            label,
        )
    }

    fn view_activity_row<'a>(
        &'a self,
        activity: &'a Activity,
        seen_at: u64,
    ) -> Element<'a, Message> {
        let actor = activity
            .actor
            .as_ref()
            .map(|actor| actor.user())
            .unwrap_or_default();
        let avatar = self.artwork_tile(
            actor.avatar_url.as_deref(),
            actor.id,
            &actor.username,
            44.0,
            true,
        );
        let actor_message = if actor.id > 0 {
            Message::OpenProfile(actor.id)
        } else {
            Message::Noop
        };
        let name = if actor.username.trim().is_empty() {
            "Someone"
        } else {
            clean_username(&actor.username)
        };

        let (glyph, badge_bg) = match activity.kind {
            ActivityKind::TrackLike | ActivityKind::PlaylistLike => (
                icons::HEART,
                Color::from_rgb(0.95, 0.22, 0.35),
            ),
            ActivityKind::TrackRepost | ActivityKind::PlaylistRepost => (
                icons::REPOST,
                design_system::ACCENT_ORANGE,
            ),
            ActivityKind::TrackComment => (
                icons::COMMENTS,
                Color::from_rgb(0.18, 0.60, 0.96),
            ),
            ActivityKind::UserFollow => (
                icons::USER,
                Color::from_rgb(0.18, 0.76, 0.45),
            ),
            _ => (
                icons::BELL,
                Color::from_rgb(0.60, 0.40, 0.88),
            ),
        };

        let badge = container(
            text(glyph)
                .font(FA_SOLID)
                .size(10)
                .style(|_| t_color(Color::WHITE)),
        )
        .center_x(18)
        .center_y(18)
        .style(move |_| container::Style {
            background: Some(Background::Color(badge_bg)),
            border: Border {
                color: Color::from_rgb(0.12, 0.12, 0.14),
                width: 2.0,
                radius: border::Radius::from(999.0),
            },
            ..Default::default()
        });

        let avatar_with_badge = stack![
            avatar,
            container(badge)
                .width(Length::Fixed(44.0))
                .height(Length::Fixed(44.0))
                .align_x(iced::alignment::Horizontal::Right)
                .align_y(iced::alignment::Vertical::Bottom)
        ];

        let header_line = row![
            button(
                text(trunc(name, 32))
                    .size(14)
                    .font(UI_BOLD)
                    .wrapping(text::Wrapping::None)
            )
            .on_press(actor_message.clone())
            .padding(0)
            .style(|_, _| button::Style {
                background: None,
                text_color: design_system::TEXT_PRIMARY,
                ..Default::default()
            }),
            text(activity.action())
                .size(13)
                .wrapping(text::Wrapping::None)
                .style(|_| t_color(design_system::TEXT_SECONDARY)),
        ]
        .spacing(6)
        .align_y(iced::Alignment::Center);

        let mut details = column![header_line].spacing(4).width(Length::Fill);

        if let Some(target) = &activity.target {
            let title = target.track.as_deref().unwrap_or(target).title.trim();
            if !title.is_empty() {
                details = details.push(
                    row![
                        text(icons::COMPACT_DISC).font(FA_SOLID).size(11).style(|_| muted()),
                        text(trunc(title, 80))
                            .size(13)
                            .font(UI_BOLD)
                            .wrapping(text::Wrapping::None)
                            .style(|_| bright()),
                    ]
                    .spacing(6)
                    .align_y(iced::Alignment::Center),
                );
            }
            if let Some(body) = target
                .body
                .as_deref()
                .filter(|body| !body.trim().is_empty())
            {
                details = details.push(
                    container(
                        text(trunc(body, 180))
                            .size(12)
                            .style(|_| t_color(design_system::TEXT_SECONDARY)),
                    )
                    .padding(Padding::from([4, 8]))
                    .style(|_| container::Style {
                        background: Some(Background::Color(design_system::GLASS_BG)),
                        border: Border {
                            color: design_system::BORDER_SUBTLE,
                            width: 1.0,
                            radius: border::Radius::from(6.0),
                        },
                        ..Default::default()
                    }),
                );
            }
        }

        let timestamp =
            time_ago(activity.created_at_timestamp).unwrap_or_else(|| "Just now".into());
        details = details.push(
            text(timestamp)
                .size(12)
                .style(|_| t_color(design_system::TEXT_MUTED)),
        );

        let unread = activity.created_at_timestamp > seen_at;
        let unread_indicator: Element<'_, Message> = if unread {
            container(
                container(horizontal_space())
                    .width(Length::Fixed(8.0))
                    .height(Length::Fixed(8.0))
                    .style(|_| container::Style {
                        background: Some(Background::Color(design_system::ACCENT_ORANGE)),
                        border: Border {
                            radius: border::Radius::from(999.0),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
            )
            .padding(Padding {
                right: 4.0,
                ..Padding::ZERO
            })
            .into()
        } else {
            horizontal_space().width(Length::Fixed(0.0)).into()
        };

        let item = row![
            button(avatar_with_badge)
                .on_press(actor_message)
                .padding(0)
                .style(|_, _| button::Style::default()),
            details,
            unread_indicator,
        ]
        .spacing(14)
        .align_y(iced::Alignment::Center);

        button(item)
            .on_press(Message::OpenActivityItem(
                self.activity.owner.unwrap_or(0),
                Box::new(activity.clone()),
            ))
            .padding([10, 14])
            .width(Length::Fill)
            .style(move |_, status| button::Style {
                background: Some(Background::Color(match status {
                    button::Status::Hovered => design_system::GLASS_HOVER,
                    button::Status::Pressed => design_system::GLASS_ACTIVE,
                    _ if unread => Color::from_rgba(1.0, 0.333, 0.0, 0.05),
                    _ => design_system::GLASS_BG,
                })),
                border: Border {
                    color: if unread {
                        Color::from_rgba(1.0, 0.333, 0.0, 0.30)
                    } else if status == button::Status::Hovered {
                        design_system::BORDER_HOVER
                    } else {
                        design_system::BORDER_SUBTLE
                    },
                    width: 1.0,
                    radius: border::Radius::from(design_system::RADIUS_LG),
                },
                text_color: design_system::TEXT_PRIMARY,
                shadow: Shadow::default(),
            })
            .into()
    }

    pub(super) fn view_activities(&self) -> Element<'_, Message> {
        let ready = self.activity.owner.is_some();
        let seen = self
            .activity
            .owner
            .and_then(|id| self.activity_store.accounts.get(&id));
        let title = row![
            text("Notifications")
                .size(28)
                .font(UI_BOLD)
                .style(|_| bright()),
            horizontal_space(),
            button(text("Mark all as read").size(13).font(UI_BOLD))
                .on_press_maybe(
                    seen.filter(|account| account.latest_cursor.is_some())
                        .and_then(|_| self.activity.owner.map(Message::MarkActivityRead))
                )
                .padding([7, 14])
                .style(|_, status| design_system::secondary_btn_style(status)),
            button(text("Refresh").size(13).font(UI_BOLD))
                .on_press_maybe(
                    (ready && !self.settings.offline_mode && !self.activity.loading)
                        .then_some(Message::RefreshActivity)
                )
                .padding([7, 14])
                .style(|_, status| design_system::secondary_btn_style(status))
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center);
        let filters = row(ActivityFilter::ALL
            .into_iter()
            .filter(|filter| {
                !(*filter == ActivityFilter::Comments && self.settings.disable_comments)
                    && !(*filter == ActivityFilter::Reactions && self.settings.disable_reactions)
            })
            .map(|filter| {
                let selected = self.activity.filter == filter;
                button(text(filter.label()).size(13).font(UI_BOLD))
                    .on_press(Message::ActivityFilterChanged(filter))
                    .padding([6, 14])
                    .style(move |_, status| design_system::pill_chip_style(selected, status))
                    .into()
            }))
        .spacing(8);
        let mut content = column![title, self.h_scrollable(filters)]
            .spacing(16)
            .padding([12, 16]);
        if self.settings.offline_mode {
            content = content.push(
                text("Offline — showing saved notifications")
                    .size(13)
                    .style(|_| dim()),
            );
        }
        if !ready {
            return content
                .push(text("Sign in to see your notifications.").size(15))
                .push(pill_btn("Sign in", ORANGE, Message::LoginStart))
                .into();
        }
        if self.activity.items.is_empty() && self.activity.loading {
            return content.push(self.loading_view()).into();
        }
        if let Some(error) = &self.activity.error {
            let retry = if self.activity.next.is_some() {
                Message::ActivityMore
            } else {
                Message::RefreshActivity
            };
            content = content.push(self.error_view(error, retry));
        } else if self.activity.items.is_empty() {
            content = content.push(
                text(if self.settings.offline_mode {
                    "No saved notifications"
                } else {
                    if self.settings.disable_comments || self.settings.disable_reactions {
                        "Nothing to show with your current preferences"
                    } else {
                        "No notifications here yet"
                    }
                })
                .size(15)
                .style(|_| dim()),
            );
        }
        let seen_at = seen.map(|account| account.seen_at_ms).unwrap_or(0);
        let mut groups: Vec<(&'static str, Vec<&Activity>)> = Vec::new();
        for activity in &self.activity.items {
            let label = day_group_label(activity.created_at_timestamp);
            if let Some((_, list)) = groups.iter_mut().find(|(l, _)| *l == label) {
                list.push(activity);
            } else {
                groups.push((label, vec![activity]));
            }
        }

        for (group_title, activities) in groups {
            let group_header = row![
                text(group_title)
                    .size(13)
                    .font(UI_BOLD)
                    .style(|_| t_color(design_system::TEXT_SECONDARY)),
                container(horizontal_space())
                    .width(Length::Fill)
                    .height(1)
                    .style(|_| container::Style {
                        background: Some(Background::Color(design_system::BORDER_SUBTLE)),
                        ..Default::default()
                    }),
            ]
            .spacing(12)
            .align_y(iced::Alignment::Center);

            let group_items = column(
                activities
                    .into_iter()
                    .map(|activity| self.view_activity_row(activity, seen_at)),
            )
            .spacing(8);

            content = content.push(
                column![group_header, group_items]
                    .spacing(10)
                    .width(Length::Fill),
            );
        }

        if self.activity.loading {
            content = content.push(self.loading_view());
        } else if self.activity.next.is_some() && !self.settings.offline_mode {
            content = content.push(
                container(
                    button(text("Load more").size(13).font(UI_BOLD))
                        .on_press(Message::ActivityMore)
                        .padding([8, 24])
                        .style(|_, status| design_system::secondary_btn_style(status)),
                )
                .width(Length::Fill)
                .align_x(iced::alignment::Horizontal::Center)
                .padding(Padding {
                    top: 8.0,
                    bottom: 16.0,
                    ..Padding::ZERO
                }),
            );
        }
        content.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavify::activity::ActivityPageInfo;
    fn page(ids: &[u64], start: &str, next: Option<&str>) -> ActivityPage {
        ActivityPage {
            activities: ids
                .iter()
                .map(|id| Activity {
                    created_at_timestamp: *id,
                    ..Default::default()
                })
                .collect(),
            page_info: ActivityPageInfo {
                start_cursor: Some(start.into()),
                end_cursor: next.map(str::to_string),
                has_next_page: next.is_some(),
            },
        }
    }
    #[test]
    fn old_account_and_filter_responses_cannot_replace_current_notifications() {
        let mut center = ActivityCenter::default();
        center.reset(Some(7));
        center.begin(ActivityFilter::All, vec![], false);
        let old = center.generation;
        center.begin(ActivityFilter::Likes, vec![], false);
        assert!(center
            .apply(7, old, None, Ok(page(&[1], "one", None)))
            .is_none());
        assert!(center
            .apply(8, center.generation, None, Ok(page(&[2], "two", None)))
            .is_none());
        assert!(center.loading && center.items.is_empty());
        assert!(center
            .apply(7, center.generation, None, Ok(page(&[3], "three", None)))
            .is_some());
        assert_eq!(center.items[0].created_at_timestamp, 3);
    }
    #[test]
    fn notification_paging_deduplicates_and_preserves_failed_cursors_for_retry() {
        let mut center = ActivityCenter::default();
        center.reset(Some(7));
        center.begin(ActivityFilter::All, vec![], false);
        center.apply(
            7,
            center.generation,
            None,
            Ok(page(&[1], "first", Some("next"))),
        );
        center.loading = true;
        center.pending_after = Some("next".into());
        center.visited.insert("next".into());
        center.apply(
            7,
            center.generation,
            Some("next".into()),
            Err("network".into()),
        );
        assert_eq!(center.next.as_deref(), Some("next"));
        assert_eq!(center.items.len(), 1);
        center.loading = true;
        center.apply(
            7,
            center.generation,
            Some("next".into()),
            Ok(page(&[1, 2, 2], "second", None)),
        );
        assert_eq!(center.items.len(), 2);
        assert!(center.next.is_none());
    }
    #[test]
    fn longer_cursor_cycles_stop_without_losing_loaded_items() {
        let mut center = ActivityCenter::default();
        center.reset(Some(7));
        center.begin(ActivityFilter::All, vec![], false);
        center.apply(
            7,
            center.generation,
            None,
            Ok(page(&[1], "first", Some("a"))),
        );
        center.loading = true;
        center.pending_after = Some("b".into());
        center.visited.insert("a".into());
        center.visited.insert("b".into());
        center.apply(
            7,
            center.generation,
            Some("b".into()),
            Ok(page(&[2], "second", Some("a"))),
        );
        assert!(center.next.is_none() && center.error.is_some());
        assert_eq!(center.items.len(), 1);
    }

    #[test]
    fn comment_and_reaction_preferences_apply_to_cached_and_new_notifications() {
        let comment = Activity {
            kind: ActivityKind::TrackComment,
            created_at_timestamp: 1,
            ..Default::default()
        };
        let reaction = Activity {
            kind: ActivityKind::TrackReaction,
            created_at_timestamp: 2,
            ..Default::default()
        };
        let like = Activity {
            kind: ActivityKind::TrackLike,
            created_at_timestamp: 3,
            ..Default::default()
        };
        let mut center = ActivityCenter::default();
        center.reset(Some(7));
        center.begin(
            ActivityFilter::All,
            vec![comment.clone(), reaction.clone(), like.clone()],
            false,
        );
        center.set_visibility(true, true);
        assert_eq!(center.items.len(), 1);
        assert_eq!(center.items[0].kind, ActivityKind::TrackLike);
        let mut response = page(&[], "start", None);
        response.activities = vec![comment, reaction, like];
        center.apply(7, center.generation, None, Ok(response));
        assert_eq!(center.items.len(), 1);
    }
}
