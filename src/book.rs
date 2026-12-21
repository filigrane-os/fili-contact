// The address book: the providers of the applications (docs/api.md of Filigrane, "Contacts"), the merge of their rows into
// one card per person, and the store (~/.local/share/filigrane/contacts/<uid>.vcf, one vCard per person). No daemon: a
// refresh runs the providers and rewrites the cards that changed; the window and the command line read the files.
use std::fmt::Write as _;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use crate::{
    dupes::Decisions,
    i18n, phone,
    vcard::{self, Card, Row},
};

/// What a provider may print (docs/api.md): 10,000 rows, 10 seconds, and a bound on the bytes read
const MAX_ROWS: usize = 10_000;
const TIMEOUT: Duration = Duration::from_secs(10);
const MAX_BYTES: u64 = 32 * 1024 * 1024;

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

fn xdg(var: &str, default: &str) -> PathBuf {
    std::env::var(var)
        .ok()
        .filter(|v| !v.is_empty())
        .map_or_else(|| home().join(default), PathBuf::from)
}

/// The folder of the cards: `FILI_CONTACTS_DIR` (tests), else ~/.local/share/filigrane/contacts
pub fn store_dir() -> PathBuf {
    std::env::var("FILI_CONTACTS_DIR")
        .ok()
        .filter(|v| !v.is_empty())
        .map_or_else(
            || xdg("XDG_DATA_HOME", ".local/share").join("filigrane/contacts"),
            PathBuf::from,
        )
}

// ---- Providers ----------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct Provider {
    /// The name of its file (`fili-mail`)
    pub id: String,
    /// The name shown (`Facteur`)
    pub name: String,
    pub command: String,
    pub icon: String,
}

/// The folders of the provider files, the user's first: ~/.config/filigrane/contacts, then the `contacts` folder of each
/// shell folder (`FILI_SHELL_DIRS`, colon separated, else /usr/share/filigrane/shell and ~/.local/share/filigrane/shell)
fn provider_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![xdg("XDG_CONFIG_HOME", ".config").join("filigrane/contacts")];
    let shell = std::env::var("FILI_SHELL_DIRS")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| {
            format!(
                "/usr/share/filigrane/shell:{}",
                xdg("XDG_DATA_HOME", ".local/share")
                    .join("filigrane/shell")
                    .display()
            )
        });
    dirs.extend(
        shell
            .split(':')
            .filter(|d| !d.is_empty())
            .map(|d| Path::new(d).join("contacts")),
    );
    dirs
}

/// `key = "value"` lines of a small TOML file (the provider files have nothing else)
fn toml_strings(text: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('#') || line.starts_with('[') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let v = v.trim();
        let Some(v) = v.strip_prefix('"').and_then(|v| v.split('"').next()) else {
            continue;
        };
        out.insert(k.trim().to_string(), v.replace("\\\\", "\\"));
    }
    out
}

/// Every provider, one per name (the first folder wins)
pub fn providers() -> Vec<Provider> {
    let mut found: BTreeMap<String, Provider> = BTreeMap::new();
    for dir in provider_dirs() {
        let Ok(read) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut files: Vec<PathBuf> = read
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "toml"))
            .collect();
        files.sort();
        for path in files {
            let id = path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            if found.contains_key(&id) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let t = toml_strings(&text);
            let (Some(name), Some(command)) = (t.get("name"), t.get("command")) else {
                log::warn!("{}: a provider needs name and command", path.display());
                continue;
            };
            found.insert(
                id.clone(),
                Provider {
                    id,
                    name: name.clone(),
                    command: command.clone(),
                    icon: t.get("icon").cloned().unwrap_or_default(),
                },
            );
        }
    }
    found.into_values().collect()
}

/// Runs a provider (without a shell, split on spaces) and reads its rows
pub fn run(p: &Provider) -> Result<Vec<Row>, String> {
    let mut words = p.command.split_whitespace();
    let program = words.next().ok_or("empty command")?;
    let mut child = Command::new(program)
        .args(words)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("{program}: {e}"))?;
    let mut out = child.stdout.take().ok_or("no output")?;
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = (&mut out).take(MAX_BYTES).read_to_end(&mut bytes);
        bytes
    });
    let end = Instant::now() + TIMEOUT;
    let status = loop {
        if let Ok(Some(s)) = child.try_wait() {
            break s;
        }
        if Instant::now() >= end {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "{} did not answer within {} s",
                p.command,
                TIMEOUT.as_secs()
            ));
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let bytes = reader.join().unwrap_or_default();
    if !status.success() {
        return Err(format!("{} failed ({status})", p.command));
    }
    rows_of(&p.id, &bytes)
}

/// The rows of a provider's output (a JSON array of the contract)
pub fn rows_of(provider: &str, bytes: &[u8]) -> Result<Vec<Row>, String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("not JSON: {e}"))?;
    let list = v.as_array().ok_or("not a JSON array")?;
    let mut seen = BTreeSet::new();
    Ok(list
        .iter()
        .take(MAX_ROWS)
        .filter_map(|r| Row::from_contract(provider, r))
        .filter(|r| seen.insert(r.id.clone()))
        .collect())
}

// ---- Merge --------------------------------------------------------------------------------------------------------

struct Sets(Vec<usize>);

impl Sets {
    fn find(&mut self, i: usize) -> usize {
        let mut r = i;
        while self.0[r] != r {
            r = self.0[r];
        }
        let mut i = i;
        while self.0[i] != r {
            let next = self.0[i];
            self.0[i] = r;
            i = next;
        }
        r
    }
    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        if a != b {
            self.0[a.max(b)] = a.min(b);
        }
    }
}

