use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum MembershipWrite {
    Like(i64),
    Repost(i64),
    Follow(i64),
    PlaylistLike(i64),
}

impl Toggle {
    pub(super) fn write_key(self) -> MembershipWrite {
        match self {
            Self::Repost(id, _) => MembershipWrite::Repost(id),
            Self::Follow(id, _) => MembershipWrite::Follow(id),
            Self::PlaylistLike(id, _) => MembershipWrite::PlaylistLike(id),
        }
    }
}

impl App {
    pub(super) fn begin_membership_write(&mut self, key: MembershipWrite) -> Option<(u64, i64)> {
        let id = match key {
            MembershipWrite::Like(id)
            | MembershipWrite::Repost(id)
            | MembershipWrite::Follow(id)
            | MembershipWrite::PlaylistLike(id) => id,
        };
        if id <= 0 {
            return None;
        }
        if self.pending_memberships.contains_key(&key)
            || self.settings.offline_mode
            || !self.state.authenticated
        {
            return None;
        }
        let owner = self
            .state
            .me
            .as_ref()
            .map(|me| me.id)
            .filter(|id| *id > 0)?;
        self.membership_write_gen = self.membership_write_gen.wrapping_add(1);
        let generation = self.membership_write_gen;
        self.pending_memberships.insert(key, (generation, owner));
        Some((generation, owner))
    }
    pub(super) fn finish_membership_write(
        &mut self,
        key: MembershipWrite,
        generation: u64,
    ) -> bool {
        let Some((pending, owner)) = self.pending_memberships.get(&key).copied() else {
            return false;
        };
        if pending != generation {
            return false;
        }
        self.pending_memberships.remove(&key);
        self.state.authenticated && self.state.me.as_ref().map(|me| me.id) == Some(owner)
    }
    pub(super) fn post_track_page_comment(&mut self) -> Task<Message> {
        if self.settings.disable_comments || self.settings.offline_mode {
            return Task::none();
        }
        let Some(owner) = self
            .state
            .me
            .as_ref()
            .filter(|_| self.state.authenticated)
            .map(|me| me.id)
        else {
            self.show_toast("Sign in to post a comment", ToastKind::Info);
            return Task::none();
        };
        let Some(page) = self.track_page.as_ref() else {
            return Task::none();
        };
        let tid = page.track.id;
        if page.track.commentable == Some(false) {
            self.show_toast("Comments are disabled for this track", ToastKind::Info);
            return Task::none();
        }
        let body = page.comment_input.trim().to_string();
        if tid <= 0 || body.is_empty() || self.comment_requests.contains_key(&tid) {
            return Task::none();
        }
        let ts = if self.playing_id == Some(tid) {
            self.pos_ms
        } else {
            0
        };
        self.comment_write_gen = self.comment_write_gen.wrapping_add(1);
        let generation = self.comment_write_gen;
        self.comment_requests
            .insert(tid, (generation, owner, body.clone()));
        self.track_page_comment_pending = true;
        Task::perform(
            do_post_comment(tid, body.clone(), ts, owner),
            move |result| {
                Message::TrackPageCommentPosted(
                    tid,
                    generation,
                    body.clone(),
                    result.map_err(|e| e.to_string()),
                )
            },
        )
    }

    pub(super) fn track_page_comment_finished(
        &mut self,
        tid: i64,
        generation: u64,
        body: String,
        result: Result<(), String>,
    ) -> Task<Message> {
        let Some((pending, owner, submitted)) = self.comment_requests.get(&tid) else {
            return Task::none();
        };
        if *pending != generation || *submitted != body {
            return Task::none();
        }
        let owner = *owner;
        self.comment_requests.remove(&tid);
        self.track_page_comment_pending = self
            .track_page
            .as_ref()
            .is_some_and(|page| self.comment_requests.contains_key(&page.track.id));
        if self.state.me.as_ref().map(|me| me.id) != Some(owner) {
            return Task::none();
        }
        match result {
            Err(error) => {
                crate::log!("track-page comment failed: {error}");
                self.write_failed("Couldn't confirm the comment", &error);
                Task::none()
            }
            Ok(()) => {
                self.show_toast("Comment posted!", ToastKind::Success);
                let Some(page) = self.track_page.as_mut().filter(|page| page.track.id == tid)
                else {
                    return Task::none();
                };
                if page.comment_input.trim() == body {
                    page.comment_input.clear();
                }
                Task::perform(fetch_inspector_comments(tid), move |result| {
                    Message::TrackPageCommentsLoaded(tid, result.map_err(|e| e.to_string()))
                })
            }
        }
    }

