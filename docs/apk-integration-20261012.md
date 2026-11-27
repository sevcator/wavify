# APK research and Wavify integration - 12 October 2026

Compared Wavify's Rust API and interface code with the supplied SoundCloud
Android APK, then implemented the most useful confirmed gaps. The rebuilt
application is `target/debug/wavify.exe` (development build).

## Implemented

| Area | Gap found | Result |
| --- | --- | --- |
| Notifications | Wavify displayed an activity count without a notification timeline or a saved read cursor. | Added a bell and Notifications page, six filters, actor/target navigation, comment previews, pagination, refresh/retry, and explicit Mark all as read. |
| Notification state | A single count could outlive its account or overwrite a later read action. | Account and request generations reject stale responses. All-feed cursors and up to 200 cached notifications are stored per account in `activities.json`; read markers stay local to this installation. Marking cached items read triggers a new count so newer events retain their badge. |
| Notification interface | Long lists, offline use, missing actors and disabled comments/reactions need predictable behavior. | Virtualized rows, offline cache, deleted-actor fallbacks, preference-aware filtering, duplicate suppression and cursor-cycle detection. Failed pages retain loaded items and can be retried. |
| Playlist details | Owned playlists had no rename, description or visibility editor. | Added Edit playlist with a focused name field, multiline description and Public/Private controls. It loads current ownership/privacy first, enables Save only for valid changes, and preserves the draft on refusal. |
| Playlist ownership | Missing owner data was treated as editable. | Editing and recommendation writes require a positive current account ID matching the playlist owner's numeric ID. Matching names and unknown owners do not grant access. |
| Recommended additions | Add changed the displayed list before the API replied; failures were only logged. | Wait for server confirmation, disable duplicate pending additions, retain the recommendation on failure and show an actionable error. Reload after ambiguous failures to reconcile the server state without resending the write. |
| Playlist reloads | An earlier read of the same playlist could overwrite a newer reload. | Tag playlist reads with generations and reject stale successes/errors, including reads started before a metadata save. |

Metadata saves update title, description and visibility without submitting a
track list. This preserves entries that Wavify cannot hydrate, including private
or unavailable tracks. Local playlist caches keep their existing tracks while
their metadata is updated.

## Evidence from the supplied APK

Manifest: `2026.06.03-release`, version code `358040`.
Input files: `../4/unpacked/com.soundcloud.android/classes6.dex` and
`classes7.dex`, extracted from `../4/com.soundcloud.android.apk`.

| Class/method retained in the DEX | Confirmed contract | Integration |
| --- | --- | --- |
| `activity.feed.api.NotificationsRepository.a` (classes6) | GraphQL `myActivities(input: MyActivitiesInput)`; `first`, optional `after`, optional `typeFilter`; `pageInfo.startCursor/endCursor/hasNextPage`. | Query in `src/api/activities.graphql`, typed models in `src/activity.rs`, UI in `src/ui/activity_view.rs`. |
| `ApiMyActivitiesInput`, notification filter constants (classes6) | `LIKE`, `REPOST`, `COMMENT`, `FOLLOW`, `REACTION`; All omits the filter. | All six selections were verified with production read-only calls. |
| `NotificationsRepository.b`, `ApiActivitiesCountInput` (classes6) | GraphQL `activitiesCount`; `first`, optional `after`. | Unread count uses the saved All-feed start cursor. A read-only probe distinguished start and end cursors: the newest start returned zero newer activities, while the page end retained activity in the count. |
| Notification target models (classes6) | Track/playlist likes and reposts, user follows, timed comments and reactions; avatar/artwork templates contain `{size}`. Comment types are `NEW_COMMENT` and `MENTION`. | Typed optional actor/target fields, image-template expansion and navigation; unknown future activity types remain readable. |
| `DefaultPlaylistOperations.editPlaylistDetails` (classes7) | Edits stored locally and scheduled for synchronization. | Wavify adds a native editor and confirms its direct API update before displaying success. |
| `DefaultPlaylistWithTracksSyncer.syncLocalChanges`, `PlaylistApiUpdateObject`, `ApiEndpoints` (classes7) | Mobile PUT `/playlists/%s`; serialized fields include `track_urns`, `title`, `description`, `public`, `genre`, `tag_list`. | Kept this full-object mobile sync separate from Wavify's metadata-only web/v2 adapter. |

