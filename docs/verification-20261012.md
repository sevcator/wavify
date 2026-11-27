# Wavify repair and verification — 12 October 2026

Follow-up: [APK research and integration](apk-integration-20261012.md) adds a
notification timeline, saved per-account read cursors and playlist editing, and
reports the newer 125-test verification. The results below record the earlier
repair pass; its final activity-badge limitation is superseded by that follow-up.

Fixed reproducible API, sign-in, playback, and interface state bugs. The final
build is `target/debug/wavify.exe`. This is a development build, not an installer.

## Changes

| Area | Failure | Result |
| --- | --- | --- |
| Repost and following IDs | Repost requests with `limit=5000` returned HTTP 400 in production. | Use 200-item pages and follow all collection cursors. Live repost reads now pass. |
| Pagination | Relative cursors could not be loaded; missing client IDs broke subsequent pages; locale parameters were duplicated. | Resolve cursors against the returning page, retain its client ID, normalize empty cursors, and reject external origins. Nested mobile profile collections are covered too. |
| Reposted library | Relative cursors failed; cyclic or malformed responses could silently produce incomplete lists. | Use the same complete, validated collection reader as membership lists. |
| HLS playback | Playlists without `.m3u8` in their URL could reach the audio decoder. Mobile HLS fallback omitted authentication. | Identify HLS from transcoding metadata, resolve media segments, authenticate mobile API requests, and keep credentials off unrelated CDN origins. Progressive fallback accepts progressive transcodings only. |
| Sign-in | One embedded flow hashed Basic credentials; the protocol callback exchanged codes with the site callback URI. | Share correct Base64 Basic credentials and use `sc://auth` for app callback exchanges. Parse and decode real callback query parameters, and retain pending PKCE data when exchange fails. |
| Search interface | Delayed autocomplete could reopen a cleared, submitted, or dismissed search. Old pagination survived a new search, and duplicate tracks or repeated cursors were accepted. | Invalidate old suggestions and pagination; suppress suggestions offline; deduplicate pages and stop repeated cursors. |
| Track interface | A failed request for a previous track could clear the current track's loading state. | Tag both successful and failed comment/detail requests with their requested track ID. |
| Activity badge | Production returned HTTP 400 because `cursor` was missing; failed refreshes were converted to zero. | Supply the initial cursor, expose counting since a supplied timeline cursor, and preserve the last successful count on failure. |
| Diagnostics | `--selftest` returned success despite logged failures, and its search ID helper always returned zero. | Count passed/failed checks, return a failing exit status when any check fails, and report actual search IDs. Added mobile profile, autocomplete, and activity-count checks. |

The pagination and OAuth corrections agree with the
[SoundCloud API guide](https://developers.soundcloud.com/docs/api/guide.html).
Private mobile/v2 behavior was also checked with local mocks and live read-only
requests; the public API guide does not document every private endpoint.

## Verification

- Baseline: 79 local tests passed before changes. New regressions reproduced six
  API/playback failures before their fixes; live requests separately reproduced
  the oversized repost page and missing activity cursor failures.
- Added 19 regression tests. Final full test run: **100 passed, zero failed**,
  including the two existing live reachability probes.
- Final development build succeeded for both binaries.
- Changed Rust files pass `rustfmt --check`.
- Clippy completed without errors. Existing style/size warnings and upstream
  `wgpu` future-compatibility warnings remain.
- Live API diagnostic: **37/37 checks passed**, covering identity, search,
  discovery, pagination, metadata, audio resolution and CDN reads, radio,
  artist/social reads, library membership, history reads, and snippet streams.
- Expanded final application self-test: **28/28 checks passed**, including
  mobile profiles, autocomplete, activity counts, complete liked tracks, and
  GraphQL reaction reads.
- Windows startup smoke test: the process remained responsive and loaded Home,
  library, playlists, followings, stories, and membership flags. The smoke-test
  process was stopped after verification.

Reproduce from the project directory with the installed GNU nightly toolchain:

```powershell
cargo +nightly-x86_64-pc-windows-gnu test --offline --lib --bins
cargo +nightly-x86_64-pc-windows-gnu build --offline --bins
cargo +nightly-x86_64-pc-windows-gnu clippy --offline --lib --bins
.\target\debug\test_all_soundcloud.exe --log api-live-verification.log
.\target\debug\wavify.exe --selftest
```

Local evidence: `test-verification-20261012.log`,
`api-live-verification-fixed-20261012.log`,
`selftest-verification-20261012.log`, and `startup-smoke-final-20261012.log`
with its corresponding stderr log. These logs are excluded from version control.

## Limits

No live likes, follows, reposts, comments, reactions, playlist edits, or history
deletions were performed. Write behavior was checked with local mock regressions.
Interactive sign-in, YouTube Music playback, audible playback, installer/update
installation, and visual inspection across window sizes remain unverified.
The Windows computer-use helper could not connect to its native pipe after
retry and reinitialization; interface verification used state tests and startup
checks instead.

The activity badge currently counts from the initial timeline cursor (`0`);
Wavify has no notification timeline supplying a persisted last-viewed cursor.
This count is not proof that every returned activity is unread.
