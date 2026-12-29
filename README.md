# BinCtrl for Linux phones

[![Tests](https://github.com/VoidedKN0X/BinCtrl-Linux/actions/workflows/ci.yml/badge.svg?branch=main&event=push)](https://github.com/VoidedKN0X/BinCtrl-Linux/actions/workflows/ci.yml) [![Latest release](https://img.shields.io/github/v/release/VoidedKN0X/BinCtrl-Linux?label=release)](https://github.com/VoidedKN0X/BinCtrl-Linux/releases/latest) [![License: GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-blue)](LICENSE)

BinCtrl is the waste collection calendar for Belgium on Linux phones (postmarketOS, Mobian and
others with Phosh), part of the VKNXWorks "Ctrl" series. It's native Rust with GTK4 and libadwaita and
replaces Fost Plus' Recycle! app: it reads the same public
Recycle! data the recycleapp.be web app uses, for every municipality whose waste company publishes
its calendar through Recycle!.

It comes in the series' "Ctrl Tonal" look; BinCtrl's seed colour is leaf green, **#8CDE73**, or your
phone's accent colour.

## Screenshots

<p>
  <img src="data/screenshots/1-upcoming.png" width="200" alt="The next collections for your address">
  <img src="data/screenshots/2-calendar.png" width="200" alt="The collection calendar">
  <img src="data/screenshots/3-sorting-guide.png" width="200" alt="The sorting guide: what goes where">
</p>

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
- **Short vibrations** when you switch tabs, flip a switch, pick a day in the calendar or type your
  PIN; a firmer one after a wrong PIN. They follow the phone's own feedback setting (feedbackd): on
  silent nothing vibrates. The app has no switch of its own for them.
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

    tar -xzf BinCtrl-Linux-<version>-aarch64-alpine.tar.gz
    sh BinCtrl-Linux-<version>-aarch64-alpine/install.sh

`sh install.sh --uninstall` removes BinCtrl with its reminder timer and NtfyCtrl registration (your
addresses in `~/.config/binctrl` stay until you delete that folder).

## Built by GitHub

**Built by GitHub, not on a personal computer.** Releases are built by [GitHub Actions](.github/workflows/ci.yml)
from the code in this repository, natively on aarch64 in Alpine edge, after the tests pass; the job that
builds has no secrets and the job that publishes runs none of the app's code.

**Check a download.** Compare `sha256sum BinCtrl-Linux-<version>-aarch64-alpine.tar.gz` with the SHA-256 in
the release notes, and check where it was built with the [GitHub CLI](https://cli.github.com/):
`gh attestation verify BinCtrl-Linux-<version>-aarch64-alpine.tar.gz -R VoidedKN0X/BinCtrl-Linux --signer-workflow VoidedKN0X/ctrl-apk/.github/workflows/app-release.yml`
(the release workflow is shared by all Ctrl apps and lives in the Ctrl apk repository).

## Command line

- `binctrl --remind [evening|morning] [--force]`: the reminder check (what the timer runs); without a
  kind, whatever is due now; `--force` ignores the time and "already sent".
- `binctrl --calendar`, `--guide`, `--parks`, `--add-address`: open there.

## Privacy

BinCtrl has no server of its own and no analytics. It only talks to:

- **Recycle!** (api.fostplus.be and assets.recycleapp.be, by Fost Plus): the postcodes, streets and
  house numbers of your addresses, to get their calendars, the sorting guide, parks and collection
  points, and the logos and pictures

Your names for your addresses and your reminders stay on the phone. The links on the You page and the
links you tap open in your browser.

## Security

Found a security problem? Please don't open a public issue: [report it privately](https://github.com/VoidedKN0X/BinCtrl-Linux/security/advisories/new). [SECURITY.md](SECURITY.md) says what counts, which versions get fixes and how releases are built and protected.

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

## Building

See [DEVELOPMENT.md](DEVELOPMENT.md) for building from source.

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

## Support the project

BinCtrl is free and open source. If it's useful to you, you can support development on [GitHub Sponsors](https://github.com/sponsors/VoidedKN0X). Bugs and ideas are welcome in the [issue tracker](https://github.com/VoidedKN0X/BinCtrl-Linux/issues). Starring the repo helps too.

## The Ctrl series

Native apps for self-hosted services and everyday tools, all with the same design. Most of them exist for Android and for Linux phones (postmarketOS / Phosh). The Android apps install from their Releases page or the [CtrlF-Droid](https://github.com/VoidedKN0X/CtrlF-Droid) F-Droid repo, the Linux apps with apk from the [Ctrl apk repository](https://github.com/VoidedKN0X/ctrl-apk).

| App | What it's for | Android | Linux |
| --- | --- | --- | --- |
| AdCtrl | Control your AdGuard Home DNS server | [AdCtrl](https://github.com/VoidedKN0X/AdCtrl) | [AdCtrl-Linux](https://github.com/VoidedKN0X/AdCtrl-Linux) |
| ArrCtrl | Radarr, Sonarr, Prowlarr, Bazarr, qBittorrent, autobrr and Cleanuparr in one app | [ArrCtrl](https://github.com/VoidedKN0X/ArrCtrl) | [ArrCtrl-Linux](https://github.com/VoidedKN0X/ArrCtrl-Linux) |
| AskCtrl | Chat with Claude, OpenAI and your own AI servers, with your own keys | [AskCtrl](https://github.com/VoidedKN0X/AskCtrl) | [AskCtrl-Linux](https://github.com/VoidedKN0X/AskCtrl-Linux) |
| AuthCtrl | Offline two-factor authenticator with an encrypted vault | [AuthCtrl](https://github.com/VoidedKN0X/AuthCtrl) | [AuthCtrl-Linux](https://github.com/VoidedKN0X/AuthCtrl-Linux) |
| BeamCtrl | TV remote for phones with an IR blaster | [BeamCtrl](https://github.com/VoidedKN0X/BeamCtrl) | – |
| **BinCtrl** (this app) | Waste collection calendar for Belgium, with reminders | [BinCtrl](https://github.com/VoidedKN0X/BinCtrl) | [BinCtrl-Linux](https://github.com/VoidedKN0X/BinCtrl-Linux) |
| CallCtrl | Phone app: dialer, call history and in-call screen | [CallCtrl](https://github.com/VoidedKN0X/CallCtrl) | – |
| CameraCtrl | Private camera with RAW (DNG) on every lens | [CameraCtrl](https://github.com/VoidedKN0X/CameraCtrl) | [CameraCtrl-Linux](https://github.com/VoidedKN0X/CameraCtrl-Linux) |
| ChatCtrl | Matrix chat client for matrix.org and self-hosted Synapse | [ChatCtrl](https://github.com/VoidedKN0X/ChatCtrl) | [ChatCtrl-Linux](https://github.com/VoidedKN0X/ChatCtrl-Linux) |
| ClockCtrl | Alarms, timers, stopwatch and world clock | [ClockCtrl](https://github.com/VoidedKN0X/ClockCtrl) | [ClockCtrl-Linux](https://github.com/VoidedKN0X/ClockCtrl-Linux) |
| ContactCtrl | Contacts: browse, edit, import and export | [ContactCtrl](https://github.com/VoidedKN0X/ContactCtrl) | – |
| CordCtrl | Unofficial, native Discord client | [CordCtrl](https://github.com/VoidedKN0X/CordCtrl) | [CordCtrl-Linux](https://github.com/VoidedKN0X/CordCtrl-Linux) |
| CraftyCtrl | Manage Minecraft servers on Crafty Controller | [CraftyCtrl](https://github.com/VoidedKN0X/CraftyCtrl) | [CraftyCtrl-Linux](https://github.com/VoidedKN0X/CraftyCtrl-Linux) |
| DateCtrl | Calendar for the calendars on your phone and your accounts | [DateCtrl](https://github.com/VoidedKN0X/DateCtrl) | [DateCtrl-Linux](https://github.com/VoidedKN0X/DateCtrl-Linux) |
| DiagCtrl | Offline phone tests and reports | [DiagCtrl](https://github.com/VoidedKN0X/DiagCtrl) | – |
| DocCtrl | Private, offline viewer for PDFs, e-books and comics | [DocCtrl](https://github.com/VoidedKN0X/DocCtrl) | [DocCtrl-Linux](https://github.com/VoidedKN0X/DocCtrl-Linux) |
| FilesCtrl | File manager with NFS, SMB, SFTP, FTP and WebDAV | [FilesCtrl](https://github.com/VoidedKN0X/FilesCtrl) | [FilesCtrl-Linux](https://github.com/VoidedKN0X/FilesCtrl-Linux) |
| FluxCtrl | Native Fluxer chat client with voice and video calls | [FluxCtrl](https://github.com/VoidedKN0X/FluxCtrl) | [FluxCtrl-Linux](https://github.com/VoidedKN0X/FluxCtrl-Linux) |
| FrigateCtrl | Watch and review your Frigate NVR cameras | [FrigateCtrl](https://github.com/VoidedKN0X/FrigateCtrl) | [FrigateCtrl-Linux](https://github.com/VoidedKN0X/FrigateCtrl-Linux) |
| GalleryCtrl | Private, offline gallery with an encrypted vault | [GalleryCtrl](https://github.com/VoidedKN0X/GalleryCtrl) | [GalleryCtrl-Linux](https://github.com/VoidedKN0X/GalleryCtrl-Linux) |
| HomeCtrl | Native app for your Home Assistant | [HomeCtrl](https://github.com/VoidedKN0X/HomeCtrl) | [HomeCtrl-Linux](https://github.com/VoidedKN0X/HomeCtrl-Linux) |
| ImmichCtrl | Photos and backup for your Immich server | [ImmichCtrl](https://github.com/VoidedKN0X/ImmichCtrl) | [ImmichCtrl-Linux](https://github.com/VoidedKN0X/ImmichCtrl-Linux) |
| JellyCtrl | Movies, shows, music and Live TV from Jellyfin | [JellyCtrl](https://github.com/VoidedKN0X/JellyCtrl) | [JellyCtrl-Linux](https://github.com/VoidedKN0X/JellyCtrl-Linux) |
| LijnCtrl | Live De Lijn bus and tram departures | [LijnCtrl](https://github.com/VoidedKN0X/LijnCtrl) | [LijnCtrl-Linux](https://github.com/VoidedKN0X/LijnCtrl-Linux) |
| LinkCtrl | Connect your phone and computer (KDE Connect) | [LinkCtrl](https://github.com/VoidedKN0X/LinkCtrl) | [LinkCtrl-Linux](https://github.com/VoidedKN0X/LinkCtrl-Linux) |
| LumenCtrl | Private, offline photo and video editor | [LumenCtrl](https://github.com/VoidedKN0X/LumenCtrl) | [LumenCtrl-Linux](https://github.com/VoidedKN0X/LumenCtrl-Linux) |
| MailCtrl | Email for Gmail and Proton Mail | [MailCtrl](https://github.com/VoidedKN0X/MailCtrl) | [MailCtrl-Linux](https://github.com/VoidedKN0X/MailCtrl-Linux) |
| MapsCtrl | Private, offline maps and navigation | [MapsCtrl](https://github.com/VoidedKN0X/MapsCtrl) | [MapsCtrl-Linux](https://github.com/VoidedKN0X/MapsCtrl-Linux) |
| MemoCtrl | Notes on your Memos server | [MemoCtrl](https://github.com/VoidedKN0X/MemoCtrl) | [MemoCtrl-Linux](https://github.com/VoidedKN0X/MemoCtrl-Linux) |
| NaviCtrl | Music player for Navidrome servers | [NaviCtrl](https://github.com/VoidedKN0X/NaviCtrl) | [NaviCtrl-Linux](https://github.com/VoidedKN0X/NaviCtrl-Linux) |
| NtfyCtrl | Shared ntfy push service for the Ctrl apps, with topics and history | – | [NtfyCtrl-Linux](https://github.com/VoidedKN0X/NtfyCtrl-Linux) |
| PaperCtrl | Scan and browse documents on Paperless-ngx | [PaperCtrl](https://github.com/VoidedKN0X/PaperCtrl) | [PaperCtrl-Linux](https://github.com/VoidedKN0X/PaperCtrl-Linux) |
| PrintCtrl | Bambu Lab printers through Bambuddy, and Spoolman spools | [PrintCtrl](https://github.com/VoidedKN0X/PrintCtrl) | [PrintCtrl-Linux](https://github.com/VoidedKN0X/PrintCtrl-Linux) |
| ProxCtrl | Manage your Proxmox VE server | [ProxCtrl](https://github.com/VoidedKN0X/ProxCtrl) | [ProxCtrl-Linux](https://github.com/VoidedKN0X/ProxCtrl-Linux) |
| RecorderCtrl | Private, offline voice recorder | [RecorderCtrl](https://github.com/VoidedKN0X/RecorderCtrl) | [RecorderCtrl-Linux](https://github.com/VoidedKN0X/RecorderCtrl-Linux) |
| ReelCtrl | Video and music player for the files on your phone and network streams | [ReelCtrl](https://github.com/VoidedKN0X/ReelCtrl) | [ReelCtrl-Linux](https://github.com/VoidedKN0X/ReelCtrl-Linux) |
| RideCtrl | Offline maintenance, fuel and mod log for your vehicles | [RideCtrl](https://github.com/VoidedKN0X/RideCtrl) | [RideCtrl-Linux](https://github.com/VoidedKN0X/RideCtrl-Linux) |
| SeerrCtrl | Request movies and shows on Seerr / Jellyseerr | [SeerrCtrl](https://github.com/VoidedKN0X/SeerrCtrl) | [SeerrCtrl-Linux](https://github.com/VoidedKN0X/SeerrCtrl-Linux) |
| SendCtrl | Send files and text to nearby devices with LocalSend | [SendCtrl](https://github.com/VoidedKN0X/SendCtrl) | [SendCtrl-Linux](https://github.com/VoidedKN0X/SendCtrl-Linux) |
| ShutterCtrl | Remote control and photo transfer for Canon cameras | [ShutterCtrl](https://github.com/VoidedKN0X/ShutterCtrl) | – |
| SkyCtrl | Weather, air quality, pollen and warnings for your places | [SkyCtrl](https://github.com/VoidedKN0X/SkyCtrl) | [SkyCtrl-Linux](https://github.com/VoidedKN0X/SkyCtrl-Linux) |
| SoundCtrl | JBL headphones and speakers, without the account | [SoundCtrl](https://github.com/VoidedKN0X/SoundCtrl) | – |
| SumCtrl | Offline calculator, unit converter and work tools | [SumCtrl](https://github.com/VoidedKN0X/SumCtrl) | [SumCtrl-Linux](https://github.com/VoidedKN0X/SumCtrl-Linux) |
| SynapseCtrl | Administer your Matrix Synapse server | [SynapseCtrl](https://github.com/VoidedKN0X/SynapseCtrl) | [SynapseCtrl-Linux](https://github.com/VoidedKN0X/SynapseCtrl-Linux) |
| TalkCtrl | Cardo intercom settings, radio and updates | [TalkCtrl](https://github.com/VoidedKN0X/TalkCtrl) | – |
| TapoCtrl | Tapo plugs, bulbs and cameras on your home network | [TapoCtrl](https://github.com/VoidedKN0X/TapoCtrl) | [TapoCtrl-Linux](https://github.com/VoidedKN0X/TapoCtrl-Linux) |
| TextCtrl | Private SMS and MMS messaging | [TextCtrl](https://github.com/VoidedKN0X/TextCtrl) | – |
| TrueCtrl | Monitor and manage your TrueNAS server | [TrueCtrl](https://github.com/VoidedKN0X/TrueCtrl) | [TrueCtrl-Linux](https://github.com/VoidedKN0X/TrueCtrl-Linux) |
| TubeCtrl | YouTube without ads, with SponsorBlock, Return YouTube Dislike and DeArrow | [TubeCtrl](https://github.com/VoidedKN0X/TubeCtrl) | [TubeCtrl-Linux](https://github.com/VoidedKN0X/TubeCtrl-Linux) |
| VaultCtrl | Bitwarden and Vaultwarden password manager | [VaultCtrl](https://github.com/VoidedKN0X/VaultCtrl) | [VaultCtrl-Linux](https://github.com/VoidedKN0X/VaultCtrl-Linux) |
| WakeCtrl | Keep the screen awake, per app or while charging | [WakeCtrl](https://github.com/VoidedKN0X/WakeCtrl) | – |
| WrtCtrl | Manage your OpenWrt router | [WrtCtrl](https://github.com/VoidedKN0X/WrtCtrl) | [WrtCtrl-Linux](https://github.com/VoidedKN0X/WrtCtrl-Linux) |

## License

GNU General Public License v3.0 only (see LICENSE).
