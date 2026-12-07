// State of use of Rolodex, in its own folder ~/.local/state/filigrane/fili-contact/: `ui` (small choices of the interface, `key=value`
// lines: window buttons, height of the Debug panel, the source shown in the sidebar).
use std::path::PathBuf;

pub fn dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    PathBuf::from(
        std::env::var("XDG_STATE_HOME").unwrap_or_else(|_| format!("{home}/.local/state")),
    )
    .join("filigrane/fili-contact")
}

/// The state folder of Filigrane itself (light or dark, accent): written by fili-theme
pub fn filigrane_dir() -> PathBuf {
    dir().parent().map(PathBuf::from).unwrap_or_default()
}

fn write(name: &str, text: &str) {
    let _ = std::fs::create_dir_all(dir());
    let path = dir().join(name);
    let tmp = path.with_extension("tmp");
    if std::fs::write(&tmp, text).is_ok() {
        let _ = std::fs::rename(tmp, path);
    }
}

// ---- ui: `key=value` lines ----------------------------------------------------------------------------------------

pub fn ui_get(text: &str, key: &str) -> String {
    text.lines()
        .find_map(|l| {
            l.split_once('=')
                .filter(|(k, _)| *k == key)
                .map(|(_, v)| v.trim().to_string())
        })
        .unwrap_or_default()
}

/// The same text with the key set (or removed when the value is empty)
pub fn ui_set(text: &str, key: &str, value: &str) -> String {
    let clean = |s: &str| s.replace(['\n', '\r'], " ");
    let (key, value) = (clean(key).replace('=', "-"), clean(value));
    let mut lines: Vec<String> = text
        .lines()
        .filter(|l| l.split_once('=').is_none_or(|(k, _)| k != key))
        .map(String::from)
        .collect();
    if !value.trim().is_empty() {
        lines.push(format!("{key}={}", value.trim()));
    }
    lines.sort();
    if lines.is_empty() {
        String::new()
    } else {
        lines.join("\n") + "\n"
    }
}

pub fn ui(key: &str) -> String {
    ui_get(
        &std::fs::read_to_string(dir().join("ui")).unwrap_or_default(),
        key,
    )
}

pub fn set_ui(key: &str, value: &str) {
    let text = ui_set(
        &std::fs::read_to_string(dir().join("ui")).unwrap_or_default(),
        key,
        value,
    );
    write("ui", &text);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_lines() {
        let t = ui_set("", "volume", "80");
        let t = ui_set(&t, "mute", "1");
        assert_eq!(ui_get(&t, "volume"), "80");
        assert_eq!(ui_set(&t, "mute", ""), "volume=80\n");
    }
}
