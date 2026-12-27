# biliterm

A Bilibili terminal UI built with Rust, [OpenTUI](https://github.com/anomalyco/opentui), and the
[`bili`](https://github.com/akirco/bili) API library (pinned to a rev in `Cargo.toml`).

The layout follows the reference design: a fixed left navigation rail, a border-only main content
panel, and no filled backgrounds. Recommendation, popular, search, history, following, favorites,
and profile pages use the real Bilibili web APIs. Cover images are rendered natively with OpenTUI's
`ImageView` (Kitty / Sixel / half blocks), with play count, danmaku count, and duration overlaid
on the bottom of each cover.

## Requirements

- Rust 1.88+
- The OpenTUI native library for your platform. Run:
  ```sh
  scripts/fetch-opentui.sh
  ```
  The script extracts it into `vendor/opentui-native`; `.cargo/config.toml` points
  `OPENTUI_LIB_DIR` at that directory. Run it from a Unix shell; on Windows use Git Bash. It
  selects the host archive on Linux, macOS, and Windows; set `OPENTUI_TARGET` (for example
  `windows-x64`) to fetch another target's archive.
- Optional: a Nerd Font for the footer icons.

## Login

`biliterm` keeps its own cookie jar at `~/.config/biliterm/cookies.json` (mode `0600`), separate
from the `bili` CLI's, so signing in here does not disturb the CLI. Nothing is read from the CLI's
jar: a `bili login` does not sign `biliterm` in.

The settings tab writes every change next to the jar, in
`~/.config/biliterm/settings.json`: the layout mode (border or borderless), where the
sidebar sits (left, top, right, or bottom), how long pages stay cached, the palette, and the
border style. The page and the file are updated together, so the next launch opens exactly
the way this one looks. The `z` key walks the same four places but keeps the change for this
run only.

推荐 and 热门 are public. Following, history, favorites, messages, search, and the profile page
need an account, and so do 点赞 / 投币 / 收藏 / 稍后再看 / 评论 — see [Login flow](#login-flow) below.

## Run

```sh
cargo run
```

## Development

`scripts/check.sh` runs the gate every change should pass: `cargo fmt --check`,
`cargo clippy --all-targets -- -D warnings`, `cargo test`, and the dependency-boundary check
(`python3 scripts/check-boundaries.py`). CI runs the same script on every push and pull request
(`.github/workflows/ci.yml`).

## Releases

The source lives here, private. Pushing a `v*` tag builds release binaries for Linux x86_64,
macOS (Apple Silicon `aarch64-apple-darwin` and Intel `x86_64-apple-darwin`), and Windows x86_64,
and publishes them to the public
[biliterm-beta-releases](https://github.com/akirco/biliterm-beta-releases) repository
(`.github/workflows/release.yml`); the manual run takes a tag name instead. Each asset is named
`biliterm-<tag>-<target>.tar.gz` on Unix and `.zip` on Windows. Publishing needs the
`RELEASES_TOKEN` secret, a token that can write the public repository's contents — `GITHUB_TOKEN`
only reaches this one.

Clippy is stricter than the default: `too_many_lines` (200) and `too_many_arguments` (7) live in
`clippy.toml`, and `Cargo.toml` turns on a pedantic subset (`needless_pass_by_value`,
`redundant_clone`, `trivially_copy_pass_by_ref`, `uninlined_format_args`, `redundant_locals`).
Payloads are borrowed rather than cloned; only a value that has to move into a `'static` callback
is cloned.


## Keys

| Key | Action |
| --- | --- |
| `Tab` / `Shift+Tab` | Switch to the next / previous sidebar page |
| `↑` / `↓` / `←` / `→` | Move the selected item in the right-hand card grid |
| `j` / `k` | Move in a secondary list |
| `n` / `p` | Next / previous page (`热门` / `搜索` / `关注列表` / `收藏内容`) |
| `Shift+n` / `Shift+p` | Next / previous page in the selected user's videos (`关注`) |
| `r` | Refresh the current page |
| `t` | Cycle themes |
| `b` | Toggle border mode / filled-background mode |
| `z` | Cycle the sidebar through left, top, right, bottom for this run (a bar uses 4 card columns) |
| `/` | Jump to Search |
| `Enter` | Open the selected video detail, in the main grid and in the side panes |
| `Space` | Play the selected card in mpv without opening it; on the detail page, play/pause |
| `Ctrl+Space` | Queue every video of the current list (page or side pane) in mpv |
| `Esc` | Return from video detail or a user homepage, otherwise focus the sidebar |
| `?` | Show / hide the shortcut dialog |
| `q` | Quit (press `Esc` first if the search box has focus) |
| Mouse | Click a sidebar item or a card to select it; double click a card to open it |

The search box and message box accept normal text editing; press Enter to submit.

Every card grid is keyboard driven: the main pages, the results typed on 搜索, the videos of a
followed user, and the contents of a favorites folder all open the selected card with `Enter`
or a double click.

On the video detail page the `播放` button plays the video inside the terminal.
The player only opens finished files, so the video is downloaded into one file
that keeps growing and the player is opened as soon as the head start (a tenth
of the file, between 4 and 12 MB) has landed. Playback runs ahead of the
download; if it catches up, the player reopens at the same position once the
next megabyte arrives, so a slow connection shows a short buffer instead of a
long wait. Click `播放` again to pause or resume.

The player row is a bar from the moment the page opens: the length comes from
the video info (the card's `MM:SS` covers the first frame), so it reads
`00:00 / 12:34` before anything is played.

The download is resumable: the bytes land in `<bvid>-q<quality>.mp4` under
`$XDG_CACHE_HOME/biliterm/videos` (a private `0700` directory, not the shared
temp dir), a `.done` marker is written only after the whole body is read, and a file without the marker is continued with a `Range`
request instead of being fetched again. Leaving the page stops the download but
keeps the file; the next visit picks it up. Only the eight most recently played
videos are kept. Each quality has its own file, so switching the quality starts
a fresh download rather than mixing two renditions.

The `mpv` button, `Space`, and `Ctrl+Space` all use one external player: mpv is
started in the background at launch with `--idle=yes` and an IPC socket under
`$XDG_RUNTIME_DIR/biliterm/`, and the app only sends it commands over that
socket.
The detail page's button hands over the resolved CDN URL for the quality picked
there; `Space` and `Ctrl+Space` hand over the video's page URL, which mpv
resolves with yt-dlp. Because the same instance is reused, playing another
video replaces the stream and `Ctrl+Space` writes the list to an m3u that mpv
loads with `loadlist ... replace`, instead of starting a second window.

Themes: default, terminal, dracula, nord, gruvbox, solarized, tokyo-night, catppuccin,
one-dark, monokai, rose-pine, kanagawa, github-light, gruvbox-light, one-light,
catppuccin-latte, solarized-light, cyberpunk-volt, cyberpunk-fury, cyberpunk-hot.

## Pagination

`n` / `p` are enabled where the API exposes page-number pagination:

- 热门: `popular(pn, ps)`
- 搜索: `search(page, page_size)`
- 关注列表: `followings(pn, ps)`
- 收藏内容: `fav().resource_list(..., pn, ps, ...)`
- 关注页右侧用户投稿: `user().videos(mid, pn, ps)` (`Shift+n` / `Shift+p`)

推荐 is a recommendation feed with no page number; 历史 uses a cursor instead of `pn`, and
稍后再看 has no page size.

## Login flow

Opening a page (or pressing an action) that needs an account while signed out shows a QR dialog,
which is signed by scanning it in the Bilibili app. The cookies are written to
`~/.config/biliterm/cookies.json` and the page you asked for opens by itself.

`Esc` closes the dialog, `r` fetches a fresh QR code. Nothing reads the cookie file at startup:
`bili`'s cookie store is loaded lazily, on the first request that needs to know the session.

## Notes

- Pages are cached as JSON files under `$XDG_CACHE_HOME/biliterm/pages` (or
  `~/.cache/biliterm/pages`), one file per page/keyword/video, with a 5 minute TTL. Switching
  the sidebar reads the entry back from disk, so only the page on screen is held in memory.
  `r` refreshes and overwrites the entry; expired files are pruned at startup. The right-hand
  panes reuse the same cache: a user's videos (`user-<mid>-<pn>`), a favorites folder's
  contents (`folder-<id>-<pn>`), a conversation (`thread-<talker>`), and a search typed on the
  搜索 page (same key as the page itself).
- The Messages page uses the `bili` crate's private-message API: session list, message history,
  and text sending. It requires login.
- Video bytes live in `$XDG_CACHE_HOME/biliterm/videos`, apart from the page cache: they are
  large and are worth nothing once the video is watched, so the eight-file cap is enough. The
  page cache keeps only the JSON metadata.
- The Mine page reads the account profile and that user's own submissions, shown with the same
  video cards as the other pages. Clicking an `@author` on a card or in the video info pane opens
  that user's homepage with the same layout (no settings tab) and the video page's back/follow
  buttons; the name highlights under the pointer, and `Esc` goes back.
- Cover images are fetched asynchronously; terminals without Kitty/Sixel fall back to half blocks.
- Video is different: the player draws frames through the Kitty graphics protocol only, so a
  terminal without it plays the sound but shows no picture. `mpv` is the way out there.
- The OpenTUI native archive bundles FFmpeg under LGPL-2.1-or-later; ship its notices if you
  distribute a static build.
