// CardDAV accounts (Nextcloud, Fastmail, iCloud, any server with an app password): the address books of the account become
// sources of the book, and the people the user made or imported in Rolodex can be kept on the server. Written without a resident
// process: a sync runs in the refresh, and the window starts it in the background.
//
// * HTTP goes through `curl` (no TLS stack here); the password is read from the keyring (`secret-tool`) and handed to curl on its
//   standard input, never written in a file, never on a command line.
// * Pull: the `ETag` of each card, then `addressbook-multiget` for what changed; the cards are kept as the server wrote them in
//   `dav/<account>/cards/` and read as rows of the book (source `carddav`).
// * Push (an account with `push`): the people of the user's own (made or imported here, `own-…` ids) are written to the
//   server (PUT, `If-None-Match` for a new one, `If-Match` for a change, DELETE when deleted here). The server wins a conflict
//   (`412`): its version replaces the local one, which is kept in `dav/<account>/conflicts/` and reported, never hidden.
// * What the user writes on top of a person that lives on a server (an addition to their card) stays on this computer.
use std::fmt::Write as _;
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use serde_json::{Value, json};

use crate::{
    book, edit,
    vcard::{self, Row},
    xml,
};

pub struct Resp {
    pub status: u16,
    /// The response headers, one `Name: value` per line
    pub headers: String,
    pub body: String,
}

impl Resp {
    pub fn header(&self, name: &str) -> String {
        self.headers
            .lines()
            .rev()
            .find_map(|l| {
                l.split_once(':')
                    .filter(|(k, _)| k.trim().eq_ignore_ascii_case(name))
                    .map(|(_, v)| v.trim().to_string())
            })
            .unwrap_or_default()
    }
    fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

pub trait Transport {
    fn request(
        &self,
        method: &str,
        url: &str,
        headers: &[(&str, &str)],
        body: Option<&str>,
    ) -> Result<Resp, String>;
}

// ---- urls ---------------------------------------------------------------------------------------------------------------

fn host_of(url: &str) -> &str {
    url.split("://")
        .nth(1)
        .unwrap_or(url)
        .split('/')
        .next()
        .unwrap_or("")
}

/// `scheme://host`
fn origin(url: &str) -> String {
    let (scheme, rest) = url.split_once("://").unwrap_or(("https", url));
    format!("{scheme}://{}", rest.split('/').next().unwrap_or(""))
}

/// An absolute URL for a `href` of a response (an absolute path, a full URL, or relative to `base`)
pub fn join(base: &str, href: &str) -> String {
    let href = href.trim();
    if href.starts_with("http://") || href.starts_with("https://") {
        href.to_string()
    } else if href.starts_with('/') {
        format!("{}{href}", origin(base))
    } else {
        format!("{}/{href}", base.rsplit_once('/').map_or(base, |(d, _)| d))
    }
}

fn path_of(url: &str) -> String {
    let rest = url.split("://").nth(1).map_or(url, |r| r);
    rest.find('/')
        .map_or("/".to_string(), |i| rest[i..].to_string())
}

fn with_slash(url: &str) -> String {
    if url.ends_with('/') {
        url.to_string()
    } else {
        format!("{url}/")
    }
}

fn same_resource(a: &str, b: &str) -> bool {
    a.trim_end_matches('/') == b.trim_end_matches('/')
}

// ---- curl ---------------------------------------------------------------------------------------------------------------

pub struct Curl {
    user: String,
    password: String,
}

impl Curl {
    pub fn new(user: &str, password: &str) -> Curl {
        Curl {
            user: user.to_string(),
            password: password.to_string(),
        }
    }

    fn quote(s: &str) -> String {
        s.replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace(['\n', '\r'], "")
    }

