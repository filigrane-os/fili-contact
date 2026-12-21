// fili-contact: Rolodex, the address book of Filigrane. One card per person, gathered from the applications that know people
// (their providers, docs/api.md of Filigrane, "Contacts"), in a Qt Quick window with the anatomy of every fili-* window
// (header, sidebar, footer, menu in the fili-bar, `ctl`, Lia). `fili-contact list|show|lookup|suggest|refresh` answer on the
// command line without starting Qt; `fili-contact ctl` sends a command to an open window.
use fili_ui as _;

mod book;
// The cxx-qt bridge: its generated glue is unsafe by nature (cxx-qt-build accepts no attribute on the bridge itself, hence
// on the module); the hand-written code of the file has no unsafe block. The generated constructor returns a Box.
#[allow(unsafe_code, clippy::unnecessary_box_returns)]
mod bridge;
mod carddav;
mod cli;
mod ctl;
mod dupes;
mod edit;
mod i18n;
mod logs;
mod phone;
mod state;
mod theme;
mod vcard;
mod window;
mod xml;
// The FFI calls without a safe wrapper (libc, a Qt symbol): the only unsafe code outside the cxx-qt bridge
#[allow(unsafe_code)]
mod sys;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString, QUrl};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("-V" | "--version") => {
            println!("fili-contact {}", env!("CARGO_PKG_VERSION"));
            return;
        }
        Some("-h" | "--help") => {
            println!(
                "fili-contact {}: Rolodex, the address book of Filigrane\n\nUsage: fili-contact [--no-header] [--no-footer] [--show UID]   open the window\n{}",
                env!("CARGO_PKG_VERSION"),
                cli::USAGE.replacen("usage: ", "       ", 1)
            );
            return;
        }
        Some("ctl") => {
            match ctl::client(&args[2..]) {
                Ok(answer) => println!("{answer}"),
                Err(e) => {
                    eprintln!("fili-contact ctl: {e}");
                    std::process::exit(1);
                }
            }
            return;
        }
        Some(c) if cli::is_command(c) => std::process::exit(cli::run(&args[1..])),
        Some(c) if !c.starts_with("--") => {
            eprintln!("fili-contact: unknown command {c}\n{}", cli::USAGE);
            std::process::exit(2);
        }
        _ => {}
    }
    // One window: a second launch brings it to the front (on the person given with --show)
    if let Some(pid) = ctl::windows().first() {
        let uid = bridge::start_uid_of(&args[1..]);
        if !uid.is_empty() {
            let _ = ctl::client(&["--pid".into(), pid.to_string(), "show".into(), uid]);
        }
        if window::focus_pid(*pid) {
            return;
        }
    }
    // Development (`make run`): the QML is read from the source folders instead of the binary, so a change of a .qml file
    // needs no build. FILI_QML_DIR holds Main.qml; FILI_UI_QML the kit's folder, searched before the compiled-in Fili.UI.
    // Both are taken out of the environment: the applications started from here (Conversations, Facteur) read the same
    // names and would load this window's QML, ending up with no window at all.
    let (qml_dir, ui_dir) = (
        std::env::var("FILI_QML_DIR").ok(),
        std::env::var("FILI_UI_QML").ok(),
    );
    take_out_of_env(&["FILI_QML_DIR", "FILI_UI_QML"]);
    // The log of the window (Debug panel, View > Debug Logs): ~/.local/state/filigrane/logs/fili-contact.log, panics and QML
    // errors become incidents (fili-incident)
    logs::init(
        "fili-contact",
        "filigrane-os/fili-contact",
        env!("CARGO_PKG_VERSION"),
        theme::incidents_on(),
    );
    logs::capture_qt();
    let mut app = QGuiApplication::new();
    // Wayland app-id (niri rules, fili-contact.desktop)
    QGuiApplication::set_desktop_file_name(&QString::from("fili-contact"));
    let mut engine = QQmlApplicationEngine::new();
    if let Some(mut engine) = engine.as_mut() {
        if let Some(dir) = ui_dir {
            engine.as_mut().add_import_path(&QString::from(&dir));
        }
        match qml_dir {
            Some(dir) => engine.load(&QUrl::from(&format!("file://{dir}/Main.qml"))),
            None => engine.load(&QUrl::from("qrc:/qt/qml/Fili/Rolodex/qml/Main.qml")),
        }
    }
    if let Some(app) = app.as_mut() {
        std::process::exit(app.exec());
    }
}

