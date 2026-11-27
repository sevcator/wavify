# Account-action API audit - 12 October 2026

**Live writes are not fully verified.** SoundCloud accepted the read checks but
rejected creation of the temporary private playlist with HTTP 403 and a browser
security-check request. Creation did not return a playlist ID, so dependent
playlist write checks were skipped. The interactive check remained unfinished;
only its verification-owned window was stopped. No test playlist was created.

## Fixes made

| Area | Failure found | Correction |
| --- | --- | --- |
| Reaction writes | Any GraphQL `data` object was accepted, including a missing/null mutation result or a different target. | Require `upsertInteraction.targetUrn` to match the requested second. A regression test reproduced the false success before the fix. |
| Reaction reads | Missing `targetInteractions` silently became an empty result. | Require a valid collection; an invalid response is an error. |
| Reaction interface | Reactions were inserted into the cache before acknowledgement; a failed reaction remained suppressed as a duplicate. | Update the cache only after confirmation, serialize pending submissions and permit retry after refusal. Tag replies by request, account and track. |
| Track-page comments | Posting cleared the draft immediately; replies could end a different track's pending request or refresh the wrong page. | Retain the draft until confirmation. Guard duplicate submissions and stale replies; clear only the submitted text, preserving newer edits. Workers verify the account before posting. |
| Waveform comments | A successful older comment could close a new panel at another position or clear newer text. | Match the account, submitted body, track and position before updating the panel. |
| Likes, follows and reposts | Rapid clicks could overlap, letting an earlier failure undo a later intention. | Reserve each pending membership action, tag its response and reject stale/account-mismatched completions. Workers verify the expected account. |
| Playlist picker | Success messages appeared before server acknowledgement; a multi-step save fetched credentials separately for its steps. | Display a saving state first; show success after confirmation. Use one verified account session throughout a batch and keep like/repost request guards consistent with other controls. |
| Invalid writes | Several methods sent empty authentication or nonpositive entity IDs to the server. | Validate credentials and IDs before network access. |
| Browser check | An unanswered check could keep the API action waiting indefinitely. | Coordinate checks across mobile/web writes, apply a five-minute total budget, terminate/reap only the spawned check child on timeout and return a failure so the action can be retried. |

## Verification results

| Check | Result | What it establishes |
| --- | --- | --- |
| Full tests | **151 passed, zero failed** (91 library, 60 application) | 149 local regressions plus the two existing live reachability probes. This adds 16 tests to the preceding 135-test baseline. |
| Thirteen account-write methods | Local success/refusal/invalid-input/rate-limit/server-error cases passed | Comments and deletion, track/playlist likes and unlikes, follows/unfollows, reposts/unreposts, playlist additions/removals/deletion. Mock success confirms request/response handling, not production write permission. |
| Other local write coverage | Passed | Creation, metadata-only edits, GraphQL reactions, history refusal/partial cleanup, raw private track stubs and complete guarded playlist replacement. |
| App diagnostic | **41/41 read-only checks passed** | Authentication, notifications, social pagination, metadata, library, comments/reactions and stream resolution. |
| Separate live diagnostic with private writes enabled | **37 passed, 1 failed** | All 37 reads passed. The private fixture creation failed with HTTP 403/browser-check required. Subsequent private writes were skipped and remain unverified. |
| Build, formatting, Clippy | Passed | Both binaries compile; changed files are formatted. Existing style/size and upstream wgpu warnings remain. |
| Startup smoke | Passed | The patched app created a window, remained responsive and loaded authenticated playlist/following/story data. Graphical interaction with the new state handling remains unverified. |

The write matrix checks all 13 methods against HTTP 429, 500 and 502 without
resending the failed write; it also checks refusal on both configured routes.
Existing regressions separately cover malformed successful creation/comment
responses and preservation of unavailable tracks. New Windows process tests
confirm successful/cancelled exit handling and that a timed-out check child is
terminated and reaped.

Successful live comments, track likes, follows, reposts, reactions, playlist
creation/addition/removal/editing/deletion and history writes are **not established
by this pass**. The private fixture could not be created, and the public/social
write mode was not run. No global “100% working” claim is supported by these
results.

## Finish live verification

The diagnostic now supports a private fixture with read-back checks after each
change and cleanup even when an intermediate check fails. Its scope is creation
of one uniquely named private playlist, adding/removing a track, metadata editing,
liking/unliking that owned fixture and deletion verified with HTTP 404. It does
not retry a write when its read-back fails.

To open a fresh browser check and run that verification from the project folder:

```powershell
.\target\debug\test_all_soundcloud.exe --private-writes --interactive-check --log write-audit-live-after-check.log
```

Complete SoundCloud's normal browser check when its window opens. An unfinished
or rejected check is a failed check, never evidence of a successful write. Live
comment/follow/repost testing additionally needs deliberate test targets because
those actions can notify other accounts; the private fixture does not verify them.

Other reproducible checks:

```powershell
cargo +nightly-x86_64-pc-windows-gnu test --offline --lib --bins
cargo +nightly-x86_64-pc-windows-gnu build --offline --bins
cargo +nightly-x86_64-pc-windows-gnu clippy --offline --lib --bins
.\target\debug\wavify.exe --selftest
```

Current development build: `target/debug/wavify.exe`.
Ignored evidence logs: `write-audit-reproduction.log`, `write-audit-tests.log`,
`write-audit-build.log`, `write-audit-format.log`, `write-audit-clippy.log`,
`write-audit-selftest.log`, `write-audit-live.log`, `write-audit-interactive.log`
and `write-audit-startup.log`, with their console/stderr companions.
