# Developing BinCtrl for Linux

Notes for building and testing BinCtrl. For what the app does and how to install it, see
[README.md](README.md).

## Build

Cross-compiled on a PC for `aarch64-unknown-linux-musl` against an Alpine sysroot (never on the
phone):

    scripts/make-sysroot.sh                  # once: ~/.cache/chatctrl-linux/sysroot-aarch64
    scripts/build-phone.sh --release         # target/aarch64-unknown-linux-musl/release/binctrl
    scripts/make-release.sh                  # the tarball with install.sh
    PHONE=user@phone scripts/install-phone.sh

`cargo build` and `cargo test` work on the PC too. Translations: `python3 -I scripts/i18n.py table .`
builds `data/i18n/{nl,fr,de}.json` from `data/i18n/manual-*.json` and lists anything untranslated in
`data/i18n/missing.tsv`. The place names for the postcode search: `python3 -I scripts/make-places.py BE.txt
data/places-be.tsv` with `BE.txt` from GeoNames' `https://download.geonames.org/export/zip/BE.zip`
(CC BY 4.0). The app icon is drawn by `python3 -I scripts/make-icon.py
data/icons/com.vknxworks.BinCtrl.png`.

## Testing hooks

The hooks exist only in builds with the `testhooks` cargo feature (off by default, never in a
release): `scripts/build-phone.sh --release --features testhooks`, `cargo test --features testhooks`.

The hooks exist only in builds with the `testhooks` cargo feature (off by default, never in a
release): `scripts/build-phone.sh --release --features testhooks`, `cargo test --features testhooks`.

- `BINCTRL_TEST=1`: a separate instance (`com.vknxworks.BinCtrl.Test`) with its own D-Bus name,
  notifications, keyring items, NtfyCtrl registration (with NtfyCtrl's test instance) and timer
  (`binctrl-test-reminders`). Use it with temporary `HOME`, `XDG_CONFIG_HOME`, `XDG_DATA_HOME`,
  `XDG_CACHE_HOME`; `BINCTRL_SYSTEMD_DIR=<dir>` writes the timer units elsewhere.
- `BINCTRL_IMPORT=backup.json`: applies a backup at start (addresses and settings).
- `BINCTRL_TAB=upcoming|calendar|guide|parks`; `BINCTRL_PAGE=` (several, comma-separated, 6 seconds
  apart) `upcoming`, `calendar`, `guide`, `parks`, `day/2026-12-21[/<address id>]`, `fraction/<n>`,
  `search/<text>`, `park/<n>`, `points`, `addresses`, `add-address`, `you`, `settings`,
  `settings-end`, `app-lock`, `refresh`.
- `BINCTRL_ADD=9000/Veldstraat/1[/save]`: fills the add-address steps (taking the first result).
- `BINCTRL_TODAY=2026-04-01`, `BINCTRL_NOW=19:05`: pretend it's that day and time.
- `BINCTRL_QUIT_AFTER=40`: quits after 40 seconds and takes back every notification it sent.
- `BINCTRL_TEST_BASE=http://127.0.0.1:PORT`: sends every request to a local test server.
- `BINCTRL_TEST_FRAMES=12`: scrolls the visible list for 4 s after 12 s and prints the frame times
  (`CTRL_BLUR=0` turns the blur behind the tab bar off, `CTRL_BLUR_RADIUS=<px>` changes its radius).

`CTRL_FONT_SCALE=1.25` scales every text as the phone's text size setting would (GtkSettings gtk-xft-dpi), for
checking layouts with large text.
`BINCTRL_LEAKCHECK=1` prints how many widgets taken off the screen are still alive 4 s later (a reference
cycle); `BINCTRL_REBUILD=20` builds the Upcoming list again every 20 s (memory checks).

### Long runs and large text (test builds)

`BINCTRL_TEST_SOAK=5` goes back to the first screen and opens the next tab or screen every 5 s, round and
round (`BINCTRL_TEST_SOAK_ONLY=a,b` only those steps; `blank` is a plain page to compare with), to watch
memory, threads and file descriptors over long runs. `BINCTRL_TEST_FONT=1.25` or `CTRL_FONT_SCALE=1.25` scales
text like the system's text size and prints `TEST overflow` lines for anything wider than the window.
`CTRL_TEST_RELEASE=1` reports whether closed screens are freed (release.rs; `=0` keeps their handlers).
Run these in a private headless phoc (WLR_BACKENDS=headless, temp HOME/XDG, private D-Bus, throwaway keyring).

## Releases

Releases are built by GitHub Actions, not on the PC (`.github/workflows/ci.yml`): bump `version` in
`Cargo.toml`, write the release note as the commit message's body, push to main. The tests run first;
then `scripts/make-release.sh` builds the tarball natively on aarch64 in Alpine edge, and the release is
published with the tarball, its SHA-256 and a build attestation.
