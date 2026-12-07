// The card of one person: the picture and the name, the main actions (Write, Message), then each address and number with the
// applications it came from, and the applications that know this person (a click shows the person there). Read only in this
// version: the values come from the applications.
import QtQuick
import Fili.Rolodex
import Fili.UI

Item {
    id: root
    // The card of book.card(uid): {uid, name, org, emails, phones, emailRows, phoneRows, rows, seen}, or null
    property var card: null
    signal writeTo(string address)
    signal copyText(string text)
    signal openRow(int index)
    signal separate(int index)
    signal review()
    signal edit()
    // The suggestion this person is part of ({people: [...]}), or null
    property var maybe: null

    // "31 January 1990", or "31 January" when the year is not known
    function birthdayText(b) {
        if (!b)
            return "";
        const noYear = b.startsWith("--");
        const m = noYear ? b.slice(2).split("-") : b.split("-").slice(1);
        const d = new Date(noYear ? 2000 : Number(b.slice(0, 4)), Number(m[0]) - 1, Number(m[1]));
        return Qt.locale().toString(d, noYear ? "d MMMM" : "d MMMM yyyy");
    }
    readonly property var openable: card ? card.rows.filter(r => r.canOpen) : []

    // "2 days ago", "3 months ago": when this person was last seen in an application
    function ago(seconds) {
        if (!seconds)
            return "";
        const days = Math.floor((Date.now() / 1000 - seconds) / 86400);
        if (days <= 0)
            return Fili.tr("today");
        if (days === 1)
            return Fili.tr("yesterday");
        if (days < 31)
            return Fili.tr("%1 days ago").replace("%1", days);
        if (days < 365)
            return Fili.tr("%1 months ago").replace("%1", Math.floor(days / 30));
        return Fili.tr("%1 years ago").replace("%1", Math.floor(days / 365));
    }

    FiliEmptyState {
        anchors.fill: parent
        visible: root.card === null
        text: Fili.tr("Select a person to see their card")
    }

    Flickable {
        id: flick
        anchors.fill: parent
        visible: root.card !== null
        clip: true
        contentHeight: body.implicitHeight + 2 * FiliTheme.space6
        boundsBehavior: Flickable.StopAtBounds
        KineticScroll {}

        Column {
            id: body
            // A card reads at 40 characters of a line: wider than that, it stays in the middle of the pane
            width: Math.min(flick.width - 2 * FiliTheme.space6, 640)
            x: Math.max(FiliTheme.space6, (flick.width - width) / 2)
            y: FiliTheme.space6
            spacing: FiliTheme.space4

            // ---- A suggestion: this person may be someone already in the book ----------------------------------------
            Rectangle {
                width: parent.width
                height: 40
                visible: root.maybe !== null
                radius: FiliTheme.radiusControl
                color: FiliTheme.selection
                Text {
                    anchors { left: parent.left; leftMargin: FiliTheme.space3; right: reviewButton.left; rightMargin: FiliTheme.space2; verticalCenter: parent.verticalCenter }
                    text: root.maybe ? Fili.tr("May be the same person as %1").replace("%1", root.maybe.people.filter(p => !root.card || p.uid !== root.card.uid).map(p => p.name).join(", ")) : ""
                    elide: Text.ElideRight
                    textFormat: Text.PlainText
                    font.family: FiliTheme.font
                    font.pixelSize: FiliTheme.sizeList
                    color: FiliTheme.text
                }
                FiliButton {
                    id: reviewButton
                    anchors { right: parent.right; rightMargin: FiliTheme.space2; verticalCenter: parent.verticalCenter }
                    label: Fili.tr("Review…")
                    onClicked: root.review()
                }
            }

            // ---- Who ----------------------------------------------------------------------------------------------
            Row {
                width: parent.width
                spacing: FiliTheme.space4
                FiliAvatar { id: avatar; size: 64; name: root.card ? root.card.name : ""; source: root.card && root.card.photo ? "file://" + encodeURI(root.card.photo) : "" }
                Column {
                    width: parent.width - avatar.width - FiliTheme.space4
                    anchors.verticalCenter: avatar.verticalCenter
                    spacing: FiliTheme.space1
                    Text {
                        width: parent.width
                        text: root.card ? root.card.name : ""
                        elide: Text.ElideRight
                        textFormat: Text.PlainText
                        font.family: FiliTheme.font
                        font.pixelSize: FiliTheme.sizeTitle + 2
                        font.weight: FiliTheme.weightAccent
                        color: FiliTheme.text
                    }
                    Text {
                        width: parent.width
                        visible: text !== ""
                        text: root.card ? [root.card.org, root.card.seen ? Fili.tr("seen %1").replace("%1", root.ago(root.card.seen)) : ""].filter(x => x).join(" · ") : ""
                        elide: Text.ElideRight
                        textFormat: Text.PlainText
                        font.family: FiliTheme.font
                        font.pixelSize: FiliTheme.sizeList
                        color: FiliTheme.textSecondary
                    }
                }
            }

            // ---- What to do -------------------------------------------------------------------------------------------
            Row {
                spacing: FiliTheme.space2
                visible: root.card !== null
                FiliButton {
                    id: writeButton
                    visible: root.card !== null && root.card.emails.length > 0
                    label: Fili.tr("Write")
                    iconName: "mail"
                    onClicked: root.writeTo(root.card.emails[0])
                }
                FiliButton {
                    label: Fili.tr("Edit…")
                    iconName: "pencil"
                    onClicked: root.edit()
                }
                FiliButton {
                    id: messageButton
                    visible: root.openable.length > 0
                    label: root.openable.length > 0 ? Fili.tr("Message in %1").replace("%1", root.openable[0].app || root.openable[0].label) : ""
                    iconName: "chat"
                    onClicked: root.openRow(root.openable[0].index)
                }
            }

            // ---- Addresses and numbers --------------------------------------------------------------------------------
            Section { title: Fili.tr("E-mail"); visible: root.card !== null && root.card.emailRows.length > 0 }
            Repeater {
                model: root.card ? root.card.emailRows : []
                ValueRow {
                    required property var modelData
                    value: modelData.value
                    from: modelData.from.join(", ")
                    actionLabel: Fili.tr("Write")
                    onAct: root.writeTo(modelData.value)
                    onCopy: root.copyText(modelData.value)
                }
            }
            Section { title: Fili.tr("Phone"); visible: root.card !== null && root.card.phoneRows.length > 0 }
            Repeater {
                model: root.card ? root.card.phoneRows : []
                ValueRow {
                    required property var modelData
                    value: modelData.display
                    mono: true
                    from: modelData.from.join(", ")
                    onCopy: root.copyText(modelData.display)
                }
            }

            // ---- Address, birthday, note ------------------------------------------------------------------------------
            Section { title: Fili.tr("Address"); visible: root.card !== null && root.card.address !== "" }
            ValueRow { visible: root.card !== null && root.card.address !== ""; value: root.card ? root.card.address : ""; onCopy: root.copyText(root.card.address) }
            Section { title: Fili.tr("Birthday"); visible: root.card !== null && root.card.birthday !== "" }
            ValueRow { visible: root.card !== null && root.card.birthday !== ""; value: root.card ? root.birthdayText(root.card.birthday) : ""; copyable: false }
            Section { title: Fili.tr("Note"); visible: root.card !== null && root.card.note !== "" }
            Text {
                width: parent.width
                visible: root.card !== null && root.card.note !== ""
                leftPadding: FiliTheme.space2
                text: root.card ? root.card.note : ""
                wrapMode: Text.Wrap
                textFormat: Text.PlainText
                font.family: FiliTheme.font
                font.pixelSize: FiliTheme.size
                color: FiliTheme.text
            }

            // ---- The applications that know this person ---------------------------------------------------------------
            Section { title: Fili.tr("In your applications"); visible: root.card !== null }
            Repeater {
                model: root.card ? root.card.rows : []
                ValueRow {
                    required property var modelData
                    value: [modelData.label, modelData.account && modelData.account !== modelData.label ? modelData.account : ""].filter(x => x).join(" · ")
                    from: [modelData.name !== "" && root.card && modelData.name !== root.card.name ? Fili.tr("as “%1”").replace("%1", modelData.name) : "",
                           modelData.seen ? root.ago(modelData.seen) : ""].filter(x => x).join(" · ")
                    actionLabel: modelData.canOpen ? Fili.tr("Show") : ""
                    extraLabel: root.card && root.card.rows.length > 1 ? Fili.tr("Separate") : ""
                    copyable: false
                    onAct: root.openRow(modelData.index)
                    onExtra: root.separate(modelData.index)
                }
            }
        }
    }
    FiliScrollBar { flick: flick; visible: flick.visible; anchors { top: flick.top; bottom: flick.bottom; right: flick.right } }

    // A section title: small capitals, tracked out, muted (like the sidebar's)
    component Section: Text {
        property string title
        width: parent ? parent.width : 0
        topPadding: FiliTheme.space2
        text: title.toUpperCase()
        font.family: FiliTheme.font
        font.pixelSize: FiliTheme.sizeLabel
        font.weight: FiliTheme.weightAccent
        font.letterSpacing: 1.4
        color: FiliTheme.muted
    }

    // One value: the value over where it came from, a button for its action and Copy on the right, shown under the pointer
    component ValueRow: Rectangle {
        id: line
        property string value
        property string from
        property bool mono: false
        property string actionLabel
        property bool copyable: true
        property string extraLabel
        signal extra()
        signal act()
        signal copy()
        width: parent ? parent.width : 0
        height: Math.max(44, valueColumn.implicitHeight + 2 * FiliTheme.space2)
        radius: FiliTheme.radiusControl
        color: lineArea.containsMouse ? FiliTheme.hoverFill : "transparent"
        MouseArea { id: lineArea; anchors.fill: parent; hoverEnabled: true; onDoubleClicked: line.copyable ? line.copy() : line.act() }
        Column {
            id: valueColumn
            anchors { left: parent.left; leftMargin: FiliTheme.space2; right: buttons.left; rightMargin: FiliTheme.space2; verticalCenter: parent.verticalCenter }
            spacing: 2
            Text {
                width: parent.width
                text: line.value
                wrapMode: Text.WrapAnywhere
                textFormat: Text.PlainText
                font.family: line.mono ? FiliTheme.mono : FiliTheme.font
                font.pixelSize: FiliTheme.size
                color: FiliTheme.text
            }
            Text {
                width: parent.width
                visible: text !== ""
                text: line.from
                wrapMode: Text.Wrap
                textFormat: Text.PlainText
                font.family: FiliTheme.font
                font.pixelSize: FiliTheme.sizeSmall
                color: FiliTheme.textSecondary
            }
        }
        Row {
            id: buttons
            anchors { right: parent.right; rightMargin: FiliTheme.space2; verticalCenter: parent.verticalCenter }
            spacing: FiliTheme.space1
            // Always there for the keyboard; faint until the pointer is on the line
            opacity: lineArea.containsMouse || activeFocus ? 1 : 0.55
            FiliButton { visible: line.extraLabel !== ""; label: line.extraLabel; onClicked: line.extra() }
            FiliButton { visible: line.actionLabel !== ""; label: line.actionLabel; onClicked: line.act() }
            FiliIconButton { visible: line.copyable; name: "copy"; tip: Fili.tr("Copy"); onClicked: line.copy() }
        }
    }
}