    fn once(
        &self,
        method: &str,
        url: &str,
        headers: &[(&str, &str)],
        body: Option<&str>,
        auth: bool,
    ) -> Result<Resp, String> {
        let tmp = crate::state::dir().join("tmp");
        fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
        let stem = format!("dav-{}-{}", std::process::id(), &book::new_uid()[..8]);
        let (out, head, data) = (
            tmp.join(format!("{stem}.out")),
            tmp.join(format!("{stem}.head")),
            tmp.join(format!("{stem}.data")),
        );
        let mut cfg = format!(
            "url = \"{}\"\nrequest = \"{method}\"\nsilent\nshow-error\nmax-time = 60\nmax-filesize = 30000000\nproto = \"=https,http\"\noutput = \"{}\"\ndump-header = \"{}\"\nwrite-out = \"%{{http_code}}\"\n",
            Self::quote(url),
            out.display(),
            head.display()
        );
        if auth {
            let _ = writeln!(
                cfg,
                "user = \"{}:{}\"",
                Self::quote(&self.user),
                Self::quote(&self.password)
            );
        }
        for (k, v) in headers {
            let _ = writeln!(cfg, "header = \"{}: {}\"", Self::quote(k), Self::quote(v));
        }
        if let Some(b) = body {
            fs::write(&data, b).map_err(|e| e.to_string())?;
            let _ = writeln!(cfg, "data-binary = \"@{}\"", data.display());
        }
        let mut child = Command::new("curl")
            .args(["--config", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|_| crate::i18n::tr("curl is not installed").to_string())?;
        child
            .stdin
            .take()
            .ok_or("no pipe")?
            .write_all(cfg.as_bytes())
            .map_err(|e| e.to_string())?;
        let result = child.wait_with_output().map_err(|e| e.to_string())?;
        let status: u16 = String::from_utf8_lossy(&result.stdout)
            .trim()
            .parse()
            .unwrap_or(0);
        let resp = Resp {
            status,
            headers: fs::read_to_string(&head)
                .unwrap_or_default()
                .replace("\r\n", "\n"),
            body: String::from_utf8_lossy(&fs::read(&out).unwrap_or_default()).to_string(),
        };
        let _ = (
            fs::remove_file(&out),
            fs::remove_file(&head),
            fs::remove_file(&data),
        );
        if !result.status.success() {
            return Err(String::from_utf8_lossy(&result.stderr)
                .lines()
                .next()
                .unwrap_or("curl failed")
                .to_string());
        }
        Ok(resp)
    }
}

impl Transport for Curl {
    /// Redirects are followed here (curl would turn PROPFIND into GET); the password goes only to the host it was given for
    fn request(
        &self,
        method: &str,
        url: &str,
        headers: &[(&str, &str)],
        body: Option<&str>,
    ) -> Result<Resp, String> {
        let mut target = url.to_string();
        for _ in 0..5 {
            let auth = host_of(&target) == host_of(url);
            let r = self.once(method, &target, headers, body, auth)?;
            if matches!(r.status, 301 | 302 | 307 | 308) {
                let loc = r.header("location");
                if loc.is_empty() {
                    return Ok(r);
                }
                target = join(&target, &loc);
                continue;
            }
            return Ok(r);
        }
        Err("too many redirects".into())
    }
}

// ---- keyring ------------------------------------------------------------------------------------------------------------

pub fn store_password(slug: &str, password: &str) -> Result<(), String> {
    let mut child = Command::new("secret-tool")
        .args([
            "store",
            "--label",
            &format!("Rolodex: {slug}"),
            "service",
            "fili-contact",
            "account",
            slug,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| crate::i18n::tr("the keyring is not available (secret-tool)").to_string())?;
    child
        .stdin
        .take()
        .ok_or("no pipe")?
        .write_all(password.as_bytes())
        .map_err(|e| e.to_string())?;
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(crate::i18n::tr("the keyring refused the password").to_string())
    }
}

pub fn password(slug: &str) -> Result<String, String> {
    let out = Command::new("secret-tool")
        .args(["lookup", "service", "fili-contact", "account", slug])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|_| crate::i18n::tr("the keyring is not available (secret-tool)").to_string())?;
    let p = String::from_utf8_lossy(&out.stdout).to_string();
    if out.status.success() && !p.is_empty() {
        Ok(p)
    } else {
        Err(
            crate::i18n::tr("no password in the keyring for this account: connect it again")
                .to_string(),
        )
    }
}

pub fn forget_password(slug: &str) {
    let _ = Command::new("secret-tool")
        .args(["clear", "service", "fili-contact", "account", slug])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

// ---- accounts -----------------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct Account {
    pub slug: String,
    /// Shown as the account of the rows
    pub name: String,
    /// The address of the address book on the server
    pub collection: String,
    pub user: String,
    /// The people of the user's own are kept on this address book too
    pub push: bool,
}

fn root(store: &Path) -> PathBuf {
    store.join("dav")
}

fn account_dir(store: &Path, slug: &str) -> PathBuf {
    root(store).join(slug)
}

fn slug_of(name: &str) -> String {
    let s: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let s = s
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if s.is_empty() { "account".into() } else { s }
}

pub fn accounts(store: &Path) -> Vec<Account> {
    let mut out: Vec<Account> = fs::read_dir(root(store))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let slug = e.file_name().to_string_lossy().into_owned();
            let v: Value =
                serde_json::from_str(&fs::read_to_string(e.path().join("account.json")).ok()?)
                    .ok()?;
            Some(Account {
                slug,
                name: v["name"].as_str()?.into(),
                collection: v["collection"].as_str()?.into(),
                user: v["user"].as_str().unwrap_or("").into(),
                push: v["push"].as_bool().unwrap_or(false),
            })
        })
        .collect();
    out.sort_by(|a, b| a.slug.cmp(&b.slug));
    out
}

fn save_account(store: &Path, a: &Account) -> Result<(), String> {
    let dir = account_dir(store, &a.slug);
    fs::create_dir_all(dir.join("cards")).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(root(store), fs::Permissions::from_mode(0o700));
    }
    fs::write(
        dir.join("account.json"),
        json!({"name": a.name, "collection": a.collection, "user": a.user, "push": a.push})
            .to_string(),
    )
    .map_err(|e| e.to_string())
}

pub fn remove_account(store: &Path, slug: &str) -> Result<(), String> {
    if accounts(store).iter().all(|a| a.slug != slug) {
        return Err(format!("no account {slug}"));
    }
    forget_password(slug);
    fs::remove_dir_all(account_dir(store, slug)).map_err(|e| e.to_string())
}

// ---- discovery ----------------------------------------------------------------------------------------------------------

pub struct Collection {
    pub url: String,
    pub name: String,
}

