# 07. Cairn UI direction (Royal minimalism, QML only)

Status: direction for builders. Mode: **Operate** (a forum people read and post in), so ambition shows as precision and restraint. Inferred from the brief, CLAUDE.md, arch 7.1–7.5, `forum.rs`/`lib.rs` shapes and Pukaar tokens. No interview was possible (subagent). Assumptions are marked (A).

**Thesis: "the building is square, the stones are round."** Every frame, rule, button and field is rectilinear and quiet: small radii, hairlines, ivory on ink. The only round, organic shapes are the stones, and a stone always means something (a post, an author mode, a pile). Gold is rare: the primary action, focus, and ornament. Status colours never touch ornament.

## 1. Colour tokens (contrast-checked, WCAG 2.x, checked with a local contrast script)

Same role names as Pukaar `tokensOf()` so its `Frame*`, `StatusChip`, `Icon` drop in. Chips and banners use Pukaar `wash(hue, card, 0.16)` as fill and the hue as text.

| Role | Dark | Light | Use |
|---|---|---|---|
| page `bg` | `#121218` ink | `#F6F3EC` parchment | window |
| well `s1` | `#18181F` | `#FBF9F4` | rail, docked composer |
| card `s2` | `#1E1E27` | `#FFFFFF` | post, row, dialog |
| hover/btn `s3` | `#2A2A35` | `#ECE7DC` | control fill, hover |
| border | `#3A3A47` | `#D9D2C3` | hairlines (decorative only) |
| ctlBd | `#6E6A78` | `#8C8679` | field/button edge, 3.15 / 3.62 vs card (≥3:1 UI) |
| fg `t1` | `#F2EEE4` ivory | `#1B1A22` ink | text, 14.3 / 17.3 on card |
| muted `t2` | `#B4AFA3` | `#55515E` | secondary, 7.6 / 7.7 |
| ph `t3` | `#948F85` | `#69656F` | meta, placeholder, 5.1 / 5.7 on card, 4.4/4.6 on s3 (no t3 on s3 below 18px) |
| accent (gold text, focus) | `#D4B26A` | `#7A5C14` | links, focus ring, selected, 8.2 / 6.2 |
| primary fill | `#D4B26A` | `#C9A44E` | primary button, label `ink #16140F` 9.1 / 7.8 |
| lapis (in flight, info) | `#93A9EC` | `#2F4FA8` | Preparing/Queued/Sending, syncing, 7.2 / 7.5 |
| ok (verdigris) | `#7FCB9B` | `#1D6F47` | Sent, On the network, 8.6 / 6.2 |
| warn (amber) | `#EFA65C` | `#8A5300` | offline, waiting for membership, 8.1 / 6.3 |
| danger (carmine) | `#F0808C` | `#B3263A` | failed, refused, destructive, 6.4 / 6.5 |
| ornament | gold at 22% | gold at 30% | motifs only, never carries meaning alone |

Rules: gold never appears in a banner or chip (amber owns warnings). Every hue above passes 4.5:1 as text on page, card and s3. If any value changes, re-run the contrast check. Scheme follows `Application.styleHints.colorScheme` live, plus a Settings override (System/Light/Dark). Theme, Reduce motion, the collapsed rail and the last posting mode of each board are saved by the core (`prefs_get` / `prefs_set`, prefs.json) and come back on the next start. Settings also lists muted authors with [Unmute].

## 2. Type

Qt has no CSS fallback list, so `Tokens` picks the first installed family once: `Qt.fontFamilies().indexOf(name) >= 0`.
- **Display serif** (titles, board names, wordmark, onboarding): `Iowan Old Style` → `Hoefler Text` → `Baskerville` (macOS) → `Noto Serif` → `DejaVu Serif` → `Liberation Serif` (Linux) → `Georgia`. No bundling by default.
- **Body sans**: the host default (`FontMetrics` family, as Pukaar), so Cairn sits inside Basecamp.
- **Mono** (fingerprints, ids): `"monospace"` (Qt resolves Menlo / DejaVu Sans Mono).
- Optional bundle (A): **Cinzel Regular** (OFL, about 60 KB), for the wordmark and small-caps eyebrows only. Load it with `FontLoader` from `src/fonts/`. Step 0 must show that `src/` ships beyond Main.qml. Else use serif small caps (`font.capitalization: Font.SmallCaps`, letterSpacing 1.2).

