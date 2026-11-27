use super::*;
use iced::widget::{column, row};
use std::collections::HashSet;

#[derive(Debug, Clone, Default)]
pub struct ProfileUsers {
    pub items: Vec<UserMini>,
    pub next: Option<String>,
    pub loaded: bool,
    pub loading: bool,
    pub error: Option<String>,
    generation: u64,
    pending: Option<Option<String>>,
    visited: HashSet<String>,
}

impl ProfileUsers {
    fn begin(&mut self, refresh: bool, retry: bool) -> Option<(u64, Option<String>)> {
        if self.loading || (!retry && self.error.is_some()) {
            return None;
        }
        if refresh {
            self.loaded = false;
            self.next = None;
            self.visited.clear();
        }
        let after = if self.loaded {
            Some(self.next.clone()?)
        } else {
            None
        };
        self.generation = self.generation.wrapping_add(1);
        self.loading = true;
        self.error = None;
        self.pending = Some(after.clone());
        if let Some(cursor) = &after {
            self.visited.insert(cursor.clone());
        }
        Some((self.generation, after))
    }

    fn apply(
        &mut self,
        generation: u64,
        after: Option<String>,
        result: Result<ApiList<UserMini>, String>,
    ) -> bool {
        if !self.loading || self.generation != generation || self.pending.as_ref() != Some(&after) {
            return false;
        }
        self.loading = false;
        self.pending = None;
        match result {
            Err(error) => {
                crate::log!("profile users page failed: {error}");
                if let Some(cursor) = after {
                    self.visited.remove(&cursor);
                }
                self.error = Some(
                    if error.contains("429") {
                        "SoundCloud is limiting requests. Please wait before trying again."
                    } else if error.contains("401") || error.contains("403") {
                        "SoundCloud refused this list. Check your sign-in, then try again."
                    } else {
                        "Couldn't load these users. Check your connection and try again."
                    }
                    .into(),
                );
            }
            Ok(page) => {
                if after.is_none() {
                    self.items.clear();
                }
                let mut known: HashSet<_> = self.items.iter().map(|user| user.id).collect();
                self.items.extend(
                    page.collection
                        .into_iter()
                        .filter(|user| user.id > 0 && known.insert(user.id)),
                );
                self.loaded = true;
                self.next = page.next_href.filter(|cursor| !cursor.trim().is_empty());
                if self
                    .next
                    .as_ref()
                    .is_some_and(|cursor| self.visited.contains(cursor))
                {
                    self.next = None;
                    self.error = Some(
                        "SoundCloud repeated this page. Refresh the list to try again.".into(),
                    );
                }
            }
        }
        true
    }
}

impl ProfileDetail {
    pub(super) fn users(&self, tab: ProfileSubTab) -> Option<&ProfileUsers> {
        match tab {
            ProfileSubTab::Followers => Some(&self.followers_list),
            ProfileSubTab::Following => Some(&self.followings_list),
            _ => None,
        }
    }
    fn users_mut(&mut self, tab: ProfileSubTab) -> Option<&mut ProfileUsers> {
        match tab {
            ProfileSubTab::Followers => Some(&mut self.followers_list),
            ProfileSubTab::Following => Some(&mut self.followings_list),
            _ => None,
        }
    }
}

async fn fetch_profile_users(
    uid: i64,
    tab: ProfileSubTab,
    after: Option<String>,
) -> Result<ApiList<UserMini>> {
    let (api, cid, _) = make_api().await?;
    if let Some(cursor) = after {
        return api.users_next(&cursor, &cid).await;
    }
    match tab {
        ProfileSubTab::Followers => api.user_followers_page(uid, &cid, 50).await,
        ProfileSubTab::Following => api.user_followings_page(uid, &cid, 50).await,
        _ => anyhow::bail!("invalid profile users tab"),
    }
}

fn list_key(tab: ProfileSubTab) -> ListKey {
    if tab == ProfileSubTab::Followers {
        ListKey::ProfileFollowers
    } else {
        ListKey::ProfileFollowing
    }
}

impl App {
    pub(super) fn load_profile_users(
        &mut self,
        uid: i64,
        tab: ProfileSubTab,
        refresh: bool,
        retry: bool,
    ) -> Task<Message> {
        if self.settings.offline_mode || self.tab != Tab::Profile {
            return Task::none();
        }
        let Some(profile) = self
            .profile
            .as_mut()
            .filter(|p| p.id == uid && p.active_tab == tab)
        else {
            return Task::none();
        };
        let Some(users) = profile.users_mut(tab) else {
            return Task::none();
        };
        let Some((generation, after)) = users.begin(refresh, retry) else {
            return Task::none();
        };
        let profile_generation = self.profile_gen;
        let first = after.is_none();
        let requested = after.clone();
        let request = Task::perform(fetch_profile_users(uid, tab, after), move |result| {
            Message::ProfileUsersLoaded(
                uid,
                tab,
                profile_generation,
                generation,
                requested.clone(),
                result.map_err(|e| e.to_string()),
            )
        });
        if first {
            self.list_windows.remove(&list_key(tab));
        }
        if refresh {
            Task::batch([
                request,
                scrollable::snap_to(main_content_scroll_id(), scrollable::RelativeOffset::START),
            ])
        } else {
            request
        }
    }

