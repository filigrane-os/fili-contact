// Objects exposed to QML (module Fili.Rolodex): Fili, the environment of the window (live theme, translations, window
// management, the log, the context for the assistant), like Cinema's and Agenda's; Book, the address book (book.rs) as the
// window shows it: the list for the search and the source of the sidebar, the card of one person, the refresh.
#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[qproperty(bool, light, READ, NOTIFY = theme_changed)]
        #[qproperty(QString, accent, READ, NOTIFY = theme_changed)]
        // Counts the changes of the settings files (fili-contact.toml, theme.toml): bindings that read it follow a change made
        // while the window is open
        #[qproperty(i32, settings_rev, cxx_name = "settingsRev", READ, NOTIFY = theme_changed)]
        #[qproperty(bool, key_nav, cxx_name = "keyNav")]
        type Fili = super::FiliRust;

        #[qsignal]
        #[cxx_name = "themeChanged"]
        fn theme_changed(self: Pin<&mut Fili>);
        // Command of `fili-contact ctl` (the menu of the fili-bar, the assistant, a second launch): number to reply with,
        // verb, argument
        #[qsignal]
        fn command(self: Pin<&mut Fili>, id: i32, verb: &QString, arg: &QString);
        // Answer to a command (see Main.qml, onCommand)
        #[qinvokable]
        fn reply(self: &Fili, id: i32, answer: &QString);

        #[qinvokable]
        #[cxx_name = "themeJson"]
        fn theme_json(self: &Fili) -> QString;
        #[qinvokable]
        fn tr(self: &Fili, text: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "windowControl"]
        fn window_control(self: &Fili) -> bool;
        #[qinvokable]
        #[cxx_name = "windowState"]
        fn window_state(self: &Fili) -> QString;
        #[qinvokable]
        fn header(self: &Fili) -> bool;
        #[qinvokable]
        fn footer(self: &Fili) -> bool;
        #[qinvokable]
        fn attention(self: &Fili) -> bool;
        #[qinvokable]
        #[cxx_name = "windowButtons"]
        fn window_buttons(self: &Fili) -> bool;
        #[qinvokable]
        #[cxx_name = "setWindowButtons"]
        fn set_window_buttons(self: &Fili, on: bool);
        #[qinvokable]
        #[cxx_name = "windowAction"]
        fn window_action(self: &Fili, name: &QString) -> bool;
        // Small interface state kept between two launches, value as text, empty when absent
        #[qinvokable]
        #[cxx_name = "uiState"]
        fn ui_state(self: &Fili, key: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "setUiState"]
        fn set_ui_state(self: &Fili, key: &QString, value: &QString);
        // About card: rows [[label, value]] as JSON
        #[qinvokable]
        #[cxx_name = "aboutRows"]
        fn about_rows(self: &Fili) -> QString;
        #[qinvokable]
        #[cxx_name = "copyText"]
        fn copy_text(self: &Fili, text: &QString);
        // Debug panel (src/logs.rs): the log entries after number `since` as JSON {"seq": last number, "entries": [[level,
        // text], ...]}, the file of the log, a way to empty the panel, the file opened by its application, and "Ask Lia"
        #[qinvokable]
        fn logs(self: &Fili, since: i32) -> QString;
        #[qinvokable]
        #[cxx_name = "logFile"]
        fn log_file(self: &Fili) -> QString;
        #[qinvokable]
        #[cxx_name = "clearLogs"]
        fn clear_logs(self: &Fili);
        #[qinvokable]
        #[cxx_name = "openPath"]
        fn open_path(self: &Fili, path: &QString);
        // "Ask Lia" header button: `fili-ai here` shows the small field of Lia scoped to this application; the button shows
        // only where the assistant (`fili-ai-daemon`) is installed
        #[qinvokable]
        #[cxx_name = "askLia"]
        fn ask_lia(self: &Fili);
        #[qinvokable]
        #[cxx_name = "liaAvailable"]
        fn lia_available(self: &Fili) -> bool;
        #[qinvokable]
        #[cxx_name = "reportProblem"]
        fn report_problem(self: &Fili, text: &QString) -> QString;
        // The Share sheet of the kit (docs/host-contract.md): `fili_ui::share` runs `fili-share`
        #[qinvokable]
        #[cxx_name = "shareAvailable"]
        fn share_available(self: &Fili) -> bool;
        #[qinvokable]
        #[cxx_name = "shareProtocols"]
        fn share_protocols(self: Pin<&mut Fili>);
        #[qsignal]
        #[cxx_name = "shareProtocolsReady"]
        fn share_protocols_ready(self: Pin<&mut Fili>, json: &QString);
        #[qinvokable]
        #[cxx_name = "sharePeers"]
        fn share_peers(self: Pin<&mut Fili>, proto: &QString, tag: &QString);
        #[qsignal]
        #[cxx_name = "sharePeersReady"]
        fn share_peers_ready(self: Pin<&mut Fili>, proto: &QString, tag: &QString, json: &QString);
        #[qinvokable]
        #[cxx_name = "shareSend"]
        fn share_send(self: &Fili, proto: &QString, id: &QString, name: &QString, paths: &QString);
        // Opens the options file in the default editor (written with its comments the first time)
        #[qinvokable]
        #[cxx_name = "openSettings"]
        fn open_settings(self: &Fili);
        // The uid given on the command line (`fili-contact --show UID`), empty when none
        #[qinvokable]
        #[cxx_name = "startUid"]
        fn start_uid(self: &Fili) -> QString;
        // The context of the window for the assistant ($XDG_RUNTIME_DIR/fili/context/<pid>.json); "" removes it
        #[qinvokable]
        #[cxx_name = "publishContext"]
        fn publish_context(self: &Fili, json: &QString);
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        // The people of the current view: JSON [{uid, name, org, detail, emails, phones, sources, seen}]
        #[qproperty(QString, list, READ, NOTIFY = changed)]
        // Every person of the book, before the search and the source
        #[qproperty(i32, total, READ, NOTIFY = changed)]
        // The sources of the sidebar: JSON [{id, label, count}]
        #[qproperty(QString, sources, READ, NOTIFY = changed)]
        // The people who may be one person: JSON [{id, uids, score, reason, people: [{uid, name, emails, phones, rows}]}]
        #[qproperty(QString, suggestions, READ, NOTIFY = changed)]
        // Whether the last merge, split or refusal can be taken back
        #[qproperty(bool, can_undo, cxx_name = "canUndo", READ, NOTIFY = changed)]
        #[qproperty(bool, busy, READ, NOTIFY = changed)]
        // A notice or an error for the footer, empty when none
        #[qproperty(QString, message, READ, NOTIFY = changed)]
        #[qproperty(bool, failed, READ, NOTIFY = changed)]
        type Book = super::BookRust;

        #[qsignal]
        fn changed(self: Pin<&mut Book>);
        // The store as it is now (fast: reads the files)
        #[qinvokable]
        fn load(self: Pin<&mut Book>);
        // Runs the providers in the background, then loads
        #[qinvokable]
        fn refresh(self: Pin<&mut Book>);
        // The view: a search (words in any order) and a source ("" every one, "recent" the people seen in the last 30 days)
        #[qinvokable]
        #[cxx_name = "setView"]
        fn set_view(self: Pin<&mut Book>, query: &QString, source: &QString);
        // One person with where each value came from: JSON, or "null"
        #[qinvokable]
        fn card(self: &Book, uid: &QString) -> QString;
        // Shows this person in the application of one of its rows (its `open` command)
        #[qinvokable]
        #[cxx_name = "openRow"]
        fn open_row(self: &Book, uid: &QString, index: i32) -> bool;
        // These people are one person (JSON list of uids), remembered across refreshes; false when it changed nothing
        #[qinvokable]
        #[cxx_name = "mergeCards"]
        fn merge_cards(self: Pin<&mut Book>, uids: &QString) -> bool;
        // These people are different people (JSON list of uids): not suggested again
        #[qinvokable]
        #[cxx_name = "notSame"]
        fn not_same(self: Pin<&mut Book>, uids: &QString) -> bool;
        // Rows of a person (JSON list of numbers) that are not that person
        #[qinvokable]
        #[cxx_name = "splitRows"]
        fn split_rows(self: Pin<&mut Book>, uid: &QString, rows: &QString) -> bool;
        // Takes back the last merge, split or refusal
        #[qinvokable]
        #[cxx_name = "undoMerge"]
        fn undo_merge(self: Pin<&mut Book>) -> bool;
        // Creates (uid empty) or changes a person from the editor's fields (JSON: name, org, address, birthday, note, emails,
        // phones); "" when done, else what is wrong, in the language of the user
        #[qinvokable]
        #[cxx_name = "savePerson"]
        fn save_person(self: Pin<&mut Book>, uid: &QString, fields: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "deletePerson"]
        fn delete_person(self: Pin<&mut Book>, uid: &QString) -> bool;
        // The people of a vCard file (a path or a file:// URL) as your own: how many, or -1
        #[qinvokable]
        #[cxx_name = "importFile"]
        fn import_file(self: Pin<&mut Book>, path: &QString) -> i32;
        // The cards as a .vcf file for the Share sheet: its path, empty on failure
        #[qinvokable]
        #[cxx_name = "shareFile"]
        fn share_file(self: Pin<&mut Book>, uids: &QString) -> QString;
        // These people (JSON list of uids, all when empty) as a vCard file
        #[qinvokable]
        #[cxx_name = "exportCards"]
        fn export_cards(self: Pin<&mut Book>, uids: &QString, path: &QString) -> bool;
        // Agenda follows the birthdays of the book (a read-only calendar); false when it could not
        #[qinvokable]
        #[cxx_name = "subscribeBirthdays"]
        fn subscribe_birthdays(self: Pin<&mut Book>) -> bool;
        // Connects a CardDAV account (JSON: address of the server or of an address book, user, password that goes to the keyring,
        // push: whether the people made here are kept on the server too), then reads everything again; the result is said in
        // the footer
        #[qinvokable]
        #[cxx_name = "addAccount"]
        fn add_account(self: Pin<&mut Book>, spec: &QString);
        // These people deleted in one step (JSON list of uids)
        #[qinvokable]
        #[cxx_name = "deletePeople"]
        fn delete_people(self: Pin<&mut Book>, uids: &QString) -> bool;
        // One new message to all these addresses (JSON list)
        #[qinvokable]
        #[cxx_name = "writeMany"]
        fn write_many(self: &Book, addresses: &QString);
        // A new message to this address (the mail application of the desktop: Facteur)
        #[qinvokable]
        fn write(self: &Book, address: &QString);
        #[qinvokable]
        #[cxx_name = "clearMessage"]
        fn clear_message(self: Pin<&mut Book>);
    }

    impl cxx_qt::Threading for Fili {}
    impl cxx_qt::Initialize for Fili {}
    impl cxx_qt::Threading for Book {}
    impl cxx_qt::Initialize for Book {}
}

