// Who wrote it (spec 4.2): author stone, name, mono fingerprint. Driven by the core author {kind, label, key?, fingerprint?, name?}.
// Anonymous has no fingerprint. The accessible name is the core label ("uid 3fa2c1d4e5f6", "Mira (3fa2c1d4e5f6)", "Anonymous").
import QtQuick
import QtQuick.Layouts
import "../theme"
import "../js/Format.js" as F

RowLayout {
    id: badge
    property var author: null
    property bool mine: false                     // your own anonymous post must not read as someone else's: the name says so
    property color color: Tokens.t.fg
    readonly property string mode: F.authorMode(author)
    readonly property bool aliased: mode === "alias" || mode === "aliasUid"
    readonly property string who: mode === "anonymous" ? (mine ? "Anonymous (yours on this device)" : "Anonymous") : aliased ? (author.name || F.authorLabel(author)) : "uid"
    // Spec: "3fa2…" (4 characters and an ellipsis). Aliases wrap it in brackets, as the core label does.
    readonly property string mark: mode === "anonymous" || !author || !author.fingerprint ? ""
        : aliased ? "(" + F.short(author.fingerprint, 4) + ")" : F.short(author.fingerprint, 4)

    spacing: Tokens.space.sm
    Accessible.role: Accessible.StaticText
    Accessible.name: mode === "anonymous" && mine ? who : F.authorLabel(author)

    StoneGlyph { kind: badge.mode === "anonymous" ? "anon" : badge.mode; Layout.alignment: Qt.AlignVCenter }
    Text {
        text: badge.who
        color: badge.color
        font.pixelSize: Tokens.sizes.small
        font.weight: Font.Medium
        elide: Text.ElideRight
        Layout.maximumWidth: Tokens.px(300)
        Accessible.ignored: true
    }
    Text {
        visible: badge.mark !== ""
        text: badge.mark
        color: Tokens.t.muted
        font.family: Tokens.mono
        font.pixelSize: Tokens.sizes.small
        Accessible.ignored: true
    }
}