const HEAD: &str = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<d:propfind xmlns:d=\"DAV:\" xmlns:c=\"urn:ietf:params:xml:ns:carddav\" xmlns:cs=\"http://calendarserver.org/ns/\"><d:prop>";
const XML: (&str, &str) = ("Content-Type", "application/xml; charset=utf-8");

fn propfind(t: &dyn Transport, url: &str, depth: &str, props: &str) -> Result<Resp, String> {
    let body = format!("{HEAD}{props}</d:prop></d:propfind>");
    let r = t.request("PROPFIND", url, &[XML, ("Depth", depth)], Some(&body))?;
    match r.status {
        207 => Ok(r),
        401 | 403 => {
            Err(crate::i18n::tr("the server refused the user name or the password").to_string())
        }
        s => Err(crate::i18n::trf("the server answered %1", &[&s])),
    }
}

fn responses(body: &str) -> Vec<&str> {
    xml::elements(body, "response")
}

fn last_segment(url: &str) -> String {
    url.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or("contacts")
        .to_string()
}

/// The address books of an account, from the address the user gave: the server, the principal, the home of the address books,
/// or one address book
pub fn discover(t: &dyn Transport, start: &str) -> Result<Vec<Collection>, String> {
    const FIRST: &str =
        "<d:resourcetype/><d:displayname/><d:current-user-principal/><c:addressbook-home-set/>";
    let start = start.trim();
    let mut url = start.to_string();
    let first = propfind(t, &url, "0", FIRST).or_else(|e| {
        // a bare server name: the well-known address of CardDAV (RFC 6764)
        if path_of(start) == "/" {
            propfind(
                t,
                &format!("{}/.well-known/carddav", origin(start)),
                "0",
                FIRST,
            )
            .map_err(|_| e)
        } else {
            Err(e)
        }
    })?;
    let none = || crate::i18n::tr("no address books were found at this address").to_string();
    if let Some(r) = responses(&first.body).first()
        && let Some(rt) = xml::first(r, "resourcetype")
        && xml::has(rt, "addressbook")
    {
        let name = xml::first(r, "displayname")
            .map(xml::text)
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| last_segment(&url));
        return Ok(vec![Collection {
            url: with_slash(&url),
            name,
        }]);
    }
    let href_in = |body: &str, outer: &str| {
        xml::first(body, outer)
            .and_then(|o| xml::first(o, "href"))
            .map(xml::text)
            .filter(|h| !h.is_empty())
    };
    let home = if let Some(h) = href_in(&first.body, "addressbook-home-set") {
        join(&url, &h)
    } else {
        let principal = href_in(&first.body, "current-user-principal").ok_or_else(none)?;
        url = join(&url, &principal);
        let p = propfind(t, &url, "0", "<c:addressbook-home-set/>")?;
        join(
            &url,
            &href_in(&p.body, "addressbook-home-set").ok_or_else(none)?,
        )
    };
    let list = propfind(t, &home, "1", "<d:resourcetype/><d:displayname/>")?;
    let mut out = Vec::new();
    for r in responses(&list.body) {
        let (Some(href), Some(rt)) = (xml::first(r, "href"), xml::first(r, "resourcetype")) else {
            continue;
        };
        if !xml::has(rt, "addressbook") {
            continue;
        }
        let url = with_slash(&join(&home, &xml::text(href)));
        let name = xml::first(r, "displayname")
            .map(xml::text)
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| last_segment(&url));
        out.push(Collection { url, name });
    }
    if out.is_empty() { Err(none()) } else { Ok(out) }
}

/// Connects an account: one source for each address book of the server (the password goes to the keyring). Returns their names.
pub fn connect(
    t: &dyn Transport,
    store: &Path,
    address: &str,
    user: &str,
    password: &str,
    push: bool,
    keep: bool,
) -> Result<Vec<String>, String> {
    let mut made = Vec::new();
    for c in discover(t, address)? {
        let host = host_of(&c.url).to_string();
        let mut name = c.name.clone();
        if accounts(store).iter().any(|a| a.name == name) {
            name = format!("{} ({host})", c.name);
        }
        let account = Account {
            slug: slug_of(&name),
            name,
            collection: c.url.clone(),
            user: user.to_string(),
            push,
        };
        if accounts(store).iter().any(|a| a.slug == account.slug) {
            continue;
        }
        save_account(store, &account)?;
        if keep {
            store_password(&account.slug, password)?;
        }
        made.push(account.name);
    }
    if made.is_empty() {
        Err(crate::i18n::tr("these address books are already connected").to_string())
    } else {
        Ok(made)
    }
}

// ---- state ----------------------------------------------------------------------------------------------------------------

#[derive(Default)]
struct State {
    /// Cards of the server: address -> (etag, id of the file in `cards/`)
    items: BTreeMap<String, (String, String)>,
    /// People of the user's own kept on the server: id -> (address, etag, digest of what was sent)
    pushed: BTreeMap<String, (String, String, String)>,
}