use std::{path::PathBuf, pin::Pin, process::Stdio};

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;

use crate::{book, dupes, edit, i18n, state, theme, vcard::Card, window};

const ABOUT: &str = "Rolodex (fili-contact) is the address book of Filigrane: one card per person, gathered from the applications (Facteur, Conversations…). `card` is the person shown, `query` the search, `source` the list of the sidebar";

fn read_light() -> bool {
    std::fs::read_to_string(state::filigrane_dir().join("theme"))
        .map(|t| t.trim() == "light")
        .unwrap_or(false)
}

fn read_accent() -> String {
    std::fs::read_to_string(state::filigrane_dir().join("accent"))
        .map(|t| t.trim().to_string())
        .unwrap_or_else(|_| "default".into())
}

pub fn args() -> Vec<String> {
    std::env::args().skip(1).collect()
}

fn quiet(c: &mut std::process::Command) -> &mut std::process::Command {
    c.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
}

fn program_exists(name: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(name).is_file()))
}

/// Waits for changes in a directory (inotify, blocked on read: nothing wakes up while nothing changes) and calls `then`
/// until it returns false.
fn watch_dir(dir: PathBuf, then: impl Fn() -> bool + Send + 'static) {
    std::thread::spawn(move || {
        let _ = std::fs::create_dir_all(&dir);
        let Ok(c) = std::ffi::CString::new(dir.as_os_str().as_encoded_bytes()) else {
            return;
        };
        let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC) };
        if fd < 0
            || unsafe {
                libc::inotify_add_watch(
                    fd,
                    c.as_ptr(),
                    libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO | libc::IN_CREATE,
                )
            } < 0
        {
            return;
        }
        let mut buf = [0u8; 4096];
        loop {
            if unsafe { libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) } <= 0 || !then() {
                return;
            }
        }
    });
}

