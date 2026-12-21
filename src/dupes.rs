// Merging people who are one person without sharing an address or a number ("Marie", "Marie mimi", "marie Martin"): the
// decisions of the user, kept apart from the cards, and the suggestions the book makes from them.
//
// The cards are rebuilt from the applications at every refresh, so a merge cannot live in a card: it is a decision about rows
// of the applications (docs/api.md, "Contacts"), kept in `decisions.json` next to the cards and applied by every merge:
//   same     groups of rows that are one person (a merge made by hand, or a suggestion accepted)
//   isolate  rows that never join another by a shared address or number (a merge undone, "Separate")
//   apart    pairs of rows of two people the user said are not the same person (never suggested again)
// `decisions.prev.json` is the file before the last change: one undo.
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use crate::{
    book::{self, fold},
    edit, i18n,
    vcard::{Card, Row},
};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Decisions {
    pub same: Vec<Vec<String>>,
    pub isolate: BTreeSet<String>,
    pub apart: BTreeSet<(String, String)>,
    /// Rows of people the user deleted: left out of the book
    pub hidden: BTreeSet<String>,
}

fn file(dir: &Path) -> PathBuf {
    dir.join("decisions.json")
}

fn undo_dir(dir: &Path) -> PathBuf {
    dir.join("undo")
}

impl Decisions {
    pub fn parse(text: &str) -> Decisions {
        let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
        let strings = |v: &Value| -> Vec<String> {
            v.as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect()
        };
        Decisions {
            same: v["same"]
                .as_array()
                .into_iter()
                .flatten()
                .map(strings)
                .filter(|g| g.len() > 1)
                .collect(),
            isolate: strings(&v["isolate"]).into_iter().collect(),
            apart: v["apart"]
                .as_array()
                .into_iter()
                .flatten()
                .map(strings)
                .filter(|p| p.len() == 2)
                .map(|p| order(&p[0], &p[1]))
                .collect(),
            hidden: strings(&v["hidden"]).into_iter().collect(),
        }
    }

    pub fn to_json(&self) -> Value {
        json!({"v": 1, "same": self.same, "isolate": self.isolate, "apart": self.apart.iter().map(|(a, b)| [a, b]).collect::<Vec<_>>(), "hidden": self.hidden})
    }

    pub fn load(dir: &Path) -> Decisions {
        Decisions::parse(&std::fs::read_to_string(file(dir)).unwrap_or_default())
    }

    /// Writes the decisions (the undo of a change is the snapshot taken before it, see `snapshot`)
    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        write_private(
            &file(dir),
            &(serde_json::to_string_pretty(&self.to_json()).unwrap_or_default() + "\n"),
        )
    }

    /// Whether any row of `a` and any row of `b` were said to be different people
    fn apart_from(&self, a: &[String], b: &[String]) -> bool {
        a.iter()
            .any(|x| b.iter().any(|y| self.apart.contains(&order(x, y))))
    }
}

fn order(a: &str, b: &str) -> (String, String) {
    if a <= b {
        (a.into(), b.into())
    } else {
        (b.into(), a.into())
    }
}

fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    let tmp = path.with_extension("json.tmp");
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o.open(&tmp)?.write_all(text.as_bytes())?;
    std::fs::rename(tmp, path)
}

// ---- Operations ---------------------------------------------------------------------------------------------------

fn keys_of(cards: &[Card], uids: &[String]) -> Vec<Vec<String>> {
    uids.iter()
        .filter_map(|u| cards.iter().find(|c| &c.uid == u))
        .map(|c| c.rows.iter().map(Row::key).collect())
        .collect()
}

