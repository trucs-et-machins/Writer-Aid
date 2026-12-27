# Show screenshots in a pull request

A pull request that changes what a screen looks like shows it in its description, so it can be
judged without building the app.

- **What:** each changed screen on phone and desktop, at least one of them in dark. When an
  existing screen changes, show before and after.
- **From where:** only `cargo xtask shots`, or the running demo for a state no shot covers.
  The demo book is synthetic. **Never a real vault**: the repository is public.
- **No visible change:** write "No visible change" instead.
- **Cannot be shown** (a system dialog, dragging, a real phone): say so, and how to try it.

## Take them

`cargo xtask shots --only board` takes the shots whose name starts with `board` (names in
[shots.toml](../../crates/ui/shots.toml)) and writes them to `target/shots/`. A new screen or
state gets its shot there in the same pull request. For "before", run the same in a worktree of
`main`.

## Put them in the description

GitHub's web page takes pictures by drag and drop. From a command line there is no upload, so the
pictures go on the branch `pr-shots`: it shares no history with `main` and is never merged or
deleted, which keeps them out of `main`. Use one folder per pull request.

```bash
git fetch origin pr-shots:pr-shots && git worktree add ../pr-shots pr-shots
# Only if that branch does not exist yet:
# git worktree add --orphan -b pr-shots ../pr-shots
mkdir -p ../pr-shots/corkboard && cp target/shots/board-*.png ../pr-shots/corkboard/
cd ../pr-shots && git add corkboard && git commit -m "docs: screenshots of the corkboard"
git push origin pr-shots && git rev-parse HEAD
```

If the push is refused because someone else pushed first: `git pull --rebase origin pr-shots`,
then push again and take the new commit id.

Link each picture by that **commit id**, not the branch name, so a later push cannot change it:

```html
<img width="720" alt="Corkboard, desktop, dark"
  src="https://raw.githubusercontent.com/trucs-et-machins/Writer-Aid/COMMIT/corkboard/board-edit-dark-desktop.png">
```

Use `width="300"` for a phone. Open the pull request once and check that every picture loads.

The [gallery](../gallery/README.md) is separate: a few pictures for newcomers, refreshed with
`cargo xtask gallery`.