/// The keys of a row: its addresses lower-cased, its numbers as phone keys
fn keys(row: &Row, territory: &str) -> Vec<String> {
    let mut k: Vec<String> = row
        .emails
        .iter()
        .map(|e| format!("e:{}", e.trim().to_lowercase()))
        .collect();
    k.extend(
        row.phones
            .iter()
            .filter_map(|p| phone::key(p, territory))
            .map(|p| format!("p:{p}")),
    );
    k
}

/// A name that is only an address or a number is no name
fn real_name(name: &str) -> bool {
    !name.is_empty() && !name.contains('@') && name.chars().any(char::is_alphabetic)
}

/// The name of a card: the one most rows give, the longest on a tie; else the first address or number
fn name_of(rows: &[&Row], emails: &[String], phones: &[String]) -> String {
    // The name the user wrote wins
    if let Some(r) = rows
        .iter()
        .find(|r| r.provider == crate::edit::PROVIDER && !r.name.is_empty())
    {
        return r.name.clone();
    }
    let mut votes: BTreeMap<&str, usize> = BTreeMap::new();
    for r in rows.iter().filter(|r| real_name(&r.name)) {
        *votes.entry(r.name.as_str()).or_default() += 1;
    }
    votes
        .into_iter()
        .max_by(|a, b| {
            a.1.cmp(&b.1)
                .then(a.0.chars().count().cmp(&b.0.chars().count()))
                .then(b.0.cmp(a.0))
        })
        .map(|(n, _)| n.to_string())
        .or_else(|| emails.first().cloned())
        .or_else(|| phones.first().map(|p| phone::display(p)))
        .unwrap_or_default()
}

pub fn new_uid() -> String {
    let mut b = [0u8; 16];
    if std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut b))
        .is_err()
    {
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        b.copy_from_slice(&t.to_le_bytes());
    }
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h = b.iter().fold(String::with_capacity(32), |mut s, x| {
        let _ = write!(s, "{x:02x}");
        s
    });
    format!(
        "{}-{}-{}-{}-{}",
        &h[..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..]
    )
}

/// An address that sends but nobody reads (no-reply, notifications, a mailer daemon, GitHub's `reply+TOKEN@reply.github.com`):
/// not a person
pub fn automated(email: &str) -> bool {
    let email = email.to_lowercase();
    let (local, domain) = email.split_once('@').unwrap_or((email.as_str(), ""));
    let squashed: String = local.chars().filter(char::is_ascii_alphanumeric).collect();
    // A reply address made for one message ("reply-fec8157273…", "bounces+12345…"): long, with many digits
    let digits = local.chars().filter(char::is_ascii_digit).count();
    // The sending service: `noreply.github.com`, `reply.github.com`, `bounce.example.com`
    let host = domain.split('.').next().unwrap_or("");
    let machine_host = [
        "noreply",
        "no-reply",
        "donotreply",
        "reply",
        "bounce",
        "bounces",
        "notifications",
        "notification",
        "mailer-daemon",
    ];
    // `reply+AAJA2WXYJQTMS74LBADRQX6CIU3OVEVBNHHGGUYJC4`: a token after a plus sign
    let token = local.split_once('+').is_some_and(|(_, t)| t.len() >= 16);
    [
        "noreply",
        "donotreply",
        "nepasrepondre",
        "mailerdaemon",
        "postmaster",
        "bounce",
        "notification",
        "newsletter",
        "mailer",
        "automated",
    ]
    .iter()
    .any(|w| squashed.contains(w))
        || machine_host.contains(&host)
        || token
        || (local.len() > 24 && digits >= 8)
}

/// A row that is only automated addresses is left out of the book
fn a_person(r: &Row) -> bool {
    !r.phones.is_empty() || r.emails.iter().any(|e| !automated(e))
}

