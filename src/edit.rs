// Writing: the people the user creates, edits, deletes, imports and exports. What the applications know stays theirs (a refresh
// brings it back): the user's own details live in vCard files of their own, `own/<uid>.vcf` in the store, which Rolodex reads
// as one more provider (`rolodex`). Editing a person adds to it: the own row is joined to the person by a decision, and its
// name wins over the ones the applications give. Deleting a person that applications know hides their rows (`hidden`).
// Every change takes a snapshot first (`undo/`): Ctrl+Z puts back the decisions and the own files.
use std::path::{Path, PathBuf};

use crate::{
    book,
    dupes::{self, Decisions},
    vcard::{self, Card, Row},
};

pub const PROVIDER: &str = "rolodex";

/// What the user typed for a person
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Details {
    pub name: String,
    pub org: String,
    pub address: String,
    pub birthday: String,
    pub note: String,
    /// A picture file: the one chosen (any path), or the copy already kept; empty for none
    pub photo: String,
    pub emails: Vec<String>,
    pub phones: Vec<String>,
}

impl Details {
    pub fn from_json(v: &serde_json::Value) -> Details {
        let text = |k: &str| v[k].as_str().unwrap_or("").trim().to_string();
        let list = |k: &str| -> Vec<String> {
            v[k].as_array()
                .into_iter()
                .flatten()
                .filter_map(|x| x.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        };
        Details {
            name: text("name"),
            org: text("org"),
            address: text("address"),
            birthday: text("birthday"),
            note: text("note"),
            photo: text("photo").trim_start_matches("file://").to_string(),
            emails: list("emails"),
            phones: list("phones"),
        }
    }

    /// What is wrong with the details, in English, or None
    pub fn problem(&self) -> Option<&'static str> {
        if self.name.is_empty() && self.emails.is_empty() && self.phones.is_empty() {
            return Some("A person needs a name, an address or a number");
        }
        if self
            .emails
            .iter()
            .any(|e| !e.contains('@') || e.contains(char::is_whitespace))
        {
            return Some("An e-mail address needs an @ and no space");
        }
        if !self.birthday.is_empty() && vcard::birthday(&self.birthday).is_none() {
            return Some("A birthday is written 1990-01-31, or --01-31 without the year");
        }
        None
    }

    /// The card of these details; `photo` is the path of the copy kept for it
    fn card(&self, uid: &str, photo: &str) -> Card {
        Card {
            uid: uid.into(),
            name: self.name.clone(),
            org: self.org.clone(),
            address: self.address.clone(),
            birthday: vcard::birthday(&self.birthday).unwrap_or_default(),
            note: self.note.clone(),
            photo: photo.into(),
            emails: self.emails.clone(),
            phones: self.phones.clone(),
            rows: Vec::new(),
        }
    }

    pub fn of_row(r: &Row) -> Details {
        Details {
            name: r.name.clone(),
            org: r.org.clone(),
            address: r.address.clone(),
            birthday: r.birthday.clone(),
            note: r.note.clone(),
            photo: r.photo.clone(),
            emails: r.emails.clone(),
            phones: r.phones.clone(),
        }
    }
}

pub fn own_dir(dir: &Path) -> PathBuf {
    dir.join("own")
}

fn own_file(dir: &Path, uid: &str) -> PathBuf {
    let safe: String = uid
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    own_dir(dir).join(format!("{safe}.vcf"))
}

/// The rows of the people the user wrote down themselves
pub fn load_own(dir: &Path) -> Vec<Row> {
    let Ok(read) = std::fs::read_dir(own_dir(dir)) else {
        return Vec::new();
    };
    let mut rows: Vec<Row> = read
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "vcf"))
        .filter_map(|p| vcard::read(&std::fs::read_to_string(p).ok()?))
        .map(|c| Row {
            provider: PROVIDER.into(),
            id: c.uid,
            source: PROVIDER.into(),
            name: c.name,
            emails: c.emails,
            phones: c.phones,
            org: c.org,
            address: c.address,
            birthday: c.birthday,
            note: c.note,
            photo: c.photo,
            ..Row::default()
        })
        .collect();
    rows.sort_by(|a, b| a.id.cmp(&b.id));
    rows
}