fn load_state(store: &Path, slug: &str) -> State {
    let v: Value = fs::read_to_string(account_dir(store, slug).join("state.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null);
    let mut st = State::default();
    for (href, i) in v["items"].as_object().into_iter().flatten() {
        st.items.insert(
            href.clone(),
            (
                i["etag"].as_str().unwrap_or("").into(),
                i["id"].as_str().unwrap_or("").into(),
            ),
        );
    }
    for (id, i) in v["pushed"].as_object().into_iter().flatten() {
        st.pushed.insert(
            id.clone(),
            (
                i["href"].as_str().unwrap_or("").into(),
                i["etag"].as_str().unwrap_or("").into(),
                i["hash"].as_str().unwrap_or("").into(),
            ),
        );
    }
    st
}

fn save_state(store: &Path, slug: &str, st: &State) {
    let items: serde_json::Map<String, Value> = st
        .items
        .iter()
        .map(|(h, (e, id))| (h.clone(), json!({"etag": e, "id": id})))
        .collect();
    let pushed: serde_json::Map<String, Value> = st
        .pushed
        .iter()
        .map(|(id, (h, e, d))| (id.clone(), json!({"href": h, "etag": e, "hash": d})))
        .collect();
    let _ = fs::write(
        account_dir(store, slug).join("state.json"),
        json!({"items": items, "pushed": pushed}).to_string(),
    );
}

fn digest(t: &str) -> String {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    t.hash(&mut h);
    format!("{:016x}", h.finish())
}

fn quoted(etag: &str) -> String {
    if etag.starts_with('"') || etag.starts_with("W/") {
        etag.to_string()
    } else {
        format!("\"{etag}\"")
    }
}

fn file_id(href: &str) -> String {
    digest(href)
}

// ---- vCard 3.0 for the server ---------------------------------------------------------------------------------------------

/// A person as vCard 3.0, the version every server takes (4.0 is not kept by all of them)
pub fn to_vcard3(c: &vcard::Card) -> String {
    let esc = vcard::escape;
    let mut out = String::new();
    let mut line = |l: String| vcard::fold(&l, &mut out);
    line("BEGIN:VCARD".into());
    line("VERSION:3.0".into());
    line(format!("UID:{}", esc(&c.uid)));
    line(format!("FN:{}", esc(&c.name)));
    // N is required in 3.0: the last word is the family name
    let (given, family) = c.name.rsplit_once(' ').unwrap_or((c.name.as_str(), ""));
    line(format!(
        "N:{};{};;;",
        esc(if family.is_empty() { given } else { family }),
        esc(if family.is_empty() { "" } else { given })
    ));
    if !c.org.is_empty() {
        line(format!("ORG:{}", esc(&c.org)));
    }
    for e in &c.emails {
        line(format!("EMAIL;TYPE=INTERNET:{}", esc(e)));
    }
    for p in &c.phones {
        line(format!("TEL;TYPE=VOICE:{}", esc(p)));
    }
    if !c.address.is_empty() {
        line(format!("ADR;TYPE=HOME:;;{};;;;", esc(&c.address)));
    }
    if !c.birthday.is_empty() {
        line(format!("BDAY:{}", c.birthday));
    }
    if !c.note.is_empty() {
        line(format!("NOTE:{}", esc(&c.note)));
    }
    if c.photo.starts_with('/')
        && let Some((mime, bytes)) = fs::read(&c.photo)
            .ok()
            .filter(|b| b.len() <= 1024 * 1024)
            .and_then(|b| Some((vcard::picture_mime(&b)?, b)))
    {
        line(format!(
            "PHOTO;ENCODING=b;TYPE={}:{}",
            vcard::extension_of(mime).to_uppercase(),
            vcard::base64_encode(&bytes)
        ));
    }
    line("END:VCARD".into());
    out
}

// ---- sync -----------------------------------------------------------------------------------------------------------------

#[derive(Default, Debug, PartialEq)]
pub struct Stats {
    pub pushed: usize,
    pub pulled: usize,
    pub removed: usize,
    /// People whose local version lost to the server's: the ids, the local version is in `conflicts/`
    pub conflicts: Vec<String>,
}

/// The own people to keep on the server: (id, vCard 3.0)
fn to_push(store: &Path) -> Vec<(String, String)> {
    let dir = edit::own_dir(store);
    let mut out = Vec::new();
    for f in fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
    {
        if f.extension().is_some_and(|e| e == "vcf")
            && let Some(mut card) = fs::read_to_string(&f).ok().and_then(|t| vcard::read(&t))
            && edit::is_theirs(&card.uid)
        {
            let id = card.uid.clone();
            // The server gets the same UID: it is how the pulled copy is told from a person of the server
            card.uid.clone_from(&id);
            out.push((id, to_vcard3(&card)));
        }
    }
    out.sort();
    out
}

#[allow(clippy::too_many_lines)] // one pass of the protocol, step by step: split, it would only scatter the state
pub fn sync(t: &dyn Transport, store: &Path, account: &Account) -> Result<Stats, String> {
    let coll = with_slash(&account.collection);
    let dir = account_dir(store, &account.slug);
    let cards = dir.join("cards");
    fs::create_dir_all(&cards).map_err(|e| e.to_string())?;
    let mut st = load_state(store, &account.slug);
    let mut stats = Stats::default();

    // 1. push what the user made or changed here
    if account.push {
        let mine = to_push(store);
        for (id, text) in &mine {
            let sent = digest(text);
            match st.pushed.get(id).cloned() {
                None => {
                    let href = format!("{coll}{id}.vcf");
                    let r = t.request(
                        "PUT",
                        &href,
                        &[
                            ("Content-Type", "text/vcard; charset=utf-8"),
                            ("If-None-Match", "*"),
                        ],
                        Some(text),
                    )?;
                    if r.ok() {
                        st.pushed
                            .insert(id.clone(), (href.clone(), r.header("etag"), sent));
                        st.items.insert(href, (r.header("etag"), String::new()));
                        stats.pushed += 1;
                    } else if r.status != 412 {
                        return Err(crate::i18n::trf("the server answered %1", &[&r.status]));
                    }
                }
                Some((href, etag, hash)) if hash != sent => {
                    let mut headers = vec![("Content-Type", "text/vcard; charset=utf-8")];
                    let m = quoted(&etag);
                    if !etag.is_empty() {
                        headers.push(("If-Match", &m));
                    }
                    let r = t.request("PUT", &href, &headers, Some(text))?;
                    if r.ok() {
                        st.pushed
                            .insert(id.clone(), (href.clone(), r.header("etag"), sent));
                        st.items.insert(href, (r.header("etag"), String::new()));
                        stats.pushed += 1;
                    } else if r.status == 412 {
                        // Both sides changed: the server wins, the version made here is kept beside
                        let got = t.request("GET", &href, &[], None)?;
                        if got.ok() {
                            fs::create_dir_all(dir.join("conflicts")).map_err(|e| e.to_string())?;
                            fs::write(dir.join("conflicts").join(format!("{id}.vcf")), text)
                                .map_err(|e| e.to_string())?;
                            edit::replace_own(store, id, &got.body)?;
                            let again = to_push(store)
                                .into_iter()
                                .find(|(i, _)| i == id)
                                .map(|(_, t)| digest(&t))
                                .unwrap_or_default();
                            st.pushed
                                .insert(id.clone(), (href, got.header("etag"), again));
                            stats.conflicts.push(id.clone());
                        }
                    } else {
                        return Err(crate::i18n::trf("the server answered %1", &[&r.status]));
                    }
                }
                _ => {}
            }
        }
        // People deleted here
        for (id, (href, etag, _)) in st.pushed.clone() {
            if mine.iter().all(|(i, _)| *i != id) {
                let m = quoted(&etag);
                let headers: Vec<(&str, &str)> = if etag.is_empty() {
                    vec![]
                } else {
                    vec![("If-Match", &m)]
                };
                let r = t.request("DELETE", &href, &headers, None)?;
                if r.ok() || r.status == 404 {
                    st.pushed.remove(&id);
                    st.items.remove(&href);
                    stats.pushed += 1;
                }
            }
        }
    }

    // 2. pull what changed there
    let list = propfind(t, &coll, "1", "<d:getetag/><d:getcontenttype/>")?;
    let mut remote: BTreeMap<String, String> = BTreeMap::new();
    for r in responses(&list.body) {
        let Some(href) = xml::first(r, "href").map(xml::text) else {
            continue;
        };
        let url = join(&coll, &href);
        if same_resource(&url, &coll) {
            continue;
        }
        if let Some(etag) = xml::first(r, "getetag")
            .map(xml::text)
            .filter(|e| !e.is_empty())
        {
            remote.insert(url, etag);
        }
    }
    let changed: Vec<String> = remote
        .iter()
        .filter(|(h, e)| st.items.get(*h).is_none_or(|(old, _)| old != *e))
        .map(|(h, _)| h.clone())
        .collect();
    for batch in changed.chunks(25) {
        let hrefs: String = batch.iter().fold(String::new(), |mut s, h| {
            let _ = write!(s, "<d:href>{}</d:href>", xml::escape(&path_of(h)));
            s
        });
        let body = format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<c:addressbook-multiget xmlns:d=\"DAV:\" xmlns:c=\"urn:ietf:params:xml:ns:carddav\"><d:prop><d:getetag/><c:address-data/></d:prop>{hrefs}</c:addressbook-multiget>"
        );
        let r = t.request("REPORT", &coll, &[XML, ("Depth", "1")], Some(&body))?;
        if r.status != 207 {
            return Err(crate::i18n::trf("the server answered %1", &[&r.status]));
        }
        for resp in responses(&r.body) {
            let (Some(href), Some(data)) = (
                xml::first(resp, "href").map(xml::text),
                xml::first(resp, "address-data").map(xml::text),
            ) else {
                continue;
            };
            let url = join(&coll, &href);
            let id = file_id(&url);
            fs::write(cards.join(format!("{id}.vcf")), &data).map_err(|e| e.to_string())?;
            st.items.insert(
                url,
                (
                    xml::first(resp, "getetag")
                        .map(xml::text)
                        .unwrap_or_default(),
                    id,
                ),
            );
            stats.pulled += 1;
        }
    }
    // Gone from the server
    for href in st
        .items
        .keys()
        .filter(|h| !remote.contains_key(*h))
        .cloned()
        .collect::<Vec<_>>()
    {
        if let Some((_, id)) = st.items.remove(&href) {
            if !id.is_empty() {
                let _ = fs::remove_file(cards.join(format!("{id}.vcf")));
            }
            // A person of ours that somebody deleted on the server stays ours here: it is sent again
            st.pushed.retain(|_, (h, _, _)| *h != href);
            stats.removed += 1;
        }
    }
    save_state(store, &account.slug, &st);
    Ok(stats)
}

/// Syncs the accounts with the transport of each (user and password from the keyring); one that fails does not stop the others:
/// (name, result)
pub fn sync_all(store: &Path) -> Vec<(String, Result<Stats, String>)> {
    accounts(store)
        .into_iter()
        .map(|a| {
            let result = password(&a.slug).and_then(|p| sync(&Curl::new(&a.user, &p), store, &a));
            (a.name, result)
        })
        .collect()
}

// ---- rows -----------------------------------------------------------------------------------------------------------------

/// The people of the servers as rows of the book (provider `carddav:<account>`, source `carddav`), except the ones that are the
/// user's own: their file here is the master and the server only mirrors it
pub fn load_rows(store: &Path) -> Vec<Row> {
    let own = edit::own_ids(store);
    let mut rows = Vec::new();
    for a in accounts(store) {
        let photos = account_dir(store, &a.slug).join("photos");
        for f in fs::read_dir(account_dir(store, &a.slug).join("cards"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
        {
            let Some(card) = fs::read_to_string(&f).ok().and_then(|t| {
                vcard::read(&t).or_else(|| {
                    vcard::read(&format!(
                        "BEGIN:VCARD\nUID:{}\n{}",
                        f.file_stem()
                            .map_or(String::new(), |s| s.to_string_lossy().into_owned()),
                        t.trim_start_matches("BEGIN:VCARD")
                    ))
                })
            }) else {
                continue;
            };
            if own.contains(&card.uid) {
                continue;
            }
            // A picture the server holds inside the card is kept as a file
            let photo = if card.photo.starts_with("data:") {
                keep_photo(&photos, &f, &card.photo)
            } else {
                String::new()
            };
            let row = Row {
                provider: format!("carddav:{}", a.slug),
                id: card.uid,
                source: "carddav".into(),
                account: a.name.clone(),
                name: card.name,
                emails: card
                    .emails
                    .into_iter()
                    .filter(|e| e.contains('@'))
                    .collect(),
                phones: card.phones,
                org: card.org,
                address: card.address,
                birthday: card.birthday,
                note: card.note,
                photo,
                ..Row::default()
            };
            if !row.name.is_empty() || !row.emails.is_empty() || !row.phones.is_empty() {
                rows.push(row);
            }
        }
    }
    rows.sort_by(|a, b| (&a.provider, &a.id).cmp(&(&b.provider, &b.id)));
    rows
}

fn keep_photo(dir: &Path, card_file: &Path, data: &str) -> String {
    let Some(bytes) = data
        .split_once("base64,")
        .and_then(|(_, b)| vcard::base64_decode(b))
    else {
        return String::new();
    };
    let Some(mime) = vcard::picture_mime(&bytes) else {
        return String::new();
    };
    let path = dir.join(format!(
        "{}.{}",
        card_file
            .file_stem()
            .map_or(String::new(), |s| s.to_string_lossy().into_owned()),
        vcard::extension_of(mime)
    ));
    if path.is_file() || (fs::create_dir_all(dir).is_ok() && fs::write(&path, bytes).is_ok()) {
        path.display().to_string()
    } else {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// A server in memory: the address book at /book/ with its cards
    #[derive(Default)]
    struct Fake {
        files: RefCell<BTreeMap<String, (String, String)>>,
        n: RefCell<u32>,
    }

    impl Fake {
        fn put(&self, path: &str, text: &str) -> String {
            *self.n.borrow_mut() += 1;
            let etag = format!("\"e{}\"", self.n.borrow());
            self.files
                .borrow_mut()
                .insert(path.to_string(), (etag.clone(), text.to_string()));
            etag
        }
    }

    impl Transport for Fake {
        fn request(
            &self,
            method: &str,
            url: &str,
            headers: &[(&str, &str)],
            body: Option<&str>,
        ) -> Result<Resp, String> {
            let path = path_of(url);
            let h = |k: &str| {
                headers
                    .iter()
                    .find(|(a, _)| a.eq_ignore_ascii_case(k))
                    .map(|(_, v)| *v)
            };
            let reply = |status: u16, headers: &str, body: String| {
                Ok(Resp {
                    status,
                    headers: headers.to_string(),
                    body,
                })
            };
            match method {
                "PROPFIND" if path == "/book/" => {
                    let mut out = String::from(
                        "<d:multistatus xmlns:d=\"DAV:\"><d:response><d:href>/book/</d:href></d:response>",
                    );
                    for (p, (e, _)) in self.files.borrow().iter() {
                        let _ = write!(
                            out,
                            "<d:response><d:href>{p}</d:href><d:propstat><d:prop><d:getetag>{e}</d:getetag></d:prop></d:propstat></d:response>"
                        );
                    }
                    reply(207, "", out + "</d:multistatus>")
                }
                "REPORT" => {
                    let mut out = String::from(
                        "<d:multistatus xmlns:d=\"DAV:\" xmlns:c=\"urn:ietf:params:xml:ns:carddav\">",
                    );
                    for href in xml::elements(body.unwrap_or(""), "href") {
                        if let Some((e, t)) = self.files.borrow().get(&xml::text(href)) {
                            let _ = write!(
                                out,
                                "<d:response><d:href>{href}</d:href><d:propstat><d:prop><d:getetag>{e}</d:getetag><c:address-data>{}</c:address-data></d:prop></d:propstat></d:response>",
                                xml::escape(t)
                            );
                        }
                    }
                    reply(207, "", out + "</d:multistatus>")
                }
                "GET" => match self.files.borrow().get(&path) {
                    Some((e, t)) => reply(200, &format!("ETag: {e}"), t.clone()),
                    None => reply(404, "", String::new()),
                },
                "PUT" => {
                    let exists = self.files.borrow().get(&path).map(|(e, _)| e.clone());
                    if h("If-None-Match") == Some("*") && exists.is_some()
                        || h("If-Match").is_some_and(|m| exists.as_deref() != Some(m))
                    {
                        return reply(412, "", String::new());
                    }
                    let etag = self.put(&path, body.unwrap_or(""));
                    reply(201, &format!("ETag: {etag}"), String::new())
                }
                "DELETE" => {
                    let exists = self.files.borrow().get(&path).map(|(e, _)| e.clone());
                    if h("If-Match").is_some_and(|m| exists.as_deref() != Some(m)) {
                        return reply(412, "", String::new());
                    }
                    self.files.borrow_mut().remove(&path);
                    reply(204, "", String::new())
                }
                _ => reply(405, "", String::new()),
            }
        }
    }

    fn setup(name: &str) -> (PathBuf, Account) {
        let store =
            std::env::temp_dir().join(format!("fili-contact-dav-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&store);
        let a = Account {
            slug: "test".into(),
            name: "Test book".into(),
            collection: "https://dav.example/book/".into(),
            user: "u".into(),
            push: true,
        };
        save_account(&store, &a).unwrap();
        (store, a)
    }

    const SAM: &str = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:sam-1\r\nFN:Sam Smith\r\nEMAIL:sam@example.org\r\nTEL:+33612345678\r\nEND:VCARD\r\n";

    #[test]
    fn the_cards_of_the_server_become_rows_and_follow_it() {
        let (store, a) = setup("pull");
        let server = Fake::default();
        server.put("/book/sam.vcf", SAM);
        let stats = sync(&server, &store, &a).unwrap();
        assert_eq!((stats.pulled, stats.pushed), (1, 0));
        let rows = load_rows(&store);
        assert_eq!(
            (
                rows.len(),
                rows[0].name.as_str(),
                rows[0].source.as_str(),
                rows[0].account.as_str()
            ),
            (1, "Sam Smith", "carddav", "Test book")
        );
        assert_eq!(rows[0].provider, "carddav:test");
        // Nothing changed: nothing pulled; changed there: pulled again
        assert_eq!(sync(&server, &store, &a).unwrap().pulled, 0);
        server.put("/book/sam.vcf", &SAM.replace("Sam Smith", "Samuel Smith"));
        assert_eq!(sync(&server, &store, &a).unwrap().pulled, 1);
        assert_eq!(load_rows(&store)[0].name, "Samuel Smith");
        // Deleted there: gone here
        server.files.borrow_mut().clear();
        assert_eq!(sync(&server, &store, &a).unwrap().removed, 1);
        assert!(load_rows(&store).is_empty());
        let _ = fs::remove_dir_all(&store);
    }

    #[test]
    #[allow(clippy::too_many_lines)] // one scenario, step after step
    fn the_people_of_the_user_are_kept_on_the_server_and_follow_their_changes() {
        let (store, a) = setup("push");
        let server = Fake::default();
        edit::create(
            &store,
            &edit::Details {
                name: "Ada Lovelace".into(),
                emails: vec!["ada@example.org".into()],
                birthday: "1815-12-10".into(),
                ..Default::default()
            },
        )
        .unwrap();
        let uid = edit::own_ids(&store).remove(0);
        edit::create(
            &store,
            &edit::Details {
                name: "Other".into(),
                ..Default::default()
            },
        )
        .unwrap();
        // What the user adds on top of a person of an application is theirs alone: it is not sent
        let app = Row {
            provider: "fili-mail".into(),
            id: "mail:bob@x.org".into(),
            source: "fili-mail".into(),
            name: "bob".into(),
            emails: vec!["bob@x.org".into()],
            ..Row::default()
        };
        let mut cards = book::load_from(&store);
        cards.extend(book::merge(
            vec![app],
            &std::collections::HashMap::default(),
            "FR",
            &crate::dupes::Decisions::default(),
        ));
        book::save(&store, &cards).unwrap();
        let bob = book::load_from(&store)
            .into_iter()
            .find(|c| c.name == "bob")
            .unwrap();
        edit::edit(
            &store,
            &bob.uid,
            &edit::Details {
                name: "Bob Martin".into(),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(sync(&server, &store, &a).unwrap().pushed, 2);
        let sent = server
            .files
            .borrow()
            .get(&format!("/book/{uid}.vcf"))
            .unwrap()
            .1
            .clone();
        assert!(
            sent.contains("VERSION:3.0")
                && sent.contains("FN:Ada Lovelace")
                && sent.contains("N:Lovelace;Ada;;;")
                && sent.contains("EMAIL;TYPE=INTERNET:ada@example.org")
                && sent.contains("BDAY:1815-12-10"),
            "{sent}"
        );
        // The pulled copy of what we sent is not a second Ada
        assert!(load_rows(&store).is_empty());
        assert_eq!(
            sync(&server, &store, &a).unwrap(),
            Stats::default(),
            "nothing changed, nothing sent"
        );
        // Changed here: sent again; deleted here: deleted there
        let card = book::load_from(&store)
            .into_iter()
            .find(|c| c.name == "Ada Lovelace")
            .unwrap();
        edit::edit(
            &store,
            &card.uid,
            &edit::Details {
                name: "Ada King".into(),
                emails: vec!["ada@example.org".into()],
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(sync(&server, &store, &a).unwrap().pushed, 1);
        assert!(
            server
                .files
                .borrow()
                .get(&format!("/book/{uid}.vcf"))
                .unwrap()
                .1
                .contains("FN:Ada King")
        );
        edit::delete(
            &store,
            &book::load_from(&store)
                .into_iter()
                .find(|c| c.name == "Ada King")
                .unwrap()
                .uid,
        )
        .unwrap();
        assert_eq!(sync(&server, &store, &a).unwrap().pushed, 1);
        assert!(
            !server
                .files
                .borrow()
                .contains_key(&format!("/book/{uid}.vcf"))
        );
        let _ = fs::remove_dir_all(&store);
    }

    #[test]
    fn the_server_wins_a_conflict_and_what_was_lost_is_kept_and_said() {
        let (store, a) = setup("conflict");
        let server = Fake::default();
        edit::create(
            &store,
            &edit::Details {
                name: "Ada".into(),
                emails: vec!["ada@example.org".into()],
                ..Default::default()
            },
        )
        .unwrap();
        let uid = edit::own_ids(&store).remove(0);
        sync(&server, &store, &a).unwrap();
        // Somebody changes the card on the server, and the user changes it here
        server.put(&format!("/book/{uid}.vcf"), &format!("BEGIN:VCARD\r\nVERSION:3.0\r\nUID:{uid}\r\nFN:Ada Server\r\nEMAIL:ada@example.org\r\nEND:VCARD\r\n"));
        let card = book::load_from(&store)
            .into_iter()
            .find(|c| c.name == "Ada")
            .unwrap();
        edit::edit(
            &store,
            &card.uid,
            &edit::Details {
                name: "Ada Local".into(),
                emails: vec!["ada@example.org".into()],
                ..Default::default()
            },
        )
        .unwrap();
        let stats = sync(&server, &store, &a).unwrap();
        assert_eq!(stats.conflicts, vec![uid.clone()]);
        assert_eq!(
            edit::load_own(&store)[0].name,
            "Ada Server",
            "the server wins"
        );
        assert!(
            fs::read_to_string(
                account_dir(&store, "test")
                    .join("conflicts")
                    .join(format!("{uid}.vcf"))
            )
            .unwrap()
            .contains("Ada Local")
        );
        let _ = fs::remove_dir_all(&store);
    }

    #[test]
    fn an_address_book_is_found_from_the_server_the_principal_or_the_book() {
        struct Disco;
        impl Transport for Disco {
            fn request(
                &self,
                _m: &str,
                url: &str,
                _h: &[(&str, &str)],
                _b: Option<&str>,
            ) -> Result<Resp, String> {
                let body = match path_of(url).as_str() {
                    "/" | "/.well-known/carddav" => {
                        "<d:multistatus xmlns:d=\"DAV:\"><d:response><d:href>/</d:href><d:propstat><d:prop><d:current-user-principal><d:href>/p/me/</d:href></d:current-user-principal></d:prop></d:propstat></d:response></d:multistatus>"
                    }
                    "/p/me/" => {
                        "<d:multistatus xmlns:d=\"DAV:\" xmlns:c=\"urn:ietf:params:xml:ns:carddav\"><d:response><d:href>/p/me/</d:href><d:propstat><d:prop><c:addressbook-home-set><d:href>/books/</d:href></c:addressbook-home-set></d:prop></d:propstat></d:response></d:multistatus>"
                    }
                    "/books/" => {
                        "<d:multistatus xmlns:d=\"DAV:\" xmlns:c=\"urn:ietf:params:xml:ns:carddav\"><d:response><d:href>/books/</d:href><d:propstat><d:prop><d:resourcetype><d:collection/></d:resourcetype></d:prop></d:propstat></d:response><d:response><d:href>/books/main/</d:href><d:propstat><d:prop><d:resourcetype><d:collection/><c:addressbook/></d:resourcetype><d:displayname>Contacts</d:displayname></d:prop></d:propstat></d:response></d:multistatus>"
                    }
                    _ => {
                        return Ok(Resp {
                            status: 404,
                            headers: String::new(),
                            body: String::new(),
                        });
                    }
                };
                Ok(Resp {
                    status: 207,
                    headers: String::new(),
                    body: body.into(),
                })
            }
        }
        let found = discover(&Disco, "https://dav.example").unwrap();
        assert_eq!(
            (found.len(), found[0].name.as_str(), found[0].url.as_str()),
            (1, "Contacts", "https://dav.example/books/main/")
        );
    }

    #[test]
    fn a_vcard3_has_the_names_a_server_wants() {
        let c = vcard::Card {
            uid: "u".into(),
            name: "Madonna".into(),
            ..Default::default()
        };
        assert!(to_vcard3(&c).contains("N:Madonna;;;;"));
        assert_eq!(
            slug_of("Contacts (dav.example.org)"),
            "contacts-dav-example-org"
        );
    }
}