/// `--show UID` of the command line
pub fn start_uid_of(args: &[String]) -> String {
    args.iter()
        .position(|a| a == "--show")
        .and_then(|i| args.get(i + 1))
        .cloned()
        .unwrap_or_default()
}

const SETTINGS_TEMPLATE: &str = "# Rolodex (fili-contact): settings. The theme keys of theme.toml ([theme], [theme.dark], [theme.light]) can be set here
# too, for Rolodex only.

[debug]
# A crash or a QML error becomes an incident (a notification, then Lia): \"off\" stops it
# incidents = \"on\"
";

#[derive(Default)]
pub struct FiliRust {
    light: bool,
    accent: QString,
    settings_rev: i32,
    key_nav: bool,
}

impl cxx_qt::Initialize for qobject::Fili {
    fn initialize(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().light = read_light();
        self.as_mut().rust_mut().accent = QString::from(&read_accent());
        // The settings directory (fili-contact.toml, theme.toml written by `fili-theme font|header` or by hand)
        let qt = self.qt_thread();
        if let Some(dir) = theme::path().parent() {
            watch_dir(dir.to_path_buf(), move || {
                qt.queue(|mut f| {
                    let rev = f.settings_rev.wrapping_add(1);
                    f.as_mut().rust_mut().settings_rev = rev;
                    f.as_mut().theme_changed();
                })
                .is_ok()
            });
        }
        // The state directory of Filigrane (light or dark, accent)
        let qt = self.qt_thread();
        watch_dir(state::filigrane_dir(), move || {
            let (light, accent) = (read_light(), read_accent());
            qt.queue(move |mut f| {
                if f.light != light || f.accent.to_string() != accent {
                    f.as_mut().rust_mut().light = light;
                    f.as_mut().rust_mut().accent = QString::from(&accent);
                    f.as_mut().theme_changed();
                }
            })
            .is_ok()
        });
        // Commands from `fili-contact ctl`
        let qt = self.qt_thread();
        crate::ctl::serve(move |id, verb, arg| {
            let _ = qt.queue(move |mut f| {
                f.as_mut()
                    .command(id, &QString::from(&verb), &QString::from(&arg))
            });
        });
    }
}