/// Changes the decisions, then builds the cards again from the rows the store holds (no application is read) and saves them
fn apply(
    dir: &Path,
    change: impl FnOnce(&[Card], &mut Decisions) -> bool,
) -> Result<Vec<Card>, String> {
    let cards = book::load_from(dir);
    let mut dec = Decisions::load(dir);
    if !change(&cards, &mut dec) {
        return Err("nothing to change".into());
    }
    snapshot(dir)?;
    dec.save(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?;
    rebuild(dir, cards, &dec)
}

fn rebuild(dir: &Path, cards: Vec<Card>, dec: &Decisions) -> Result<Vec<Card>, String> {
    let old = cards
        .iter()
        .flat_map(|c| c.rows.iter().map(|r| (r.key(), c.uid.clone())))
        .collect();
    // The rows of the applications as the store holds them, and the people of the user's own as the files say now
    let rows = cards
        .into_iter()
        .flat_map(|c| c.rows)
        .filter(|r| r.provider != edit::PROVIDER)
        .chain(edit::load_own(dir))
        .collect();
    let merged = book::merge(rows, &old, &crate::phone::user_territory(), dec);
    book::save(dir, &merged).map_err(|e| format!("{}: {e}", dir.display()))?;
    book::announce_change();
    Ok(merged)
}

/// The cards again from the rows in the store and the decisions on disk
pub fn rebuild_from_store(dir: &Path) -> Result<Vec<Card>, String> {
    rebuild(dir, book::load_from(dir), &Decisions::load(dir))
}

/// What a change can put back: the decisions and the files of the user's own, copied to `undo/` before the change
pub fn snapshot(dir: &Path) -> Result<(), String> {
    let undo = undo_dir(dir);
    let _ = std::fs::remove_dir_all(&undo);
    std::fs::create_dir_all(&undo).map_err(|e| e.to_string())?;
    if file(dir).is_file() {
        std::fs::copy(file(dir), undo.join("decisions.json")).map_err(|e| e.to_string())?;
    }
    copy_tree(&edit::own_dir(dir), &undo.join("own")).map_err(|e| e.to_string())
}

/// A folder and what is in it (files and folders, no links), copied to a new place
fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from).into_iter().flatten().flatten() {
        let (src, dst) = (e.path(), to.join(e.file_name()));
        match e.file_type() {
            Ok(t) if t.is_dir() => copy_tree(&src, &dst)?,
            Ok(t) if t.is_file() => {
                std::fs::copy(&src, &dst)?;
            }
            _ => {}
        }
    }
    Ok(())
}

/// These people are one person
pub fn merge_cards(dir: &Path, uids: &[String]) -> Result<Vec<Card>, String> {
    apply(dir, |cards, dec| {
        let group: Vec<String> = keys_of(cards, uids).into_iter().flatten().collect();
        if keys_of(cards, uids).len() < 2 {
            return false;
        }
        dec.isolate.retain(|k| !group.contains(k));
        dec.same.push(group);
        true
    })
}

/// These rows of a person are not that person: each one stands alone (or with the rows it was merged with by a decision)
pub fn split_rows(dir: &Path, uid: &str, indexes: &[usize]) -> Result<Vec<Card>, String> {
    apply(dir, |cards, dec| {
        let Some(card) = cards.iter().find(|c| c.uid == uid) else {
            return false;
        };
        let keys: Vec<String> = indexes
            .iter()
            .filter_map(|i| card.rows.get(*i))
            .map(Row::key)
            .collect();
        if keys.is_empty() || keys.len() >= card.rows.len() {
            return false;
        }
        for g in &mut dec.same {
            g.retain(|k| !keys.contains(k));
        }
        dec.same.retain(|g| g.len() > 1);
        dec.isolate.extend(keys.iter().cloned());
        // And they are not the same person as the rest
        for k in &keys {
            for r in card.rows.iter().map(Row::key).filter(|r| !keys.contains(r)) {
                dec.apart.insert(order(k, &r));
            }
        }
        true
    })
}

/// These people are different people: never suggested together again
pub fn not_same(dir: &Path, uids: &[String]) -> Result<Vec<Card>, String> {
    apply(dir, |cards, dec| {
        let groups = keys_of(cards, uids);
        let mut any = false;
        for (i, a) in groups.iter().enumerate() {
            for b in groups.iter().skip(i + 1) {
                for x in a.iter().take(20) {
                    for y in b.iter().take(20) {
                        any |= dec.apart.insert(order(x, y));
                    }
                }
            }
        }
        any
    })
}

