# The Dropbox remote

`DropboxRemote` ([`crates/sync/src/dropbox.rs`](../../crates/sync/src/dropbox.rs)) keeps a vault
in a Dropbox App folder over HTTPS. What a round does with it: [sync](sync.md). Setup:
[guide](../guides/dropbox-setup.md).

## Requests and replies

Paths are App-folder relative (`/v2/pages/x.wa`). It lists `/v2` and `/v3` (`files/list_folder`,
recursive, `/continue`) and the App folder's top (not recursive), and looks for other formats'
headers with `files/get_metadata` (only `not_found` or a folder is absent; `restricted_content`
or any refusal lists it unreadable); `files/download` gives metadata in `Dropbox-API-Result`.

| Reply | Becomes |
|---|---|
| 409 `conflict` | `Conflict` |
| 409 `not_found` | `NotFound` |
| 409 `reset`, or `not_found`, on `/continue` | the listing begins again, 3 tries, then `Offline`; never a shorter listing |
| 401 | the access token is refreshed once, then `Auth` |
| 403 | `Auth` |
| 429, 5xx, network, 409 `too_many_…` | `Offline` |
| any other refused download, or a listed file without `rev` | `Unreadable` (that file only, with a `reason`) |

**A listing is followed, not collected** (`dropbox/listed.rs`): entries count in the order they
come, a later one replaces an earlier one at its path, and a `deleted` one takes away its path
and what is inside. So each path is listed once, at its last revision. A file taken away like
this is simply missing, and a missing file is restored
([ADR 0012](../adr/0012-missing-is-not-deleted.md)).

**A rate limit is kept** (`dropbox/pace.rs`): a 429 is about the whole app, so nothing is sent
before its wait is over (`Retry-After`, else `retry_after` in the body, else 1 s), sign-in
renewal included. The refused call itself answers `Offline`. The next one waits up to 10 s
inside the call; during a longer wait calls answer `Offline` at once, so a round or a re-key
stops there and goes on later. At most an hour is kept, in memory: a lock or restart forgets it.
A 503 can be about one file, so its `Retry-After` holds up nothing else.

Sign-in is `OAuth2` PKCE without a client secret: `Pkce::new`, `authorize_url` (no redirect,
Dropbox shows a code), `exchange_code`, later `refresh`. Refresh uses the App key saved with
the connection.

## The fake server

`dropbox/fake.rs` answers in-process with what the real server does, as far as we know it.
`wa-app` has a smaller one (`tests/rekey/dropbox_http.rs`) behind the public `Http`.
Source: Dropbox's published API specification, `files.stone` and `auth.stone` in
[dropbox-api-spec](https://github.com/dropbox/dropbox-api-spec), read on 2026-12-27. The
documentation website could not be reached then, and no real account was used.

| Behaviour of the fake | Rests on |
|---|---|
| Wrong, missing or outdated `rev` is a `conflict` with `strict_conflict`; so is a folder in the way | specification |
| `/continue` can answer `reset` ("call `list_folder` to obtain a new cursor") or `path/not_found` | specification |
| A later page can name a path again, or as `deleted`: entries are to be followed in order | specification (the rule); that it happens before `has_more` is false is our reading |
| Every later page repeats the last entry of the page before | assumption, on purpose worse than expected |
| `path_lower` is the lowercase path; `path_display` keeps the case | specification |
| Paths that differ only in case are one file | memory |
| A folder stays when its last file goes, and then lists as empty with a 200 | memory |
| A recursive listing names the folder itself | memory |
| 429 has `retry_after` in seconds in its body, 1 if missing | specification |
| 429 and 503 have a `Retry-After` header, in seconds | memory, and the HTTP standard |

Not imitated: a 400 for a `rev` that is not hexadecimal, `restricted_content` on a download,
a full account, and how Dropbox lowers letters outside ASCII.