/// The rows merged into cards: rows that share an address or a number are one person. A card keeps the uid most of its rows
/// had before (`old`: row key -> uid), so that a refresh does not change who is who; a new person gets a new uid.
#[allow(clippy::too_many_lines)] // one pass: group the rows, then build each card from its group
pub fn merge(
    rows: Vec<Row>,
    old: &HashMap<String, String>,
    territory: &str,
    decisions: &Decisions,
) -> Vec<Card> {
    // What the user deleted stays out; automated senders are nobody (a person the user wrote down is always a person)
    let rows: Vec<Row> = rows
        .into_iter()
        .filter(|r| {
            !decisions.hidden.contains(&r.key())
                && (r.provider == crate::edit::PROVIDER || a_person(r))
        })
        .collect();
    let mut sets = Sets((0..rows.len()).collect());
    let mut by_key: HashMap<String, usize> = HashMap::new();
    for (i, r) in rows.iter().enumerate() {
        // A row the user separated joins nobody by a shared address or number
        if decisions.isolate.contains(&r.key()) {
            continue;
        }
        for k in keys(r, territory) {
            match by_key.get(&k) {
                Some(&j) => sets.join(i, j),
                None => {
                    by_key.insert(k, i);
                }
            }
        }
    }
    // The merges the user made: the rows of a group that are still there are one person
    let at: HashMap<String, usize> = rows.iter().enumerate().map(|(i, r)| (r.key(), i)).collect();
    for group in &decisions.same {
        let mut here = group.iter().filter_map(|k| at.get(k).copied());
        if let Some(first) = here.next() {
            for other in here {
                sets.join(first, other);
            }
        }
    }
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in 0..rows.len() {
        let root = sets.find(i);
        groups.entry(root).or_default().push(i);
    }
    let mut taken = BTreeSet::new();
    let mut cards = Vec::new();
    // Each row belongs to one group: it is moved into its card, not copied
    let mut slots: Vec<Option<Row>> = rows.into_iter().map(Some).collect();
    for members in groups.into_values() {
        let group: Vec<&Row> = members.iter().filter_map(|&i| slots[i].as_ref()).collect();
        let mut emails: Vec<String> = Vec::new();
        let mut phones: Vec<String> = Vec::new();
        for r in &group {
            for e in &r.emails {
                if !emails.iter().any(|x| x.eq_ignore_ascii_case(e)) {
                    emails.push(e.clone());
                }
            }
            for p in r.phones.iter().filter_map(|p| phone::key(p, territory)) {
                if !phones.contains(&p) {
                    phones.push(p);
                }
            }
        }
        // The uid most rows had (the oldest on a tie); one uid is never given to two cards
        let mut votes: BTreeMap<&String, usize> = BTreeMap::new();
        for r in &group {
            if let Some(u) = old.get(&r.key()) {
                *votes.entry(u).or_default() += 1;
            }
        }
        let mut ranked: Vec<(&String, usize)> = votes.into_iter().collect();
        ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        let uid = ranked
            .into_iter()
            .find(|(u, _)| !taken.contains(*u))
            .map_or_else(new_uid, |(u, _)| u.clone());
        taken.insert(uid.clone());
        // The user's own details come first, then the rows seen most recently
        let mut by_trust = group;
        by_trust.sort_by_key(|r| r.provider != crate::edit::PROVIDER);
        let first = |f: &dyn Fn(&Row) -> &str| -> String {
            by_trust
                .iter()
                .map(|r| f(r))
                .find(|v| !v.is_empty())
                .unwrap_or("")
                .to_string()
        };
        let org = first(&|r| &r.org);
        let name = name_of(&by_trust, &emails, &phones);
        let (address, birthday, note) = (
            first(&|r| &r.address),
            first(&|r| &r.birthday),
            first(&|r| &r.note),
        );
        let photo = photo_of_rows(&by_trust);
        let mut card_rows: Vec<Row> = members.iter().filter_map(|&i| slots[i].take()).collect();
        card_rows.sort_by(|a, b| b.seen.cmp(&a.seen).then(a.key().cmp(&b.key())));
        cards.push(Card {
            uid,
            name,
            org,
            address,
            birthday,
            note,
            photo,
            emails,
            phones,
            rows: card_rows,
        });
    }
    sort(&mut cards);
    cards
}

/// Accents and case removed, for sorting and searching
pub fn fold(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'â' | 'ä' | 'á' | 'ã' | 'å' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' | 'ì' => 'i',
            'ô' | 'ö' | 'ó' | 'ò' | 'õ' | 'ø' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            'ÿ' | 'ý' => 'y',
            c => c,
        })
        .collect()
}

/// By name, people with a real name first (an address alone sorts after)
pub fn sort(cards: &mut [Card]) {
    cards.sort_by_cached_key(|c| (!real_name(&c.name), fold(&c.name), c.uid.clone()));
}

// ---- Store --------------------------------------------------------------------------------------------------------

/// Every card of the store, sorted
pub fn load() -> Vec<Card> {
    load_from(&store_dir())
}

pub fn load_from(dir: &Path) -> Vec<Card> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut cards: Vec<Card> = read
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "vcf"))
        .filter_map(|p| vcard::read(&std::fs::read_to_string(p).ok()?))
        .collect();
    sort(&mut cards);
    cards
}

/// The file of a card: its uid, made safe for a file name
fn file_of(dir: &Path, uid: &str) -> PathBuf {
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
    dir.join(format!("{safe}.vcf"))
}

pub fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o.open(path)?.write_all(text.as_bytes())
}

/// Writes the cards that changed, removes the files of people who are gone; returns (written, removed)
pub fn save(dir: &Path, cards: &[Card]) -> std::io::Result<(usize, usize)> {
    std::fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // Private: these are the people the user knows
        let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
    }
    let mut keep = BTreeSet::new();
    let mut written = 0;
    for c in cards {
        let path = file_of(dir, &c.uid);
        let text = vcard::write(c);
        keep.insert(path.clone());
        if std::fs::read_to_string(&path).is_ok_and(|t| t == text) {
            continue;
        }
        let tmp = path.with_extension("vcf.tmp");
        write_private(&tmp, &text)?;
        std::fs::rename(&tmp, &path)?;
        written += 1;
    }
    write_birthdays(dir, cards);
    let mut removed = 0;
    for e in std::fs::read_dir(dir)?.flatten() {
        let p = e.path();
        if p.extension().is_some_and(|x| x == "vcf")
            && !keep.contains(&p)
            && std::fs::remove_file(&p).is_ok()
        {
            removed += 1;
        }
    }
    Ok((written, removed))
}

// ---- Birthdays ----------------------------------------------------------------------------------------------------

/// Where the birthdays of the book are kept as a calendar: an iCalendar file that Agenda can subscribe to
pub fn birthdays_path() -> PathBuf {
    store_dir().join("birthdays.ics")
}

fn is_leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

/// The year of today (to the day near a new year is enough: it only starts the yearly events close to now)
fn this_year() -> i64 {
    1970 + std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
        / 31_556_952
}