/// Goes back to the state before the last change: its decisions and its own files
pub fn undo(dir: &Path) -> Result<Vec<Card>, String> {
    let undo = undo_dir(dir);
    if !undo.is_dir() {
        return Err("nothing to undo".into());
    }
    match std::fs::copy(undo.join("decisions.json"), file(dir)) {
        Ok(_) => {}
        Err(_) => {
            let _ = std::fs::remove_file(file(dir));
        }
    }
    let own = edit::own_dir(dir);
    let _ = std::fs::remove_dir_all(&own);
    copy_tree(&undo.join("own"), &own).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&undo);
    rebuild_from_store(dir)
}

pub fn can_undo(dir: &Path) -> bool {
    undo_dir(dir).is_dir()
}

// ---- Suggestions --------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    pub uids: Vec<String>,
    pub score: u32,
    pub reason: &'static str,
}

/// Words of a name or of the local part of an address: folded, at least two letters, no number
fn tokens(s: &str) -> BTreeSet<String> {
    fold(s)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.chars().count() >= 2 && !t.chars().all(|c| c.is_ascii_digit()))
        .map(String::from)
        .collect()
}

struct Sig {
    name: BTreeSet<String>,
    /// The words of each address' local part ("marie.martin" -> {marie, martin}), automated addresses left out
    locals: Vec<BTreeSet<String>>,
}

fn sig(c: &Card) -> Sig {
    let name = if c.name.contains('@') {
        BTreeSet::new()
    } else {
        tokens(&c.name)
    };
    let locals = c
        .emails
        .iter()
        .filter(|e| !book::automated(e))
        .map(|e| tokens(e.split('@').next().unwrap_or("")))
        .filter(|t| t.len() >= 2)
        .collect();
    Sig { name, locals }
}

/// How alike two people are (0 = not at all) and why; `freq` is how many people carry each word
fn score(a: &Sig, b: &Sig, freq: &BTreeMap<&str, usize>) -> (u32, &'static str) {
    let rare = |s: &BTreeSet<String>| {
        s.len() >= 2
            || s.iter()
                .all(|t| freq.get(t.as_str()).copied().unwrap_or(0) <= 4)
    };
    if !a.name.is_empty() && a.name == b.name && rare(&a.name) {
        return (90, "Same name");
    }
    if a.locals.contains(&b.name) || b.locals.contains(&a.name) {
        return (80, "The address looks like the name");
    }
    if a.locals.iter().any(|l| b.locals.contains(l)) {
        return (75, "Same address name at another domain");
    }
    let (small, big) = if a.name.len() <= b.name.len() {
        (&a.name, &b.name)
    } else {
        (&b.name, &a.name)
    };
    if !small.is_empty() && small.len() < big.len() && small.is_subset(big) && rare(small) {
        return (70, "One name contains the other");
    }
    (0, "")
}

