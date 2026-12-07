// QML interface compiled into the binary (module Fili.Rolodex, qrc:/qt/qml/Fili/Rolodex/qml/), Rust objects of src/bridge.rs.
use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    // Tokens of the shared kit (Fili.UI), for the test that checks the FiliTheme.* names used in the QML
    if let Ok(p) = std::env::var("DEP_FILI_UI_THEME_QML") {
        println!("cargo::rustc-env=FILI_UI_THEME_QML={p}");
    }
    // Version of the About card: tag or commit of the repository (absent outside a repository)
    if let Ok(o) = std::process::Command::new("git")
        .args(["describe", "--tags", "--always", "--dirty"])
        .output()
        && o.status.success()
    {
        println!(
            "cargo:rustc-env=FILI_CONTACT_GIT={}",
            String::from_utf8_lossy(&o.stdout).trim()
        );
    }
    CxxQtBuilder::new_qml_module(
        QmlModule::new("Fili.Rolodex")
            .qml_files([
                "qml/Main.qml",
                "qml/ContactCard.qml",
                "qml/DuplicatePane.qml",
                "qml/PersonEditor.qml",
            ])
            .depend("Fili.UI")
            .depend("QtQuick")
            .depend("QtQuick.Controls"),
    )
    // Fonts of the interface travel with the binary: the application looks the same on any distribution
    .qrc_resources([
        "fonts/Jost-Variable.ttf",
        "fonts/JetBrainsMono-Variable.ttf",
        "fonts/FiliIcons.ttf",
        "icons/fili-contact.svg",
    ])
    .qt_module("Quick")
    .files(["src/bridge.rs"])
    .build();
}
