// Window of Rolodex (fili-contact): the address book of Filigrane. Header (the title and the count, refresh, search, Lia and the
// window buttons), sidebar (everyone, the people seen lately, one row per source), the list of people, the card of the one
// chosen, a footer: the anatomy of every fili-* window (app-window.md of the filigrane-ui skill). Every command is in `actions`
// below: the menu of the fili-bar (shell/appmenu/fili-contact.json) and `fili-contact ctl` run them by name.
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import Fili.Rolodex
import Fili.UI

ApplicationWindow {
    id: win
    // The kit reads the theme through the application's object. Evaluated first: the tokens must be right from the first binding
    readonly property bool kitReady: { FiliHost.backend = Fili; return true; }
    FontLoader { source: "qrc:/qt/qml/Fili/Rolodex/fonts/Jost-Variable.ttf" }
    FontLoader { source: "qrc:/qt/qml/Fili/Rolodex/fonts/JetBrainsMono-Variable.ttf" }
    FontLoader { source: "qrc:/qt/qml/Fili/Rolodex/fonts/FiliIcons.ttf" }
    width: 1040
    height: 680
    minimumWidth: 520
    minimumHeight: 420
    visible: true
    color: FiliTheme.background
    title: current ? current.name + " — Rolodex" : "Rolodex"

    Book { id: book }

    // ---- State ---------------------------------------------------------------------------------------------------
    property bool showHeader: Fili.header()
    property bool showFooter: Fili.footer()
    property bool windowButtons: Fili.windowButtons()
    property bool attentionOn: Fili.attention()
    property string attentionText: ""
    readonly property bool attending: attentionOn && attentionText !== ""
    readonly property color onAccent: (0.299 * FiliTheme.accentColor.r + 0.587 * FiliTheme.accentColor.g + 0.114 * FiliTheme.accentColor.b) > 0.55 ? "#14181f" : "#ffffff"
    readonly property color tintHover: FiliTheme.alpha(onAccent, 0.2)
    function attend(text) { attentionText = text || Fili.tr("Needs your attention"); }
    onActiveChanged: if (active) attentionText = ""
    // The search shows the header while it is used, even when the header is off
    property bool searching: false
    readonly property bool headerShown: showHeader || searching
    readonly property bool footerShown: showFooter || book.message !== "" || attending

    // Half a screen: the sidebar keeps its place but shows icons and counts only, the header tightens
    readonly property bool compact: width < 900
    // Folded to icons: the kit's state (the button of the header, kept between two launches; else the width decides)
    FiliSidebarState { id: sideState; windowWidth: win.width }
    readonly property bool folded: sideState.folded
    readonly property int sideWidth: side.width
    // The source of the sidebar ("" everyone, "recent", or a source id) and the search
    property string source: Fili.uiState("source")
    property string query: ""
    readonly property var people: JSON.parse(book.list)
    readonly property var sources: JSON.parse(book.sources)
    // People who may be one person, and the one suggestion shown
    readonly property var suggestions: JSON.parse(book.suggestions)
    readonly property bool duplicatesView: source === "duplicates"
    property string suggestionId: ""
    readonly property var suggestion: suggestions.find(s => s.id === suggestionId) || null
    // The suggestion the person shown is part of
    readonly property var suggestionOfCurrent: currentUid !== "" ? (suggestions.find(s => s.uids.includes(currentUid)) || null) : null
    onSuggestionsChanged: {
        if (duplicatesView && suggestion === null)
            suggestionId = suggestions.length > 0 ? suggestions[0].id : "";
    }
    // People picked with Ctrl+click, to merge by hand
    property var picked: []
    // The row last clicked, where a Shift+click range starts
    property int rangeFrom: -1
    function togglePick(uid) {
        let now = picked.slice();
        if (now.length === 0 && currentUid !== "" && currentUid !== uid)
            now.push(currentUid);
        const i = now.indexOf(uid);
        if (i >= 0)
            now.splice(i, 1);
        else
            now.push(uid);
        picked = now;
    }
    readonly property var pickedPeople: picked.map(u => people.find(p => p.uid === u)).filter(p => p)
    // Merges these people; in the duplicates view the suggestion shown is replaced by what is left of it (the people that were
    // not ticked), else by the first one
    function mergeUids(uids) {
        const left = suggestion ? suggestion.uids.filter(u => !uids.includes(u)) : [];
        if (book.mergeCards(JSON.stringify(uids))) {
            picked = [];
            const next = suggestions.find(s => s.uids.some(u => left.includes(u)));
            suggestionId = next ? next.id : (suggestions.length > 0 ? suggestions[0].id : "");
        }
    }
    function refuseUids(uids) {
        const left = suggestion ? suggestion.uids.filter(u => !uids.includes(u)) : [];
        book.notSame(JSON.stringify(uids));
        const next = suggestions.find(s => s.uids.some(u => left.includes(u)));
        suggestionId = next ? next.id : (suggestions.length > 0 ? suggestions[0].id : "");
    }
    // The people the suggestion shown is about: the ticked ones
    readonly property var chosenUids: duplicatesView && suggestion ? (dupPane.chosen.length >= 2 ? dupPane.chosen : suggestion.uids) : []
    // The person shown: its uid, and its card (with where each value came from)
    property string currentUid: ""
    property var current: null
    function select(uid) {
        currentUid = uid;
        current = uid !== "" ? JSON.parse(book.card(uid)) : null;
        const i = people.findIndex(p => p.uid === uid);
        if (i >= 0)
            list.positionViewAtIndex(i, ListView.Contain);
        Qt.callLater(publishContext);
    }
    function step(n) {
        if (duplicatesView) {
            if (suggestions.length === 0)
                return;
            const k = suggestions.findIndex(x => x.id === suggestionId);
            suggestionId = suggestions[Math.max(0, Math.min(suggestions.length - 1, k < 0 ? 0 : k + n))].id;
            return;
        }
        if (people.length === 0)
            return;
        const at = people.findIndex(p => p.uid === currentUid);
        select(people[Math.max(0, Math.min(people.length - 1, at < 0 ? 0 : at + n))].uid);
    }
    function setSource(s) {
        source = s;
        picked = [];
        if (s === "duplicates" && suggestion === null)
            suggestionId = suggestions.length > 0 ? suggestions[0].id : "";
        Fili.setUiState("source", s);
        book.setView(query, s);
    }
    onQueryChanged: book.setView(query, source)
    // After a load or a refresh: the card follows the new data, the first person is shown when none is
    onPeopleChanged: {
        if (currentUid !== "" && JSON.parse(book.card(currentUid)) !== null)
            current = JSON.parse(book.card(currentUid));
        else if (people.length > 0 && query === "")
            select(people[0].uid);
        else
            select(people.length > 0 ? people[0].uid : "");
        Qt.callLater(publishContext);
    }
    readonly property string sourceLabel: source === "" ? Fili.tr("Everyone") : source === "duplicates" ? Fili.tr("Possible duplicates") : (sources.find(s => s.id === source) || { label: source }).label

    // What the window shows, for the assistant and `fili-context` (no addresses beyond those of the person shown)
    function publishContext() {
        Fili.publishContext(JSON.stringify({
            source: source, query: query, shown: people.length,
            card: current ? { uid: current.uid, name: current.name, emails: current.emails, phones: current.phones } : null
        }));
    }
    Component.onDestruction: Fili.publishContext("")
    Component.onCompleted: {
        book.setView("", source);
        book.load();
        if (Fili.startUid() !== "")
            select(Fili.startUid());
        // The applications are read again at each opening, in the background: the window shows the cards of last time meanwhile
        book.refresh();
    }

    // `fili-contact --shot FILE`: draws the window into a PNG and quits (documentation, tests without a screen)
    Timer {
        readonly property var args: Qt.application.arguments
        readonly property int at: args.indexOf("--shot")
        interval: 2500
        running: at >= 0 && at + 1 < args.length
        onTriggered: scene.grabToImage(r => { r.saveToFile(args[at + 1]); Qt.quit(); })
    }

    // ---- Actions on the person shown ----------------------------------------------------------------------------
    readonly property var openable: current ? current.rows.filter(r => r.canOpen) : []
    function write() { if (current && current.emails.length > 0) book.write(current.emails[0]); }
    function message() { if (openable.length > 0) book.openRow(current.uid, openable[0].index); }
    function cardText() {
        if (!current)
            return "";
        return [current.name + (current.org ? " (" + current.org + ")" : "")].concat(current.emails, current.phoneRows.map(p => p.display)).join("\n");
    }
    function copy(text) {
        if (text === "")
            return;
        Fili.copyText(text);
        notice = Fili.tr("Copied");
    }
    property string notice: ""
    Timer { interval: 2500; running: win.notice !== ""; onTriggered: win.notice = "" }
    Timer { interval: 6000; running: book.message !== "" && !book.failed && !book.busy; onTriggered: book.clearMessage() }

    Connections {
        target: Fili
        function onThemeChanged() {
            win.showHeader = Fili.header();
            win.showFooter = Fili.footer();
            win.attentionOn = Fili.attention();
        }
    }

    // ---- Commands: the menu of the fili-bar and the assistant (fili-contact ctl) ----------------------------------
    readonly property var actions: ({
        "about": { on: () => true, run: () => aboutCard.show() },
        "settings": { on: () => true, run: () => Fili.openSettings() },
        "refresh": { on: () => !book.busy, run: () => book.refresh() },
        "search": { on: () => true, run: rest => { win.searching = true; search.text = rest || search.text; search.focusField(); } },
        "toggle-sidebar": { on: () => true, run: () => sideState.toggle() },
        "show-everyone": { on: () => true, run: () => win.setSource("") },
        "show-recent": { on: () => true, run: () => win.setSource("recent") },
        "show-duplicates": { on: () => true, run: () => win.setSource("duplicates") },
        "write-selected": { on: () => win.picked.length >= 1 && win.pickedPeople.some(p => p.emails.length > 0), run: () => book.writeMany(JSON.stringify(win.pickedPeople.filter(p => p.emails.length > 0).map(p => p.emails[0]))) },
        "copy-selected": { on: () => win.picked.length >= 1 && win.pickedPeople.some(p => p.emails.length > 0), run: () => win.copy(win.pickedPeople.filter(p => p.emails.length > 0).map(p => p.name && p.name !== p.emails[0] ? p.name + " <" + p.emails[0] + ">" : p.emails[0]).join(", ")) },
        "delete-selected": { on: () => win.picked.length >= 1, run: () => { book.deletePeople(JSON.stringify(win.picked)); win.picked = []; } },
        "not-same-selected": { on: () => win.picked.length >= 2, run: () => { book.notSame(JSON.stringify(win.picked)); win.picked = []; } },
        "clear-selection": { on: () => win.picked.length > 0, run: () => win.picked = [] },
        "select-all": { on: () => !win.duplicatesView && win.people.length > 0, run: () => win.picked = win.people.map(p => p.uid) },
        "merge-selected": { on: () => win.picked.length >= 2, run: () => win.mergeUids(win.picked) },
        "merge-suggestion": { on: () => win.duplicatesView && win.suggestion !== null, run: () => win.mergeUids(win.chosenUids) },
        "not-same": { on: () => win.duplicatesView && win.suggestion !== null, run: () => win.refuseUids(win.chosenUids) },
        "undo-merge": { on: () => book.canUndo, run: () => book.undoMerge() },
        "separate": { on: () => win.current !== null && win.current.rows.length > 1, run: rest => book.splitRows(win.current.uid, "[" + (rest.trim() || "0") + "]") },
        "new-person": { on: () => !editor.visible, run: () => editor.create() },
        "edit-person": { on: () => win.current !== null && !win.duplicatesView && !editor.visible, run: () => editor.edit(win.current) },
        "delete-person": { on: () => win.current !== null && !win.duplicatesView && !editor.visible, run: () => book.deletePerson(win.current.uid) },
        "birthdays-in-agenda": { on: () => true, run: () => book.subscribeBirthdays() },
        "add-account": { on: () => !editor.visible && !book.busy, run: () => accountDialog.start() },
        "import-vcard": { on: () => !editor.visible, run: () => importDialog.open() },
        "share-vcard": { on: () => !editor.visible && (win.picked.length > 0 || win.current !== null) && Fili.shareAvailable(), run: () => win.shareCards() },
        "export-vcard": { on: () => !editor.visible, run: () => exportDialog.open() },
        "next-person": { on: () => win.people.length > 0, run: () => win.step(1) },
        "previous-person": { on: () => win.people.length > 0, run: () => win.step(-1) },
        "select": { on: () => true, run: rest => win.select(rest.trim()) },
        "write": { on: () => win.current !== null && win.current.emails.length > 0, run: () => win.write() },
        "message": { on: () => win.openable.length > 0, run: () => win.message() },
        "copy": { on: () => win.current !== null, run: () => win.copy(win.cardText()) },
        "copy-email": { on: () => win.current !== null && win.current.emails.length > 0, run: () => win.copy(win.current.emails[0]) },
        "copy-phone": { on: () => win.current !== null && win.current.phones.length > 0, run: () => win.copy(win.current.phoneRows[0].display) },
        "toggle-header": { on: () => true, run: () => win.showHeader = !win.showHeader },
        "toggle-footer": { on: () => true, run: () => win.showFooter = !win.showFooter },
        "attention": { on: () => true, run: () => win.attend("") },
        "attention-clear": { on: () => win.attentionText !== "", run: () => win.attentionText = "" },
        "debug": { on: () => true, run: () => debug.open = !debug.open },
        "toggle-window-buttons": { on: () => true, run: () => { win.windowButtons = !win.windowButtons; Fili.setWindowButtons(win.windowButtons); } },
        "window-actions": { on: () => win.windowButtons, run: () => windowPanel.visible ? windowPanel.close() : windowPanel.open() },
        "close": { on: () => true, run: () => Qt.quit() }
    })
    function runAction(name, rest) {
        const a = actions[name];
        if (!a)
            return { ok: false, error: "unknown action: " + name + " (fili-contact ctl actions lists them)" };
        if (modal && !["about", "debug"].includes(name))
            return { ok: false, error: "a dialog is open: " + name };
        if (!a.on())
            return { ok: false, error: "action disabled now: " + name };
        a.run(rest || "");
        return { ok: true };
    }
    function stateJson() {
        return { source: source, query: query, shown: people.length, total: book.total, busy: book.busy, message: book.message,
                 current: current ? { uid: current.uid, name: current.name } : null };
    }
    Connections {
        target: Fili
        function onCommand(id, verb, arg) {
            let answer;
            if (verb === "action")
                answer = win.runAction(arg.split(" ")[0], arg.split(" ").slice(1).join(" "));
            else if (verb === "actions")
                answer = { ok: true, actions: Object.keys(win.actions).map(n => ({ name: n, enabled: win.actions[n].on() })) };
            else if (verb === "state")
                answer = Object.assign({ ok: true }, win.stateJson());
            else if (verb === "show") {
                win.select(arg.trim());
                answer = win.current ? { ok: true } : { ok: false, error: "nobody with this uid: " + arg };
            } else
                answer = { ok: false, error: "unknown command: " + verb };
            Fili.reply(id, JSON.stringify(answer));
        }
    }

    // ---- Shortcuts -------------------------------------------------------------------------------------------------
    // A dialog is open: nothing behind it answers, neither a shortcut nor a command of the bar's menu
    readonly property bool modal: editor.visible || accountDialog.visible || aboutCard.visible
    readonly property bool typing: search.activeFocus || modal
    Shortcut { sequence: "Ctrl+W"; onActivated: Qt.quit() }
    Shortcut { sequence: "Ctrl+Q"; onActivated: Qt.quit() }
    Shortcut { sequence: "Ctrl+R"; onActivated: win.runAction("refresh") }
    Shortcut { sequence: "Ctrl+F"; onActivated: win.runAction("search") }
    Shortcut { sequence: "Ctrl+B"; onActivated: win.runAction("toggle-sidebar") }
    Shortcut { sequence: "Ctrl+1"; onActivated: win.runAction("show-everyone") }
    Shortcut { sequence: "Ctrl+2"; onActivated: win.runAction("show-recent") }
    Shortcut { sequence: "Ctrl+N"; enabled: !win.typing; onActivated: win.runAction("new-person") }
    Shortcut { sequence: "Ctrl+I"; enabled: !win.typing; onActivated: win.runAction("edit-person") }
    Shortcut { sequence: "Ctrl+O"; enabled: !win.typing; onActivated: win.runAction("import-vcard") }
    Shortcut { sequence: "Ctrl+S"; enabled: !win.typing; onActivated: win.runAction("export-vcard") }
    Shortcut { sequence: "Delete"; enabled: !win.typing; onActivated: win.runAction(win.duplicatesView ? "not-same" : win.picked.length > 0 ? "delete-selected" : "delete-person") }
    Shortcut { sequence: "Ctrl+3"; onActivated: win.runAction("show-duplicates") }
    Shortcut { sequence: "Ctrl+Z"; enabled: !win.typing; onActivated: win.runAction("undo-merge") }
    Shortcut { sequence: "Ctrl+A"; enabled: !win.typing; onActivated: win.runAction("select-all") }
    Shortcut { sequence: "Ctrl+Alt+M"; onActivated: win.runAction("merge-selected") }
    Shortcut { sequence: "Return"; enabled: !win.typing; onActivated: win.runAction("merge-suggestion") }
    Shortcut { sequence: "Escape"; enabled: win.picked.length > 0; onActivated: win.picked = [] }
    Shortcut { sequence: "Down"; enabled: !win.typing; onActivated: win.runAction("next-person") }
    Shortcut { sequence: "Up"; enabled: !win.typing; onActivated: win.runAction("previous-person") }
    Shortcut { sequence: "Ctrl+E"; onActivated: win.runAction("write") }
    Shortcut { sequence: "Ctrl+M"; onActivated: win.runAction("message") }
    Shortcut { sequence: "Ctrl+C"; enabled: !win.typing; onActivated: win.runAction("copy") }
    Shortcut { sequence: "Ctrl+Shift+L"; onActivated: win.runAction("debug") }
    Shortcut { sequence: "Ctrl+Shift+W"; enabled: win.windowButtons; onActivated: win.runAction("window-actions") }

    function showTip(owner, text) { tooltip.show(owner, { text: text }); }
    function hideTip(owner) { tooltip.hide(owner); }

    // Everything that is drawn sits in one item, so that a picture of the window can be taken (--shot)
    Item {
        id: scene
        anchors.fill: parent
        Rectangle { anchors.fill: parent; color: FiliTheme.background; z: -1 }

        // ---- Header ---------------------------------------------------------------------------------------------------
        Rectangle {
            id: toolbar
            width: parent.width
            height: win.headerShown ? FiliTheme.toolbarHeight : 0
            visible: win.headerShown
            color: win.attending ? FiliTheme.accentColor : FiliTheme.background
            MouseArea { anchors.fill: parent; z: -1; enabled: win.attending; onClicked: win.attentionText = "" }
            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: FiliTheme.borderWidth; color: FiliTheme.divider }
            // The title over the count, the pair centred vertically (FiliHeader's second line)
            Column {
                anchors { left: stepper.right; leftMargin: FiliTheme.space3; right: newButton.left; rightMargin: FiliTheme.space3; verticalCenter: parent.verticalCenter }
                spacing: 0
                Text {
                    width: parent.width
                    text: win.sourceLabel
                    elide: Text.ElideRight
                    font.family: FiliTheme.font
                    font.pixelSize: FiliTheme.sizeList
                    font.weight: FiliTheme.weightAccent
                    color: win.attending ? win.onAccent : FiliTheme.text
                }
                Text {
                    width: parent.width
                    text: win.duplicatesView ? Fili.tr("%1 to review").replace("%1", win.suggestions.length)
                        : win.picked.length > 0 ? Fili.tr("%1 selected").replace("%1", win.picked.length)
                        : win.query !== "" ? Fili.tr("%1 of %2").replace("%1", win.people.length).replace("%2", book.total)
                        : (win.people.length === 1 ? Fili.tr("1 person") : Fili.tr("%1 people").replace("%1", win.people.length))
                    elide: Text.ElideRight
                    font.family: FiliTheme.mono
                    font.pixelSize: FiliTheme.sizeSmall
                    color: win.attending ? win.onAccent : FiliTheme.textSecondary
                }
            }
            // Folds the sidebar to icons, or unfolds it
            FiliSidebarToggle {
                id: sidebarButton
                side: sideState
                accented: win.attending
                ink: win.onAccent
                anchors { left: parent.left; leftMargin: FiliTheme.space3; verticalCenter: parent.verticalCenter }
            }
            // Previous / next person of the list on show
            FiliNavCapsule {
                id: stepper
                anchors { left: sidebarButton.right; leftMargin: FiliTheme.space1; verticalCenter: parent.verticalCenter }
                canBack: win.people.length > 0 && win.people.findIndex(p => p.uid === win.currentUid) > 0
                canForward: win.people.length > 0 && win.people.findIndex(p => p.uid === win.currentUid) < win.people.length - 1
                backTip: Fili.tr("Previous person")
                forwardTip: Fili.tr("Next person")
                accented: win.attending
                ink: win.onAccent
                onBack: win.runAction("previous-person")
                onForward: win.runAction("next-person")
            }
            // Window buttons at the far right: close, and the panel of window actions (niri only)
            Rectangle {
                id: closeButton
                visible: win.windowButtons
                anchors { right: parent.right; rightMargin: (toolbar.height - height) / 2; verticalCenter: parent.verticalCenter }
                width: 28
                height: 24
                radius: FiliTheme.radiusControl
                color: closeArea.pressed ? FiliTheme.danger : closeArea.containsMouse ? FiliTheme.alpha(FiliTheme.danger, 0.75) : "transparent"
                WindowGlyph { anchors.centerIn: parent; kind: "close"; width: 16; height: 16; color: closeArea.containsMouse ? "#ffffff" : win.attending ? win.onAccent : FiliTheme.text }
                MouseArea { id: closeArea; anchors.fill: parent; hoverEnabled: true; onClicked: Qt.quit() }
                Accessible.role: Accessible.Button
                Accessible.name: Fili.tr("Close window")
            }
            FiliWindowButton {
                id: windowButton
                visible: win.windowButtons
                panel: windowPanel
                anchors { right: closeButton.left; rightMargin: FiliTheme.space1; verticalCenter: parent.verticalCenter }
                ink: win.attending ? win.onAccent : FiliTheme.text
                hoverColor: win.attending ? win.tintHover : FiliTheme.hoverFill
            }
            FiliLiaButton {
                id: liaButton
                visible: Fili.liaAvailable()
                anchors { right: windowButton.visible ? windowButton.left : parent.right; rightMargin: windowButton.visible ? FiliTheme.space1 : FiliTheme.margin; verticalCenter: parent.verticalCenter }
                ink: win.attending ? win.onAccent : FiliTheme.text
            }
            FiliTextField {
                id: search
                search: true
                active: win.query !== ""
                accented: win.attending
                ink: win.onAccent
                width: win.compact ? Math.min(200, toolbar.width * 0.3) : Math.min(260, toolbar.width / 3)
                anchors { right: liaButton.visible ? liaButton.left : windowButton.visible ? windowButton.left : parent.right; rightMargin: liaButton.visible || windowButton.visible ? FiliTheme.space3 : FiliTheme.margin; verticalCenter: parent.verticalCenter }
                placeholder: Fili.tr("Search")
                onTextChanged: win.query = text
                onAccepted: if (win.people.length > 0) win.select(win.people[0].uid)
                onActiveFocusChanged: if (!activeFocus && text === "") win.searching = false
                Keys.onDownPressed: { win.step(1); list.forceActiveFocus(); }
            }
            FiliButton {
                id: newButton
                label: win.width < 780 ? "" : Fili.tr("New")
                iconName: "plus"
                filled: !win.attending
                anchors { right: refreshButton.left; rightMargin: FiliTheme.space3; verticalCenter: parent.verticalCenter }
                onClicked: win.runAction("new-person")
            }
            FiliIconButton {
                id: refreshButton
                name: "refresh"
                tip: Fili.tr("Read the applications again")
                hint: "Ctrl+R"
                enabledState: !book.busy
                accented: win.attending
                ink: win.onAccent
                anchors { right: search.left; rightMargin: FiliTheme.space3; verticalCenter: parent.verticalCenter }
                onClicked: book.refresh()
            }
        }

        // ---- Sidebar --------------------------------------------------------------------------------------------------
        FiliSidebar {
            id: side
            anchors { top: toolbar.bottom; bottom: debug.top; left: parent.left }
            folded: sideState.folded
            FiliSidebarRow {
                width: parent.width
                label: Fili.tr("Everyone")
                iconName: "users"
                count: book.total > 0 ? String(book.total) : ""
                selected: win.source === ""
                onClicked: win.setSource("")
            }
            Repeater {
                model: win.sources.filter(s => s.id === "recent")
                FiliSidebarRow {
                    required property var modelData
                    width: parent.width
                    label: modelData.label
                    iconName: "history"
                    count: modelData.count > 0 ? String(modelData.count) : ""
                    selected: win.source === "recent"
                    onClicked: win.setSource("recent")
                }
            }
            FiliSidebarRow {
                width: parent.width
                visible: (win.suggestions.length > 0 || win.duplicatesView)
                label: Fili.tr("Duplicates")
                iconName: "swap"
                count: win.suggestions.length > 0 ? String(win.suggestions.length) : ""
                selected: win.duplicatesView
                onClicked: win.setSource("duplicates")
            }
            FiliSidebarSection {
                width: parent.width
                title: Fili.tr("Sources")
                visible: win.sources.length > 1
                Repeater {
                    model: win.sources.filter(s => s.id !== "recent")
                    FiliSidebarRow {
                        required property var modelData
                        width: parent.width
                        label: modelData.label
                        iconName: ["fili-mail", "google", "carddav"].includes(modelData.id) ? "mail" : modelData.id === "rolodex" ? "users" : ["whatsapp", "gmessages"].includes(modelData.id) ? modelData.id : "chat"
                        count: String(modelData.count)
                        selected: win.source === modelData.id
                        onClicked: win.setSource(modelData.id)
                    }
                }
            }
        }

        // ---- The list of people ----------------------------------------------------------------------------------------
        Item {
            id: listPane
            anchors { top: toolbar.bottom; bottom: debug.top; left: side.right }
            width: Math.max(220, Math.min(340, (win.width - win.sideWidth) * 0.38))
            Rectangle { anchors { right: parent.right; top: parent.top; bottom: parent.bottom } width: FiliTheme.borderWidth; color: FiliTheme.divider }
            ListView {
                id: list
                anchors { fill: parent; rightMargin: FiliTheme.borderWidth }
                clip: true
                visible: !win.duplicatesView
                model: win.people
                boundsBehavior: Flickable.StopAtBounds
                activeFocusOnTab: true
                KineticScroll {}
                delegate: Rectangle {
                    id: row
                    required property var modelData
                    required property int index
                    readonly property bool picked: win.picked.includes(modelData.uid)
                    readonly property bool chosen: win.picked.length > 0 ? picked : modelData.uid === win.currentUid
                    width: list.width
                    height: 48
                    color: chosen ? (area.containsMouse ? FiliTheme.selectionHover : FiliTheme.selection) : area.containsMouse ? FiliTheme.hoverFill : "transparent"
                    FiliAvatar {
                        id: mark
                        anchors { left: parent.left; leftMargin: FiliTheme.space3; verticalCenter: parent.verticalCenter }
                        size: 32
                        name: row.modelData.name
                        source: row.modelData.photo ? "file://" + encodeURI(row.modelData.photo) : ""
                    }
                    Text {
                        anchors { left: mark.right; leftMargin: FiliTheme.space3; right: parent.right; rightMargin: FiliTheme.space3; top: parent.top; topMargin: 7 }
                        text: row.modelData.name
                        elide: Text.ElideRight
                        textFormat: Text.PlainText
                        font.family: FiliTheme.font
                        font.pixelSize: FiliTheme.size
                        color: FiliTheme.text
                    }
                    Text {
                        anchors { left: mark.right; leftMargin: FiliTheme.space3; right: parent.right; rightMargin: FiliTheme.space3; bottom: parent.bottom; bottomMargin: 7 }
                        text: row.modelData.detail !== row.modelData.name ? row.modelData.detail : row.modelData.sources.map(s => s.label).join(" · ")
                        elide: Text.ElideRight
                        textFormat: Text.PlainText
                        font.family: FiliTheme.font
                        font.pixelSize: FiliTheme.sizeSmall
                        color: FiliTheme.textSecondary
                    }
                    MouseArea {
                        id: area
                        anchors.fill: parent
                        hoverEnabled: true
                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                        onClicked: mouse => {
                            const uid = row.modelData.uid;
                            if (mouse.button === Qt.RightButton) {
                                // On a person of the selection: the actions on the whole selection; elsewhere: that person alone
                                const p = mapToItem(scene, mouse.x, mouse.y);
                                if (win.picked.length > 1 && win.picked.includes(uid)) {
                                    multiMenu.open(p.x, p.y, win.multiItems());
                                } else {
                                    win.picked = [];
                                    win.rangeFrom = row.index;
                                    win.select(uid);
                                    personMenu.open(p.x, p.y, win.personItems());
                                }
                                return;
                            }
                            if (mouse.modifiers & Qt.ShiftModifier) {
                                // Everyone between the last click and this one
                                const from = win.rangeFrom >= 0 ? win.rangeFrom : Math.max(0, win.people.findIndex(x => x.uid === win.currentUid));
                                const [a, b] = from < row.index ? [from, row.index] : [row.index, from];
                                win.picked = win.people.slice(a, b + 1).map(x => x.uid);
                                return;
                            }
                            win.rangeFrom = row.index;
                            if (mouse.modifiers & Qt.ControlModifier) {
                                win.togglePick(uid);
                                return;
                            }
                            win.picked = [];
                            win.select(uid);
                        }
                    }
                    Accessible.role: Accessible.ListItem
                    Accessible.name: row.modelData.name
                }
            }
            FiliScrollBar { flick: list; visible: !win.duplicatesView; anchors { top: list.top; bottom: list.bottom; right: list.right } }
            // The suggestions: the names of the people who may be one, and why
            ListView {
                id: dupList
                anchors { fill: parent; rightMargin: FiliTheme.borderWidth }
                clip: true
                visible: win.duplicatesView
                model: win.suggestions
                boundsBehavior: Flickable.StopAtBounds
                KineticScroll {}
                delegate: Rectangle {
                    id: dup
                    required property var modelData
                    width: dupList.width
                    height: 52
                    color: modelData.id === win.suggestionId ? (dupArea.containsMouse ? FiliTheme.selectionHover : FiliTheme.selection) : dupArea.containsMouse ? FiliTheme.hoverFill : "transparent"
                    Text {
                        anchors { left: parent.left; leftMargin: FiliTheme.space3; right: parent.right; rightMargin: FiliTheme.space3; top: parent.top; topMargin: 9 }
                        text: dup.modelData.people.map(p => p.name).join(" · ")
                        elide: Text.ElideRight
                        textFormat: Text.PlainText
                        font.family: FiliTheme.font
                        font.pixelSize: FiliTheme.size
                        color: FiliTheme.text
                    }
                    Text {
                        anchors { left: parent.left; leftMargin: FiliTheme.space3; right: parent.right; rightMargin: FiliTheme.space3; bottom: parent.bottom; bottomMargin: 9 }
                        text: dup.modelData.reason
                        elide: Text.ElideRight
                        font.family: FiliTheme.font
                        font.pixelSize: FiliTheme.sizeSmall
                        color: FiliTheme.textSecondary
                    }
                    MouseArea { id: dupArea; anchors.fill: parent; hoverEnabled: true; onClicked: win.suggestionId = dup.modelData.id }
                }
            }
            FiliScrollBar { flick: dupList; visible: win.duplicatesView; anchors { top: dupList.top; bottom: dupList.bottom; right: dupList.right } }
            FiliEmptyState {
                anchors.fill: parent
                visible: win.duplicatesView ? win.suggestions.length === 0 : win.people.length === 0
                markWidth: 0
                text: win.duplicatesView ? Fili.tr("No one to merge: the book has no doubles left")
                    : book.busy && book.total === 0 ? Fili.tr("Reading the applications…")
                    : win.query !== "" ? Fili.tr("Nobody matches this search")
                    : book.total === 0 ? Fili.tr("Nobody yet: the applications that know people (Facteur, Conversations) fill this book")
                    : Fili.tr("Nobody here")
            }
        }

        // ---- The card ----------------------------------------------------------------------------------------------------
        // The suggestion shown, or the people picked by hand
        DuplicatePane {
            id: dupPane
            anchors { top: toolbar.bottom; bottom: debug.top; left: listPane.right; right: parent.right }
            visible: (win.duplicatesView && win.suggestion !== null) || (!win.duplicatesView && win.picked.length >= 2)
            people: win.duplicatesView ? (win.suggestion ? win.suggestion.people : []) : win.pickedPeople
            reason: win.duplicatesView && win.suggestion ? win.suggestion.reason : Fili.tr("You selected these people")
            refusable: win.duplicatesView
            onMerge: win.runAction(win.duplicatesView ? "merge-suggestion" : "merge-selected")
            onRefuse: win.runAction("not-same")
            z: 5
        }
        ContactCard {
            id: cardView
            anchors { top: toolbar.bottom; bottom: debug.top; left: listPane.right; right: parent.right }
            visible: !win.duplicatesView && win.picked.length < 2
            card: win.current
            maybe: win.suggestionOfCurrent
            onEdit: win.runAction("edit-person")
            onReview: { win.suggestionId = win.suggestionOfCurrent.id; win.setSource("duplicates"); }
            onSeparate: index => book.splitRows(win.current.uid, "[" + index + "]")
            onWriteTo: address => book.write(address)
            onCopyText: text => win.copy(text)
            onOpenRow: index => book.openRow(win.current.uid, index)
        }

        // Debug panel (View > Debug Logs): the log of the window above the footer, or at the bottom when it is hidden
        FiliDebugPanel {
            id: debug
            anchors { bottom: statusbar.top; left: parent.left; right: parent.right }
        }

        // ---- Footer ---------------------------------------------------------------------------------------------------
        Rectangle {
            id: statusbar
            anchors.bottom: parent.bottom
            width: parent.width
            height: win.footerShown ? FiliTheme.statusHeight : 0
            visible: win.footerShown
            color: win.attending ? FiliTheme.accentColor : FiliTheme.backgroundDeep
            MouseArea { anchors.fill: parent; z: -1; enabled: win.attending; onClicked: win.attentionText = "" }
            Rectangle { width: parent.width; height: FiliTheme.borderWidth; color: FiliTheme.divider }
            Text {
                anchors { fill: parent; leftMargin: FiliTheme.space3; rightMargin: FiliTheme.space3; topMargin: 1 }
                visible: win.attending
                verticalAlignment: Text.AlignVCenter
                horizontalAlignment: Text.AlignHCenter
                elide: Text.ElideMiddle
                text: win.attentionText
                font.family: FiliTheme.font
                font.pixelSize: FiliTheme.sizeSmall
                font.weight: FiliTheme.weightAccent
                color: win.onAccent
            }
            // A notice or an error takes the whole bar
            Text {
                anchors { fill: parent; leftMargin: FiliTheme.space3; rightMargin: FiliTheme.space3; topMargin: 1 }
                visible: book.message !== "" && !win.attending
                verticalAlignment: Text.AlignVCenter
                horizontalAlignment: Text.AlignHCenter
                elide: Text.ElideMiddle
                text: book.message
                font.family: FiliTheme.font
                font.pixelSize: FiliTheme.sizeSmall
                color: book.failed ? FiliTheme.danger : FiliTheme.textSecondary
                MouseArea { anchors.fill: parent; onClicked: book.clearMessage() }
            }
            Text {
                anchors { left: parent.left; leftMargin: FiliTheme.margin; right: parent.horizontalCenter; top: parent.top; topMargin: 1; bottom: parent.bottom }
                visible: book.message === "" && !win.attending
                verticalAlignment: Text.AlignVCenter
                elide: Text.ElideRight
                text: win.sourceLabel + (win.query !== "" ? " · " + win.query : "")
                font.family: FiliTheme.font
                font.pixelSize: FiliTheme.sizeSmall
                color: FiliTheme.textSecondary
            }
            Text {
                anchors { right: parent.right; rightMargin: FiliTheme.margin; left: parent.horizontalCenter; top: parent.top; topMargin: 1; bottom: parent.bottom }
                visible: book.message === "" && !win.attending
                verticalAlignment: Text.AlignVCenter
                horizontalAlignment: Text.AlignRight
                elide: Text.ElideMiddle
                text: win.notice !== "" ? win.notice : (win.people.length === 1 ? Fili.tr("1 person") : Fili.tr("%1 people").replace("%1", win.people.length))
                font.family: FiliTheme.mono
                font.pixelSize: FiliTheme.sizeSmall
                color: FiliTheme.textSecondary
            }
        }

        // ---- Menus, panels ---------------------------------------------------------------------------------------------
        FiliMenu {
            id: personMenu
            onActivated: id => win.runAction(id)
        }
        FiliMenu {
            id: multiMenu
            onActivated: id => win.runAction(id)
        }
        FiliWindowPanel {
            id: windowPanel
            anchorRight: width - (toolbar.height - closeButton.height) / 2
            anchorTop: toolbar.height + 1
        }
        FiliAboutCard {
            id: aboutCard
            appName: "Rolodex"
            tagline: Fili.tr("The people you know, from every application, one card per person")
            iconSource: "qrc:/qt/qml/Fili/Rolodex/icons/fili-contact.svg"
        }
        PersonEditor {
            id: editor
            onSaved: (uid, fields) => {
                const problem = book.savePerson(uid, fields);
                if (problem !== "") {
                    editor.problem = problem;
                    editor.open();
                }
            }
            onVisibleChanged: Qt.callLater(win.publishContext)
        }
        // A CardDAV account: the address of the server (or of an address book), the user and the password (kept in the keyring)
        FiliDialog {
            id: accountDialog
            title: Fili.tr("Add a CardDAV account")
            confirmLabel: Fili.tr("Connect")
            cardWidth: 480
            confirmEnabled: serverField.text.trim() !== "" && userField.text.trim() !== "" && passwordField.text !== ""
            function start() {
                serverField.text = "";
                userField.text = "";
                passwordField.text = "";
                pushBox.checked = false;
                open();
                serverField.focusField();
            }
            onAccepted: book.addAccount(JSON.stringify({ address: serverField.text, user: userField.text, password: passwordField.text, push: pushBox.checked }))
            FiliTextField { id: serverField; width: parent.width; placeholder: Fili.tr("Server, for example https://cloud.example.org") }
            FiliTextField { id: userField; width: parent.width; placeholder: Fili.tr("User name") }
            FiliTextField { id: passwordField; width: parent.width; placeholder: Fili.tr("Password or app password"); secret: true; onAccepted: accountDialog.accept() }
            FiliCheckBox { id: pushBox; label: Fili.tr("Keep the people I make here on this server too"); onToggled: checked = !checked }
            Text {
                width: parent.width
                wrapMode: Text.Wrap
                text: Fili.tr("The password goes to the keyring of the session, never to a file. What you write on top of a person of the server stays on this computer.")
                font.family: FiliTheme.font
                font.pixelSize: FiliTheme.sizeSmall
                color: FiliTheme.muted
            }
        }
        FileDialog {
            id: importDialog
            title: Fili.tr("Import vCard")
            nameFilters: [Fili.tr("vCard files") + " (*.vcf)", Fili.tr("All files") + " (*)"]
            onAccepted: book.importFile(selectedFile.toString())
        }
        FileDialog {
            id: exportDialog
            title: Fili.tr("Export vCard")
            fileMode: FileDialog.SaveFile
            nameFilters: [Fili.tr("vCard files") + " (*.vcf)"]
            defaultSuffix: "vcf"
            onAccepted: book.exportCards(JSON.stringify(win.picked.length > 0 ? win.picked : (win.current ? [win.current.uid] : [])), selectedFile.toString())
        }
        FiliShareSheet { id: shareSheet }
        FiliTooltip { id: tooltip }
    }

    // The selection, or the person on screen, offered to the Share sheet as a vCard file
    function shareCards() {
        const file = book.shareFile(JSON.stringify(picked.length > 0 ? picked : [current.uid]));
        if (file !== "")
            shareSheet.open([file]);
    }

    // The entries of the menu of a selection of several people (right click on one of them)
    function multiItems() {
        const n = picked.length;
        return [
            { id: "merge-selected", label: Fili.tr("Merge %1 People").replace("%1", n), hint: "Ctrl+Alt+M" },
            { id: "write-selected", label: Fili.tr("Write to %1 People").replace("%1", pickedPeople.filter(p => p.emails.length > 0).length), enabled: actions["write-selected"].on() },
            { id: "copy-selected", label: Fili.tr("Copy Addresses"), enabled: actions["copy-selected"].on() },
            { id: "share-vcard", label: Fili.tr("Share…"), enabled: actions["share-vcard"].on() },
            { id: "export-vcard", label: Fili.tr("Export %1 Cards…").replace("%1", n), hint: "Ctrl+S" },
            { separator: true },
            { id: "not-same-selected", label: Fili.tr("These Are Different People") },
            { id: "delete-selected", label: Fili.tr("Delete %1 People").replace("%1", n), hint: "Delete", danger: true },
            { separator: true },
            { id: "clear-selection", label: Fili.tr("Clear Selection"), hint: "Esc" }
        ];
    }

    // The entries of the menu of a person (right click on the list)
    function personItems() {
        return [
            { id: "write", label: Fili.tr("Write"), hint: "Ctrl+E", enabled: actions["write"].on() },
            { id: "message", label: openable.length > 0 ? Fili.tr("Message in %1").replace("%1", openable[0].app || openable[0].label) : Fili.tr("Message"), hint: "Ctrl+M", enabled: actions["message"].on() },
            { separator: true },
            { id: "edit-person", label: Fili.tr("Edit…"), hint: "Ctrl+I" },
            { id: "delete-person", label: Fili.tr("Delete"), hint: "Delete", danger: true },
            { separator: true },
            { id: "share-vcard", label: Fili.tr("Share…"), enabled: actions["share-vcard"].on() },
            { id: "copy", label: Fili.tr("Copy Card"), hint: "Ctrl+C" },
            { id: "copy-email", label: Fili.tr("Copy Address"), enabled: actions["copy-email"].on() },
            { id: "copy-phone", label: Fili.tr("Copy Number"), enabled: actions["copy-phone"].on() }
        ];
    }
}