pub fn photos_dir(dir: &Path) -> PathBuf {
    own_dir(dir).join("photos")
}

/// Keeps a private copy of the picture chosen for a person (a file the user may move or delete later): returns its path, or
/// "" when there is none. A picture already kept is left as it is.
fn keep_photo(dir: &Path, uid: &str, source: &str) -> Result<String, String> {
    let kept = photos_dir(dir);
    let stem: String = uid
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let remove_old = |except: &str| {
        for f in std::fs::read_dir(&kept)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
        {
            if f.file_stem().is_some_and(|s| s.to_string_lossy() == stem)
                && f.to_string_lossy() != except
            {
                let _ = std::fs::remove_file(f);
            }
        }
    };
    if source.is_empty() {
        remove_old("");
        return Ok(String::new());
    }
    if Path::new(source).starts_with(&kept) {
        return Ok(source.into());
    }
    let bytes = if let Some(data) = source.strip_prefix("data:") {
        vcard::base64_decode(data.split_once("base64,").map_or("", |(_, b)| b))
            .ok_or("the picture is not readable")?
    } else {
        let meta = std::fs::metadata(source).map_err(|e| format!("{source}: {e}"))?;
        if meta.len() > 8 * 1024 * 1024 {
            return Err("The picture is larger than 8 MB".into());
        }
        std::fs::read(source).map_err(|e| format!("{source}: {e}"))?
    };
    let mime = vcard::picture_mime(&bytes)
        .ok_or("This file is not a picture (PNG, JPEG, WebP, GIF or BMP)")?;
    std::fs::create_dir_all(&kept).map_err(|e| e.to_string())?;
    let path = kept.join(format!("{stem}.{}", vcard::extension_of(mime)));
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    remove_old(&path.to_string_lossy());
    Ok(path.display().to_string())
}

fn write_own(dir: &Path, uid: &str, d: &Details) -> Result<(), String> {
    let path = own_file(dir, uid);
    std::fs::create_dir_all(own_dir(dir)).map_err(|e| e.to_string())?;
    let photo = keep_photo(dir, uid, &d.photo)?;
    let tmp = path.with_extension("vcf.tmp");
    {
        use std::io::Write;
        let mut o = std::fs::OpenOptions::new();
        o.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
        o.open(&tmp)
            .and_then(|mut f| {
                f.write_all(vcard::write_with(&d.card(uid, &photo), false, false).as_bytes())
            })
            .map_err(|e| e.to_string())?;
    }
    std::fs::rename(tmp, path).map_err(|e| e.to_string())
}

fn new_uid() -> String {
    format!("own-{}", &book::new_uid()[..13])
}

/// The id of what the user adds on top of a person of the applications (it is theirs alone: never sent to a server)
fn new_overlay() -> String {
    format!("overlay-{}", &book::new_uid()[..13])
}

/// A person the user made or imported (their own, not an addition to someone else): what a `CardDAV` account may keep for them
pub fn is_theirs(row_id: &str) -> bool {
    row_id.starts_with("own-")
}

/// The ids of the people of the user's own
pub fn own_ids(dir: &Path) -> Vec<String> {
    load_own(dir).into_iter().map(|r| r.id).collect()
}

/// A person of the user's own, written from a vCard (what a server holds): the file with this id is replaced
pub fn replace_own(dir: &Path, id: &str, text: &str) -> Result<(), String> {
    let c = vcard::read(text).ok_or("not a vCard")?;
    let d = Details::of_row(&Row {
        name: c.name,
        emails: c.emails.into_iter().filter(|e| e.contains('@')).collect(),
        phones: c.phones,
        org: c.org,
        address: c.address,
        birthday: c.birthday,
        note: c.note,
        photo: c.photo,
        ..Row::default()
    });
    write_own(dir, id, &d)
}