/// The birthdays of the cards as an iCalendar file: one all-day event a year for each person who has one. The event starts
/// last year (what matters is the day, the year of birth is not given to the calendar), so that an agenda never walks back
/// through two centuries of occurrences.
pub fn birthdays_ics(cards: &[Card], year: i64) -> String {
    let mut out = String::new();
    let mut line = |l: String| vcard::fold(&l, &mut out);
    line("BEGIN:VCALENDAR".into());
    line("VERSION:2.0".into());
    line("PRODID:-//Filigrane//Rolodex//EN".into());
    line("CALSCALE:GREGORIAN".into());
    line(format!(
        "X-WR-CALNAME:{}",
        vcard::escape(i18n::tr("Birthdays"))
    ));
    for c in cards.iter().filter(|c| !c.birthday.is_empty()) {
        let digits: String = c.birthday.chars().filter(char::is_ascii_digit).collect();
        let (month, day) = (
            &digits[digits.len() - 4..digits.len() - 2],
            &digits[digits.len() - 2..],
        );
        let mut y = year - 1;
        if month == "02" && day == "29" {
            while !is_leap(y) {
                y -= 1;
            }
        }
        line("BEGIN:VEVENT".into());
        line(format!("UID:birthday-{}@fili-contact", c.uid));
        // The same text at every write, so that an unchanged book leaves the file (and the agenda) alone
        line("DTSTAMP:20260101T000000Z".into());
        line(format!("DTSTART;VALUE=DATE:{y}{month}{day}"));
        line("RRULE:FREQ=YEARLY".into());
        line(format!(
            "SUMMARY:{}",
            vcard::escape(&i18n::trf("Birthday of %1", &[&c.name]))
        ));
        line("CATEGORIES:Birthday".into());
        line("TRANSP:TRANSPARENT".into());
        line("END:VEVENT".into());
    }
    line("END:VCALENDAR".into());
    out
}

fn write_birthdays(dir: &Path, cards: &[Card]) {
    let text = birthdays_ics(cards, this_year());
    let path = dir.join("birthdays.ics");
    if std::fs::read_to_string(&path).is_ok_and(|t| t == text) {
        return;
    }
    let _ = write_private(&path.with_extension("ics.tmp"), &text)
        .and_then(|()| std::fs::rename(path.with_extension("ics.tmp"), path));
}

/// Makes Agenda subscribe to the birthdays file (a read-only calendar, kept up to date by Agenda): Ok(true) when it did,
/// Ok(false) when Agenda already has it
pub fn subscribe_birthdays() -> Result<bool, String> {
    // The file exists before Agenda first reads it
    write_birthdays(&store_dir(), &load());
    let name = i18n::tr("Birthdays");
    let list = Command::new("fili-cal")
        .args(["calendar", "list"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|_| "Agenda (fili-cal) is not installed".to_string())?;
    let text = String::from_utf8_lossy(&list.stdout);
    if text
        .lines()
        .any(|l| l.split('\t').nth(1) == Some(name) && l.contains("subscription"))
    {
        return Ok(false);
    }
    let link = format!("file://{}", birthdays_path().display());
    let out = Command::new("fili-cal")
        .args(["calendar", "subscribe", &link, name, "--refresh", "30"])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(true)
    } else {
        Err(String::from_utf8_lossy(&out.stderr)
            .lines()
            .next()
            .unwrap_or("fili-cal failed")
            .to_string())
    }
}

/// What a refresh did, provider by provider
#[derive(Debug, Default)]
pub struct Report {
    /// (provider name, rows read or the error)
    pub providers: Vec<(String, Result<usize, String>)>,
    pub cards: usize,
    pub written: usize,
    pub removed: usize,
    pub pictures: usize,
    /// People whose version made here lost to the one of a server (kept in `dav/<account>/conflicts/`)
    pub conflicts: usize,
}

impl Report {
    pub fn to_json(&self) -> Value {
        json!({
            "cards": self.cards, "written": self.written, "removed": self.removed, "pictures": self.pictures, "conflicts": self.conflicts,
            "providers": self.providers.iter().map(|(n, r)| match r {
                Ok(rows) => json!({"name": n, "rows": rows}),
                Err(e) => json!({"name": n, "error": e}),
            }).collect::<Vec<_>>(),
        })
    }
}

/// Runs every provider (side by side), merges and saves. A provider that fails keeps the rows it gave last time: an
/// application that is not running does not make its people disappear.
pub fn refresh() -> Result<(Vec<Card>, Report), String> {
    let dir = store_dir();
    let before = load_from(&dir);
    let all = providers();
    let handles: Vec<_> = all
        .iter()
        .cloned()
        .map(|p| std::thread::spawn(move || run(&p)))
        .collect();
    let mut rows = Vec::new();
    let mut report = Report::default();
    for (p, h) in all.iter().zip(handles) {
        let got = h
            .join()
            .unwrap_or_else(|_| Err("the provider thread failed".into()));
        match got {
            Ok(r) => {
                report.providers.push((p.name.clone(), Ok(r.len())));
                rows.extend(r);
            }
            Err(e) => {
                log::warn!("provider {}: {e}", p.id);
                rows.extend(
                    before
                        .iter()
                        .flat_map(|c| c.rows.iter())
                        .filter(|r| r.provider == p.id)
                        .cloned(),
                );
                report.providers.push((p.name.clone(), Err(e)));
            }
        }
    }
    // The people the user wrote down themselves are one more provider, and so are the address books of the CardDAV accounts
    // (kept in step with their servers first; an account that does not answer keeps what it gave last time)
    for (name, result) in crate::carddav::sync_all(&dir) {
        match result {
            Ok(s) => {
                report.conflicts += s.conflicts.len();
                report
                    .providers
                    .push((name, Ok(s.pulled + s.pushed + s.removed)));
            }
            Err(e) => {
                log::warn!("account {name}: {e}");
                report.providers.push((name, Err(e)));
            }
        }
    }
    rows.extend(crate::edit::load_own(&dir));
    rows.extend(crate::carddav::load_rows(&dir));
    let old: HashMap<String, String> = before
        .iter()
        .flat_map(|c| c.rows.iter().map(|r| (r.key(), c.uid.clone())))
        .collect();
    let cards = merge(rows, &old, &phone::user_territory(), &Decisions::load(&dir));
    let (written, removed) = save(&dir, &cards).map_err(|e| format!("{}: {e}", dir.display()))?;
    report.cards = cards.len();
    report.written = written;
    report.removed = removed;
    if written + removed > 0 {
        announce_change();
    }
    Ok((cards, report))
}

