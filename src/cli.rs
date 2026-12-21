// The command line of Rolodex, for scripts, the other applications and Lia (docs/api.md of Filigrane, "Contacts"). It reads
// the store and never starts Qt; `refresh` runs the providers.
use serde_json::{Value, json};
use std::fmt::Write as _;

use crate::{book, carddav, dupes, edit, phone};

pub const USAGE: &str = "usage: fili-contact list [--source SOURCE] [--json]
       fili-contact show UID|TEXT [--json]          one person (a uid, or a search that finds one)
       fili-contact lookup EMAIL|PHONE [--json]     the person with this address or number (null when none)
       fili-contact suggest PREFIX [--kind email|phone] [--limit N] [--json]
       fili-contact refresh [--no-pictures] [--json]  read the applications again (shell/contacts/*.toml), then fetch the pictures
       fili-contact add NAME [--email A]... [--phone N]... [--org O] [--address A] [--birthday D] [--note T]
       fili-contact edit UID [the same options]     change what you wrote for a person (a given --email or --phone replaces the list)
       fili-contact rm UID                          delete a person (an application's rows are hidden; undo brings them back)
       fili-contact import FILE.vcf                 the people of a vCard file, as your own
       fili-contact export UID... [--output FILE]   vCard of these people (all when none), on the standard output or in FILE
       fili-contact account add ADDRESS USER [--name NAME] [--push]   connect a CardDAV account (the password on the standard input)
       fili-contact account list|rm SLUG|sync                         the accounts, forget one, sync them now (--push keeps your own people on the server)
       fili-contact birthdays [--subscribe]         the birthdays file (a calendar); --subscribe makes Agenda follow it
       fili-contact duplicates [--json]             people who may be one person (a refusal is remembered)
       fili-contact merge UID UID...                these people are one person (remembered across refreshes)
       fili-contact split UID ROW...                take rows of a person (their numbers in `show --json`) apart from it
       fili-contact not-same UID UID...             these people are different people: not suggested again
       fili-contact undo                            take back the last merge, split or refusal
       fili-contact providers [--json]              the applications that give people
       fili-contact ctl [--pid PID] VERB ...        command the open window";

pub fn is_command(word: &str) -> bool {
    matches!(
        word,
        "list"
            | "show"
            | "lookup"
            | "suggest"
            | "refresh"
            | "providers"
            | "duplicates"
            | "merge"
            | "split"
            | "not-same"
            | "undo"
            | "birthdays"
            | "account"
            | "add"
            | "edit"
            | "rm"
            | "import"
            | "export"
    )
}

struct Args {
    json: bool,
    words: Vec<String>,
    options: Vec<(String, String)>,
}

fn parse(args: &[String]) -> Result<Args, String> {
    let mut a = Args {
        json: false,
        words: Vec::new(),
        options: Vec::new(),
    };
    let mut it = args.iter();
    while let Some(w) = it.next() {
        match w.as_str() {
            "--json" => a.json = true,
            "--no-pictures" => a.options.push(("no-pictures".into(), String::new())),
            "--subscribe" => a.options.push(("subscribe".into(), String::new())),
            "--push" => a.options.push(("push".into(), String::new())),
            "--source" | "--kind" | "--limit" | "--email" | "--phone" | "--org" | "--address"
            | "--birthday" | "--note" | "--name" | "--output" => {
                let v = it.next().ok_or(format!("{w} needs a value"))?;
                a.options
                    .push((w.trim_start_matches('-').to_string(), v.clone()));
            }
            o if o.starts_with("--") => return Err(format!("unknown option {o}")),
            _ => a.words.push(w.clone()),
        }
    }
    Ok(a)
}

impl Args {
    fn all(&self, name: &str) -> Vec<String> {
        self.options
            .iter()
            .filter(|(k, _)| k == name)
            .map(|(_, v)| v.clone())
            .collect()
    }

    fn option(&self, name: &str) -> Option<&str> {
        self.options
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }
}

fn print_json(v: &Value) {
    println!("{}", serde_json::to_string_pretty(v).unwrap_or_default());
}

fn card_text(c: &Value) -> String {
    let mut out = c["name"].as_str().unwrap_or("").to_string();
    if let Some(o) = c["org"].as_str().filter(|o| !o.is_empty()) {
        let _ = write!(out, " ({o})");
    }
    for e in c["emails"].as_array().into_iter().flatten() {
        let _ = write!(out, "\n  {}", e.as_str().unwrap_or(""));
    }
    for p in c["phones"].as_array().into_iter().flatten() {
        let _ = write!(out, "\n  {}", phone::display(p.as_str().unwrap_or("")));
    }
    let from: Vec<&str> = c["sources"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| s["label"].as_str())
        .collect();
    if !from.is_empty() {
        let _ = write!(out, "\n  from {}", from.join(", "));
    }
    out
}

/// Runs a command; the exit code
#[allow(clippy::too_many_lines)] // one arm per command, each short
pub fn run(args: &[String]) -> i32 {
    // `fili-contact list | head`: a closed pipe ends the program quietly instead of a panic of println!
    crate::sys::default_sigpipe();
    let (cmd, rest) = (args[0].as_str(), &args[1..]);
    let a = match parse(rest) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("fili-contact: {e}\n{USAGE}");
            return 2;
        }
    };
    let providers = book::providers();
    match cmd {
        "account" => account_command(&a),
        "birthdays" => {
            let n = book::load()
                .iter()
                .filter(|c| !c.birthday.is_empty())
                .count();
            println!("{} ({n} birthdays)", book::birthdays_path().display());
            if a.words.is_empty() && a.option("subscribe").is_none() {
                return 0;
            }
            match book::subscribe_birthdays() {
                Ok(true) => println!("Agenda now follows the birthdays"),
                Ok(false) => println!("Agenda already follows the birthdays"),
                Err(e) => {
                    eprintln!("fili-contact: {e}");
                    return 1;
                }
            }
            0
        }
        "add" | "edit" | "rm" | "import" | "export" => write_command(cmd, &a, &providers),
        "duplicates" => {
            let cards = book::load();
            let list = dupes::suggestions(&cards, &dupes::Decisions::load(&book::store_dir()));
            let v = dupes::suggestions_json(&cards, &list);
            if a.json {
                print_json(&v);
            } else {
                for s in v.as_array().into_iter().flatten() {
                    let names: Vec<&str> = s["people"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|p| p["name"].as_str())
                        .collect();
                    println!(
                        "{}  ({}, {})",
                        names.join(" | "),
                        s["reason"].as_str().unwrap_or(""),
                        s["score"]
                    );
                }
            }
            0
        }
        "merge" | "not-same" | "undo" | "split" => {
            let dir = book::store_dir();
            let result = match cmd {
                "merge" if a.words.len() >= 2 => dupes::merge_cards(&dir, &a.words),
                "not-same" if a.words.len() >= 2 => dupes::not_same(&dir, &a.words),
                "split" if a.words.len() >= 2 => {
                    let rows: Vec<usize> =
                        a.words[1..].iter().filter_map(|r| r.parse().ok()).collect();
                    dupes::split_rows(&dir, &a.words[0], &rows)
                }
                "undo" => dupes::undo(&dir),
                _ => {
                    eprintln!("{USAGE}");
                    return 2;
                }
            };
            match result {
                Ok(cards) => {
                    if a.json {
                        print_json(&json!({"cards": cards.len()}));
                    } else {
                        println!("{} people (fili-contact undo takes it back)", cards.len());
                    }
                    0
                }
                Err(e) => {
                    eprintln!("fili-contact: {e}");
                    1
                }
            }
        }
        "providers" => {
            let list: Vec<Value> = providers
                .iter()
                .map(|p| json!({"id": p.id, "name": p.name, "command": p.command, "icon": p.icon}))
                .collect();
            if a.json {
                print_json(&json!(list));
            } else {
                for p in &providers {
                    println!("{:<16} {:<16} {}", p.id, p.name, p.command);
                }
            }
            0
        }
        "refresh" => match book::refresh() {
            Ok((_, mut report)) => {
                if a.option("no-pictures").is_none() {
                    report.pictures = book::fetch_pictures().unwrap_or(0);
                }
                if a.json {
                    print_json(&report.to_json());
                } else {
                    for (name, r) in &report.providers {
                        match r {
                            Ok(n) => println!("{name}: {n} rows"),
                            Err(e) => println!("{name}: {e} (its people from last time are kept)"),
                        }
                    }
                    println!(
                        "{} people, {} cards written, {} removed",
                        report.cards, report.written, report.removed
                    );
                }
                0
            }
            Err(e) => {
                eprintln!("fili-contact: {e}");
                1
            }
        },
        "list" => {
            let cards = book::load();
            let source = a.option("source");
            let list: Vec<Value> = cards
                .iter()
                .filter(|c| source.is_none_or(|s| c.rows.iter().any(|r| r.source == s)))
                .map(|c| book::summary(c, &providers))
                .collect();
            if a.json {
                print_json(&json!(list));
            } else {
                for c in &list {
                    println!(
                        "{}  {}",
                        c["name"].as_str().unwrap_or(""),
                        c["detail"].as_str().unwrap_or("")
                    );
                }
            }
            0
        }
        "show" | "lookup" => {
            let Some(what) = a.words.first() else {
                eprintln!("{USAGE}");
                return 2;
            };
            let cards = book::load();
            let found = if cmd == "lookup" {
                book::lookup(&cards, what)
            } else {
                cards.iter().find(|c| &c.uid == what).or_else(|| {
                    let hits: Vec<_> = cards.iter().filter(|c| book::matches(c, what)).collect();
                    (hits.len() == 1).then(|| hits[0])
                })
            };
            let v = found.map_or(Value::Null, |c| book::detail(c, &providers));
            if a.json {
                print_json(&v);
                return 0;
            }
            if v.is_null() {
                eprintln!("fili-contact: nobody matches {what}");
                return 1;
            }
            println!("{}", card_text(&v));
            0
        }
        "suggest" => {
            let Some(prefix) = a.words.first() else {
                eprintln!("{USAGE}");
                return 2;
            };
            let kind = a.option("kind").unwrap_or("");
            if !["", "email", "phone"].contains(&kind) {
                eprintln!("fili-contact: --kind is email or phone");
                return 2;
            }
            let limit = a.option("limit").and_then(|l| l.parse().ok()).unwrap_or(20);
            let list = book::suggest(&book::load(), prefix, kind, limit);
            if a.json {
                print_json(&json!(list));
            } else {
                for s in &list {
                    let value = s["email"]
                        .as_str()
                        .or(s["phone"].as_str())
                        .or(s["detail"].as_str())
                        .unwrap_or("");
                    println!("{}  {value}", s["name"].as_str().unwrap_or(""));
                }
            }
            0
        }
        _ => {
            eprintln!("{USAGE}");
            2
        }
    }
}

/// The commands that write: add, edit, rm, import, export
#[allow(clippy::too_many_lines)] // one arm per command, each short
fn write_command(cmd: &str, a: &Args, providers: &[book::Provider]) -> i32 {
    let dir = book::store_dir();
    let done = |r: Result<Vec<crate::vcard::Card>, String>| match r {
        Ok(cards) => {
            if a.json {
                print_json(&json!({"cards": cards.len()}));
            } else {
                println!("{} people (fili-contact undo takes it back)", cards.len());
            }
            0
        }
        Err(e) => {
            eprintln!("fili-contact: {e}");
            1
        }
    };
    let flags = |mut d: edit::Details| {
        if let Some(n) = a.option("name") {
            d.name = n.into();
        }
        for (key, field) in [
            ("org", &mut d.org),
            ("address", &mut d.address),
            ("birthday", &mut d.birthday),
            ("note", &mut d.note),
        ] {
            if let Some(v) = a.option(key) {
                *field = v.into();
            }
        }
        if !a.all("email").is_empty() {
            d.emails = a.all("email");
        }
        if !a.all("phone").is_empty() {
            d.phones = a.all("phone");
        }
        d
    };
    match cmd {
        "add" => {
            let mut d = edit::Details::default();
            if let Some(name) = a.words.first() {
                d.name.clone_from(name);
            }
            done(edit::create(&dir, &flags(d)))
        }
        "edit" | "rm" => {
            let Some(uid) = a.words.first() else {
                eprintln!("{USAGE}");
                return 2;
            };
            let cards = book::load();
            let Some(card) = cards.iter().find(|c| &c.uid == uid) else {
                eprintln!("fili-contact: nobody with this uid (fili-contact list --json)");
                return 1;
            };
            if cmd == "rm" {
                return done(edit::delete(&dir, uid));
            }
            let mut base = edit::mine(card);
            if base.name.is_empty() {
                base.name.clone_from(&card.name);
            }
            done(edit::edit(&dir, uid, &flags(base)))
        }
        "import" => {
            let Some(file) = a.words.first() else {
                eprintln!("{USAGE}");
                return 2;
            };
            match std::fs::read_to_string(file)
                .map_err(|e| format!("{file}: {e}"))
                .and_then(|t| edit::import(&dir, &t))
            {
                Ok((n, _)) => {
                    println!("{n} people imported (fili-contact undo takes it back)");
                    0
                }
                Err(e) => {
                    eprintln!("fili-contact: {e}");
                    1
                }
            }
        }
        _ => {
            let all = book::load();
            let cards: Vec<_> = if a.words.is_empty() {
                all.iter().collect()
            } else {
                all.iter().filter(|c| a.words.contains(&c.uid)).collect()
            };
            let text = edit::export(&cards.into_iter().cloned().collect::<Vec<_>>());
            let _ = providers;
            if let Some(f) = a.option("output") {
                match std::fs::write(f, text) {
                    Ok(()) => 0,
                    Err(e) => {
                        eprintln!("fili-contact: {f}: {e}");
                        1
                    }
                }
            } else {
                print!("{text}");
                0
            }
        }
    }
}

/// `account add|list|rm|sync`
fn account_command(a: &Args) -> i32 {
    let store = book::store_dir();
    match a.words.first().map(String::as_str) {
        Some("list") | None => {
            let list = carddav::accounts(&store);
            if a.json {
                print_json(&json!(list.iter().map(|x| json!({"slug": x.slug, "name": x.name, "collection": x.collection, "user": x.user, "push": x.push})).collect::<Vec<_>>()));
            } else {
                for x in &list {
                    println!(
                        "{:<20} {:<24} {}{}",
                        x.slug,
                        x.name,
                        x.collection,
                        if x.push {
                            "  (keeps your own people)"
                        } else {
                            ""
                        }
                    );
                }
            }
            0
        }
        Some("add") => {
            let (Some(address), Some(user)) = (a.words.get(1), a.words.get(2)) else {
                eprintln!("{USAGE}");
                return 2;
            };
            // The password is read from the standard input (never an argument: it would show in the process list)
            let mut password = String::new();
            let _ = std::io::stdin().read_line(&mut password);
            let password = password.trim_end_matches(['\n', '\r']).to_string();
            if password.is_empty() {
                eprintln!("fili-contact: the password is read from the standard input");
                return 2;
            }
            match carddav::connect(
                &carddav::Curl::new(user, &password),
                &store,
                address,
                user,
                &password,
                a.option("push").is_some(),
                true,
            ) {
                Ok(made) => {
                    println!("connected: {}", made.join(", "));
                    0
                }
                Err(e) => {
                    eprintln!("fili-contact: {e}");
                    1
                }
            }
        }
        Some("rm") => {
            if let Some(slug) = a.words.get(1) {
                match carddav::remove_account(&store, slug) {
                    Ok(()) => 0,
                    Err(e) => {
                        eprintln!("fili-contact: {e}");
                        1
                    }
                }
            } else {
                eprintln!("{USAGE}");
                2
            }
        }
        Some("sync") => {
            let mut code = 0;
            for (name, r) in carddav::sync_all(&store) {
                match r {
                    Ok(s) => println!(
                        "{name}: {} pulled, {} sent, {} gone, {} conflicts",
                        s.pulled,
                        s.pushed,
                        s.removed,
                        s.conflicts.len()
                    ),
                    Err(e) => {
                        println!("{name}: {e}");
                        code = 1;
                    }
                }
            }
            code
        }
        _ => {
            eprintln!("{USAGE}");
            2
        }
    }
}