    pub(super) fn accept_profile_users(
        &mut self,
        uid: i64,
        tab: ProfileSubTab,
        profile_generation: u64,
        generation: u64,
        after: Option<String>,
        result: Result<ApiList<UserMini>, String>,
    ) -> Task<Message> {
        if self.profile_gen != profile_generation {
            return Task::none();
        }
        let Some(users) = self
            .profile
            .as_mut()
            .filter(|p| p.id == uid)
            .and_then(|p| p.users_mut(tab))
        else {
            return Task::none();
        };
        let urls = result
            .as_ref()
            .ok()
            .map(|page| {
                page.collection
                    .iter()
                    .filter_map(|user| user.avatar_url.clone())
                    .collect()
            })
            .unwrap_or_default();
        if users.apply(generation, after, result) {
            Task::perform(fetch_artwork(urls), Message::ArtworkLoaded)
        } else {
            Task::none()
        }
    }

    pub(super) fn view_profile_users<'a>(
        &'a self,
        profile: &'a ProfileDetail,
        tab: ProfileSubTab,
    ) -> Element<'a, Message> {
        let users = profile.users(tab).expect("profile users tab");
        let uid = profile.id;
        let mut content = column![row![
            text(format!("{} loaded", users.items.len()))
                .size(13)
                .style(|_| dim()),
            horizontal_space(),
            button(text("Refresh").size(13))
                .on_press_maybe(
                    (!users.loading && !self.settings.offline_mode)
                        .then_some(Message::ProfileUsersRefresh(uid, tab))
                )
                .padding([7, 12]),
        ]
        .align_y(iced::Alignment::Center)]
        .spacing(12);
        if let Some(error) = &users.error {
            let retry = if users.loaded && users.next.is_none() {
                Message::ProfileUsersRefresh(uid, tab)
            } else {
                Message::ProfileUsersRetry(uid, tab)
            };
            content = content.push(self.error_view(error, retry));
        }
        content =
            content.push(
                self.virtual_rows(list_key(tab), &users.items, 54.0, 6.0, |_, user| {
                    self.user_card(user, 40)
                }),
            );
        if users.loading {
            content = content.push(self.loading_view());
        } else if users.error.is_none() {
            if users.next.is_some() {
                content = content.push(
                    button(text("Load more").size(13))
                        .on_press(Message::ProfileLoadMore(uid, tab))
                        .padding([8, 16]),
                );
            } else if users.loaded {
                content = content.push(
                    text(if users.items.is_empty() {
                        if tab == ProfileSubTab::Followers {
                            "No followers found"
                        } else {
                            "No following users found"
                        }
                    } else {
                        "All available users loaded"
                    })
                    .size(13)
                    .style(|_| dim()),
                );
            }
        }
        content.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(ids: &[i64], next: Option<&str>) -> ApiList<UserMini> {
        ApiList {
            collection: ids
                .iter()
                .map(|id| UserMini {
                    id: *id,
                    username: format!("User {id}"),
                    ..Default::default()
                })
                .collect(),
            next_href: next.map(str::to_string),
        }
    }

    #[test]
    fn profile_users_continue_beyond_fifty_and_merge_duplicate_ids() {
        let mut users = ProfileUsers::default();
        let (generation, after) = users.begin(false, false).unwrap();
        users.apply(
            generation,
            after,
            Ok(page(&(1..=50).collect::<Vec<_>>(), Some("page2"))),
        );
        let (generation, after) = users.begin(false, false).unwrap();
        assert_eq!(after.as_deref(), Some("page2"));
        assert!(users.begin(false, false).is_none());
        users.apply(generation, after, Ok(page(&[0, 50, 51, 52, 52], None)));
        assert_eq!(users.items.len(), 52);
        assert_eq!(users.items.last().unwrap().id, 52);
        assert!(users.loaded && !users.loading && users.next.is_none());
        assert!(users.begin(false, false).is_none());
    }

    #[test]
    fn profile_user_failures_preserve_rows_and_retry_the_same_cursor_only_on_request() {
        let mut users = ProfileUsers::default();
        let (generation, after) = users.begin(false, false).unwrap();
        users.apply(generation, after, Ok(page(&[1], Some("page2"))));
        let (old_generation, after) = users.begin(false, false).unwrap();
        users.apply(old_generation, after, Err("HTTP 429".into()));
        assert_eq!(users.items[0].id, 1);
        assert_eq!(users.next.as_deref(), Some("page2"));
        assert!(users.error.as_ref().unwrap().contains("limiting"));
        assert!(users.begin(false, false).is_none());
        let (generation, after) = users.begin(false, true).unwrap();
        assert_eq!(after.as_deref(), Some("page2"));
        assert!(!users.apply(old_generation, after.clone(), Ok(page(&[99], None))));
        assert!(users.loading);
        users.apply(generation, after, Ok(page(&[2], None)));
        assert!(users.error.is_none());
        assert_eq!(
            users.items.iter().map(|user| user.id).collect::<Vec<_>>(),
            vec![1, 2]
        );
    }

    #[test]
    fn confirmed_empty_lists_are_cached_and_refresh_failure_keeps_previous_rows() {
        let mut users = ProfileUsers::default();
        let (generation, after) = users.begin(false, false).unwrap();
        users.apply(generation, after, Ok(page(&[], None)));
        assert!(users.loaded && users.begin(false, false).is_none());
        users.items = page(&[1], None).collection;
        let (generation, after) = users.begin(true, true).unwrap();
        assert!(after.is_none());
        users.apply(generation, after, Err("connection interrupted".into()));
        assert_eq!(users.items[0].id, 1);
        let (generation, after) = users.begin(false, true).unwrap();
        users.apply(generation, after, Ok(page(&[2], None)));
        assert_eq!(users.items.len(), 1);
        assert_eq!(users.items[0].id, 2);
    }

    #[test]
    fn profile_user_cursor_cycles_stop_and_refresh_can_start_over() {
        let mut users = ProfileUsers::default();
        for (ids, next) in [
            (&[1][..], Some("a")),
            (&[2][..], Some("b")),
            (&[3][..], Some("a")),
        ] {
            let (generation, after) = users.begin(false, false).unwrap();
            users.apply(generation, after, Ok(page(ids, next)));
        }
        assert_eq!(users.items.len(), 3);
        assert!(users.error.is_some() && users.next.is_none());
        assert!(users.begin(false, true).is_none());
        let (generation, after) = users.begin(true, true).unwrap();
        users.apply(generation, after, Ok(page(&[4], Some("a"))));
        assert!(users.error.is_none());
        assert_eq!(users.next.as_deref(), Some("a"));
    }

    #[test]
    fn profile_users_reject_old_same_profile_responses_and_keep_tab_states_independent() {
        let mut app = App::new(Settings::default(), false, Size::new(1100.0, 720.0));
        app.tab = Tab::Profile;
        app.profile_gen = 2;
        app.profile = Some(ProfileDetail {
            id: 7,
            active_tab: ProfileSubTab::Followers,
            ..Default::default()
        });
        let _ = app.load_profile_users(7, ProfileSubTab::Followers, false, false);
        let generation = app.profile.as_ref().unwrap().followers_list.generation;
        let _ = app.accept_profile_users(
            7,
            ProfileSubTab::Followers,
            1,
            generation,
            None,
            Ok(page(&[99], None)),
        );
        assert!(app.profile.as_ref().unwrap().followers_list.loading);
        assert!(app
            .profile
            .as_ref()
            .unwrap()
            .followers_list
            .items
            .is_empty());
        let _ = app.update(Message::ProfileSubTabSelected(ProfileSubTab::Following));
        let _ = app.accept_profile_users(
            7,
            ProfileSubTab::Followers,
            2,
            generation,
            None,
            Ok(page(&[1], None)),
        );
        let profile = app.profile.as_ref().unwrap();
        assert_eq!(profile.followers_list.items[0].id, 1);
        assert!(profile.followings_list.loading && profile.followings_list.items.is_empty());
        let following_generation = profile.followings_list.generation;
        let _ = app.accept_profile_users(
            8,
            ProfileSubTab::Following,
            2,
            following_generation,
            None,
            Err("HTTP 403".into()),
        );
        assert!(app.profile.as_ref().unwrap().followings_list.loading);
        let _ = app.accept_profile_users(
            7,
            ProfileSubTab::Following,
            2,
            following_generation,
            None,
            Ok(page(&[2], None)),
        );
        assert_eq!(app.profile.as_ref().unwrap().followings_list.items[0].id, 2);
    }

    #[test]
    fn reopening_the_same_profile_rejects_earlier_profile_successes_and_failures() {
        let mut app = App::new(Settings::default(), false, Size::new(1100.0, 720.0));
        app.loading_profile = Some(7);
        app.profile_gen = 2;
        app.profile = None;
        let _ = app.update(Message::ProfileLoaded(7, 1, Err("old failure".into())));
        let _ = app.update(Message::ProfileLoaded(
            7,
            1,
            Ok(ProfileDetail {
                id: 7,
                username: "Old profile".into(),
                ..Default::default()
            }),
        ));
        assert!(app.profile.is_none() && app.page_error.is_none());
        assert_eq!(app.loading_profile, Some(7));
        let _ = app.update(Message::ProfileLoaded(
            7,
            2,
            Ok(ProfileDetail {
                id: 7,
                username: "Current profile".into(),
                ..Default::default()
            }),
        ));
        assert_eq!(app.profile.as_ref().unwrap().username, "Current profile");
        assert!(app.loading_profile.is_none());
    }
}