// ---- Pictures -----------------------------------------------------------------------------------------------------

/// Whether the user lets Rolodex fetch pictures: `[photos] fetch = "off"` in ~/.config/filigrane/fili-contact.toml stops it
pub fn fetching_pictures() -> bool {
    let text = std::fs::read_to_string(
        xdg("XDG_CONFIG_HOME", ".config").join("filigrane/fili-contact.toml"),
    )
    .unwrap_or_default();
    let mut in_photos = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_photos = line == "[photos]";
        } else if in_photos
            && line.starts_with("fetch")
            && line.contains("off")
            && !line.starts_with('#')
        {
            return false;
        }
    }
    true
}

/// The path a `photo_cmd` printed, when it is an existing picture file
fn run_photo(cmd: &str) -> Option<String> {
    let mut words = cmd.split_whitespace();
    let mut child = Command::new(words.next()?)
        .args(words)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut out = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = (&mut out).take(4096).read_to_string(&mut s);
        s
    });
    let end = Instant::now() + Duration::from_secs(15);
    loop {
        match child.try_wait() {
            Ok(Some(st)) if st.success() => break,
            Ok(Some(_)) | Err(_) => return None,
            Ok(None) if Instant::now() >= end => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
        }
    }
    let path = reader.join().ok()?.trim().to_string();
    (path.starts_with('/') && Path::new(&path).is_file()).then_some(path)
}

/// Fetches the pictures that the providers offered a command for (the rows without a `photo`), side by side, for at most
/// `budget`: what is not done is done by the next refresh. Returns how many rows got a picture.
pub fn fetch_pictures_in(cards: &mut [Card], budget: Duration) -> usize {
    use std::sync::{Arc, Mutex};
    let mut cmds: Vec<String> = cards
        .iter()
        .flat_map(|c| c.rows.iter())
        .filter(|r| r.photo.is_empty() && !r.photo_cmd.is_empty())
        .map(|r| r.photo_cmd.clone())
        .collect();
    cmds.sort();
    cmds.dedup();
    if cmds.is_empty() {
        return 0;
    }
    let queue = Arc::new(Mutex::new(cmds));
    let found: Arc<Mutex<HashMap<String, String>>> = Arc::default();
    let end = Instant::now() + budget;
    let workers: Vec<_> = (0..8)
        .map(|_| {
            let (queue, found) = (queue.clone(), found.clone());
            std::thread::spawn(move || {
                while Instant::now() < end {
                    let Some(cmd) = queue
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .pop()
                    else {
                        break;
                    };
                    if let Some(p) = run_photo(&cmd) {
                        found
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .insert(cmd, p);
                    }
                }
            })
        })
        .collect();
    for w in workers {
        let _ = w.join();
    }
    let found = found
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut n = 0;
    for r in cards.iter_mut().flat_map(|c| c.rows.iter_mut()) {
        if r.photo.is_empty()
            && let Some(p) = found.get(&r.photo_cmd)
        {
            r.photo = p.clone();
            n += 1;
        }
    }
    n
}

/// The pictures phase of a refresh, on the cards of the store: returns how many rows got one
pub fn fetch_pictures() -> Result<usize, String> {
    if !fetching_pictures() {
        return Ok(0);
    }
    let dir = store_dir();
    let mut cards = load_from(&dir);
    let n = fetch_pictures_in(&mut cards, Duration::from_secs(40));
    if n > 0 {
        save(&dir, &cards).map_err(|e| format!("{}: {e}", dir.display()))?;
        announce_change();
    }
    Ok(n)
}