Scale (Pukaar `px(n) = baseSize * n / 14`, so it follows the system font size):
| token | px | face/weight | where |
|---|---|---|---|
| cap | 12 | sans 500, +0.6 tracking, small caps | eyebrows, chip text |
| small | 13 | sans 400 | meta (author, time) |
| body | 14 | sans 400, lineHeight 1.5 | post text, max 68 ch |
| lead | 16 | sans 400 | onboarding copy, empty-state line |
| h3 | 18 | serif 600 | thread title in lists |
| h2 | 22 | serif 600 | page title, thread title on Thread |
| h1 | 30 | serif 500 | Board plaque, onboarding step |
| hero | 40 | serif 400 | Welcome only |
Serif never below 18 px. Numbers in counters use `font.features: {"tnum": 1}` (A: Qt 6.6 or later, else skip).

## 3. Spacing, radius, size

- Space (4-grid): `xs 4, sm 8, md 12, lg 16, xl 24, xxl 32, x3 48, x4 64`. Lists: row padding `lg`, gap between rows `sm`. Page side margin `xl` (`xxl` ≥1100 px).
- Reading column: Thread and Composer content max **720 px**, centred. Board list max 880 px. Space around the column is the "generous quiet", not filler panels.
- Radius (sharper than Pukaar): `card 6, ctl 4, chip 3, dialog 8`. Stones are the only full curves.
- Rail: 220 px expanded / 56 px icon rail below 1000 px (Pukaar logic, `Settings` remembered). Hit targets ≥ 32 px desktop, rail rows 40 px. Hairline = 1 px `border`.

## 4. The royal motif system (Shape + PathSvg / Canvas only, no images)

Each motif lives in `components/Motif*.qml`, take `color` (default ornament token) and `size`, set `Accessible.ignored: true` and use `preferredRendererType: Shape.CurveRenderer`. Patterns render once to a `Canvas` (`renderStrategy: Canvas.Cooperative`, cached with `layer.enabled`). They never render per frame.

1. **Cairn mark** (`MotifCairn`): 4 stacked stones, each a squashed superellipse (PathSvg with 4 cubic arcs, widths 1.0/0.82/0.62/0.42, slight ±3° tilt each, 2 px gaps). Variants: `count` 1–5, `open: true` draws the top stone as a dashed outline ("add yours"). Where: wordmark in rail (20 px), Welcome hero (120 px), empty states (64 px, open top), unlock screen. Never in lists.
2. **Author stone** (`StoneGlyph`, 12 px, left of the author label): Uid = filled stone, Alias = stone with a 1.5 px ring, Alias + uid = ring + centre dot, Anonymous = hollow dashed stone. Always paired with the text label (`uid 3fa2…`, `Mira (3fa2…)`, `Anonymous`). The only motif that encodes data, and it is redundant by design.
3. **Lozenge rule** (`MotifRule`): hairline, centred 6 px diamond, 24 px gap each side. Where: under the thread root (separates the first stone from the pile), between onboarding steps. One per visible region, max. Not on Settings: finish check 6 wins, a plain hairline separates its groups.
4. **Plaque corners** (`MotifPlaque`): four 10 px L-shaped corner ticks around a title, no box. Where: Board header name, onboarding step card. Never on posts, and not in dialogs: the Composer mode picker marks its selected card with the gold ring alone.
5. **Khatam lattice** (`MotifLattice`, Canvas): An 8-point star tessellation with a 48 px cell. The stroke is 0.5 px of `fg` at 4% (dark) or 6% (light). A radial mask fades it out toward the content. Where: Onboarding backdrop, Unlock, large empty states only. Never behind dense text, lists or dialogs. Never animated.
6. **Plumb lines** (thread tree, `ReplyRow`): 1 px vertical `border` line per depth level, with a 4 px lozenge where a reply branches. Functional ornament: it is the reply tree.

