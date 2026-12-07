// Several people who may be one person, side by side: what each one has, why they are proposed, and what to do (merge them,
// say they are different people). Used for the suggestions of the book and for the people the user selected by hand.
import QtQuick
import Fili.Rolodex
import Fili.UI

Item {
    id: root
    // [{uid, name, emails, phones}]
    property var people: []
    property string reason: ""
    // The suggestions of the book can be refused; a selection made by hand cannot (nothing was proposed)
    property bool refusable: true
    // The people to act on: with more than two, the user chooses which ones are the same person; the others stay as they are
    property var chosen: []
    readonly property bool choosing: refusable && people.length > 2
    onPeopleChanged: chosen = people.map(p => p.uid)
    function toggle(uid) {
        const i = chosen.indexOf(uid);
        chosen = i >= 0 ? chosen.filter(u => u !== uid) : chosen.concat([uid]);
    }
    signal merge()
    signal refuse()

    Flickable {
        id: flick
        anchors.fill: parent
        clip: true
        contentHeight: body.implicitHeight + 2 * FiliTheme.space6
        boundsBehavior: Flickable.StopAtBounds
        KineticScroll {}
        Column {
            id: body
            width: Math.min(flick.width - 2 * FiliTheme.space6, 760)
            x: Math.max(FiliTheme.space6, (flick.width - width) / 2)
            y: FiliTheme.space6
            spacing: FiliTheme.space4
            Text {
                width: parent.width
                text: root.people.length > 2 ? Fili.tr("%1 people who may be one person").replace("%1", root.people.length) : Fili.tr("Two people who may be one person")
                wrapMode: Text.Wrap
                font.family: FiliTheme.font
                font.pixelSize: FiliTheme.sizeTitle
                font.weight: FiliTheme.weightAccent
                color: FiliTheme.text
            }
            Text {
                width: parent.width
                visible: text !== ""
                text: root.reason
                wrapMode: Text.Wrap
                font.family: FiliTheme.font
                font.pixelSize: FiliTheme.sizeList
                color: FiliTheme.textSecondary
            }
            Text {
                width: parent.width
                visible: root.choosing
                text: Fili.tr("Tick the people who are the same person: the others stay as they are, for another merge.")
                wrapMode: Text.Wrap
                font.family: FiliTheme.font
                font.pixelSize: FiliTheme.sizeList
                color: FiliTheme.textSecondary
            }
            Flow {
                width: parent.width
                spacing: FiliTheme.space2
                FiliButton {
                    label: root.choosing ? Fili.tr("Merge the %1 ticked").replace("%1", root.chosen.length) : Fili.tr("Merge")
                    iconName: "check"
                    filled: true
                    enabledState: root.chosen.length >= 2
                    onClicked: root.merge()
                }
                FiliButton {
                    visible: root.refusable
                    label: root.choosing ? Fili.tr("The %1 ticked are different people").replace("%1", root.chosen.length) : Fili.tr("Not the same person")
                    enabledState: root.chosen.length >= 2
                    onClicked: root.refuse()
                }
            }
            // One tile per person, the whole text of each address and number (it wraps, never cut off)
            Flow {
                width: parent.width
                spacing: FiliTheme.space3
                Repeater {
                    model: root.people.slice(0, 6)
                    Rectangle {
                        id: tile
                        required property var modelData
                        readonly property bool on: root.chosen.includes(modelData.uid)
                        width: Math.max(260, Math.min(420, (body.width - FiliTheme.space3) / Math.min(root.people.length, 2)))
                        height: col.implicitHeight + 2 * FiliTheme.space3
                        radius: FiliTheme.radiusControl
                        color: root.choosing && !on ? "transparent" : FiliTheme.surface
                        border.width: FiliTheme.borderWidth
                        border.color: root.choosing && on ? FiliTheme.accentColor : FiliTheme.border
                        opacity: root.choosing && !on ? 0.6 : 1
                        MouseArea { anchors.fill: parent; enabled: root.choosing; onClicked: root.toggle(tile.modelData.uid) }
                        Column {
                            id: col
                            x: FiliTheme.space3
                            y: FiliTheme.space3
                            width: parent.width - 2 * FiliTheme.space3
                            spacing: FiliTheme.space2
                            Row {
                                width: parent.width
                                spacing: FiliTheme.space2
                                FiliCheckBox {
                                    id: box
                                    visible: root.choosing
                                    anchors.verticalCenter: av.verticalCenter
                                    checked: tile.on
                                    onToggled: root.toggle(tile.modelData.uid)
                                    Accessible.name: tile.modelData.name
                                }
                                FiliAvatar { id: av; size: 32; name: tile.modelData.name; source: tile.modelData.photo ? "file://" + encodeURI(tile.modelData.photo) : "" }
                                Text {
                                    width: col.width - av.width - (box.visible ? box.width + FiliTheme.space2 : 0) - FiliTheme.space2
                                    anchors.verticalCenter: av.verticalCenter
                                    text: tile.modelData.name
                                    wrapMode: Text.WrapAnywhere
                                    textFormat: Text.PlainText
                                    font.family: FiliTheme.font
                                    font.pixelSize: FiliTheme.size
                                    font.weight: FiliTheme.weightAccent
                                    color: FiliTheme.text
                                }
                            }
                            Repeater {
                                model: tile.modelData.emails.concat(tile.modelData.phones)
                                Text {
                                    required property string modelData
                                    width: col.width
                                    text: modelData
                                    wrapMode: Text.WrapAnywhere
                                    textFormat: Text.PlainText
                                    font.family: FiliTheme.mono
                                    font.pixelSize: FiliTheme.sizeSmall
                                    color: FiliTheme.text
                                }
                            }
                            Text {
                                width: col.width
                                visible: text !== ""
                                text: [tile.modelData.org, (tile.modelData.from || (tile.modelData.sources || []).map(x => x.label)).join(", ")].filter(x => x).join(" · ")
                                wrapMode: Text.Wrap
                                textFormat: Text.PlainText
                                font.family: FiliTheme.font
                                font.pixelSize: FiliTheme.sizeSmall
                                color: FiliTheme.textSecondary
                            }
                        }
                    }
                }
            }
            Text {
                width: parent.width
                visible: root.people.length > 6
                text: Fili.tr("and %1 more").replace("%1", root.people.length - 6) + " · " + Fili.tr("They become one card: check that they are one person.")
                wrapMode: Text.Wrap
                font.family: FiliTheme.font
                font.pixelSize: FiliTheme.sizeList
                color: FiliTheme.danger
            }
            Text {
                width: parent.width
                text: Fili.tr("A merge is remembered and can be taken back with Ctrl+Z.")
                wrapMode: Text.Wrap
                font.family: FiliTheme.font
                font.pixelSize: FiliTheme.sizeSmall
                color: FiliTheme.muted
            }
        }
    }
    FiliScrollBar { flick: flick; anchors { top: flick.top; bottom: flick.bottom; right: flick.right } }
}