/// Tells the open windows of other applications that names may have changed (`fili-event`, when Filigrane has it)
pub fn announce_change() {
    let _ = Command::new("fili-event")
        .args(["emit", "contacts.changed"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

// ---- Reading ------------------------------------------------------------------------------------------------------

/// The label of a source: the known ones by name, else the provider's name
pub fn source_label(source: &str, providers: &[Provider]) -> String {
    match source {
        "google" => "Google Contacts".into(),
        "whatsapp" => "WhatsApp".into(),
        "gmessages" => "Google Messages".into(),
        "signal" => "Signal".into(),
        "telegram" => "Telegram".into(),
        "carddav" => "CardDAV".into(),
        s => providers.iter().find(|p| p.id == s).map_or_else(
            || {
                let mut c = s.chars();
                c.next()
                    .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                    .unwrap_or_default()
            },
            |p| p.name.clone(),
        ),
    }
}

/// Does the card match a search: every word of the query is in its name, organization, an address or a number (digits
/// compared without spaces)
pub fn matches(c: &Card, query: &str) -> bool {
    let words: Vec<String> = fold(query).split_whitespace().map(String::from).collect();
    if words.is_empty() {
        return true;
    }
    let mut hay = fold(&c.name);
    for x in c
        .emails
        .iter()
        .chain(std::iter::once(&c.org))
        .chain(c.rows.iter().map(|r| &r.name))
    {
        hay.push(' ');
        hay.push_str(&fold(x));
    }
    let digits: Vec<String> = c
        .phones
        .iter()
        .map(|p| p.chars().filter(char::is_ascii_digit).collect())
        .collect();
    words.iter().all(|w| {
        if hay.contains(w.as_str()) {
            return true;
        }
        let d: String = w.chars().filter(char::is_ascii_digit).collect();
        // A number typed nationally ("0612") also finds "+33612…"
        let national = d.strip_prefix('0').unwrap_or(&d);
        d.len() >= 3
            && d.len() == w.chars().filter(|c| !" +-.()".contains(*c)).count()
            && digits
                .iter()
                .any(|p| p.contains(&d) || p.contains(national))
    })
}

/// The card that holds this address or number
pub fn lookup<'a>(cards: &'a [Card], what: &str) -> Option<&'a Card> {
    let what = what.trim();
    if what.contains('@') {
        let w = what.to_lowercase();
        return cards
            .iter()
            .find(|c| c.emails.iter().any(|e| e.to_lowercase() == w));
    }
    let k = phone::key(what, &phone::user_territory())?;
    cards.iter().find(|c| c.phones.contains(&k))
}

/// People whose name, address or number starts with the prefix (a word of the name counts): one entry per address
/// (`kind` email), per number (`kind` phone), or per card
pub fn suggest(cards: &[Card], prefix: &str, kind: &str, limit: usize) -> Vec<Value> {
    let p = fold(prefix.trim());
    if p.is_empty() {
        return Vec::new();
    }
    let digits: String = p.chars().filter(char::is_ascii_digit).collect();
    let name_hit = |c: &Card| {
        fold(&c.name).split_whitespace().any(|w| w.starts_with(&p)) || fold(&c.name).starts_with(&p)
    };
    let mut out = Vec::new();
    // People seen recently come first
    let mut order: Vec<&Card> = cards.iter().collect();
    order.sort_by_key(|c| std::cmp::Reverse(c.seen()));
    for c in order {
        let named = name_hit(c);
        match kind {
            "email" => {
                for e in c.emails.iter().filter(|e| named || fold(e).starts_with(&p)) {
                    out.push(json!({"uid": c.uid, "name": c.name, "email": e}));
                }
            }
            "phone" => {
                for ph in c.phones.iter().filter(|ph| {
                    named || (digits.len() >= 2 && ph.trim_start_matches('+').contains(&digits))
                }) {
                    out.push(json!({"uid": c.uid, "name": c.name, "phone": ph}));
                }
            }
            _ => {
                if named || c.emails.iter().any(|e| fold(e).starts_with(&p)) {
                    out.push(summary(c, &[]));
                }
            }
        }
        if out.len() >= limit {
            out.truncate(limit);
            break;
        }
    }
    out
}

/// The first picture of these rows that still exists on disk (the user's own first)
fn photo_of_rows(rows: &[&Row]) -> String {
    rows.iter()
        .map(|r| r.photo.as_str())
        .find(|p| p.starts_with('/') && Path::new(p).is_file())
        .unwrap_or("")
        .to_string()
}

/// The first picture of a card that still exists on disk
pub fn photo_of(c: &Card) -> String {
    let mut rows: Vec<&Row> = c.rows.iter().collect();
    rows.sort_by_key(|r| r.provider != crate::edit::PROVIDER);
    photo_of_rows(&rows)
}

/// A card as the window's list and `list --json` show it
pub fn summary(c: &Card, providers: &[Provider]) -> Value {
    let sources: BTreeSet<&str> = c.rows.iter().map(|r| r.source.as_str()).collect();
    json!({
        "uid": c.uid, "name": c.name, "org": c.org, "photo": photo_of(c),
        "address": c.address, "birthday": c.birthday, "note": c.note,
        "detail": c.emails.first().cloned().or_else(|| c.phones.first().map(|p| phone::display(p))).unwrap_or_default(),
        "emails": c.emails, "phones": c.phones,
        "sources": sources.iter().map(|s| json!({"id": s, "label": source_label(s, providers)})).collect::<Vec<_>>(),
        "seen": c.seen(),
    })
}

/// A card with everything the window shows: each value with where it came from, and the rows that can be opened
pub fn detail(c: &Card, providers: &[Provider]) -> Value {
    let territory = phone::user_territory();
    let from = |pred: &dyn Fn(&Row) -> bool| -> Vec<String> {
        let set: BTreeSet<String> = c
            .rows
            .iter()
            .filter(|r| pred(r))
            .map(|r| source_label(&r.source, providers))
            .collect();
        set.into_iter().collect()
    };
    let emails: Vec<Value> = c
        .emails
        .iter()
        .map(|e| json!({"value": e, "from": from(&|r: &Row| r.emails.iter().any(|x| x.eq_ignore_ascii_case(e)))}))
        .collect();
    let phones: Vec<Value> = c
        .phones
        .iter()
        .map(|p| {
            json!({"value": p, "display": phone::display(p),
                "from": from(&|r: &Row| r.phones.iter().any(|x| phone::key(x, &territory).as_deref() == Some(p.as_str())))})
        })
        .collect();
    let rows: Vec<Value> = c
        .rows
        .iter()
        .enumerate()
        .map(|(i, r)| {
            json!({"index": i, "source": r.source, "label": source_label(&r.source, providers), "account": r.account,
                "name": r.name, "canOpen": !r.open.is_empty(), "seen": r.seen,
                "app": providers.iter().find(|p| p.id == r.provider).map(|p| p.name.clone()).unwrap_or_default()})
        })
        .collect();
    let mut v = summary(c, providers);
    // What the user wrote for this person (the editor starts from it) and whether the whole person is theirs
    let mine = crate::edit::mine(c);
    v["mine"] = json!({"name": mine.name, "org": mine.org, "address": mine.address, "birthday": mine.birthday, "note": mine.note, "photo": mine.photo,
        "emails": mine.emails, "phones": mine.phones});
    v["onlyMine"] = json!(c.rows.iter().all(|r| r.provider == crate::edit::PROVIDER));
    v["emailRows"] = json!(emails);
    v["phoneRows"] = json!(phones);
    v["rows"] = json!(rows);
    v
}

/// The sources of the book with their count of people, sorted by label
pub fn sources(cards: &[Card], providers: &[Provider]) -> Vec<Value> {
    let mut count: BTreeMap<String, usize> = BTreeMap::new();
    for c in cards {
        for s in c
            .rows
            .iter()
            .map(|r| r.source.clone())
            .collect::<BTreeSet<_>>()
        {
            *count.entry(s).or_default() += 1;
        }
    }
    let mut out: Vec<Value> = count
        .into_iter()
        .map(|(s, n)| json!({"id": s, "label": source_label(&s, providers), "count": n}))
        .collect();
    out.sort_by_key(|v| fold(v["label"].as_str().unwrap_or("")));
    out
}

/// Runs the `open` command of a row of a card (without a shell); false when it has none or it cannot start
pub fn open_row(c: &Card, index: usize) -> bool {
    let Some(r) = c.rows.get(index).filter(|r| !r.open.is_empty()) else {
        return false;
    };
    let mut words = r.open.split_whitespace();
    let Some(program) = words.next() else {
        return false;
    };
    Command::new(program)
        .args(words)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|mut child| {
            std::thread::spawn(move || child.wait());
        })
        .is_ok()
}