impl qobject::Fili {
    pub fn reply(&self, id: i32, answer: &QString) {
        crate::ctl::reply(id, &answer.to_string());
    }

    pub fn theme_json(&self) -> QString {
        QString::from(&theme::theme_json())
    }

    pub fn tr(&self, text: &QString) -> QString {
        QString::from(i18n::tr(&text.to_string()))
    }

    pub fn window_control(&self) -> bool {
        window::available()
    }

    pub fn window_state(&self) -> QString {
        QString::from(&window::state())
    }

    pub fn header(&self) -> bool {
        theme::window_part("header", &args())
    }

    pub fn attention(&self) -> bool {
        theme::window_part("attention", &args())
    }

    pub fn footer(&self) -> bool {
        theme::window_part("footer", &args())
    }

    pub fn window_buttons(&self) -> bool {
        state::ui("window_buttons") != "0"
    }

    pub fn set_window_buttons(&self, on: bool) {
        state::set_ui("window_buttons", if on { "1" } else { "0" });
    }

    pub fn window_action(&self, name: &QString) -> bool {
        window::run(&name.to_string())
    }

    pub fn ui_state(&self, key: &QString) -> QString {
        QString::from(&state::ui(&key.to_string()))
    }

    pub fn set_ui_state(&self, key: &QString, value: &QString) {
        state::set_ui(&key.to_string(), &value.to_string());
    }

    pub fn about_rows(&self) -> QString {
        let version = option_env!("FILI_CONTACT_GIT")
            .map(str::to_string)
            .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string());
        let rows = [
            (i18n::tr("Also known as"), "fili-contact".to_string()),
            (i18n::tr("Part of"), "Filigrane".to_string()),
            (i18n::tr("Version"), version),
            (
                i18n::tr("Cards"),
                book::store_dir()
                    .display()
                    .to_string()
                    .replace(&std::env::var("HOME").unwrap_or_default(), "~"),
            ),
            (
                i18n::tr("Settings"),
                "~/.config/filigrane/fili-contact.toml".to_string(),
            ),
            (i18n::tr("License"), "GPL-3.0-or-later".to_string()),
        ];
        QString::from(
            &serde_json::to_string(
                &rows
                    .iter()
                    .map(|(k, v)| [k.to_string(), v.clone()])
                    .collect::<Vec<_>>(),
            )
            .unwrap(),
        )
    }

    pub fn logs(&self, since: i32) -> QString {
        let (seq, entries) = crate::logs::since(since.max(0) as u64);
        QString::from(&serde_json::json!({ "seq": seq, "entries": entries }).to_string())
    }

    pub fn log_file(&self) -> QString {
        QString::from(&crate::logs::path().display().to_string())
    }

    pub fn clear_logs(&self) {
        crate::logs::clear();
    }

    pub fn open_path(&self, path: &QString) {
        let _ = quiet(std::process::Command::new("xdg-open").arg(path.to_string())).spawn();
    }

    pub fn ask_lia(&self) {
        if let Ok(mut child) = quiet(std::process::Command::new("fili-ai").arg("here")).spawn() {
            std::thread::spawn(move || child.wait());
        }
    }

    pub fn lia_available(&self) -> bool {
        program_exists("fili-ai-daemon")
    }

    pub fn report_problem(&self, text: &QString) -> QString {
        let said = text.to_string();
        let message = if said.trim().is_empty() {
            "Problem reported from the Debug panel".to_string()
        } else {
            said
        };
        QString::from(&crate::logs::incident("manual", &message, true).unwrap_or_default())
    }

    pub fn share_available(&self) -> bool {
        fili_ui::share::available()
    }

    pub fn share_protocols(self: Pin<&mut Self>) {
        let qt = self.qt_thread();
        std::thread::spawn(move || {
            let json = fili_ui::share::protocols();
            let _ = qt.queue(move |mut f| f.as_mut().share_protocols_ready(&QString::from(&json)));
        });
    }

    pub fn share_peers(self: Pin<&mut Self>, proto: &QString, tag: &QString) {
        let (proto, tag) = (proto.to_string(), tag.to_string());
        let qt = self.qt_thread();
        std::thread::spawn(move || {
            let json = fili_ui::share::peers(&proto);
            let _ = qt.queue(move |mut f| {
                f.as_mut().share_peers_ready(
                    &QString::from(&proto),
                    &QString::from(&tag),
                    &QString::from(&json),
                )
            });
        });
    }

    pub fn share_send(&self, proto: &QString, id: &QString, name: &QString, paths: &QString) {
        fili_ui::share::send(
            &proto.to_string(),
            &id.to_string(),
            &name.to_string(),
            &paths.to_string(),
        );
    }

    pub fn open_settings(&self) {
        let path = theme::path();
        if !path.exists() {
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(&path, SETTINGS_TEMPLATE);
        }
        let _ = quiet(std::process::Command::new("xdg-open").arg(path)).spawn();
    }

    pub fn copy_text(&self, text: &QString) {
        use std::io::Write;
        if let Ok(mut c) = std::process::Command::new("wl-copy")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            && let Some(mut stdin) = c.stdin.take()
        {
            let _ = stdin.write_all(text.to_string().as_bytes());
            drop(stdin);
            std::thread::spawn(move || c.wait());
        }
    }

    pub fn start_uid(&self) -> QString {
        QString::from(&start_uid_of(&args()))
    }

    pub fn publish_context(&self, json: &QString) {
        let Some(dir) =
            std::env::var_os("XDG_RUNTIME_DIR").map(|d| PathBuf::from(d).join("fili/context"))
        else {
            return;
        };
        let file = dir.join(format!("{}.json", std::process::id()));
        let own = json.to_string();
        if own.trim().is_empty() {
            let _ = std::fs::remove_file(file);
            return;
        }
        let _ = std::fs::create_dir_all(&dir);
        let mut v: serde_json::Value =
            serde_json::from_str(&own).unwrap_or_else(|_| serde_json::json!({}));
        let Some(o) = v.as_object_mut() else { return };
        o.insert("app".into(), "Rolodex".into());
        o.insert("pid".into(), std::process::id().into());
        o.insert("about".into(), ABOUT.into());
        let tmp = file.with_extension("json.tmp");
        if std::fs::write(&tmp, v.to_string() + "\n").is_ok() {
            let _ = std::fs::rename(tmp, file);
        }
    }
}