/// People who may be one person, in groups of two to six (a bigger group is too uncertain to propose), the surest first.
/// Pairs the user refused (`apart`) are not proposed, nor are people who already are one card.
pub fn suggestions(cards: &[Card], dec: &Decisions) -> Vec<Suggestion> {
    // The root of the group of `i` (union-find)
    fn root(p: &mut [usize], i: usize) -> usize {
        let mut r = i;
        while p[r] != r {
            r = p[r];
        }
        r
    }
    const MIN: u32 = 70;
    let sigs: Vec<Sig> = cards.iter().map(sig).collect();
    let mut freq: BTreeMap<&str, usize> = BTreeMap::new();
    for s in &sigs {
        for t in &s.name {
            *freq.entry(t.as_str()).or_default() += 1;
        }
    }
    // Candidates share a word (of the name, or of an address); a word everybody has says nothing
    let mut index: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, s) in sigs.iter().enumerate() {
        for t in s.name.iter().chain(s.locals.iter().flatten()) {
            let v = index.entry(t.as_str()).or_default();
            if v.last() != Some(&i) {
                v.push(i);
            }
        }
    }
    let keys: Vec<Vec<String>> = cards
        .iter()
        .map(|c| c.rows.iter().map(Row::key).collect())
        .collect();
    let mut pairs: BTreeMap<(usize, usize), (u32, &'static str)> = BTreeMap::new();
    for list in index.values().filter(|l| l.len() > 1 && l.len() <= 12) {
        for (x, &i) in list.iter().enumerate() {
            for &j in &list[x + 1..] {
                if pairs.contains_key(&(i, j)) || dec.apart_from(&keys[i], &keys[j]) {
                    continue;
                }
                let (s, why) = score(&sigs[i], &sigs[j], &freq);
                if s >= MIN {
                    pairs.insert((i, j), (s, why));
                }
            }
        }
    }
    // Pairs joined into groups
    let mut parent: Vec<usize> = (0..cards.len()).collect();
    for &(i, j) in pairs.keys() {
        let (a, b) = (root(&mut parent, i), root(&mut parent, j));
        if a != b {
            parent[a.max(b)] = a.min(b);
        }
    }
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for &(i, j) in pairs.keys() {
        let r = root(&mut parent, i);
        let g = groups.entry(r).or_default();
        for k in [i, j] {
            if !g.contains(&k) {
                g.push(k);
            }
        }
    }
    let mut out: Vec<Suggestion> = groups
        .into_values()
        .filter(|g| g.len() <= 6)
        .map(|g| {
            let best = pairs
                .iter()
                .filter(|((i, j), _)| g.contains(i) && g.contains(j))
                .map(|(_, v)| *v)
                .max_by_key(|v| v.0)
                .unwrap_or((0, ""));
            let mut members = g;
            members.sort_by_key(|&i| {
                (
                    std::cmp::Reverse(cards[i].rows.len()),
                    cards[i].name.clone(),
                )
            });
            Suggestion {
                uids: members.iter().map(|&i| cards[i].uid.clone()).collect(),
                score: best.0,
                reason: best.1,
            }
        })
        .collect();
    out.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.uids.cmp(&b.uids)));
    out
}

/// The reason of a suggestion in the language of the user
fn reason_text(reason: &str) -> String {
    match reason {
        "Same name" => i18n::tr("Same name"),
        "The address looks like the name" => i18n::tr("The address looks like the name"),
        "Same address name at another domain" => i18n::tr("Same address name at another domain"),
        "One name contains the other" => i18n::tr("One name contains the other"),
        other => other,
    }
    .to_string()
}