    pub(super) fn submit_track_reaction(
        &mut self,
        track: i64,
        second: u64,
        codepoint: String,
        origin: Point,
    ) -> Task<Message> {
        if self.settings.disable_reactions
            || self.settings.offline_mode
            || self.pending_reaction.is_some()
            || track <= 0
            || codepoint.is_empty()
        {
            return Task::none();
        }
        let Some(owner) = self
            .state
            .me
            .as_ref()
            .filter(|_| self.state.authenticated)
            .map(|me| me.id)
        else {
            // Spawn immediate visual burst and floating emoji so user gets instant visual delight
            self.particles.extend(Particle::burst(&codepoint, origin));
            let excess = self.particles.len().saturating_sub(MAX_PARTICLES);
            self.particles.drain(..excess);
            let x_frac = if self.dur_ms > 0 {
                ((second * 1000) as f32 / self.dur_ms as f32).clamp(0.0, 1.0)
            } else {
                0.5
            };
            self.floating.push(FloatingReaction {
                spawned_at: std::time::Instant::now(),
                codepoint,
                x_frac,
                drift: 0.0,
            });
            self.show_toast("Sign in to SoundCloud to sync reactions", ToastKind::Info);
            return Task::none();
        };
        if self.last_posted_reaction.as_ref() == Some(&(track, second, codepoint.clone())) {
            return Task::none();
        }
        if !self.allow_reaction_post() {
            self.show_toast(
                "Reaction limit reached — please wait a moment",
                ToastKind::Info,
            );
            return Task::none();
        }
        self.reaction_write_gen = self.reaction_write_gen.wrapping_add(1);
        let generation = self.reaction_write_gen;
        self.pending_reaction = Some((generation, owner, track, second, codepoint.clone()));
        self.particles.extend(Particle::burst(&codepoint, origin));
        let excess = self.particles.len().saturating_sub(MAX_PARTICLES);
        self.particles.drain(..excess);
        let x_frac = if self.dur_ms > 0 {
            ((second * 1000) as f32 / self.dur_ms as f32).clamp(0.0, 1.0)
        } else {
            0.5
        };
        self.floating.push(FloatingReaction {
            spawned_at: std::time::Instant::now(),
            codepoint: codepoint.clone(),
            x_frac,
            drift: 0.0,
        });
        Task::perform(
            do_add_reaction(track, second, codepoint.clone(), owner),
            move |result| {
                Message::ReactionPosted(generation, track, second, codepoint.clone(), result)
            },
        )
    }

    pub(super) fn track_reaction_finished(
        &mut self,
        generation: u64,
        track: i64,
        second: u64,
        codepoint: String,
        result: Result<(), String>,
    ) -> Task<Message> {
        let Some((pending, owner, pending_track, pending_second, pending_code)) =
            self.pending_reaction.as_ref()
        else {
            return Task::none();
        };
        if *pending != generation
            || *pending_track != track
            || *pending_second != second
            || *pending_code != codepoint
        {
            return Task::none();
        }
        let owner = *owner;
        self.pending_reaction = None;
        if self.state.me.as_ref().map(|me| me.id) != Some(owner) {
            return Task::none();
        }
        match result {
            Err(error) => {
                crate::log!("reaction FAILED: {error}");
                self.action_failed(&error);
            }
            Ok(()) => {
                self.last_posted_reaction = Some((track, second, codepoint.clone()));
                if self.playing_id == Some(track) {
                    let list = self.reactions.entry(second).or_default();
                    let reaction = WaveReaction { second, codepoint };
                    if let Some(existing) = list.last_mut() {
                        *existing = reaction;
                    } else {
                        list.push(reaction);
                    }
                }
                self.show_toast("Reaction added!", ToastKind::Success);
            }
        }
        Task::none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let mut app = App::new(Settings::default(), false, Size::new(1100.0, 720.0));
        app.state.authenticated = true;
        app.state.me = Some(Me {
            id: 7,
            username: "Tester".into(),
            ..Default::default()
        });
        app
    }
    fn page(track: i64, body: &str) -> TrackDetailPage {
        TrackDetailPage {
            track: Track {
                id: track,
                commentable: Some(true),
                ..Default::default()
            },
            related_tracks: vec![],
            comments: vec![],
            likers: vec![],
            reposters: vec![],
            active_tab: TrackSubTab::Comments,
            pending: Default::default(),
            comment_input: body.into(),
        }
    }

