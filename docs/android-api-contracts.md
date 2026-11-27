# Android API reference

Latest write verification: [account-action API audit](write-audit-20261012.md).
Read checks pass; production writes currently require a completed SoundCloud
browser check, so local contract tests do not establish successful live writes.

See [APK research and integration](apk-integration-20261012.md) for the additional
GraphQL notification/feed/count contracts, playlist metadata sync evidence and
the latest verification results.

Reference: `../4/unpacked/com.soundcloud.android/classes6.dex` and
`classes7.dex`, extracted from SoundCloud `2026.06.03-release`.
Method names below are retained in the APK; short names are R8 names.

| Operation | APK method | Mobile request |
| --- | --- | --- |
| Common headers | `HttpHeaderInterceptor.intercept` | Android `User-Agent`, numeric `App-Version: 358040` (manifest version code) |
| Likes | `DeltaSyncer.c`, `DeltaSyncer.d` | `POST /likes/{tracks,playlists}/{create,delete}`, `{"likes":[{"target_urn":"soundcloud:…"}]}` |
| Repost | `RepostOperations.pushAddRepost` | `POST /reposts/tracks/{urn}`, optional `{"caption":"…"}` |
| Remove repost | `RepostOperations.pushRemoveRepost` | `DELETE /reposts/tracks/{urn}` |
| Follow | `MyFollowingsSyncer.pushFollowing` | `POST /follows/users/{urn}`; `DELETE` to unfollow |
| Create playlist | `DefaultPlaylistOperations.c` | `POST /playlists`, `{"playlist":{"title":"…","public":false},"track_urns":["soundcloud:tracks:…"]}` |
| Append track | `DefaultPlaylistOperations$addTracksToPlaylist$1$1$1.invoke` | `POST /playlists/{urn}/tracks`, `{"urn":"soundcloud:tracks:…"}` (serialized `ApiTrackUrn`) |
| Remove track | `DefaultPlaylistOperations$removeTrackFromPlaylist$1$1.invoke` | `DELETE /playlists/{urn}/tracks/{urn}` |
| Comment | `CommentsRepository.a` | `POST /tracks/{track_urn}/comments`, flat `{"body":"…","track_time":5000}`; responses use `commenter` and `track_time` |
| Read history | `FetchPlayHistoryCommand.playHistory` | `GET /recently-played/tracks`, collection entries with `urn` and `played_at` |
| Clear history | `ClearPlayHistoryCommand.call` | `DELETE /recently-played/tracks/all` |
| Clear contexts | `ClearRecentlyPlayedCommand.call` | `DELETE /recently-played/contexts/all` |

Web API v2 payloads and mobile payloads differ. Keep mobile URNs and
boolean visibility separate from web track objects and `sharing` strings.
The APK confirms history reads and deletion; it does not establish support
for Wavify's existing POST history routes. Those writes must report refusal.
Authentication failures, rate limits, and browser challenges are failures;
an attempted write is not evidence that it succeeded.

## Implementation safeguards

- Mobile and web payloads stay separate; web fallbacks honor the configured client ID.
- OAuth headers and cookies use the same current token. URN-only entities are normalized before decoding.
- A write is retried only after an explicit browser challenge was passed. Rate limits, network errors, server errors, and malformed successful responses never trigger duplicate writes.
- Playlist edits use atomic mobile routes. Web replacement requires a complete raw track list including private/unhydrated IDs. App edits are serialized.
- Failed library pages preserve cached UI flags. External and cyclic collection cursors are rejected.
- History rejection and partial clear/sync failures are reported accurately. Full tracks and URN stubs retain server order.
- HLS masters, initialization segments, and relative media URLs are resolved before playback.

## Verification

Local mock regressions: 53 passed, including 32 new API regressions. No SoundCloud account changes:

```powershell
cargo test --offline --lib -- --skip test_live_probe --skip test_reachability_cache_invalidation
cargo check --offline --lib --bins
```

The skipped tests are existing live network probes, not API contract tests.
The live diagnostic defaults to read-only and exits unsuccessfully on failures:

```powershell
cargo run --bin test_all_soundcloud -- --log api-live-verification.log
```

Only explicitly passing `--writes` enables visible account mutations. No live write
checks were performed for this repair. The read-only production probe failed during
Windows Schannel/SSPI TLS setup (`SEC_E_NO_CREDENTIALS`), before any HTTP response.
A separate TLS client reached the mobile host. Certificate verification was not disabled.
A Rustls backend was evaluated but not retained: this machine's GCC lacks `cc1`,
required by its cryptographic dependency. The original TLS backend remains in use.