/// A person of the user's own
pub fn create(dir: &Path, d: &Details) -> Result<Vec<Card>, String> {
    if let Some(p) = d.problem() {
        return Err(p.into());
    }
    dupes::snapshot(dir)?;
    write_own(dir, &new_uid(), d)?;
    dupes::rebuild_from_store(dir)
}

/// The user's details of a person: its own row is changed, or made and joined to the person
pub fn edit(dir: &Path, uid: &str, d: &Details) -> Result<Vec<Card>, String> {
    if let Some(p) = d.problem() {
        return Err(p.into());
    }
    let cards = book::load_from(dir);
    let card = cards
        .iter()
        .find(|c| c.uid == uid)
        .ok_or("no such person")?;
    dupes::snapshot(dir)?;
    if let Some(own) = card.rows.iter().find(|r| r.provider == PROVIDER) {
        write_own(dir, &own.id, d)?;
    } else {
        let id = new_overlay();
        write_own(dir, &id, d)?;
        let mut dec = Decisions::load(dir);
        let mut group: Vec<String> = card.rows.iter().map(Row::key).collect();
        group.push(
            Row {
                provider: PROVIDER.into(),
                id,
                ..Row::default()
            }
            .key(),
        );
        dec.same.push(group);
        dec.save(dir).map_err(|e| e.to_string())?;
    }
    dupes::rebuild_from_store(dir)
}

/// The details the user wrote for a person (empty when none): what the editor starts from
pub fn mine(card: &Card) -> Details {
    card.rows
        .iter()
        .find(|r| r.provider == PROVIDER)
        .map(Details::of_row)
        .unwrap_or_default()
}

/// A person is deleted: the files of the user's own go, the rows of the applications are hidden
pub fn delete(dir: &Path, uid: &str) -> Result<Vec<Card>, String> {
    delete_many(dir, &[uid.to_string()])
}

/// Several people deleted in one step (one undo takes them all back)
pub fn delete_many(dir: &Path, uids: &[String]) -> Result<Vec<Card>, String> {
    let cards = book::load_from(dir);
    let found: Vec<&Card> = uids
        .iter()
        .filter_map(|u| cards.iter().find(|c| &c.uid == u))
        .collect();
    if found.is_empty() {
        return Err("no such person".into());
    }
    dupes::snapshot(dir)?;
    let mut dec = Decisions::load(dir);
    for card in found {
        for r in &card.rows {
            if r.provider == PROVIDER {
                let _ = std::fs::remove_file(own_file(dir, &r.id));
                let _ = keep_photo(dir, &r.id, "");
            } else {
                dec.hidden.insert(r.key());
            }
        }
    }
    dec.save(dir).map_err(|e| e.to_string())?;
    dupes::rebuild_from_store(dir)
}

/// The people of a vCard file (any number of cards), as people of the user's own; returns how many
pub fn import(dir: &Path, text: &str) -> Result<(usize, Vec<Card>), String> {
    let mut people = Vec::new();
    for block in text.replace("\r\n", "\n").split("BEGIN:VCARD").skip(1) {
        let block = format!("BEGIN:VCARD{block}");
        // A card without a UID gets one: the file of another book may not have it
        let block = if block
            .lines()
            .any(|l| l.to_ascii_uppercase().starts_with("UID"))
        {
            block
        } else {
            block.replacen("BEGIN:VCARD", &format!("BEGIN:VCARD\nUID:{}", new_uid()), 1)
        };
        if let Some(c) = vcard::read(&block) {
            let mut d = Details::of_row(&Row {
                name: c.name.clone(),
                emails: c.emails.clone(),
                phones: c.phones.clone(),
                org: c.org.clone(),
                address: c.address.clone(),
                birthday: c.birthday.clone(),
                note: c.note.clone(),
                photo: c.photo.clone(),
                ..Row::default()
            });
            d.emails.retain(|e| e.contains('@'));
            if d.problem().is_none() {
                people.push(d);
            }
        }
    }
    if people.is_empty() {
        return Err("no vCard with a name, an address or a number in this file".into());
    }
    dupes::snapshot(dir)?;
    for d in &people {
        write_own(dir, &new_uid(), d)?;
    }
    Ok((people.len(), dupes::rebuild_from_store(dir)?))
}