Must not:
- Decorate errors, outbox rows, Network counters, Settings fields, dialogs or post bodies.
- Use status colours on motifs, or animate patterns.
- Put the lattice and the plaque in one screen region.
- Add crowns, crests, heraldry or any emblem. Use abstract geometry only.

## 5. Motion

- Tokens from Pukaar: `fast 120, base 160, slow 220`, `Easing.OutCubic`. Colour/hover/press 120–160 ms only.
- Page push/pop (`StackView`): 220 ms opacity 0→1 + y 8→0. No horizontal sweeps.
- New posts from the poller: fade in 160 ms at their place. Never reorder or scroll the list under the reader. For a reader who is up the list, show a "3 new replies ↓" pill instead.
- Pending/mining indicator: `StoneSettle`. Three 6 px stones drop 2 px onto each other in a 1.2 s loop. An invisible item stops its loop. Spinners only in the Connecting banner.
- `Settings → Reduce motion` (A: Qt has no reliable system hint) sets all durations to 0 and freezes loops. Nothing depends on timing (7.5).

## 6. Page sketches (rail on the left on every page except Onboarding/Unlock)

Shell: `[rail] | [banner slot, 0–1 banner] / [breadcrumb + page]`. Breadcrumb `Boards › Rust help › Thread title`, Esc/Back goes up one.

**Onboarding (first account)**, 5 steps, one at a time, lattice backdrop, 560 px column:
```
             ◇ cairn mark (120)
        Cairn                                  (hero serif)
        A forum where every post is a stone.   (lead, t2)
        Add yours with your name, a nickname, or none.
        ─────────── ◇ ───────────
        [ Begin ]                      Restore from backup
   step 2  ⌜ Name this account ⌝  [ Account name____ ]  "Only on this device."
   step 3  How posting works: 3 small cards = the 3 modes (same copy as Composer)
   step 4  Fresh key: (•) Every board  ( ) Every thread  ( ) Every 7 days  ( ) Never
           "A new key stops others linking your posts across boards."
   step 5  Backup (password ≥8) and app lock, both "Skip for now"
        ● ● ○ ○ ○  step dots (text "Step 2 of 5" for screen readers)   [Back] [Continue]
```

**Boards**
```
 Boards                                  [Open by id] [+ New board]
 ─────────────────────────────────────────────────────────────────
 Rust help                     ◦ 42 threads · active 5 min ago   >
 Ask anything about the core. (t2, 1 line)
 Logos testnet 0.4             ◦ 9 threads · active 2 h ago      >
```
Rows sorted most active first (core order). Pending board creation shows as a row with `StoneSettle` + "Preparing".
**Board (thread list)**
```
 Boards › Rust help
   ⌜ Rust help ⌝  (h1 serif)  Ask anything about the core.   PoW floor: low
   [Active | New]                                       [+ New thread]
 ───────────────────────────────────────────────────────────────────────
 How do I rotate keys?                                  12 replies
 ● Mira (3fa2…) · 2 h · last reply 5 min                 [Sending ↗]
 "I set per-board but…"  (preview, 2 lines, t2)
 ─────────
 [hidden by moderator] / [muted author] rows collapse to one muted line + Show
```
**Thread (reply tree, depth cap)**
```
 Boards › Rust help › How do I rotate keys?
 How do I rotate keys?                   (h2 serif, 720 col)
 ● Mira (3fa2…) · 2 h · edited
 Root post body…                                         [⋯ Edit Retract Mute]
 ─────────── ◇ ───────────   12 replies
 │ ○ Anonymous · 1 h                       [Reply]
 │ Reply text…
 │ ├ ● uid 9c01… · 40 min
 │ │ Nested reply…
 │ │ │ ┊ depth ≥ 4: no more indent, shows "↳ replying to uid 9c01…: first 60 chars"
 ⚠ "Older posts appear as other members come online." (parent_missing)
 ┌ docked composer (s1) ─────────────────────────────────────────────┐
 │ Replying to uid 9c01…  ×      [mode: As you ▾]   Ctrl+Enter [Post]│
 └───────────────────────────────────────────────────────────────────┘
```
Depth cap: indent 24 px per level up to **depth 3** (core gives unbounded `depth`). Deeper replies stay at level 3 with the "replying to" quote. Long threads: flat ListView, `depth` from core drives indent, no nested views.

