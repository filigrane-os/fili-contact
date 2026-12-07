# Rolodex (`fili-contact`)

Rolodex is the address book of the user: one card per person, gathered from the applications that know people (Facteur: the
addresses of the mail and the Google Contacts; Conversations: the numbers of WhatsApp and Google Messages). The cards are vCard
files in `~/.local/share/filigrane/contacts/`, rebuilt from the applications: this version reads, it does not edit.
- Find people with the command line, not with the window: `fili-contact lookup EMAIL|PHONE --json` (the person with this address
  or number, `null` when none), `fili-contact suggest PREFIX --json [--kind email|phone]`, `fili-contact show UID|NAME --json`,
  `fili-contact list --json [--source SOURCE]`. A phone number is matched in any form (`06 12 34 56 78`, `+33612345678`).
- `fili-contact refresh` reads the applications again (`fili-contact providers` lists them). An application that cannot be read
  keeps its people from last time: say which one failed.
- `fili-contact ctl [--pid PID] show UID` shows a card in the open window; `ctl action NAME` runs a command of its menu (write,
  message, copy, refresh, show-everyone, show-recent).
- Write to someone: Facteur (`fili-mail mailto:ADDRESS` opens a new message); a message: the `open` command of the row, in the
  card (`Message in Conversations`). Never send a message or a mail yourself unless the user asked for that one.
- These are the people the user knows: never send their names, addresses or numbers outside the machine.
