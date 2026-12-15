# BinCtrl for Linux phones

[![Tests](https://github.com/VoidedKN0X/BinCtrl-Linux/actions/workflows/ci.yml/badge.svg?branch=main&event=push)](https://github.com/VoidedKN0X/BinCtrl-Linux/actions/workflows/ci.yml)

BinCtrl is the waste collection calendar for Belgium on Linux phones (postmarketOS, Mobian and
others with Phosh), part of the VKNXWorks "Ctrl" series. It's native Rust with GTK4 and libadwaita,
has no Android version of its own and replaces Fost Plus' Recycle! app: it reads the same public
Recycle! data the recycleapp.be web app uses, for every municipality whose waste company publishes
its calendar through Recycle!.

It comes in the series' "Ctrl Tonal" look; BinCtrl's seed colour is leaf green, **#8CDE73**, or your
phone's accent colour.

## Features

- **Addresses**: add an address in three steps, as Recycle! knows it: postcode or town (every
  place of a postcode on its own row, like "8800 Rumbeke" next to "8800 Roeselare", and the one you
  pick is what the address shows; a town's name is looked up on the phone), street, house number; checked with Recycle! before it's added (and you're
  told when it has no collections). Several addresses (up to 12), each with your own name ("Home"),
  reorder, remove; switch between them at the top of every tab.
- **Upcoming**: the next collection large, with the fractions' own logos and colours (PMD,
  paper-cardboard, residual waste, GFT/organic, glass, textile, Christmas trees, … exactly as the
  waste company calls them, in your language); changes in their own card (moved for a public holiday:
  "Mon 6 Apr → Wed 8 Apr · Public holiday"); then every collection day of the coming 4, 8, 12 or 26
  weeks, cancelled collections struck through, replacement days marked; the waste company's events
  (tap for the details and their link); and your waste company with "Waste not collected?" (their
  page and phone number).
- **Calendar**: a month at a time (buttons or swipe), a dot in the fraction's colour for every
  collection, a mark on changed days, today and the chosen day highlighted; the chosen day's
  collections below and the month's fractions with how often they come.
- **Reminders** (off until you turn them on): the evening before (at a time you choose, 16:00 to
  23:30) and/or the morning of (4:00 to 11:30), per address and per fraction ("Remind me about"), and
  optionally for events. "Tomorrow: PMD and Paper-cardboard · Put it out this evening", with a note
  when a collection comes instead of on another day. Tapping one opens the calendar on that day.
  "Send a test reminder" sends one for the next collection.
  BinCtrl doesn't keep running for them: with **NtfyCtrl** (the Ctrl apps' shared background service)
  switched on, BinCtrl registers two daily checks with it, and NtfyCtrl wakes BinCtrl without a window
  at those times; without NtfyCtrl, a **systemd user timer** (`binctrl-reminders.timer`) runs
  `binctrl --remind` at those times. Either way the process looks at its kept calendar (refreshed
  when it's older than 12 hours), notifies and ends. A time missed while the phone was off still
  reminds you afterwards as long as it isn't too late (evening reminders until midnight, morning ones
  until noon), and never twice.
- **Sorting guide** ("what goes where"): your waste company's fractions with what goes in, what
  doesn't and what's good to know, with Recycle!'s pictures and links, as a tree where the guide has
  several kinds (batteries < 3 kg, ≥ 3 kg, …). A search through all of it ("glas", "frituurvet",
  "piles") lists where something goes, and separately where it must *not* go.
- **Recycling parks** for your postcode: open now (until when) or when they open next; the week's
  opening hours, days with other hours (holidays) coming up, the park's own notes and link, and
  **Open in maps** (a `geo:` link, which MapsCtrl handles). **Other collection points** around them:
  glass bins, Bebat battery points and thrift stores, those in your postcode first.
- **Your calendar app**: "Add to calendar" opens the collections from today on as an .ics file in
  DateCtrl (or the phone's default calendar app), which shows them and imports them into the calendar
  you pick (one all-day event per fraction and day, stable UIDs, so adding again later skips the ones
  already there); or export the .ics file.
- **Offline**: each address's calendar (two months back to a year ahead), sorting guide, parks and
  the logos are kept and shown without a connection ("Offline · 3 h ago").
- **Languages**: English, Dutch, French and German, following the phone; the collection data comes
  in the same language from Recycle!.
- **Series features**: app lock with its own PIN (PBKDF2, 600,000 rounds, peppered with a keyring
  secret) and optional fingerprint unlock through fprintd (PIN needed after a restart and every
  72 hours, growing waits after wrong PINs); theme System, Light, Dark or Pure black; "Colour from
  wallpaper" (the phone's accent colour, on by default); Reduce transparency; 24 or 12 hours; backup
  and restore of addresses and settings as JSON (never the PIN); the You page.
- **App menu** (long-press the icon): Calendar, Sorting guide, Recycling parks, Add an address.

## Install

**With apk (recommended).** Add the [Ctrl apk repository](https://github.com/VoidedKN0X/ctrl-apk) to the phone once (three commands, in its README), then:

```sh
sudo apk add binctrl
```

It installs in `/usr` with everything it needs, and updates with the rest of the system (`sudo apk upgrade`, or GNOME Software's updates).

**Or by hand, from a release:**

On the phone (postmarketOS / Alpine edge, aarch64); the runtime packages are already there on a
Phosh phone:

    sudo apk add gtk4.0 libadwaita gnome-keyring

Then unpack the release tarball and run its installer (no root, installs into `~/.local`):

    tar -xzf BinCtrl-Linux-1.0.0-aarch64-alpine.tar.gz
    sh BinCtrl-Linux-1.0.0-aarch64-alpine/install.sh

`sh install.sh --uninstall` removes BinCtrl with its reminder timer and NtfyCtrl registration (your
addresses in `~/.config/binctrl` stay until you delete that folder).

## Command line

- `binctrl --remind [evening|morning] [--force]`: the reminder check (what the timer runs); without a
  kind, whatever is due now; `--force` ignores the time and "already sent".
- `binctrl --calendar`, `--guide`, `--parks`, `--add-address`: open there.

## Data and credits

Collection calendars, fractions, logos, the sorting guide, recycling parks and collection points come
from [Recycle!](https://www.recycleapp.be/) by Fost Plus and the waste companies (intercommunales)
that publish through it, read through the public API the recycleapp.be web app uses
(`api.fostplus.be/recyclecms/public/v1`, no key or token). BinCtrl sends it only the postcodes,
streets and house numbers of your addresses. BinCtrl is not made or endorsed by Fost Plus or any
waste company.

Finding a postcode by a town's name uses a list of Belgian postcodes and place names built into
BinCtrl, made from the postal code data of [GeoNames](https://www.geonames.org/)
([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)), with the other languages' names of
larger towns added (`data/places-be.tsv`, made by `scripts/make-places.py`). The search happens on
the phone; only the postcodes found are sent to Recycle!.

## Building

See [DEVELOPMENT.md](DEVELOPMENT.md) for building from source.

## Built by GitHub

**Built by GitHub, not on a personal computer.** Releases are built by [GitHub Actions](.github/workflows/ci.yml)
from the code in this repository, natively on aarch64 in Alpine edge, after the tests pass; the job that
builds has no secrets and the job that publishes runs none of the app's code.

**Check a download.** Compare `sha256sum BinCtrl-Linux-<version>-aarch64-alpine.tar.gz` with the SHA-256 in
the release notes, and check where it was built with the [GitHub CLI](https://cli.github.com/):
`gh attestation verify BinCtrl-Linux-<version>-aarch64-alpine.tar.gz -R VoidedKN0X/BinCtrl-Linux --signer-workflow VoidedKN0X/ctrl-apk/.github/workflows/app-release.yml`
(the release workflow is shared by all Ctrl apps and lives in the Ctrl apk repository).

## Licence

GNU General Public License v3.0 only (see LICENSE).

## Not possible on Phosh

Phosh has no home-screen widgets, so there is no "next collection" widget; the reminders are the way
to see it without opening the app. Linux has no exact-alarm service an app can hand a time to, so
reminders come from NtfyCtrl's timer or a systemd user timer instead of Android's alarms; neither can
wake a suspended phone by itself, so a reminder due while the phone sleeps comes as soon as it wakes
up (and is skipped once it's too late to matter). Without NtfyCtrl, a reminder is posted by a
short-lived `binctrl --remind`, so whether tapping it after that process has ended opens BinCtrl
depends on Phosh; with NtfyCtrl it always does. Adding the calendar goes through an .ics file that
DateCtrl imports (it asks which calendar) rather than writing into the calendar storage behind your
back. Waste collection has no file type or link scheme to be the default app for, so BinCtrl has no
"Use as default" setting. Addresses in the Brussels-Capital Region have no collections in Recycle!'s
data (Bruxelles-Propreté publishes its own calendar), so BinCtrl can't show them.