**Composer** (the New thread dialog. A reply uses the docked version.)
```
 New thread in Rust help                                  [×]
 [ Title__________________________________ ] 0/200
 [ Text (multi-line) _______________________ ] 0/6000
 Post as
 ⌜ ● As you      ⌝  ( ◎ Under a name )  ( ○ Anonymous )
   Signed by this account. People can see that your posts
   in this board come from the same key.
   Alias: [ Name___ ] 0/40  [ ] Also show my key fingerprint
   Anonymous: "No name and no key. Nobody can link this post to
   you or to your other posts. You cannot edit it later. The node
   you connect through can still see your network address."
 Account: [ Personal ▾ ]                Draft saved · [Cancel] [Post]
```
Picker is a radio group (arrow keys move, Space selects), selected card gets the gold ring (no plaque corners: no ornament in dialogs). The privacy note changes with the mode, always visible, never a tooltip.
**Outbox**
```
 Outbox                                    Pending 3 · Failed 1 · Sent today 8
 ── Needs you ──
 ✕ Refused: text too long for this board            [Edit] [Discard]
 ✕ Failed: network error · tries 3 · retry in 40 s  [Retry now] [Edit]
 ── In progress ──
 ⋯ Preparing (proof of work) "Re: rotation"  StoneSettle
 ↗ Sending  "How do I rotate keys?"
 ── Sent in last 24 h ──   ✓ On the network · open >
```

**Accounts and rotation**
```
 Accounts                                  [+ New] [Import backup] [Export]
 ● Personal   id 3fa2c1…  key #4   New key: every board   [Rotate now] [⋯ Rename]
 ● Work       id 77b0e9…  key #1   New key: never
 Rotate now → ConfirmDialog: "Your next posts use a new key. Old posts keep the old one."
```

**Network status**
```
 Network          ● Connected · logos.dev · last message 12 s ago
 Delivery link   connected      Storage  ok        Peers  not reported by Delivery
 Catching up     ━━━━━━━━━━━━━━──────── 120 new posts
 Queue           3 waiting to send
 Counters (tnum) sent 41 · received 380 · from storage 120 · deferred 2
 ▸ Dropped (8): bad signature 1 · bad proof of work 2 · wrong topic 5   (collapsed)
 Last errors     send: …  storage: …   (plain text, selectable, Copy)
```

**Settings**: one column, labels left (200 px), controls right. Each group has a plain 1 px hairline header (no ornament):
- Appearance: theme, reduce motion.
- Network: preset with the notice "Restart Cairn to apply", Core/Edge, mix, bandwidth.
- Posting: PoW floor, default mode.
- Show: anonymous posts, moderated posts.
- Security: app lock, backup.

## 7. States catalogue (icon + text always, never colour alone)

