# Changelog

## 0.3.1

- Menus: one taller than the window scrolls, a submenu without room beside its menu takes its place with a row to go back,
  and the arrow keys skip separators and unavailable entries in submenus too (fili-ui kit v0.46.0).

## 0.3.0

- Themes may bring ornaments ([decor] of the theme file, see the noel theme): snow, a frame and figures around the window, in the sidebar, on dialogs and buttons. A window that is already open takes them, and gives them back, when the theme changes. Nothing changes under a theme without them (fili-ui kit v0.43.1).

## 0.2.2

- Fixed: the line under the name ran out of the About card; it now wraps.
- fili-ui kit 0.35.1.

## 0.2.1

- The window follows the named themes (`[theme] base`): the theme is now read by the kit.

## 0.2.0

- Share…: send one or several people as a vCard file to an application (Facteur, Conversations), by Bluetooth or LocalSend.

## 0.1.1

- Person editor: the note scrolls like every other view (kinetic scroll, scroll bar of the kit).

## 0.1.0

First version: the address book of Filigrane.

- Window: a Minimize button in the header (fili-ui 0.24.0, `fili-window`).
- One card per person, gathered from the applications that declare a contacts provider (`shell/contacts/<name>.toml`,
  docs/api.md of Filigrane): Facteur (addresses, Google Contacts) and Conversations (WhatsApp, Google Messages). People who
  share an address or a phone number (E.164) are one card; automated addresses (no-reply…) are left out.
- Cards are vCard 4.0 files, one per person, in `~/.local/share/filigrane/contacts/`; a refresh rewrites only what changed and
  keeps the people of an application that could not be read.
- Window: sidebar (everyone, recent, one row per source), list with search (name, address, number, organization), card with where
  each value came from, *Write* and *Message in…*.
- Doubles: people who share nothing but look alike ("Marie", "Marie mimi", "marie Martin") are suggested in *Duplicates*
  (same name, one name inside the other, an address that looks like the name; a word everybody has, like your own first name,
  proposes nothing). *Merge*, *Not the same person* (never suggested again), Ctrl+click to merge by hand, *Separate* on a
  card, Ctrl+Z. Decisions are kept in `decisions.json` next to the cards, so a refresh keeps them.
- Writing: *New person*, *Edit…* (name, organization, e-mails, phones, address, birthday, note), *Delete*, Import and Export of
  vCard files, all with Ctrl+Z. What you write lives in your own vCard files (`own/`), is added to what the applications give
  and its name wins; deleting a person the applications know hides their rows. CLI: `add`, `edit`, `rm`, `import`, `export`.
- Photo: choose a picture for a person (a private copy is kept; exports carry it inside the vCard; foreign vCards with a photo
  import it).
- Birthdays: the book keeps `birthdays.ics` (a yearly all-day event per birthday); *File > Show Birthdays in Agenda* (or
  `fili-contact birthdays --subscribe`) makes Agenda follow it as a read-only calendar (needs an Agenda that follows `file://`
  links).
- CardDAV (Nextcloud, Fastmail, iCloud, any server): *File > Add CardDAV Account…* or `fili-contact account add ADDRESS USER
  [--push]` (the password on the standard input, kept in the keyring). The address books become sources of the book and are read
  again at each refresh. With `--push`, the people you make or import here are kept on the server too (vCard 3.0, changes and
  deletions follow); a conflict goes to the server's version, yours is kept in `dav/<account>/conflicts/` and said in the
  footer. What you write on top of a person that lives on a server stays on this computer.
- Automated senders (no-reply, GitHub notifications, one-message reply addresses) are not people.
- Pictures: profile pictures of Conversations and the icon of a sender's site (Facteur), fetched in the background.
- Command line: `list`, `show`, `lookup`, `suggest`, `refresh`, `providers`, `duplicates`, `merge`, `split`, `not-same`, `undo` (`--json`), and `ctl` for the open window.
