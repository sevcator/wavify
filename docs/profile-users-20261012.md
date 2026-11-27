# Profile followers and following - 12 October 2026

Follow-up: [account-action API audit](write-audit-20261012.md) records the newer
151-test build and the live-write browser-check blocker. The results here cover
the preceding profile-pagination pass.

Added browsing beyond the first 50 users in profile Followers and Following
tabs. Scroll near the bottom to fetch another page, or use Load more. Refresh
reloads the list; failed requests show Retry and preserve the users already
loaded. A loaded count and completion message make the list's state visible.

The interface builds only visible user rows, keeping long lists responsive.
Confirmed empty lists do not reload whenever their tab is selected. Duplicate
IDs and invalid user IDs are removed while merging pages. Repeated cursors stop
pagination and display a refresh action instead of looping.

## Implementation

- `src/api.rs`: followers/following page methods return the server continuation
  URL. `users_next` uses the existing trusted-origin cursor normalization,
  retaining client IDs and supporting relative URLs. Existing vector readers
  remain available to their callers.
- `src/ui/profile_users.rs`: independent Followers/Following state, incremental
  fetching, virtualized rows, refresh/retry and page-generation checks.
- `src/ui.rs`: profile generations reject responses from an earlier opening of
  the same profile. User-page replies also carry the profile ID, tab, profile
  generation, page generation and requested cursor, so stale replies cannot
  replace a current list or end its loading state.
- `src/selftest.rs`: read-only first-page and continuation checks for both
  kinds of user list.

The change applies to the two profile tabs. Other existing first-page vector
readers, including the Library's artist collection, keep their previous behavior.

## Verification

- **135 tests passed, zero failures**: 83 library and 52 application tests.
  This adds 10 regressions to the preceding 125-test baseline. Two existing
  library tests are live reachability probes; 133 tests are local.
- New regressions cover continuation past 50 users, relative URLs/client IDs,
  refusal and malformed responses, external cursors, duplicate IDs, explicit
  retries, empty lists, cursor cycles, independent tabs and stale same-profile
  responses.
- **41/41 read-only app diagnostics passed**, including first and second pages
  for both Followers and Following. Each new production page returned five
  users; no follows or other account writes were performed.
- Both binaries built successfully. Changed Rust files pass formatting checks.
  Clippy completed without errors, retaining existing style/size and upstream
  wgpu compatibility warnings.
- Windows startup smoke test created a window, remained responsive and loaded
  authenticated playlist, following and story data. The test process was stopped.
  Graphical interaction with the new lists has not been visually verified.

Run from the project directory:

```powershell
cargo +nightly-x86_64-pc-windows-gnu test --offline --lib --bins
cargo +nightly-x86_64-pc-windows-gnu build --offline --bins
cargo +nightly-x86_64-pc-windows-gnu clippy --offline --lib --bins
.\target\debug\wavify.exe --selftest
```

Development executable: `target/debug/wavify.exe`.
Ignored evidence logs: `profile-users-tests.log`, `profile-users-build.log`,
`profile-users-format.log`, `profile-users-clippy.log`,
`profile-users-selftest.log`, `profile-users-startup.log` and its stderr log.
