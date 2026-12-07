# Rolodex (fili-contact)

The address book of Filigrane: **one card per person**, gathered from the applications that know people (Facteur, Conversations…)
without replacing their own books. Rust, cxx-qt, the `fili-ui` kit, the anatomy of every Filigrane window (header, sidebar,
footer, menu in the fili-bar, `ctl` commands, Lia).

- Each application declares a *provider* (`shell/contacts/<name>.toml`, `command = "fili-mail contacts --json"`): the rows it
  prints are merged by e-mail and phone number (E.164) into cards, stored as standard vCard files in
  `~/.local/share/filigrane/contacts/`. Nothing is locked in and nothing runs in the background.
- The card shows where each address and number came from, and *Write* (Facteur) or *Message in…* (Conversations) in one click.
- For scripts and Lia: `fili-contact lookup EMAIL|PHONE --json`, `suggest PREFIX [--kind email|phone]`, `show`, `list`, `refresh`.
- Contract: docs/api.md of Filigrane, "Contacts". Plan: docs/plan-fili-contact.md.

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