// ---- Book ---------------------------------------------------------------------------------------------------------

/// People seen within this many days are in "Recent"
const RECENT_DAYS: i64 = 30;

#[derive(Default)]
pub struct BookRust {
    list: QString,
    total: i32,
    sources: QString,
    suggestions: QString,
    can_undo: bool,
    busy: bool,
    message: QString,
    failed: bool,
    cards: Vec<Card>,
    providers: Vec<book::Provider>,
    query: String,
    source: String,
}

impl cxx_qt::Initialize for qobject::Book {
    fn initialize(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().list = QString::from("[]");
        self.as_mut().rust_mut().sources = QString::from("[]");
        self.as_mut().rust_mut().suggestions = QString::from("[]");
    }
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// The people of a view, as JSON
pub fn view_json(
    cards: &[Card],
    providers: &[book::Provider],
    query: &str,
    source: &str,
    now: i64,
) -> String {
    let mut shown: Vec<&Card> = cards
        .iter()
        .filter(|c| match source {
            "" => true,
            "recent" => c.seen() > 0 && c.seen() >= now - RECENT_DAYS * 86400,
            s => c.rows.iter().any(|r| r.source == s),
        })
        .filter(|c| book::matches(c, query))
        .collect();
    if source == "recent" {
        shown.sort_by_key(|c| std::cmp::Reverse(c.seen()));
    }
    serde_json::Value::Array(shown.iter().map(|c| book::summary(c, providers)).collect())
        .to_string()
}

impl qobject::Book {
    fn set_cards(mut self: Pin<&mut Self>, cards: Vec<Card>) {
        let providers = book::providers();
        let mut sources = book::sources(&cards, &providers);
        let recent = cards
            .iter()
            .filter(|c| c.seen() > 0 && c.seen() >= now() - RECENT_DAYS * 86400)
            .count();
        sources.insert(
            0,
            serde_json::json!({"id": "recent", "label": i18n::tr("Recent"), "count": recent}),
        );
        let mut r = self.as_mut().rust_mut();
        r.total = cards.len() as i32;
        r.sources = QString::from(&serde_json::Value::Array(sources).to_string());
        let dir = book::store_dir();
        let list = dupes::suggestions(&cards, &dupes::Decisions::load(&dir));
        r.suggestions = QString::from(&dupes::suggestions_json(&cards, &list).to_string());
        r.can_undo = dupes::can_undo(&dir);
        r.cards = cards;
        r.providers = providers;
        self.as_mut().show();
    }

    fn show(mut self: Pin<&mut Self>) {
        let json = view_json(
            &self.cards,
            &self.providers,
            &self.query,
            &self.source,
            now(),
        );
        self.as_mut().rust_mut().list = QString::from(&json);
        self.as_mut().changed();
    }

