pragma Singleton
// Cairn design tokens (docs/ui-direction.md sections 1 to 5). The only file that spells out a colour or a size.
// Role names follow Pukaar's tokensOf(). Contrast values are in the spec table; re-check them if a colour changes.
import QtQuick

QtObject {
    id: root

    // "system" | "light" | "dark". Settings writes these two.
    property string scheme: "system"
    property bool reduceMotion: false
    readonly property bool dark: scheme === "system" ? Application.styleHints.colorScheme === Qt.Dark : scheme === "dark"

    function fade(hex, a) { var c = Qt.color(hex); return Qt.rgba(c.r, c.g, c.b, a) }
    function wash(hex, over, a) { return Qt.tint(over, fade(hex, a === undefined ? 0.16 : a)) }

    // One scheme from its base roles. Chips and banners: hue text on wash(hue, card, 0.16).
    function tokensOf(c) {
        var s2 = Qt.color(c.s2)
        var tone = function (hex) { var bg = wash(hex, s2); return { fg: hex, bg: bg, bd: bg, edge: hex } }
        return {
            page: c.bg, well: c.s1, card: c.s2, hover: c.s3, btn: c.s3, field: c.bg,
            bd: c.border, ctlBd: c.ctlBd,
            fg: c.t1, muted: c.t2, ph: c.t3, disabled: c.t3,
            accent: c.accent, focus: c.accent,
            primary: c.fill, primaryHover: Qt.tint(Qt.color(c.fill), fade("#ffffff", 0.12)), onPrimary: c.ink, ink: c.ink,
            lapis: tone(c.lapis), ok: tone(c.ok), warn: tone(c.warn), danger: tone(c.danger),
            ornament: fade(c.gold, c.ornA), tipBg: c.s3, tipFg: c.t1, tipBd: c.border,
            scrim: c.scrim, shadow: c.shadow
        }
    }
    readonly property var darkTokens: tokensOf({
        bg: "#121218", s1: "#18181F", s2: "#1E1E27", s3: "#2A2A35", border: "#3A3A47", ctlBd: "#6E6A78",
        t1: "#F2EEE4", t2: "#B4AFA3", t3: "#948F85", accent: "#D4B26A", fill: "#D4B26A", ink: "#16140F",
        lapis: "#93A9EC", ok: "#7FCB9B", warn: "#EFA65C", danger: "#F0808C",
        gold: "#D4B26A", ornA: 0.22, scrim: "#99000000", shadow: "#80000000"
    })
    readonly property var lightTokens: tokensOf({
        bg: "#F6F3EC", s1: "#FBF9F4", s2: "#FFFFFF", s3: "#ECE7DC", border: "#D9D2C3", ctlBd: "#8C8679",
        t1: "#1B1A22", t2: "#55515E", t3: "#69656F", accent: "#7A5C14", fill: "#C9A44E", ink: "#16140F",
        lapis: "#2F4FA8", ok: "#1D6F47", warn: "#8A5300", danger: "#B3263A",
        gold: "#C9A44E", ornA: 0.30, scrim: "#66000000", shadow: "#2E000000"
    })
    readonly property var t: dark ? darkTokens : lightTokens

    // Space (4-grid), corner radii (stones are the only full curves), fixed sizes.
    readonly property var space: ({ xs: 4, sm: 8, md: 12, lg: 16, xl: 24, xxl: 32, x3: 48, x4: 64 })
    readonly property var radii: ({ card: 6, ctl: 4, chip: 3, dialog: 8 })
    readonly property var size: ({ column: 720, boards: 880, rail: 220, railIcon: 56, railRow: 40, hit: 32, railBreak: 1000, wideBreak: 1100 })

    // Type: px(n) is the designed size at Basecamp's own 13 pt system font, and grows with a larger
    // system font. It never shrinks (Basecamp's 13 made px(14) = 13 before): body stays 14, chips 12.
    readonly property real baseSize: systemFont.font.pointSize > 0 ? systemFont.font.pointSize : 13
    function px(n) { return n * Math.max(1, baseSize / 13) }
    readonly property var sizes: ({ cap: px(12), small: px(13), body: px(14), lead: px(16), h3: px(18), h2: px(22), h1: px(30), hero: px(40) })
    readonly property FontMetrics systemFont: FontMetrics {}

    // The first installed family wins. Qt has no CSS fallback list. Serif never goes below 18 px.
    function pick(names) {
        var have = Qt.fontFamilies()
        for (var i = 0; i < names.length; i++)
            if (have.indexOf(names[i]) >= 0) return names[i]
        return names[names.length - 1]
    }
    readonly property string serif: pick(["Iowan Old Style", "Hoefler Text", "Baskerville", "Noto Serif", "DejaVu Serif", "Liberation Serif", "Georgia"])
    readonly property string sans: systemFont.font.family
    readonly property string mono: "monospace"

    // Durations in ms, 0 under Reduce motion. Page change and fade-in use slow and base.
    readonly property var motion: ({ fast: reduceMotion ? 0 : 120, base: reduceMotion ? 0 : 160, slow: reduceMotion ? 0 : 220,
                                     ease: Easing.OutCubic, loop: reduceMotion ? 0 : 1200 })
}