| State | Where | Look | Copy |
|---|---|---|---|
| Empty | Boards, Board, Thread | `MotifCairn open` 64 px, lead line, one primary button | "No threads yet. Start the pile." [New thread] |
| Loading (first fetch) | page | 3 skeleton rows in `s3`, no shimmer. After 2 s add "Still loading…" | |
| Connecting | banner, lapis, spinner | posting still enabled | "Connecting to the Logos network… You can still post. Your post goes out after the connection opens." |
| Catching up | 2 px lapis bar under banner slot + count | not blocking | "Catching up: 120 new posts" |
| Offline | amber banner, `warn` icon, "Details" → Network | | "Offline. Your posts are saved. They go out after you reconnect." |
| Needs membership | amber banner + guide link, outbox rows "Waiting for membership" | | per 7.3 |
| Pending: Preparing (mining) / Queued / Sending | lapis chip + `StoneSettle`, on the post and in Outbox | The post shows in place at full contrast. Only the chip marks it. | "Preparing", "Queued", "Sending" |
| Sent / On the network | ok chip. It fades out of the post after 5 s and stays in Outbox. | | "Sent" |
| Failed with retry | carmine chip `Failed` + inline row: reason, "retry in 40 s", [Retry now] | text kept | `error` from core, rewritten plain |
| Refused with edit | carmine chip `Refused` + [Edit] reopens Composer with the text | draft never lost | "This board refused the post: <reason>. Edit and send again." |
| Core error on action | inline under the field, `danger`, focus stays | field keeps text | plain sentence + what to do |
| Peer history missing | muted inline note in Thread | | "Older posts appear as other members come online." |
| Hidden/muted/retracted | one muted line, [Show] for hidden/muted | | "Hidden by a moderator", "You muted this author", "Retracted by the author" |
| Locked | Unlock screen: cairn + lattice, password field | | "Cairn is locked." |

## 8. Accessibility basics

- Keyboard: rail (Ctrl+1…5), Tab order top-to-bottom, Enter opens row, Esc/Backspace up one level, Ctrl/Cmd+Enter posts, `N` new thread on Board, `R` reply on focused post.
- Focus: 2 px gold ring offset 2 px on every control and row (`activeFocus`), never removed.
- `Accessible.name/role/description` on icon buttons, chips (`"Status: Sending"`), StoneGlyph ignored (label carries it), rows announce "title, by X, 12 replies".
- AA contrast in both themes (table 1). Text sizes from `baseSize`. Layouts reflow at 200%, no fixed heights on text containers.
- Status: icon + word. A message the user must act on never closes by itself. Reduce-motion toggle.

## 9. Build order (QML files under `ui/src/`)

Limits: `Main.qml` ≤ 300 lines, page ≤ 400, component ≤ 200, theme ≤ 200, js ≤ 150. Over limit → split.
0. Spike: confirm `src/theme/qmldir` singleton and `src/fonts/` ship in the .lgx. If not, `Main` instantiates `Tokens {}` once and pages take `t`/`tk` as a required property.
1. `theme/Tokens.qml` (colours from table 1, `px()`, gaps, radii, motion, font picker) + `theme/qmldir`.
2. `js/Core.js` (exists) + `js/Format.js` (relative time, fingerprints, state→label/icon/hue map, plural).
3. `src/Store.qml`: polls `changes(rev)` every 1.5 s, one call in flight, fetches only dirty pages.
4. `components/`: `Icon.qml`, `FrameButton.qml`, `FrameField.qml`, `FrameArea.qml` (from Pukaar 780–2000), `StatusChip.qml`, `Banner.qml`, `EmptyState.qml`, `ConfirmDialog.qml`.
5. Motifs: `MotifCairn.qml`, `StoneGlyph.qml`, `MotifRule.qml`, `MotifPlaque.qml`, `MotifLattice.qml`, `StoneSettle.qml`.
6. `components/IdentityBadge.qml` (StoneGlyph + label + mono fingerprint), `ThreadRow.qml`, `PostCard.qml`, `ReplyRow.qml` (plumb lines, depth cap 3), `ModePicker.qml`, `Composer.qml`.
7. `Main.qml` shell: rail, banner slot, breadcrumb, StackView.
8. Pages: `BoardsPage` → `BoardPage` → `ThreadPage` → `ComposeDialog` → `OutboxPage` → `OnboardingPage` → `AccountsPage` → `NetworkPage` → `SettingsPage` → `UnlockPage`.
9. Finish: states pass (section 7) on every page, dark + light screenshots, `/impeccable critique`.

## Spike result (build step 0)