    pub fn load(self: Pin<&mut Self>) {
        self.set_cards(book::load());
    }

    pub fn refresh(mut self: Pin<&mut Self>) {
        if self.busy {
            return;
        }
        self.as_mut().rust_mut().busy = true;
        self.as_mut().rust_mut().message = QString::from(i18n::tr("Reading the applications…"));
        self.as_mut().rust_mut().failed = false;
        self.as_mut().changed();
        let qt = self.qt_thread();
        std::thread::spawn(move || {
            let done = book::refresh();
            let _ = qt.queue(move |mut b| {
                b.as_mut().rust_mut().busy = false;
                match done {
                    Ok((cards, report)) => {
                        let errors: Vec<String> = report
                            .providers
                            .iter()
                            .filter_map(|(n, r)| r.as_ref().err().map(|e| format!("{n}: {e}")))
                            .collect();
                        for e in &errors {
                            log::warn!("{e}");
                        }
                        let text = if report.conflicts > 0 {
                            i18n::trf("%1 people changed on a server and here: the server's version was kept (your version is in the account's conflicts folder)", &[&report.conflicts])
                        } else if errors.is_empty() && report.providers.len() == 1 {
                            i18n::trf(
                                "%1 people from %2",
                                &[&report.cards, &report.providers[0].0],
                            )
                        } else if errors.is_empty() {
                            i18n::trf(
                                "%1 people from %2 applications",
                                &[&report.cards, &report.providers.len()],
                            )
                        } else {
                            i18n::trf(
                                "%1 could not be read: its people from last time are kept",
                                &[&errors.join(", ")],
                            )
                        };
                        b.as_mut().rust_mut().failed = !errors.is_empty() || report.conflicts > 0;
                        b.as_mut().rust_mut().message = QString::from(&text);
                        b.as_mut().set_cards(cards);
                        b.as_mut().fetch_pictures();
                    }
                    Err(e) => {
                        log::error!("refresh: {e}");
                        b.as_mut().rust_mut().failed = true;
                        b.as_mut().rust_mut().message = QString::from(&e);
                        b.as_mut().changed();
                    }
                }
            });
        });
    }

    /// The pictures the applications can fetch, in the background; the cards are read again when some came
    fn fetch_pictures(self: Pin<&mut Self>) {
        let qt = self.qt_thread();
        std::thread::spawn(move || match book::fetch_pictures() {
            Ok(n) if n > 0 => {
                let _ = qt.queue(|b| b.load());
            }
            Ok(_) => {}
            Err(e) => log::warn!("pictures: {e}"),
        });
    }

    pub fn set_view(mut self: Pin<&mut Self>, query: &QString, source: &QString) {
        self.as_mut().rust_mut().query = query.to_string();
        self.as_mut().rust_mut().source = source.to_string();
        self.show();
    }

    /// The result of a change of decisions: the cards, and a line for the footer
    fn decided(mut self: Pin<&mut Self>, done: Result<Vec<Card>, String>, said: &str) -> bool {
        match done {
            Ok(cards) => {
                self.as_mut().rust_mut().failed = false;
                self.as_mut().rust_mut().message = QString::from(said);
                self.as_mut().set_cards(cards);
                true
            }
            Err(e) => {
                log::warn!("decision: {e}");
                false
            }
        }
    }

    fn uids_of(json: &QString) -> Vec<String> {
        serde_json::from_str::<Vec<String>>(&json.to_string()).unwrap_or_default()
    }

    pub fn save_person(self: Pin<&mut Self>, uid: &QString, fields: &QString) -> QString {
        let d = edit::Details::from_json(
            &serde_json::from_str(&fields.to_string()).unwrap_or_default(),
        );
        if let Some(p) = d.problem() {
            return QString::from(match p {
                "A person needs a name, an address or a number" => {
                    i18n::tr("A person needs a name, an address or a number")
                }
                "An e-mail address needs an @ and no space" => {
                    i18n::tr("An e-mail address needs an @ and no space")
                }
                _ => i18n::tr("A birthday is written 1990-01-31, or --01-31 without the year"),
            });
        }
        let dir = book::store_dir();
        let uid = uid.to_string();
        let done = if uid.is_empty() {
            edit::create(&dir, &d)
        } else {
            edit::edit(&dir, &uid, &d)
        };
        if let Err(e) = &done {
            return QString::from(match e.as_str() {
                "The picture is larger than 8 MB" => i18n::tr("The picture is larger than 8 MB"),
                "This file is not a picture (PNG, JPEG, WebP, GIF or BMP)" => {
                    i18n::tr("This file is not a picture (PNG, JPEG, WebP, GIF or BMP)")
                }
                _ => i18n::tr("Could not save"),
            });
        }
        self.decided(done, i18n::tr("Saved: Ctrl+Z takes it back"));
        QString::default()
    }