    #[test]
    fn refused_comments_keep_drafts_suppress_duplicates_and_allow_explicit_retry() {
        let mut app = app();
        app.track_page = Some(page(42, "Keep this draft"));
        let _ = app.post_track_page_comment();
        let first = app.comment_write_gen;
        let _ = app.post_track_page_comment();
        assert_eq!(app.comment_write_gen, first);
        assert_eq!(
            app.track_page.as_ref().unwrap().comment_input,
            "Keep this draft"
        );
        let _ = app.track_page_comment_finished(
            42,
            first,
            "Keep this draft".into(),
            Err("HTTP 429".into()),
        );
        assert!(!app.track_page_comment_pending);
        assert_eq!(
            app.track_page.as_ref().unwrap().comment_input,
            "Keep this draft"
        );
        let _ = app.post_track_page_comment();
        let second = app.comment_write_gen;
        let _ = app.track_page_comment_finished(42, first, "Keep this draft".into(), Ok(()));
        assert!(app.track_page_comment_pending);
        assert_eq!(
            app.track_page.as_ref().unwrap().comment_input,
            "Keep this draft"
        );
        let _ = app.track_page_comment_finished(42, second, "Keep this draft".into(), Ok(()));
        assert!(!app.track_page_comment_pending);
        assert!(app.track_page.as_ref().unwrap().comment_input.is_empty());
    }

    #[test]
    fn comment_success_does_not_erase_new_text_or_end_another_tracks_request() {
        let mut app = app();
        app.track_page = Some(page(42, "First draft"));
        let _ = app.post_track_page_comment();
        let first = app.comment_write_gen;
        app.track_page.as_mut().unwrap().comment_input = "Next draft".into();
        let _ = app.track_page_comment_finished(42, first, "First draft".into(), Ok(()));
        assert_eq!(app.track_page.as_ref().unwrap().comment_input, "Next draft");
        let _ = app.post_track_page_comment();
        let old = app.comment_write_gen;
        app.track_page = Some(page(43, "Other track"));
        let _ = app.post_track_page_comment();
        let current = app.comment_write_gen;
        let _ = app.track_page_comment_finished(42, old, "Next draft".into(), Ok(()));
        assert!(app.track_page_comment_pending);
        assert_eq!(
            app.track_page.as_ref().unwrap().comment_input,
            "Other track"
        );
        let _ = app.track_page_comment_finished(43, current, "Other track".into(), Ok(()));
        assert!(!app.track_page_comment_pending);
    }

    #[test]
    fn comments_and_reactions_do_not_send_when_signed_out_or_disabled() {
        let mut app = app();
        app.track_page = Some(page(42, "Draft"));
        app.state.authenticated = false;
        let _ = app.post_track_page_comment();
        let _ = app.submit_track_reaction(42, 5, "1F525".into(), Point::ORIGIN);
        assert!(app.comment_requests.is_empty() && app.pending_reaction.is_none());
        app.state.authenticated = true;
        app.settings.disable_comments = true;
        app.settings.disable_reactions = true;
        let _ = app.post_track_page_comment();
        let _ = app.submit_track_reaction(42, 5, "1F525".into(), Point::ORIGIN);
        assert!(app.comment_requests.is_empty() && app.pending_reaction.is_none());
        assert_eq!(app.track_page.as_ref().unwrap().comment_input, "Draft");
    }