/// Removes variables from the environment, so that the applications started from here do not see them.
#[allow(unsafe_code)]
fn take_out_of_env(keys: &[&str]) {
    for key in keys {
        // SAFETY: called from main before the log and Qt start, while the process has a single thread: nothing reads the
        // environment at the same time
        unsafe { std::env::remove_var(key) };
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::HashMap, fs};

    fn read(rel: &str) -> String {
        fs::read_to_string(format!("{}/{rel}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    fn qml_files() -> Vec<std::path::PathBuf> {
        fs::read_dir(format!("{}/qml", env!("CARGO_MANIFEST_DIR")))
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect()
    }

    // A misspelled token does not fail at run time: the item just stays transparent
    #[test]
    fn every_theme_token_used_in_qml_is_defined() {
        let defined: Vec<String> = fs::read_to_string(env!("FILI_UI_THEME_QML"))
            .unwrap()
            .lines()
            .filter_map(|l| l.trim().strip_prefix("readonly property "))
            .filter_map(|l| Some(l.split(':').next()?.split_whitespace().last()?.to_string()))
            .chain(["alpha".to_string()])
            .collect();
        for path in qml_files() {
            let text = fs::read_to_string(&path).unwrap();
            for (i, _) in text.match_indices("FiliTheme.") {
                let name: String = text[i + 10..]
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                assert!(
                    defined.contains(&name),
                    "{}: FiliTheme.{name} is not defined",
                    path.display()
                );
            }
        }
    }

    // Name used from QML -> exposed or not, for every `fn` declared in the extern blocks of the bridge
    fn exposed_in(source: &str) -> HashMap<String, bool> {
        let lines: Vec<&str> = source.lines().map(str::trim).collect();
        let mut exposed = HashMap::new();
        for (i, l) in lines.iter().enumerate() {
            let Some(rest) = l
                .strip_prefix("fn ")
                .or_else(|| l.strip_prefix("unsafe fn "))
                .filter(|_| l.ends_with(';'))
            else {
                continue;
            };
            let rust_name = rest.split('(').next().unwrap_or("");
            let mut attrs = Vec::new();
            let mut j = i;
            while j > 0 && lines[j - 1].starts_with("#[") {
                j -= 1;
                attrs.push(lines[j]);
            }
            let cxx = attrs.iter().find_map(|a| {
                a.strip_prefix("#[cxx_name = \"")
                    .and_then(|r| r.strip_suffix("\"]"))
            });
            let mut camel = String::new();
            let mut up = false;
            for c in rust_name.chars() {
                if c == '_' {
                    up = true;
                } else if up {
                    camel.extend(c.to_uppercase());
                    up = false;
                } else {
                    camel.push(c);
                }
            }
            let ok = attrs
                .iter()
                .any(|a| *a == "#[qinvokable]" || a.starts_with("#[qsignal"));
            exposed.insert(cxx.map(String::from).unwrap_or(camel), ok);
        }
        exposed
    }

    // A function the QML calls on Fili or the book but that is not exposed (#[qinvokable]) is a run-time TypeError that no
    // other test sees: the button just does nothing
    #[test]
    fn every_function_called_by_the_qml_is_exposed() {
        let exposed = exposed_in(&read("src/bridge.rs"));
        for obj in ["Fili.", "book."] {
            for path in qml_files() {
                let text = fs::read_to_string(&path).unwrap();
                for (i, _) in text.match_indices(obj) {
                    if i > 0
                        && text[..i]
                            .chars()
                            .last()
                            .is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.')
                    {
                        continue;
                    }
                    let name: String = text[i + obj.len()..]
                        .chars()
                        .take_while(|c| c.is_alphanumeric() || *c == '_')
                        .collect();
                    if text[i + obj.len() + name.len()..].starts_with('(') {
                        assert!(
                            exposed.get(&name) == Some(&true),
                            "{}: {obj}{name}() is called but not exposed to QML (missing #[qinvokable])",
                            path.display()
                        );
                    }
                }
            }
        }
    }

    // A QML file that build.rs does not list is "type not found" at run time
    #[test]
    fn every_qml_file_is_listed_in_build_rs() {
        let build = read("build.rs");
        for path in qml_files() {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            assert!(
                build.contains(&format!("\"qml/{name}\"")),
                "{name} is not listed in build.rs"
            );
        }
    }
}
