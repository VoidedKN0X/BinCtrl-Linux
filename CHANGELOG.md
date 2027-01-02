# Changelog

What changed in each release of BinCtrl for Linux, newest first. Every release on the [Releases page](https://github.com/VoidedKN0X/BinCtrl-Linux/releases) has the same notes, with the download and its SHA-256.

This file follows the release list in the app's AppStream metadata (`data/com.vknxworks.BinCtrl.metainfo.xml`), which is what GNOME Software shows.

## v1.0.27 (2027-01-02)

**Improved:** With the phone on its side and the keyboard open, a long title takes one line instead of two, and the field you type in stays in sight in a few more cases.

**Under the hood:** the libraries for the connection to the keyring are up to date. When a server sends BinCtrl on to another address, that address is no longer told where it came from. A file that is being saved for the first time at the very moment it is read is no longer taken for a damaged one.

## v1.0.26 (2026-12-31)

**Fixed: Settings after a restore.** After restoring a backup, the page went on showing the old choices until it was opened again; now it shows the restored ones at once.

**Fixed: a rare crash.** BinCtrl could, rarely, close by itself while a window to save a file closed.

Checked on a PC with the phone's system and a made-up address: a backup saved, cancelled and replaced, and restored, with the page the same as after a restart; every page in German and French on a screen of 360 points; the pages at rest. On a Fairphone 6: updated from the last version with a PIN, a wrong and the right PIN, five starts. Not tried: a file window on the phone itself.

## v1.0.25 (2026-12-30)

**Fixed: "Forgot PIN?" asks the keyring first.** When the phone's keyring stayed shut, what BinCtrl keeps on the phone could already be erased although the app lock stayed on. Now nothing is erased until the keyring is open.

Checked on a PC with the phone's system and made-up data: "Forgot PIN?" with the phone's question refused, the keyring's question closed, not answered, and answered after 25 seconds, and with the PIN typed in the meantime; the pages on a screen of 360 points, in German and French, also with large text. On a Fairphone 6: updated from the last version with an app PIN, a wrong and the right PIN, five starts. Not tried: a real finger on the screen.

## v1.0.24 (2026-12-30)

**Better with large text:** the words in empty text fields are shown whole, and long lines of a menu wrap.

**Better in German:** dates have their dot: "30. Dezember".

Checked on a PC with the phone's system and made-up data: the pages in German and French with large text and long names; the app lock turned on and off with both keyring services; 400 starts one after another, half of them with the app lock on and half on one processor core. On a Fairphone 6: updated from the last version with an app PIN, a wrong and the right PIN, five starts. Not tried: a real finger on the screen.

## v1.0.23 (2026-12-30)

**Fixed:** a PIN typed while the phone asks for the keyring's password now says "Waiting for the keyring", and BinCtrl opens by itself after the answer. Before, the page could stand still.

**Better with large text:** texts that were cut off go on in a second line.

Checked on a PC with the phone's system and a made-up address: the keyring's password asked and answered late, also with a PIN typed in the meantime, with both keyring services; 14 pages in German with large text and long names; 400 starts one after another, half of them with the app lock on and half on one processor core. On a Fairphone 6: updated from the last version with an app PIN, a wrong and the right PIN, five starts. Not tried: a real finger on the screen.

## v1.0.22 (2026-12-30)

A drawing (SVG) made so that it never finishes, as the logo of a kind of waste, could keep the processor busy. Such drawings are left out; ordinary ones and photos still show. Checked on a Fairphone 6 with made-up data and a test build of the same code: updated from 1.0.21 with a PIN, a wrong PIN refused, PIN changed, after a restart the old one is refused and the new one opens. On a PC with the phone's system: damaged and endless drawings beside ordinary pictures, and 100 starts with and without a PIN. Not tried: turning the phone itself, a real finger.

## v1.0.21 (2026-12-30)

A damaged logo could make the app stop responding. It now shows the first letter instead (seen on a PC with the phone's system, not on a phone). On its side, the page for your PIN starts at the top and goes back there after a wrong PIN, so you see "Wrong PIN".

## v1.0.20 (2026-12-30)

The scroll bar no longer lies over the kinds of collection points. At twice the text size the round letters in the calendar stay round and the kinds of waste keep their whole names. A long title at the top of a page takes a second line and stays off the buttons beside it. With a real keyboard, Enter on the lock page gives your PIN instead of typing a digit once more. "Forgot PIN?" says what it waits for, and erases nothing when BinCtrl was opened or locked again in the meantime.

## v1.0.19 (2026-12-29)

swiping the calendar to the left or right shows the next or previous month. Before, nothing happened and only the arrows worked. Tapping a day still picks it, and the page still scrolls when you pull it up.

**Fixed:** a short message at the bottom of the screen, like "Saved", stays on one line. Before, it could be broken in two on the phone.

Checked on a PC with the phone's system: the calendar with a stand-in for a finger and with a mouse, in two text sizes, up to the first and the last month. On a Fairphone 6: updated over 1.0.18 with an app PIN, swiping the calendar with a stand-in for a mouse, and the message "Saved". Not tried: a real finger on the screen, and turning the phone itself.

## v1.0.18 (2026-12-29)

**Better:** Typing with the phone on its side: when the keyboard leaves only a low strip of the window, the page scrolls to the field you type in and keeps the cursor in sight. The tab bar steps aside meanwhile, and on the Sort tab the address does too. With large text, wide buttons show all their words.

Found by testing on a PC with the phone's system, and checked there: typing in windows as low as the keyboard leaves, at normal and twice the text size, all pages upright and sideways, and 100 starts in a row. Checked on a Fairphone 6 with a made-up address on a stand-in server: the update from 1.0.17 with an app PIN and a stand-in for the fingerprint reader, and a wrong PIN. Not tried: a real finger, and turning the phone itself.

## v1.0.17 (2026-12-28)

**Better:** The PIN of the app lock is kept more carefully. When the phone's storage is full or its keyring doesn't take a new PIN, BinCtrl says so and your old PIN keeps working. Your PIN also stays when the phone's keyring service, gnome-keyring, is replaced by its successor oo7. With large text, the tile on the You page stays a square. A rare case in which the app wouldn't have opened is gone; it was found by reading the code and never seen in BinCtrl.

Found by testing on a PC with the phone's system, and checked there: a full storage, the change of keyring service, "Forgot PIN?", 100 starts in a row, and all pages at twice the text size, upright and sideways. Checked on a Fairphone 6 with made-up addresses on a stand-in server: the update from 1.0.16 with an app PIN and a stand-in for the fingerprint reader, a wrong PIN, and changing the PIN. Not tried: a real finger.

## v1.0.16 (2026-12-27)

Leaving Settings while BinCtrl asked for your finger could still turn fingerprint unlock on. The question now ends when you leave the page. (Seen on a Fairphone 6 with a stand-in fingerprint reader; not tried with a real finger.)

## v1.0.15 (2026-12-27)

**Better:** - A setting that can't be saved, for example because the storage is full, is said instead of being lost without a word.
- Pages no longer run off the screen with very large text in German and French, and longer descriptions aren't cut off after a few lines.
- The opening hours of the parks write the days of the week with a capital in English and German: "opens Tuesday 10:00".
- The dots of a long PIN stay on the screen.
- A screen reader reads the delete key of the PIN pad by its name.
- The corners of a long message no longer cut into its words.
- Calendar and settings files you save are written whole: when that fails, the file from before stays. (Found by reading the code.)

Security: stricter checks when you change the PIN, turn on the fingerprint or turn off the app lock. The PIN page opened from Settings has a back button.

Tried on a Fairphone 6 with a stand-in server and a stand-in fingerprint reader, with the update from 1.0.14; the PIN, the addresses and the settings stay. French, and the names for a screen reader, on a PC with the phone's system. Not tried with a real finger.

## v1.0.14 (2026-12-25)

no backup is made while your addresses can't be read: it would have been one without addresses, and restoring it later replaces all of them (only checked in the code, not seen on a phone). The keys of the PIN page stay in place while its text changes; at large text, taps could miss. **New:** short vibrations on tabs, switches and PIN keys, and a firmer one for a wrong PIN, in the same places as on Android. They follow the phone's own feedback setting. Not tried: fingerprint, and whether the vibrations are felt.

## v1.0.13 (2026-12-25)

A damaged file on this phone (settings or addresses) no longer makes BinCtrl start over without a word: what can still be read stays, the damaged file is kept as a copy, and you are told once. Removing an address says so when it couldn't be saved, and then the address stays. What you were typing stays when the app locks. **Security:** when the app lock's own file is damaged or gone, BinCtrl stays locked with your PIN, or waits for the phone's keyring. While the app is locked, open menus and windows are hidden too.

## v1.0.12 (2026-12-25)

Security: while BinCtrl is locked, open menus and windows are hidden too. They come back when you unlock it.

## v1.0.11 (2026-12-24)

With the app lock on, opening the menu of a text field no longer locks the app. A right PIN typed while the keyring doesn't answer yet is no longer called wrong: the app waits for the keyring and then opens. Text fields have a name for screen readers.

## v1.0.10 (2026-12-23)

Two kinds of waste that share one name in your language (such as bulky waste, and bulky waste on request) now say what sets them apart, in Sorting, its search, the reminder settings and "This month". At large text the calendar and the recycling parks fit the screen in every language.

## v1.0.9 (2026-12-23)

The evening reminder for the bins is no longer lost when NtfyCtrl (1.0.9 or older) wakes BinCtrl just before its time. "Forgot PIN?" now erases everything BinCtrl keeps on this phone and says exactly what goes, as on Android; cut off halfway, it finishes at the next start.

## v1.0.8 (2026-12-23)

"Forgot PIN?" now asks twice, deletes your addresses and their saved calendars first and takes the lock off last. If the app is stopped halfway, the reset is finished at the next start, before anything is shown. Long messages are no longer cut off with large text.

## v1.0.7 (2026-12-22)

BinCtrl no longer wakes up to refresh its pages while it is behind another app or the phone is locked.

## v1.0.6 (2026-12-22)

Tapping the tab you are on scrolls back to the top; messages at the bottom wrap instead of being cut off.

## v1.0.5 (2026-12-17)

The app lock is harder to get around: it stays on when its settings file is removed, the wait after wrong PINs survives a restart, the app locks when the phone's screen locks, and Forgot PIN asks for the phone's password first. Messages appear above the tab bar.

## v1.0.4 (2026-12-16)

Final review on a real phone: layout and text fixes (labels no longer cut off, in all four languages), lower idle CPU use where found, and screenshots for GNOME Software. Details in the commits.

## v1.0.3 (2026-12-15)

The floating tab bar sits lower: 12 px above the bottom edge instead of higher up, with lists, mini player, buttons and toasts moved along.

## v1.0.2 (2026-12-15)

Find your town by name (e.g. Rumbeke), and a postcode now lists each of its places (8800: Roeselare, Beveren, Oekene, Rumbeke); the place you pick is the one shown.

## v1.0.1 (2026-12-15)

Full review: memory leaks fixed, lower idle battery use, smoother scrolling with the Android blur, text grows with the system text size, no keyboard popping up on page open, a "Run in the background" switch where the app can run in the background, translations and dates in your language, and many smaller look and stability fixes.

## v1.0.0 (2026-12-14)

First release.