// One test sets the phone region (std::env::set_var is unsafe)
#[cfg(test)]
#[allow(unsafe_code)]
mod tests {
    use super::*;

    fn row(
        provider: &str,
        id: &str,
        name: &str,
        emails: &[&str],
        phones: &[&str],
        seen: i64,
    ) -> Row {
        Row {
            provider: provider.into(),
            id: id.into(),
            source: provider.into(),
            name: name.into(),
            emails: emails
                .iter()
                .map(std::string::ToString::to_string)
                .collect(),
            phones: phones
                .iter()
                .map(std::string::ToString::to_string)
                .collect(),
            seen,
            ..Row::default()
        }
    }

    fn sample() -> Vec<Row> {
        vec![
            row(
                "fili-mail",
                "mail:ada@example.org",
                "Ada Lovelace",
                &["Ada@Example.org"],
                &[],
                0,
            ),
            row(
                "google",
                "g:1",
                "Ada",
                &["ada@example.org"],
                &["06 12 34 56 78"],
                0,
            ),
            row(
                "whatsapp",
                "w:1",
                "Ada L.",
                &[],
                &["+33 6 12 34 56 78"],
                1_795_000_000,
            ),
            row(
                "whatsapp",
                "w:2",
                "Ada Lovelace",
                &[],
                &["+33 7 00 00 00 00"],
                0,
            ),
            row(
                "fili-mail",
                "mail:bob@example.org",
                "",
                &["bob@example.org"],
                &[],
                0,
            ),
        ]
    }

    #[test]
    fn rows_that_share_an_address_or_a_number_are_one_person() {
        let cards = merge(sample(), &HashMap::new(), "FR", &Decisions::default());
        assert_eq!(
            cards.len(),
            3,
            "the same name alone does not merge: Ada of w:2 stays apart"
        );
        let ada = cards.iter().find(|c| c.rows.len() == 3).unwrap();
        assert_eq!(ada.emails, vec!["Ada@Example.org"]);
        assert_eq!(ada.phones, vec!["+33612345678"]);
        assert_eq!(
            ada.name, "Ada Lovelace",
            "the longest of the names on a tie"
        );
        assert_eq!(ada.seen(), 1_795_000_000);
        let bob = cards
            .iter()
            .find(|c| c.emails == vec!["bob@example.org"])
            .unwrap();
        assert_eq!(bob.name, "bob@example.org", "no name: the address");
        assert_eq!(
            cards.last().unwrap().uid,
            bob.uid,
            "an address alone sorts after the names"
        );
    }