    pub fn subscribe_birthdays(mut self: Pin<&mut Self>) -> bool {
        let done = book::subscribe_birthdays();
        let (said, ok) = match &done {
            Ok(true) => (i18n::tr("Agenda now shows the birthdays").to_string(), true),
            Ok(false) => (
                i18n::tr("Agenda already shows the birthdays").to_string(),
                true,
            ),
            Err(e) => {
                log::warn!("birthdays: {e}");
                (
                    i18n::tr("Agenda could not follow the birthdays").to_string(),
                    false,
                )
            }
        };
        self.as_mut().rust_mut().failed = !ok;
        self.as_mut().rust_mut().message = QString::from(&said);
        self.as_mut().changed();
        ok
    }

    pub fn add_account(mut self: Pin<&mut Self>, spec: &QString) {
        if self.busy {
            return;
        }
        let v: serde_json::Value = serde_json::from_str(&spec.to_string()).unwrap_or_default();
        let text = |k: &str| v[k].as_str().unwrap_or("").trim().to_string();
        let (address, user, push) = (
            text("address"),
            text("user"),
            v["push"].as_bool().unwrap_or(false),
        );
        let password = v["password"].as_str().unwrap_or("").to_string();
        self.as_mut().rust_mut().busy = true;
        self.as_mut().rust_mut().failed = false;
        self.as_mut().rust_mut().message = QString::from(i18n::tr("Connecting the account…"));
        self.as_mut().changed();
        let qt = self.qt_thread();
        std::thread::spawn(move || {
            let done = crate::carddav::connect(
                &crate::carddav::Curl::new(&user, &password),
                &book::store_dir(),
                &address,
                &user,
                &password,
                push,
                true,
            );
            let _ = qt.queue(move |mut b| {
                b.as_mut().rust_mut().busy = false;
                match done {
                    Ok(names) => {
                        b.as_mut().rust_mut().message =
                            QString::from(&i18n::trf("Connected: %1", &[&names.join(", ")]));
                        // Its people are read now
                        b.as_mut().refresh();
                    }
                    Err(e) => {
                        log::warn!("account: {e}");
                        b.as_mut().rust_mut().failed = true;
                        b.as_mut().rust_mut().message = QString::from(&e);
                        b.as_mut().changed();
                    }
                }
            });
        });
    }

    pub fn delete_people(self: Pin<&mut Self>, uids: &QString) -> bool {
        let done = edit::delete_many(&book::store_dir(), &Self::uids_of(uids));
        self.decided(done, i18n::tr("Deleted: Ctrl+Z takes it back"))
    }

    pub fn write_many(&self, addresses: &QString) {
        let list: Vec<String> = Self::uids_of(addresses)
            .into_iter()
            .filter(|a| {
                a.contains('@')
                    && !a
                        .chars()
                        .any(|c| c.is_whitespace() || c.is_control() || c == ',')
            })
            .collect();
        if !list.is_empty() {
            let _ = quiet(
                std::process::Command::new("xdg-open").arg(format!("mailto:{}", list.join(","))),
            )
            .spawn();
        }
    }

    pub fn delete_person(self: Pin<&mut Self>, uid: &QString) -> bool {
        let done = edit::delete(&book::store_dir(), &uid.to_string());
        self.decided(done, i18n::tr("Deleted: Ctrl+Z takes it back"))
    }

    pub fn import_file(mut self: Pin<&mut Self>, path: &QString) -> i32 {
        let p = path.to_string();
        let p = p.strip_prefix("file://").unwrap_or(&p).to_string();
        let done = std::fs::read_to_string(&p)
            .map_err(|e| format!("{p}: {e}"))
            .and_then(|t| edit::import(&book::store_dir(), &t));
        match done {
            Ok((n, cards)) => {
                let said = i18n::trf("%1 people imported: Ctrl+Z takes it back", &[&n]);
                self.as_mut().decided(Ok(cards), &said);
                n as i32
            }
            Err(e) => {
                log::warn!("import: {e}");
                self.as_mut().rust_mut().failed = true;
                self.as_mut().rust_mut().message =
                    QString::from(i18n::tr("Nothing to import in this file"));
                self.as_mut().changed();
                -1
            }
        }
    }

    pub fn share_file(self: Pin<&mut Self>, uids: &QString) -> QString {
        let want = Self::uids_of(uids);
        let chosen: Vec<Card> = self
            .cards
            .iter()
            .filter(|c| want.contains(&c.uid))
            .cloned()
            .collect();
        let title = match chosen.as_slice() {
            [one] => one.name.clone(),
            _ => i18n::tr("Contacts").to_string(),
        };
        let made = if chosen.is_empty() {
            None
        } else {
            fili_ui::share::draft("fili-contact", &title, "vcf", &edit::export(&chosen)).ok()
        };
        if let Some(file) = made {
            return QString::from(&file.to_string_lossy().into_owned());
        }
        let mut me = self;
        me.as_mut().rust_mut().failed = true;
        me.as_mut().rust_mut().message =
            QString::from(&i18n::tr("Could not write the file").to_string());
        me.as_mut().changed();
        QString::default()
    }