pub fn suggestions_json(cards: &[Card], list: &[Suggestion]) -> Value {
    let providers = book::providers();
    Value::Array(
        list.iter()
            .map(|s| {
                let people: Vec<Value> = s
                    .uids
                    .iter()
                    .filter_map(|u| cards.iter().find(|c| &c.uid == u))
                    .map(|c| {
                        let from: BTreeSet<String> = c.rows.iter().map(|r| book::source_label(&r.source, &providers)).collect();
                        json!({"uid": c.uid, "name": c.name, "org": c.org, "emails": c.emails, "phones": c.phones, "rows": c.rows.len(),
                            "from": from, "photo": book::photo_of(c)})
                    })
                    .collect();
                json!({"id": s.uids.join("+"), "uids": s.uids, "score": s.score, "reason": reason_text(s.reason), "people": people})
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn row(id: &str, name: &str, emails: &[&str], phones: &[&str]) -> Row {
        Row {
            provider: "p".into(),
            id: id.into(),
            source: "p".into(),
            name: name.into(),
            emails: emails
                .iter()
                .map(std::string::ToString::to_string)
                .collect(),
            phones: phones
                .iter()
                .map(std::string::ToString::to_string)
                .collect(),
            ..Row::default()
        }
    }

    fn book() -> Vec<Card> {
        book::merge(
            vec![
                row("1", "marie", &["marie@martin.example"], &[]),
                row("2", "Marie mimi", &["marie.durand@example.com"], &[]),
                row("3", "marie Martin", &["marie.martin@example.com"], &[]),
                row("4", "Paul", &["paul@a.org"], &[]),
                row("5", "paul", &["paul@b.org"], &[]),
                row("6", "Paul H", &["th@c.org"], &[]),
                row("7", "Paul Z", &["tz@d.org"], &[]),
                row("8", "Paul Y", &["ty@e.org"], &[]),
                row("9", "Ada Lovelace", &["ada@x.org"], &[]),
                row("10", "", &["ada.lovelace@y.org"], &[]),
                row("11", "Bob", &["bob@x.org"], &["+33611111111"]),
            ],
            &HashMap::new(),
            "FR",
            &Decisions::default(),
        )
    }

    #[test]
    fn people_with_alike_names_are_suggested_together() {
        let cards = book();
        let list = suggestions(&cards, &Decisions::default());
        let names = |s: &Suggestion| -> Vec<String> {
            s.uids
                .iter()
                .map(|u| cards.iter().find(|c| &c.uid == u).unwrap().name.clone())
                .collect()
        };
        let all: Vec<Vec<String>> = list.iter().map(names).collect();
        // Marie: one name is contained in the others
        assert!(
            all.iter().any(
                |n| n.contains(&"marie".to_string()) && n.contains(&"marie Martin".to_string())
            ),
            "{all:?}"
        );
        // An address that looks like the name
        assert!(
            all.iter().any(|n| n.contains(&"Ada Lovelace".to_string())
                && n.contains(&"ada.lovelace@y.org".to_string())),
            "{all:?}"
        );
        // "Paul" is a word everybody has: it does not make Paul H, Z, Y one person
        assert!(
            !all.iter().any(|n| n.contains(&"Paul Z".to_string())),
            "{all:?}"
        );
        // Bob has nobody alike
        assert!(!all.iter().any(|n| n.contains(&"Bob".to_string())));
    }

    #[test]
    fn a_refusal_is_remembered_and_a_merge_is_kept_across_refreshes() {
        let dir = std::env::temp_dir().join(format!("fili-contact-dupes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cards = book();
        book::save(&dir, &cards).unwrap();
        let uid = |n: &str| cards.iter().find(|c| c.name == n).unwrap().uid.clone();
        let (a, b) = (uid("marie"), uid("marie Martin"));
        // Merged
        let merged = merge_cards(&dir, &[a.clone(), b.clone()]).unwrap();
        assert_eq!(merged.len(), cards.len() - 1);
        let one = merged.iter().find(|c| c.rows.len() == 2).unwrap();
        assert_eq!(one.emails.len(), 2);
        // A refresh rebuilds the cards from the applications' rows: the decision still joins them
        let rows: Vec<Row> = cards.iter().flat_map(|c| c.rows.clone()).collect();
        let again = book::merge(rows.clone(), &HashMap::new(), "FR", &Decisions::load(&dir));
        assert_eq!(again.len(), merged.len());
        // Undone
        assert_eq!(undo(&dir).unwrap().len(), cards.len());
        // Refused: not suggested again (the card that was merged away gets a new uid when it is undone)
        let cards = book::load_from(&dir);
        let uid = |n: &str| cards.iter().find(|c| c.name == n).unwrap().uid.clone();
        let (a, b) = (uid("marie"), uid("marie Martin"));
        not_same(&dir, &[a.clone(), b.clone()]).unwrap();
        let list = suggestions(&book::load_from(&dir), &Decisions::load(&dir));
        let cards = book::load_from(&dir);
        assert!(
            !list
                .iter()
                .any(|s| s.uids.contains(&a) && s.uids.contains(&b)),
            "{:?}",
            suggestions_json(&cards, &list)
        );
        // Separated: a row of a merged person stands alone, whatever shares its address
        merge_cards(&dir, &[a.clone(), b.clone()]).unwrap();
        let both = book::load_from(&dir)
            .into_iter()
            .find(|c| c.rows.len() == 2)
            .unwrap();
        let rest = split_rows(&dir, &both.uid, &[1]).unwrap();
        assert!(rest.iter().all(|c| c.rows.len() == 1));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn decisions_read_back() {
        let mut d = Decisions::default();
        d.same.push(vec!["a".into(), "b".into()]);
        d.isolate.insert("c".into());
        d.apart.insert(order("z", "y"));
        assert_eq!(Decisions::parse(&d.to_json().to_string()), d);
        assert_eq!(Decisions::parse("not json"), Decisions::default());
    }
}
