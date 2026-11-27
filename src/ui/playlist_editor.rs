use super::*;
use iced::widget::{column, row, text_editor};

fn editor_name_id() -> text_input::Id {
    text_input::Id::new("playlist-editor-name")
}

fn playlist_error(error: &str, saving: bool) -> String {
    if error.contains("429") {
        "SoundCloud's action limit was reached. Please wait before trying again.".into()
    } else if error.contains("account changed") {
        "Your account changed. Close and reopen this playlist.".into()
    } else if error.contains("401") || error.contains("403") || error.contains(BROWSER_CHECK) {
        "SoundCloud refused this request. Check your sign-in in Settings, then try again.".into()
    } else if saving {
        "The change couldn't be confirmed. Check your connection and try again.".into()
    } else {
        "Couldn't load the playlist details. Check your connection and try again.".into()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistEdits {
    pub id: i64,
    pub title: String,
    pub description: String,
    pub sharing: String,
}

#[derive(Debug)]
pub(super) struct PlaylistEditor {
    pub owner: i64,
    pub id: i64,
    pub generation: u64,
    pub title: String,
    pub description: text_editor::Content,
    pub sharing: Option<String>,
    pub loading: bool,
    pub saving: bool,
    pub error: Option<String>,
    original: Option<PlaylistEdits>,
}

impl PlaylistEditor {
    fn new(owner: i64, id: i64, generation: u64) -> Self {
        Self {
            owner,
            id,
            generation,
            title: String::new(),
            description: text_editor::Content::new(),
            sharing: None,
            loading: true,
            saving: false,
            error: None,
            original: None,
        }
    }

    pub(super) fn ready(&self) -> bool {
        !self.loading && !self.saving && self.original.is_some()
    }

    fn description_text(&self) -> String {
        let mut text = self.description.text();
        // iced adds one final line terminator when exporting its editor buffer.
        // Remove that terminator while preserving user-authored trailing lines.
        if text.ends_with('\n') {
            text.pop();
        }
        text
    }

    pub(super) fn loaded(&mut self, playlist: Result<Playlist, String>) {
        self.loading = false;
        self.original = None;
        match playlist {
            Ok(playlist) if playlist.id == self.id && owned_by(&playlist, Some(self.owner)) => {
                let Some(sharing) = playlist.visibility() else {
                    self.error = Some("SoundCloud did not return this playlist's visibility. Retry loading its details.".into());
                    return;
                };
                self.sharing = Some(sharing.into());
                self.title = playlist.title.clone();
                self.description = text_editor::Content::with_text(
                    playlist.description.as_deref().unwrap_or_default(),
                );
                self.original = Some(PlaylistEdits {
                    id: self.id,
                    title: self.title.trim().into(),
                    description: self.description_text(),
                    sharing: sharing.into(),
                });
                self.error = None;
            }
            Ok(_) => self.error = Some("Only your own playlists can be edited.".into()),
            Err(error) => {
                crate::log!("playlist metadata read failed: {error}");
                self.error = Some(playlist_error(&error, false));
            }
        }
    }

    pub(super) fn changes(&self) -> Option<PlaylistEdits> {
        if !self.ready() || self.title.trim().is_empty() {
            return None;
        }
        let edits = PlaylistEdits {
            id: self.id,
            title: self.title.trim().into(),
            description: self.description_text(),
            sharing: self.sharing.clone()?,
        };
        (self.original.as_ref() != Some(&edits)).then_some(edits)
    }
}

async fn fetch_editor_playlist(owner: i64, id: i64) -> Result<Playlist> {
    let (api, cid, auth) = make_api().await?;
    let access = auth.access().await?;
    if api.me(&access).await?.id != owner {
        anyhow::bail!("SoundCloud account changed; reopen the editor");
    }
    api.playlist_metadata(id, &cid).await
}

async fn save_editor_playlist(owner: i64, edits: PlaylistEdits) -> Result<()> {
    let (api, _, auth) = make_api().await?;
    let access = auth.access().await?;
    if api.me(&access).await?.id != owner {
        anyhow::bail!("SoundCloud account changed; reopen the editor");
    }
    api.update_playlist_details(
        &access,
        edits.id,
        &edits.title,
        &edits.description,
        &edits.sharing,
    )
    .await
}

async fn add_recommended_track(owner: i64, playlist: i64, track: i64) -> Result<()> {
    let _serial = PLAYLIST_WRITES.lock().await;
    let (api, _, auth) = make_api().await?;
    let access = auth.access().await?;
    if api.me(&access).await?.id != owner {
        anyhow::bail!("SoundCloud account changed; reopen the playlist");
    }
    api.add_track_to_playlist(&access, playlist, track).await
}

impl App {
    pub(super) fn add_playlist_recommendation(
        &mut self,
        playlist: i64,
        track_id: i64,
    ) -> Task<Message> {
        if self.settings.offline_mode
            || !self.can_edit_playlist(playlist)
            || self.recommended_adds.contains_key(&(playlist, track_id))
            || !self
                .current_playlist
                .as_ref()
                .is_some_and(|page| page.id == playlist)
        {
            return Task::none();
        }
        let Some(track) = self
            .playlist_recommended
            .iter()
            .find(|track| track.id == track_id)
            .cloned()
        else {
            return Task::none();
        };
        if self
            .current_playlist
            .as_ref()
            .is_some_and(|page| page.tracks.iter().any(|track| track.id == track_id))
        {
            return Task::none();
        }
        let owner = self.state.me.as_ref().unwrap().id;
        self.recommended_add_gen = self.recommended_add_gen.wrapping_add(1);
        let generation = self.recommended_add_gen;
        self.recommended_adds
            .insert((playlist, track_id), (owner, generation, track));
        Task::perform(
            add_recommended_track(owner, playlist, track_id),
            move |result| {
                Message::RecommendedTrackAdded(
                    owner,
                    generation,
                    playlist,
                    track_id,
                    result.map_err(|error| error.to_string()),
                )
            },
        )
    }

    pub(super) fn playlist_recommendation_finished(
        &mut self,
        owner: i64,
        generation: u64,
        playlist: i64,
        track_id: i64,
        result: Result<(), String>,
    ) -> Task<Message> {
        if self
            .recommended_adds
            .get(&(playlist, track_id))
            .map(|(user, pending, _)| (*user, *pending))
            != Some((owner, generation))
        {
            return Task::none();
        }
        let (_, _, track) = self.recommended_adds.remove(&(playlist, track_id)).unwrap();
        if self.state.me.as_ref().map(|me| me.id) != Some(owner) {
            return Task::none();
        }
        if let Err(error) = result {
            crate::log!("playlist recommendation add failed: {error}");
            self.write_failed(
                "Couldn't confirm this track was added",
                &playlist_error(&error, true),
            );
            let mut tasks = vec![self.fetch_playlists_task()];
            if self.tab == Tab::Playlist
                && self
                    .current_playlist
                    .as_ref()
                    .is_some_and(|page| page.id == playlist)
            {
                let urn = self.current_playlist.as_ref().unwrap().id_or_urn.clone();
                tasks.push(self.update(Message::OpenPlaylist(urn)));
            }
            return Task::batch(tasks);
        }
        if let Some(page) = self
            .current_playlist
            .as_mut()
            .filter(|page| page.id == playlist)
        {
            if !page.tracks.iter().any(|existing| existing.id == track_id) {
                page.tracks.push(track);
                page.track_count += 1;
            }
            self.playlist_recommended
                .retain(|track| track.id != track_id);
            self.refresh_playlist_search();
        }
        self.playlists_gen = self.playlists_gen.wrapping_add(1);
        self.show_toast("Added to playlist", ToastKind::Success);
        let mut tasks = vec![self.fetch_playlists_task()];
        if self.tab == Tab::Playlist
            && self
                .current_playlist
                .as_ref()
                .is_some_and(|page| page.id == playlist)
        {
            let urn = self.current_playlist.as_ref().unwrap().id_or_urn.clone();
            tasks.push(self.update(Message::OpenPlaylist(urn)));
        }
        Task::batch(tasks)
    }

    pub(super) fn can_edit_playlist(&self, id: i64) -> bool {
        let Some(owner) = self
            .state
            .me
            .as_ref()
            .filter(|_| self.state.authenticated)
            .map(|me| me.id)
            .filter(|id| *id > 0)
        else {
            return false;
        };
        id > 0
            && (self
                .my_playlists
                .iter()
                .any(|playlist| playlist.id == id && owned_by(playlist, Some(owner)))
                || self.current_playlist.as_ref().is_some_and(|playlist| {
                    playlist.id == id
                        && playlist.author_id == Some(owner)
                        && !is_system_playlist(&playlist.id_or_urn)
                }))
    }

    pub(super) fn open_playlist_editor(&mut self, id: i64) -> Task<Message> {
        if self.settings.offline_mode
            || self
                .playlist_editor
                .as_ref()
                .is_some_and(|editor| editor.saving)
        {
            return Task::none();
        }
        if !self.can_edit_playlist(id) {
            self.show_toast("Only your own playlists can be edited", ToastKind::Info);
            return Task::none();
        }
        self.close_page_menu();
        self.playlist_edit_gen = self.playlist_edit_gen.wrapping_add(1);
        let generation = self.playlist_edit_gen;
        let owner = self.state.me.as_ref().unwrap().id;
        self.playlist_editor = Some(PlaylistEditor::new(owner, id, generation));
        Task::perform(fetch_editor_playlist(owner, id), move |result| {
            Message::PlaylistEditLoaded(generation, result.map_err(|error| error.to_string()))
        })
    }

    pub(super) fn accept_editor_details(
        &mut self,
        generation: u64,
        result: Result<Playlist, String>,
    ) -> Task<Message> {
        if let Some(editor) = self.playlist_editor.as_mut().filter(|editor| {
            editor.loading
                && editor.generation == generation
                && self.state.me.as_ref().map(|me| me.id) == Some(editor.owner)
        }) {
            editor.loaded(result);
            if editor.ready() {
                return text_input::focus(editor_name_id());
            }
        }
        Task::none()
    }

    pub(super) fn save_playlist_editor(&mut self) -> Task<Message> {
        if self.settings.offline_mode {
            return Task::none();
        }
        let Some(editor) = self.playlist_editor.as_mut() else {
            return Task::none();
        };
        let Some(edits) = editor.changes() else {
            return Task::none();
        };
        if self.state.me.as_ref().map(|me| me.id) != Some(editor.owner) {
            return Task::none();
        }
        editor.saving = true;
        editor.error = None;
        let owner = editor.owner;
        let generation = editor.generation;
        Task::perform(save_editor_playlist(owner, edits.clone()), move |result| {
            Message::PlaylistEdited(
                owner,
                generation,
                edits.clone(),
                result.map_err(|error| error.to_string()),
            )
        })
    }

    pub(super) fn cancel_playlist_editor(&mut self) -> Task<Message> {
        if !self
            .playlist_editor
            .as_ref()
            .is_some_and(|editor| editor.saving)
        {
            self.playlist_edit_gen = self.playlist_edit_gen.wrapping_add(1);
            self.playlist_editor = None;
        }
        Task::none()
    }

    pub(super) fn playlist_edit_finished(
        &mut self,
        owner: i64,
        generation: u64,
        edits: PlaylistEdits,
        result: Result<(), String>,
    ) -> Task<Message> {
        if self.state.me.as_ref().map(|me| me.id) != Some(owner)
            || self
                .playlist_editor
                .as_ref()
                .map(|editor| (editor.generation, editor.id))
                != Some((generation, edits.id))
        {
            return Task::none();
        }
        if let Err(error) = result {
            if let Some(editor) = self.playlist_editor.as_mut() {
                editor.saving = false;
                crate::log!("playlist metadata save failed: {error}");
                editor.error = Some(playlist_error(&error, true));
            }
            return Task::none();
        }
        self.apply_playlist_edits(&edits);
        self.playlist_editor = None;
        self.playlists_gen = self.playlists_gen.wrapping_add(1);
        self.refresh_library_search();
        self.refresh_playlist_search();
        self.save_offline_store();
        self.show_toast("Playlist updated", ToastKind::Success);
        let refresh = self.tab == Tab::Playlist
            && self
                .current_playlist
                .as_ref()
                .is_some_and(|playlist| playlist.id == edits.id);
        if self
            .loading_playlist
            .as_ref()
            .is_some_and(|urn| parse_trailing_id(urn) == edits.id)
        {
            self.playlist_page_gen = self.playlist_page_gen.wrapping_add(1);
            self.loading_playlist = None;
        }
        if refresh {
            let urn = self.current_playlist.as_ref().unwrap().id_or_urn.clone();
            return self.update(Message::OpenPlaylist(urn));
        }
        Task::none()
    }

    pub(super) fn apply_playlist_edits(&mut self, edits: &PlaylistEdits) {
        fn update(playlist: &mut Playlist, edits: &PlaylistEdits) {
            if playlist.id == edits.id {
                playlist.title = edits.title.clone();
                playlist.description = Some(edits.description.clone());
                playlist.sharing = Some(edits.sharing.clone());
                playlist.public = Some(edits.sharing == "public");
            }
        }
        for playlist in self
            .my_playlists
            .iter_mut()
            .chain(&mut self.liked_playlists)
            .chain(&mut self.search.playlists)
            .chain(&mut self.offline_store.my_playlists)
            .chain(&mut self.offline_store.liked_playlists)
        {
            update(playlist, edits);
        }
        if let Some(profile) = self.profile.as_mut() {
            for playlist in &mut profile.playlists {
                update(playlist, edits);
            }
        }
        for playlist in self
            .current_playlist
            .iter_mut()
            .chain(&mut self.offline_store.playlists)
        {
            if playlist.id == edits.id {
                playlist.title = edits.title.clone();
                playlist.description = Some(edits.description.clone());
                playlist.sharing = Some(edits.sharing.clone());
            }
        }
        for section in &mut self.home {
            if let HomeShelf::Playlists(playlists) = &mut section.shelf {
                for playlist in playlists {
                    if parse_trailing_id(&playlist.id_or_urn) == edits.id
                        && !is_system_playlist(&playlist.id_or_urn)
                    {
                        playlist.title = edits.title.clone();
                    }
                }
            }
        }
    }

    pub(super) fn view_playlist_editor<'a>(
        &'a self,
        editor: &'a PlaylistEditor,
    ) -> Element<'a, Message> {
        let mut name = text_input("Playlist name", &editor.title)
            .id(editor_name_id())
            .padding(10)
            .size(16);
        let mut description = text_editor(&editor.description)
            .placeholder("Add a description")
            .height(120)
            .padding(10)
            .size(14);
        if editor.ready() {
            name = name
                .on_input(Message::PlaylistEditTitle)
                .on_submit(Message::SavePlaylistEdit);
            description = description.on_action(Message::PlaylistEditDescription);
        }
        let visibility = row([true, false].into_iter().map(|public| {
            let selected =
                editor.sharing.as_deref() == Some(if public { "public" } else { "private" });
            button(text(if public { "Public" } else { "Private" }).size(14))
                .on_press_maybe(
                    editor
                        .ready()
                        .then_some(Message::PlaylistEditSharing(public)),
                )
                .padding([8, 18])
                .style(move |_, status| button::Style {
                    background: Some(Background::Color(if selected {
                        ORANGE
                    } else if status == button::Status::Hovered {
                        BG_HOVER
                    } else {
                        BG_ELEV
                    })),
                    text_color: if selected { Color::BLACK } else { TEXT },
                    border: round(18.0),
                    ..Default::default()
                })
                .into()
        }))
        .spacing(8);
        let mut body = column![text("Edit playlist").size(24).font(UI_BOLD).style(|_| bright()), text("Name").size(13).style(|_| dim()), name, text("Description").size(13).style(|_| dim()), description, text("Visibility").size(13).style(|_| dim()), visibility, text("Public playlists appear on your profile. Private playlists are available through their private link.").size(12).style(|_| dim())].spacing(10);
        if editor.loading {
            body = body.push(self.loading_view());
        }
        if let Some(error) = &editor.error {
            body = body.push(text(error.clone()).size(13).style(|_| t_color(DANGER_RED)));
            if editor.original.is_none() {
                body = body.push(pill_btn(
                    "Retry details",
                    ORANGE,
                    Message::EditPlaylist(editor.id),
                ));
            }
        }
        body = body.push(
            row![
                horizontal_space(),
                button(text("Cancel").size(14))
                    .on_press_maybe((!editor.saving).then_some(Message::CancelPlaylistEdit))
                    .padding([9, 18]),
                button(text(if editor.saving { "Saving…" } else { "Save" }).size(14))
                    .on_press_maybe(
                        (editor.changes().is_some() && !self.settings.offline_mode)
                            .then_some(Message::SavePlaylistEdit)
                    )
                    .padding([9, 18])
            ]
            .spacing(8),
        );
        let card = mouse_area(
            container(self.v_scrollable(body).height(Length::Shrink))
                .padding(24)
                .width(Length::Fixed(500.0))
                .max_width((self.window_size.width - 24.0).max(64.0))
                .max_height((self.window_size.height - 24.0).max(64.0))
                .style(|_| panel(BG_CARD, 12.0)),
        )
        .on_press(Message::Noop)
        .on_scroll(|_| Message::Noop);
        let backdrop = button(
            container(horizontal_space())
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .on_press(if editor.saving {
            Message::Noop
        } else {
            Message::CancelPlaylistEdit
        })
        .padding(0)
        .style(|_, _| button::Style {
            background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.7))),
            ..Default::default()
        });
        let backdrop = mouse_area(backdrop).on_scroll(|_| Message::Noop);
        stack(vec![
            backdrop.into(),
            container(card)
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .into(),
        ])
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn owned(sharing: Option<&str>) -> Playlist {
        Playlist {
            id: 9,
            title: "Before".into(),
            description: Some("First line\nSecond line".into()),
            sharing: sharing.map(str::to_string),
            user: Some(UserMini {
                id: 7,
                ..Default::default()
            }),
            ..Default::default()
        }
    }
    #[test]
    fn editor_preserves_visibility_and_multiline_descriptions_until_changed() {
        let mut editor = PlaylistEditor::new(7, 9, 1);
        editor.loaded(Ok(owned(Some("private"))));
        assert!(editor.ready() && editor.changes().is_none());
        editor.title = " After ".into();
        let edits = editor.changes().unwrap();
        assert_eq!(edits.title, "After");
        assert_eq!(edits.description, "First line\nSecond line");
        assert_eq!(edits.sharing, "private");
        editor.saving = true;
        assert!(editor.changes().is_none());
    }
    #[test]
    fn unknown_visibility_missing_ownership_and_empty_titles_cannot_be_saved() {
        let mut editor = PlaylistEditor::new(7, 9, 1);
        editor.loaded(Ok(owned(None)));
        assert!(!editor.ready());
        let mut other = owned(Some("public"));
        other.user = None;
        editor.loaded(Ok(other));
        assert!(editor.changes().is_none());
        editor.loaded(Ok(owned(Some("public"))));
        editor.title = " ".into();
        assert!(editor.changes().is_none());
    }
}