    #[test]
    fn pictures_are_fetched_by_their_command() {
        let dir = std::env::temp_dir().join(format!("fili-contact-pic-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("p.png");
        std::fs::write(&file, b"x").unwrap();
        let mut r = row("m", "1", "Ada", &["ada@x.org"], &[], 0);
        r.photo_cmd = format!("echo {}", file.display());
        let mut cards = merge(
            vec![r, row("m", "2", "Bob", &["bob@x.org"], &[], 0)],
            &HashMap::new(),
            "FR",
            &Decisions::default(),
        );
        assert_eq!(fetch_pictures_in(&mut cards, Duration::from_secs(5)), 1);
        let ada = cards.iter().find(|c| c.name == "Ada").unwrap();
        assert_eq!(ada.rows[0].photo, file.display().to_string());
        assert_eq!(
            fetch_pictures_in(&mut cards, Duration::from_secs(5)),
            0,
            "nothing left to fetch"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn birthdays_are_a_calendar_of_yearly_events() {
        let card = |uid: &str, name: &str, birthday: &str| Card {
            uid: uid.into(),
            name: name.into(),
            birthday: birthday.into(),
            ..Card::default()
        };
        let ics = birthdays_ics(
            &[
                card("a", "Ada, Countess", "1815-12-10"),
                card("b", "Leap", "--02-29"),
                card("c", "None", ""),
            ],
            2026,
        );
        assert!(ics.starts_with("BEGIN:VCALENDAR\r\n") && ics.ends_with("END:VCALENDAR\r\n"));
        assert_eq!(
            ics.matches("BEGIN:VEVENT").count(),
            2,
            "only the people with a birthday"
        );
        assert!(
            ics.contains("DTSTART;VALUE=DATE:20251210"),
            "starts last year, not in 1815"
        );
        assert!(
            ics.contains("DTSTART;VALUE=DATE:20240229"),
            "a 29 February starts in a leap year"
        );
        assert!(
            ics.contains("RRULE:FREQ=YEARLY")
                && ics.contains("SUMMARY:Birthday of Ada\\, Countess")
        );
        assert_eq!(
            ics,
            birthdays_ics(
                &[
                    card("a", "Ada, Countess", "1815-12-10"),
                    card("b", "Leap", "--02-29"),
                    card("c", "None", "")
                ],
                2026
            ),
            "the same book, the same file"
        );
    }

    #[test]
    fn automated_addresses_are_nobody() {
        for a in [
            "noreply@x.org",
            "no-reply@x.org",
            "reply-fec815727367007a-596_HTML-1296803@x.com",
            "Do_Not_Reply@x.org",
            "notifications@github.com",
            "MAILER-DAEMON@x.org",
            "ne-pas-repondre@x.fr",
        ] {
            assert!(automated(a), "{a}");
        }
        for a in [
            "ada@x.org",
            "contact@x.org",
            "replies.to.ada@x.org",
            "ada.lovelace.1815@x.org",
        ] {
            assert!(!automated(a), "{a}");
        }
        let cards = merge(
            vec![
                row("m", "1", "Shop", &["noreply@shop.com"], &[], 0),
                row("m", "2", "Ada", &["ada@x.org"], &[], 0),
            ],
            &HashMap::new(),
            "FR",
            &Decisions::default(),
        );
        assert_eq!(cards.len(), 1);
    }

    #[test]
    fn a_refresh_keeps_who_is_who() {
        let first = merge(sample(), &HashMap::new(), "FR", &Decisions::default());
        let old: HashMap<String, String> = first
            .iter()
            .flat_map(|c| c.rows.iter().map(|r| (r.key(), c.uid.clone())))
            .collect();
        let again = merge(sample(), &old, "FR", &Decisions::default());
        let uids = |cs: &[Card]| cs.iter().map(|c| c.uid.clone()).collect::<BTreeSet<_>>();
        assert_eq!(uids(&first), uids(&again));
        // A new row that joins two people: one keeps its uid, the other's uid is not given twice
        let mut more = sample();
        more.push(row(
            "google",
            "g:2",
            "Ada",
            &["ada@example.org"],
            &["07 00 00 00 00"],
            0,
        ));
        let joined = merge(more, &old, "FR", &Decisions::default());
        assert_eq!(joined.len(), 2);
        assert!(joined.iter().all(|c| first.iter().any(|f| f.uid == c.uid)));
    }

    #[test]
    fn search_lookup_and_suggest() {
        let cards = merge(sample(), &HashMap::new(), "FR", &Decisions::default());
        let ada = |c: &&Card| c.rows.len() == 3;
        assert!(matches(cards.iter().find(ada).unwrap(), "lovelace ada"));
        assert!(
            matches(cards.iter().find(ada).unwrap(), "0612"),
            "a national number finds the international one"
        );
        assert!(matches(cards.iter().find(ada).unwrap(), "ÉXAMPLE"));
        assert!(!matches(cards.iter().find(ada).unwrap(), "bob"));
        assert_eq!(
            lookup(&cards, "ADA@example.org").map(|c| c.rows.len()),
            Some(3)
        );
        // SAFETY: tests of this module read the region only through this variable
        unsafe { std::env::set_var("FILI_PHONE_REGION", "FR") };
        assert_eq!(
            lookup(&cards, "06 12 34 56 78").map(|c| c.rows.len()),
            Some(3)
        );
        assert!(lookup(&cards, "nobody@example.org").is_none());
        let s = suggest(&cards, "lov", "email", 10);
        assert_eq!(
            s,
            vec![
                json!({"uid": cards.iter().find(ada).unwrap().uid, "name": "Ada Lovelace", "email": "Ada@Example.org"})
            ]
        );
        assert_eq!(suggest(&cards, "bo", "email", 10).len(), 1);
        assert_eq!(suggest(&cards, "ada", "phone", 10).len(), 2);
    }

    #[test]
    fn the_store_writes_only_what_changed() {
        let dir = std::env::temp_dir().join(format!("fili-contact-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cards = merge(sample(), &HashMap::new(), "FR", &Decisions::default());
        assert_eq!(save(&dir, &cards).unwrap(), (3, 0));
        assert_eq!(save(&dir, &cards).unwrap(), (0, 0));
        assert_eq!(load_from(&dir), cards);
        assert_eq!(save(&dir, &cards[..1]).unwrap(), (0, 2));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn providers_and_their_output() {
        assert_eq!(
            toml_strings("# x\nname = \"Facteur\"\ncommand = \"fili-mail contacts --json\"\n")["command"],
            "fili-mail contacts --json"
        );
        let rows = rows_of("p", br#"[{"v":1,"id":"a","name":"A","emails":[],"phones":["1234"],"source":"p"},{"v":1,"id":"a","name":"B","emails":[],"phones":["5678"],"source":"p"}]"#).unwrap();
        assert_eq!(rows.len(), 1, "an id twice is one row");
        assert!(rows_of("p", b"{}").is_err());
    }
}
