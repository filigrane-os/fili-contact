// The editor of a person: what the user writes down (name, organization, addresses, numbers, address, birthday, note). The
// values the applications give stay on the card; what is written here is added to them, and the name written here wins.
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import Fili.Rolodex
import Fili.UI

FiliDialog {
    id: dlg
    // The person being edited ("" for a new one)
    property string uid: ""
    property string problem: ""
    // The picture: the path of a file (the one just chosen, or the copy kept), empty for none
    property string photo: ""
    signal saved(string uid, string fields)
    title: uid === "" ? Fili.tr("New person") : Fili.tr("Edit person")
    confirmLabel: Fili.tr("Save")
    cardWidth: 520

    function create() {
        uid = "";
        fill({ name: "", org: "", address: "", birthday: "", note: "", photo: "", emails: [], phones: [] });
    }
    // `card` is a card of the book: the form starts from what the user wrote for it; its name when nothing was written
    function edit(card) {
        uid = card.uid;
        const m = card.mine;
        fill({ name: m.name || card.name, org: m.org, address: m.address, birthday: m.birthday, note: m.note, photo: m.photo || "", emails: m.emails, phones: m.phones });
    }
    function fill(v) {
        problem = "";
        nameField.text = v.name;
        orgField.text = v.org;
        emailsField.text = v.emails.join(", ");
        phonesField.text = v.phones.join(", ");
        addressField.text = v.address;
        birthdayField.text = v.birthday;
        noteArea.text = v.note;
        photo = v.photo;
        open();
        nameField.focusField();
    }
    function list(text) { return text.split(/[,;\n]/).map(s => s.trim()).filter(s => s !== ""); }
    function fields() {
        return JSON.stringify({ name: nameField.text.trim(), org: orgField.text.trim(), address: addressField.text.trim(), birthday: birthdayField.text.trim(),
                                note: noteArea.text.trim(), photo: photo, emails: list(emailsField.text), phones: list(phonesField.text) });
    }
    onAccepted: saved(uid, fields())
    // The Enter of the note adds a line, it does not save
    Keys.onReturnPressed: event => { if (!noteArea.activeFocus) accept(); }
    Keys.onEnterPressed: event => { if (!noteArea.activeFocus) accept(); }

    FileDialog {
        id: photoDialog
        title: Fili.tr("Choose a photo")
        nameFilters: [Fili.tr("Pictures") + " (*.png *.jpg *.jpeg *.webp *.gif *.bmp)"]
        onAccepted: dlg.photo = selectedFile.toString().replace("file://", "").split("/").map(decodeURIComponent).join("/")
    }

    component Label: Text {
        width: 96
        horizontalAlignment: Text.AlignRight
        font.family: FiliTheme.font
        font.pixelSize: FiliTheme.size
        color: FiliTheme.muted
    }
    // A label and a one-line field
    component Field: Row {
        property string label
        property alias text: input.text
        property string placeholder
        function focusField() { input.focusField(); }
        width: parent ? parent.width : 0
        spacing: FiliTheme.space3
        Label { text: parent.label; height: 34; verticalAlignment: Text.AlignVCenter }
        FiliTextField { id: input; width: parent.width - 96 - FiliTheme.space3; placeholder: parent.placeholder }
    }

    Column {
        width: parent.width
        spacing: FiliTheme.space3
        Row {
            width: parent.width
            spacing: FiliTheme.space3
            Label { text: Fili.tr("Photo"); height: 48; verticalAlignment: Text.AlignVCenter }
            FiliAvatar { id: preview; size: 48; name: nameField.text; source: dlg.photo !== "" ? "file://" + encodeURI(dlg.photo) : "" }
            Column {
                anchors.verticalCenter: preview.verticalCenter
                spacing: FiliTheme.space1
                FiliButton { label: dlg.photo === "" ? Fili.tr("Choose…") : Fili.tr("Change…"); onClicked: photoDialog.open() }
                FiliButton { visible: dlg.photo !== ""; label: Fili.tr("Remove"); onClicked: dlg.photo = "" }
            }
        }
        Field { id: nameField; label: Fili.tr("Name") }
        Field { id: orgField; label: Fili.tr("Organization") }
        Field { id: emailsField; label: Fili.tr("E-mail"); placeholder: Fili.tr("Several: separate them with commas") }
        Field { id: phonesField; label: Fili.tr("Phone"); placeholder: Fili.tr("Several: separate them with commas") }
        Field { id: addressField; label: Fili.tr("Address") }
        Field { id: birthdayField; label: Fili.tr("Birthday"); placeholder: "1990-01-31" }
        Row {
            width: parent.width
            spacing: FiliTheme.space3
            Label { text: Fili.tr("Note"); height: 34; verticalAlignment: Text.AlignVCenter }
            Rectangle {
                width: parent.width - 96 - FiliTheme.space3
                height: 84
                radius: FiliTheme.radiusControl
                color: FiliTheme.surface
                border.width: FiliTheme.borderWidth
                border.color: noteArea.activeFocus ? FiliTheme.accentColor : FiliTheme.border
                Flickable {
                    id: noteFlick
                    anchors { fill: parent; margins: FiliTheme.space2 }
                    clip: true
                    contentHeight: noteArea.implicitHeight
                    boundsBehavior: Flickable.StopAtBounds
                    KineticScroll {}
                    TextArea {
                        id: noteArea
                        width: noteFlick.width
                        padding: 0
                        wrapMode: TextEdit.Wrap
                        font.family: FiliTheme.font
                        font.pixelSize: FiliTheme.size
                        color: FiliTheme.text
                        selectionColor: FiliTheme.accentColor
                        background: null
                    }
                }
                FiliScrollBar { flick: noteFlick; anchors { top: noteFlick.top; bottom: noteFlick.bottom; right: parent.right } }
            }
        }
        Text {
            width: parent.width
            visible: dlg.problem !== ""
            text: dlg.problem
            wrapMode: Text.Wrap
            font.family: FiliTheme.font
            font.pixelSize: FiliTheme.sizeList
            color: FiliTheme.danger
        }
    }
}