    pub fn export_cards(self: Pin<&mut Self>, uids: &QString, path: &QString) -> bool {
        let want = Self::uids_of(uids);
        let chosen: Vec<Card> = self
            .cards
            .iter()
            .filter(|c| want.is_empty() || want.contains(&c.uid))
            .cloned()
            .collect();
        let p = path.to_string();
        let p = p.strip_prefix("file://").unwrap_or(&p).to_string();
        let ok = std::fs::write(&p, edit::export(&chosen)).is_ok();
        let mut me = self;
        me.as_mut().rust_mut().failed = !ok;
        me.as_mut().rust_mut().message = QString::from(&if ok {
            i18n::trf("%1 people exported", &[&chosen.len()])
        } else {
            i18n::tr("Could not write the file").to_string()
        });
        me.as_mut().changed();
        ok
    }

    pub fn merge_cards(self: Pin<&mut Self>, uids: &QString) -> bool {
        let done = dupes::merge_cards(&book::store_dir(), &Self::uids_of(uids));
        self.decided(done, i18n::tr("Merged: Ctrl+Z takes it back"))
    }

    pub fn not_same(self: Pin<&mut Self>, uids: &QString) -> bool {
        let done = dupes::not_same(&book::store_dir(), &Self::uids_of(uids));
        self.decided(
            done,
            i18n::tr("Noted: not suggested again. Ctrl+Z takes it back"),
        )
    }

    pub fn split_rows(self: Pin<&mut Self>, uid: &QString, rows: &QString) -> bool {
        let rows: Vec<usize> = serde_json::from_str(&rows.to_string()).unwrap_or_default();
        let done = dupes::split_rows(&book::store_dir(), &uid.to_string(), &rows);
        self.decided(done, i18n::tr("Separated: Ctrl+Z takes it back"))
    }

    pub fn undo_merge(self: Pin<&mut Self>) -> bool {
        let done = dupes::undo(&book::store_dir());
        self.decided(done, i18n::tr("Taken back"))
    }

    pub fn card(&self, uid: &QString) -> QString {
        let uid = uid.to_string();
        let v = self
            .cards
            .iter()
            .find(|c| c.uid == uid)
            .map(|c| book::detail(c, &self.providers));
        QString::from(&v.map(|v| v.to_string()).unwrap_or_else(|| "null".into()))
    }

    pub fn open_row(&self, uid: &QString, index: i32) -> bool {
        let uid = uid.to_string();
        self.cards
            .iter()
            .find(|c| c.uid == uid)
            .is_some_and(|c| book::open_row(c, index.max(0) as usize))
    }

    pub fn write(&self, address: &QString) {
        let a = address.to_string();
        if !a.contains('@') || a.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return;
        }
        let _ = quiet(std::process::Command::new("xdg-open").arg(format!("mailto:{a}"))).spawn();
    }

    pub fn clear_message(mut self: Pin<&mut Self>) {
        if !self.busy {
            self.as_mut().rust_mut().message = QString::default();
            self.as_mut().rust_mut().failed = false;
            self.as_mut().changed();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vcard::Row;

    #[test]
    fn the_show_option() {
        assert_eq!(
            start_uid_of(&["--no-header".into(), "--show".into(), "abc".into()]),
            "abc"
        );
        assert_eq!(start_uid_of(&["--show".into()]), "");
    }

    #[test]
    fn views_by_source_and_recent() {
        let card = |uid: &str, source: &str, seen: i64| Card {
            uid: uid.into(),
            name: uid.into(),
            rows: vec![Row {
                provider: source.into(),
                id: uid.into(),
                source: source.into(),
                name: uid.into(),
                seen,
                ..Row::default()
            }],
            ..Card::default()
        };
        let cards = vec![
            card("a", "whatsapp", 1000),
            card("b", "fili-mail", 0),
            card("c", "whatsapp", 2000),
        ];
        let uids = |json: String| -> Vec<String> {
            serde_json::from_str::<serde_json::Value>(&json)
                .unwrap()
                .as_array()
                .unwrap()
                .iter()
                .map(|c| c["uid"].as_str().unwrap().to_string())
                .collect()
        };
        assert_eq!(
            uids(view_json(&cards, &[], "", "", 3000)),
            vec!["a", "b", "c"]
        );
        assert_eq!(
            uids(view_json(&cards, &[], "", "whatsapp", 3000)),
            vec!["a", "c"]
        );
        assert_eq!(
            uids(view_json(&cards, &[], "", "recent", 3000)),
            vec!["c", "a"],
            "the most recent first"
        );
        assert_eq!(uids(view_json(&cards, &[], "b", "", 3000)), vec!["b"]);
    }
}