Run with builder 0.4.0, `nix build ./ui#lgx-portable`, then `tar tzf` on the .lgx (an .lgx is a gzip tar, not a zip).
- Everything under `ui/src/` ships, whole directory tree, under `variants/<platform>/src/`: `src/theme/Tokens.qml`, `src/theme/qmldir`, `src/js/*.js`, and a test file `src/fonts/*.txt` in the spike. Metadata `view` is `src/Main.qml`. The builder also writes its own `src/qmldir` (module line only). `icons/` ships too. `ui/tests/` does not ship.
- Basecamp's QML sandbox (`app/restricted/QmlSandbox.cpp`) allows files and qmldir under the module's install dir. It forbids only a `plugin` directive in that qmldir. A singleton line is fine.
- `qmltestrunner` (Qt 6.9.2 engine) loads the `Tokens` singleton through `src/theme/qmldir` with `import "theme"`. Check: `scripts/qmltest.sh`.
- Result: the singleton route is used. Pages write `import "../theme"` and read `Tokens.t.fg`. The `Tokens {}` instance fallback is not needed. It has not been run inside Basecamp yet. If that run fails, switch as step 0 says.
- Fonts: nothing bundled. A font file under `src/fonts/` would ship, so Cinzel stays possible later. For now the wordmark and eyebrows use serif small caps.
- Pukaar's comment that the builder ships only Main.qml and the icon is out of date for `view: src/Main.qml`.

## 10. Finish review: the 8 checks

1. **Path test**: a non-expert goes Boards → Board → Thread → reply → Outbox → Boards. Do it with only the mouse, then with only the keyboard. The breadcrumb and Esc always agree.
2. **Pending is visible everywhere**: a new post shows in place immediately with Preparing/Sending chip, and the same entry in Outbox with the same word.
3. **Failure never loses text**: Failed → Retry works. Refused → Edit opens the Composer with the text. A core error keeps the field content.
4. **Mode picker honesty**: each mode's note is visible without hover and in plain words. The anonymous note says the post cannot be edited and names the IP-level limit.
5. **Contrast in both themes**: run the contrast check on the final tokens. Chips (hue on 16% wash) and t3 meta are ≥ 4.5:1. The focus ring shows on every control.
6. **Ornament budget**: at most 1 motif per screen, apart from StoneGlyph and plumb lines. No ornament on errors, Outbox, Network or dialogs. Lattice only on Onboarding, Unlock and empty states.
7. **Quiet layout**: reading column ≤ 720 px. One primary (gold) button per view. No nested cards, no emoji, no gradients. Serif only at 18 px or more.
8. **Scale and size**: a 500-reply thread scrolls smoothly (flat ListView). Depth 4 and deeper renders flat with the quote. Long titles elide, with the full text in the tooltip and the accessible name. The layout fits at 150% system font. Every file is under its line limit.


## Addendum: plain words and help (UI critique close-out)

- Outbox: [Discard] (behind a confirm) on every failed or refused entry. A Sent entry says "On the network" and has [Open] (board or thread).
- A post chip shows Sent for 5 s with "Your post is live on the network", then fades. Preparing is explained in one line (`js/Words.js`: "Cairn is doing a small calculation that keeps spam out. It takes a few seconds.") in the Composer, on the pending post and in the Outbox row, and as the chip tooltip.
- Boards: "No boards yet" only after the link has been online and caught up for 4 s. Before that the page says what it waits for (connecting, catching up, offline). The empty state adds "Boards appear as other members come online."
- Onboarding has four steps: welcome, the three ways to post, name the account, backup. "How Cairn works" (rail, bottom) is one dialog: boards and threads, the three modes, why posts take seconds, offline, what Cairn cannot hide (your network address).
- Network and Accounts lead with plain words. Delivery link, peers, counters, dropped posts and the account id sit behind a "Technical details" or "Details" fold.
- Unread and search: unread is a small lapis chip with words ("3 unread", "New"), never gold or red, and nothing is marked read by opening a board (only "Mark all read"; a thread after 1.5 s open or at its end). Search is one field in the header strip (`/`, Ctrl/Cmd+K), results replace the page, thread titles first, matches in bold, Esc closes.
