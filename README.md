# Rolodex (fili-contact)

<p align="center"><img src="docs/screenshot.png" alt="Rolodex: the address book and a contact card" width="820"></p>

The address book of Filigrane: **one card per person**, gathered from the applications that know people (Facteur, Conversations…)
without replacing their own books. Rust, cxx-qt, the `fili-ui` kit, the anatomy of every Filigrane window (header, sidebar,
footer, menu in the fili-bar, `ctl` commands, Lia).

## Features

**One book from several sources**
- Each application declares a *provider* (`shell/contacts/<name>.toml`, `command = "fili-mail contacts --json"`): the rows it
  prints are merged by e-mail and phone number (E.164) into cards. Automated addresses are left out.
- Cards are standard vCard 4.0 files in `~/.local/share/filigrane/contacts/`. Nothing is locked in, nothing runs in the
  background.
- The card shows where each address and number came from.

**The window**
- Sidebar: Everyone, Recent, one entry per source; it folds to icons.
- Search.
- *Write* (Facteur) or *Message in…* (Conversations) in one click; copy an address, a number or the whole card.
- New, edit and delete your own cards: name, organisation, e-mails, phones, address, birthday, note.
- Photos: a picture you choose, the profile pictures of Conversations, the icon of the sender's site.
- Several people selected at once: write to them, delete them.
- Duplicates are suggested (Merge or Not the Same), Ctrl+click merges by hand, Separate undoes a merge, Ctrl+Z.

**Exchange**
- vCard import and export, Share.
- CardDAV accounts (password in the keyring, optional push, conflicts kept).
- Birthdays as a calendar followed by Agenda (`fili-contact birthdays --subscribe`).

**Command line** (`--json`, for scripts and Lia): `list`, `show`, `lookup EMAIL|PHONE`, `suggest PREFIX [--kind email|phone]`,
`refresh`, `providers`, `duplicates`, `merge`, `split`, `not-same`, `undo`, `add`, `edit`, `rm`, `import`, `export`,
`account add`.

Contract: docs/api.md of Filigrane, "Contacts". Plan: docs/plan-fili-contact.md.

## On the Filigrane desktop

- The whole menu of the window, shortcuts included, in the global menu of the fili-bar.
- **`ctl`**: `fili-contact ctl …` drives the open window with named commands, listed in `shell/ctl/` (`fili-api show fili-contact`) and
  checked against the code by the CI. Scripts and the assistant call a command by its name instead of reading screenshots or
  simulating keystrokes: faster, more reliable, and far fewer tokens.
- **Lia** (optional): the button of the header, "Ask Lia…" in the menu or Mod+Ctrl+Y opens a session scoped to this
  application, which already knows its commands.
- Named themes, light, dark and accent followed live; header and status bar can be hidden; window buttons, window actions
  panel and Minimize.
- Debug panel (Ctrl+Shift+L) and log; a real bug becomes an incident (nothing is reported without your agreement).
- About card, French translation, optional settings in `~/.config/filigrane/fili-contact.toml`.

## Build

Needs Qt 6 (Quick).

```
make            # release binary
make dev run    # fast build, QML read from the source folders
make check      # formatting, tests, translations, bar menu, ctl catalog
```

Lives in filigrane-os/fili-contact; the Filigrane distribution pins a tag (`apps/fili-contact/upstream`). License GPL-3.0-or-later.

## Weight

Measured on each release (window with the cards of two applications, resident memory, CPU idle).

| Version | RAM (RSS) | CPU idle |
|---|---|---|
| 0.1.0 | to measure | 0 % |