The [official SoundCloud API guide](https://developers.soundcloud.com/docs/api/guide.html#creating-playlists)
documents the public playlist object's `title`, `description` and `sharing`
fields, and its [playlist update example](https://developers.soundcloud.com/docs/api/guide.html#adding-tracks-to-a-playlist)
uses a PUT containing the property to update. Applying this partial-object shape
to Wavify's existing private v2 write adapter is an inference, covered by local
request tests. The public guide does not establish private v2 or mobile write
support; no production metadata write was performed.

DEX SHA-256:

```text
classes6.dex 004BB1301A75073C15E1FC4D69F29C9C1934B959C04A313D44CC0E991386D7F6
classes7.dex E0633163E1B56F4F0232CB887E67BB3A9D2EFEFF9E29942042176BDF8BFCCA06
```

`tools/inspect_apk_contracts.py` makes the selected class disassembly and JSON
annotations reproducible. Its optional Androguard dependency is installed under
the ignored `.tools/apk-reader` directory; no Rust runtime dependency was added.

## Verification

- **125 tests passed, zero failures**: 79 library tests and 46 application tests.
  Two existing library tests are live reachability probes; the remaining 123 are
  local. This pass adds 25 regression tests to the preceding 100-test baseline.
- New tests cover the APK query/filter shape, opaque cursors, malformed/null
  responses, count failures, partial metadata PUTs, refused writes without
  duplicate retries, private track stubs, per-account cache/read markers, stale
  account/filter/page results, ownership, drafts and confirmed recommendation
  additions.
- **37/37 read-only application diagnostics passed**, including all notification
  filters, notification pagination/count and owned-playlist metadata reads.
- **37/37 separate live API checks passed**, including search, discovery,
  social/library reads, history reads and stream resolution.
- Both binaries built successfully. Changed Rust files pass formatting checks.
  Clippy completes without errors; existing style/size warnings and upstream
  wgpu future-compatibility warnings remain.
- Windows startup smoke test: the app created a window, remained responsive,
  authenticated and loaded playlist, library/social and story data. Only the
  process started for this smoke test was stopped afterward.

Reproduce from the project directory:

```powershell
cargo +nightly-x86_64-pc-windows-gnu test --offline --lib --bins
cargo +nightly-x86_64-pc-windows-gnu build --offline --bins
cargo +nightly-x86_64-pc-windows-gnu clippy --offline --lib --bins
.\target\debug\wavify.exe --selftest
.\target\debug\test_all_soundcloud.exe --log apk-integration-live.log
py tools/inspect_apk_contracts.py --dex ../4/unpacked/com.soundcloud.android/classes6.dex --pattern '/activity/feed/api/NotificationsRepository;' --out .tools/notifications.txt
```

Evidence logs are excluded from version control: `apk-integration-tests-final.log`,
`apk-integration-build.log`, `apk-integration-clippy-final.log`,
`apk-integration-selftest.log`, `apk-integration-live.log`, and
`apk-integration-startup.log` with its stderr log. Private response captures and
analysis dependencies remain in ignored `.tools/`, outside the report.

## Candidates identified by the research

| Priority | Candidate | Work still needed |
| --- | --- | --- |
| Done | Complete followers/followings lists on profiles | [Implemented in the follow-up](profile-users-20261012.md): incremental loading, refresh/retry, virtualized rows and stale-profile guards. |
| 2 | Copy playlist | APK `DefaultPlaylistOperations.copyPlaylist` and `/playlists/%s/copy` provide a concrete contract with title and boolean visibility. Add a destination dialog and confirmed creation. |
| 3 | Reorder playlist tracks | Preserve the complete raw ordered IDs, including unavailable entries, and serialize replacement writes through the existing playlist write lock. |
| 4 | Playlist artwork, genre and tags | APK exposes image upload handling (`image_data`) and genre/tag synchronization. Integrate image selection/upload and validate each write payload before adding controls. |

The three numbered candidates remain unimplemented. Live account writes,
interactive sign-in, audible playback and graphical inspection across window
sizes remain unverified. The native computer-use helper was unavailable during
the earlier verification attempt; interface validation here uses compiled
widgets, state regressions and a Windows process/window startup check.