/// The cards as a vCard file for other address books
pub fn export(cards: &[Card]) -> String {
    cards
        .iter()
        .map(|c| vcard::write_with(c, false, true))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("fili-contact-edit-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn details(name: &str, emails: &[&str]) -> Details {
        Details {
            name: name.into(),
            emails: emails
                .iter()
                .map(std::string::ToString::to_string)
                .collect(),
            ..Details::default()
        }
    }

    #[test]
    fn a_person_is_created_edited_deleted_and_each_step_undone() {
        let d = dir("crud");
        let cards = create(
            &d,
            &Details {
                birthday: "1990-01-31".into(),
                note: "Met at\nthe fair".into(),
                phones: vec!["06 12 34 56 78".into()],
                ..details("Ada", &["ada@x.org"])
            },
        )
        .unwrap();
        assert_eq!(cards.len(), 1);
        let ada = &cards[0];
        assert_eq!(
            (ada.name.as_str(), ada.birthday.as_str(), ada.note.as_str()),
            ("Ada", "1990-01-31", "Met at\nthe fair")
        );
        // Edited
        let cards = edit(&d, &ada.uid, &details("Ada Lovelace", &["ada@x.org"])).unwrap();
        assert_eq!(cards[0].name, "Ada Lovelace");
        assert_eq!(cards[0].uid, ada.uid, "the same person");
        // Undone, then deleted
        assert_eq!(dupes::undo(&d).unwrap()[0].name, "Ada");
        let cards = delete(&d, &ada.uid).unwrap();
        assert!(cards.is_empty());
        assert!(load_own(&d).is_empty());
        assert_eq!(
            dupes::undo(&d).unwrap().len(),
            1,
            "a deleted person comes back"
        );
        assert_eq!(load_own(&d).len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn editing_a_person_of_the_applications_adds_to_it_and_deleting_hides_it() {
        let d = dir("apps");
        let app = Row {
            provider: "fili-mail".into(),
            id: "mail:bob@x.org".into(),
            source: "fili-mail".into(),
            name: "bob".into(),
            emails: vec!["bob@x.org".into()],
            ..Row::default()
        };
        book::save(
            &d,
            &book::merge(
                vec![app.clone()],
                &std::collections::HashMap::default(),
                "FR",
                &Decisions::default(),
            ),
        )
        .unwrap();
        let uid = book::load_from(&d)[0].uid.clone();
        // The name the user writes wins; the address of the application stays
        let cards = edit(
            &d,
            &uid,
            &Details {
                name: "Bob Martin".into(),
                org: "Acme".into(),
                ..Details::default()
            },
        )
        .unwrap();
        assert_eq!(cards.len(), 1);
        assert_eq!(
            (cards[0].name.as_str(), cards[0].org.as_str()),
            ("Bob Martin", "Acme")
        );
        assert_eq!(cards[0].emails, vec!["bob@x.org"]);
        assert_eq!(mine(&cards[0]).name, "Bob Martin");
        // A refresh (the application's row again) keeps it
        let again = book::merge(
            vec![app.clone()].into_iter().chain(load_own(&d)).collect(),
            &std::collections::HashMap::default(),
            "FR",
            &Decisions::load(&d),
        );
        assert_eq!((again.len(), again[0].name.as_str()), (1, "Bob Martin"));
        // Deleted: nothing comes back from the application
        assert!(delete(&d, &cards[0].uid).unwrap().is_empty());
        let after = book::merge(
            vec![app].into_iter().chain(load_own(&d)).collect(),
            &std::collections::HashMap::default(),
            "FR",
            &Decisions::load(&d),
        );
        assert!(after.is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_picture_is_kept_privately_exported_inside_and_undone_with_the_person() {
        let d = dir("photo");
        let src =
            std::env::temp_dir().join(format!("fili-contact-pic-src-{}.png", std::process::id()));
        std::fs::write(&src, b"\x89PNG\r\n\x1a\n0123456789").unwrap();
        let cards = create(
            &d,
            &Details {
                photo: src.display().to_string(),
                ..details("Ada", &[])
            },
        )
        .unwrap();
        let kept = book::photo_of(&cards[0]);
        assert!(
            kept.starts_with(&photos_dir(&d).display().to_string()) && Path::new(&kept).is_file(),
            "{kept}"
        );
        // The file the user chose can go: the copy stays
        std::fs::remove_file(&src).unwrap();
        assert!(Path::new(&kept).is_file());
        assert!(export(&cards).contains("PHOTO:data:image/png;base64,"));
        // Not a picture: refused, nothing changes
        let text =
            std::env::temp_dir().join(format!("fili-contact-notpic-{}.txt", std::process::id()));
        std::fs::write(&text, "hello").unwrap();
        assert!(
            edit(
                &d,
                &cards[0].uid,
                &Details {
                    photo: text.display().to_string(),
                    ..details("Ada", &[])
                }
            )
            .is_err()
        );
        // Removed, then the person deleted and brought back with the picture
        let cards = edit(&d, &cards[0].uid, &details("Ada", &[])).unwrap();
        assert_eq!(book::photo_of(&cards[0]), "");
        assert!(!Path::new(&kept).exists());
        assert!(dupes::undo(&d).is_ok());
        assert!(Path::new(&kept).is_file(), "undo brings the picture back");
        let _ = std::fs::remove_file(text);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn several_people_are_deleted_in_one_step_and_come_back_together() {
        let d = dir("many");
        create(&d, &details("Ada", &["ada@x.org"])).unwrap();
        create(&d, &details("Bob", &["bob@x.org"])).unwrap();
        let cards = create(&d, &details("Cy", &["cy@x.org"])).unwrap();
        let two: Vec<String> = cards
            .iter()
            .filter(|c| c.name != "Cy")
            .map(|c| c.uid.clone())
            .collect();
        assert_eq!(delete_many(&d, &two).unwrap().len(), 1);
        assert_eq!(
            dupes::undo(&d).unwrap().len(),
            3,
            "one undo for the whole step"
        );
        assert!(delete_many(&d, &["nobody".to_string()]).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn what_is_wrong_is_said() {
        assert!(details("", &[]).problem().is_some());
        assert!(details("A", &["no-at"]).problem().is_some());
        assert!(
            Details {
                birthday: "31/01/1990".into(),
                ..details("A", &[])
            }
            .problem()
            .is_some()
        );
        assert!(
            Details {
                birthday: "--01-31".into(),
                ..details("A", &[])
            }
            .problem()
            .is_none()
        );
    }

    #[test]
    fn import_and_export_round_trip() {
        let d = dir("vcf");
        let text = "BEGIN:VCARD\nVERSION:3.0\nFN:Sam Smith\nEMAIL:sam@x.org\nTEL:+33612345678\nBDAY:19900131\nADR:;;1 rue X;Lyon;;69000;France\nNOTE:hi\nEND:VCARD\nBEGIN:VCARD\nVERSION:3.0\nFN:No Uid\nEND:VCARD\nBEGIN:VCARD\nVERSION:3.0\nEND:VCARD\n";
        let (n, cards) = import(&d, text).unwrap();
        assert_eq!((n, cards.len()), (2, 2));
        let sam = cards.iter().find(|c| c.name == "Sam Smith").unwrap();
        assert_eq!(
            (sam.birthday.as_str(), sam.address.as_str()),
            ("1990-01-31", "1 rue X, Lyon, 69000, France")
        );
        let out = export(std::slice::from_ref(sam));
        assert!(
            out.contains("BDAY:19900131")
                && out.contains("EMAIL:sam@x.org")
                && !out.contains("X-FILI")
        );
        assert!(import(&d, "nothing").is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
}