    #[test]
    fn reactions_are_cached_only_after_confirmation_and_failure_can_be_retried() {
        let mut app = app();
        app.playing_id = Some(42);
        let _ = app.submit_track_reaction(42, 5, "1F525".into(), Point::ORIGIN);
        let first = app.reaction_write_gen;
        let _ = app.submit_track_reaction(42, 5, "1F525".into(), Point::ORIGIN);
        assert_eq!(app.reaction_write_gen, first);
        assert!(app.reactions.is_empty() && app.last_posted_reaction.is_none());
        let _ = app.track_reaction_finished(first, 42, 5, "1F525".into(), Err("HTTP 429".into()));
        assert!(app.pending_reaction.is_none() && app.reactions.is_empty());
        let _ = app.submit_track_reaction(42, 5, "1F525".into(), Point::ORIGIN);
        let current = app.reaction_write_gen;
        assert!(current > first && app.pending_reaction.is_some());
        let _ = app.track_reaction_finished(first, 42, 5, "1F525".into(), Ok(()));
        assert!(app.pending_reaction.is_some() && app.reactions.is_empty());
        let _ = app.track_reaction_finished(current, 42, 5, "1F525".into(), Ok(()));
        assert_eq!(app.reactions[&5].len(), 1);
        assert_eq!(app.last_posted_reaction, Some((42, 5, "1F525".into())));
    }

    #[test]
    fn old_account_and_track_completions_do_not_change_current_drafts_or_reactions() {
        let mut app = app();
        app.track_page = Some(page(42, "Draft"));
        let _ = app.post_track_page_comment();
        let generation = app.comment_write_gen;
        let _ = app.submit_track_reaction(42, 5, "1F525".into(), Point::ORIGIN);
        let reaction_generation = app.reaction_write_gen;
        app.state.me.as_mut().unwrap().id = 8;
        app.playing_id = Some(43);
        let _ = app.track_page_comment_finished(42, generation, "Draft".into(), Ok(()));
        let _ = app.track_reaction_finished(reaction_generation, 42, 5, "1F525".into(), Ok(()));
        assert_eq!(app.track_page.as_ref().unwrap().comment_input, "Draft");
        assert!(app.reactions.is_empty() && app.last_posted_reaction.is_none());
    }

    #[test]
    fn membership_writes_suppress_duplicates_and_reject_stale_account_results() {
        let mut app = app();
        let key = MembershipWrite::Follow(42);
        let (first, _) = app.begin_membership_write(key).unwrap();
        assert!(app.begin_membership_write(key).is_none());
        assert!(!app.finish_membership_write(key, first.wrapping_sub(1)));
        assert!(app.pending_memberships.contains_key(&key));
        assert!(app.finish_membership_write(key, first));
        let (next, _) = app.begin_membership_write(key).unwrap();
        assert!(!app.finish_membership_write(key, first));
        assert!(app.pending_memberships.contains_key(&key));
        app.state.me.as_mut().unwrap().id = 8;
        assert!(!app.finish_membership_write(key, next));
        assert!(!app.pending_memberships.contains_key(&key));
    }

    #[test]
    fn stale_membership_callbacks_do_not_undo_newer_like_and_follow_intentions() {
        let mut app = app();
        app.pending_memberships
            .insert(MembershipWrite::Like(42), (2, 7));
        app.pending_memberships
            .insert(MembershipWrite::Follow(43), (2, 7));
        app.liked_ids.insert(42);
        app.my_following_ids.insert(43);
        let _ = app.update(Message::TrackLikeDone(
            42,
            1,
            true,
            None,
            Err("HTTP 429".into()),
        ));
        let _ = app.update(Message::ToggleDone(
            Toggle::Follow(43, false),
            1,
            Err("HTTP 429".into()),
        ));
        assert!(app.liked_ids.contains(&42) && app.my_following_ids.contains(&43));
        assert_eq!(app.pending_memberships.len(), 2);
        let _ = app.update(Message::ToggleDone(
            Toggle::Follow(43, false),
            2,
            Err("HTTP 429".into()),
        ));
        assert!(!app.my_following_ids.contains(&43));
        assert!(app
            .pending_memberships
            .contains_key(&MembershipWrite::Like(42)));
    }

    #[test]
    fn waveform_comment_success_keeps_a_new_draft_at_a_different_position() {
        let mut app = app();
        app.dur_ms = 10000;
        app.wave_context_track = Some(42);
        app.wave_context_frac = Some(0.8);
        app.wave_context_comment = "Same text".into();
        app.wave_comment_pending = true;
        app.wave_comment_request = Some((7, 42, 1000, "Same text".into()));
        let _ = app.update(Message::WaveContextPosted(
            7,
            42,
            1000,
            "Same text".into(),
            Ok(()),
        ));
        assert_eq!(app.wave_context_frac, Some(0.8));
        assert_eq!(app.wave_context_comment, "Same text");
        assert!(!app.wave_comment_pending && app.wave_comment_request.is_none());
    }
}
