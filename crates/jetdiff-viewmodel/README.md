# jetdiff-viewmodel

The view model for the diff of one file, Split or Unified: scroll, folding, cursor, keys and geometry.

## Why

Most of what makes the diff in IntelliJ good is logic, not drawing. The sides scroll in step with an anchor 1/3 down, unchanged lines are folded in pairs on both sides, and the diff divider between the sides has specific curves. All of that lives here, without a GUI, so it can be tested without a window.

`jetdiff-ui` only draws what this crate computes. The geometry is in pixels, ready to draw.

`model` (`FileDiff`) is the diff data for one file. It lives here because it is built for display: syntax, inline highlights and the line mapping sync scroll uses.

## Usage

```rust
use jetdiff_viewmodel::{
    ComparisonPolicy, DiffMode, FileDiff, KeyParser, Language, Parsed, SplitRows,
};

let mut diff = FileDiff::new(left, right, ComparisonPolicy::Default)?;
diff.highlight_syntax(Language::Rust);

// Added and deleted files become Unified regardless. The window takes `SplitRows::Synced`,
// the terminal `SplitRows::Aligned` for Aligned Split.
let mut mode = DiffMode::new(diff.into(), unified, fold_unchanged, SplitRows::Synced);
mode.init(viewport);

let mut keys = KeyParser::default();
if let Parsed::Command(cmd) = keys.feed(key) {
    mode.execute(cmd, viewport, horizontal);
}
// mode.scroll() is the target. The UI animates there and draws from mode.state().

// A click: the UI finds the PointerTarget, DiffMode moves the cursor
mode.click(target);

// `v`: the cursor stays on the same line and height
mode.toggle(fold_unchanged, viewport);
```

```mermaid
graph TD
    key[keystroke] --> keys[keys: KeyParser]
    keys --> cmd[Command]
    cmd --> mode[mode: DiffMode]
    mode --> state[state: DiffState]
    mode --> unified[unified: UnifiedState]
    model[model: FileDiff] --> state
    model --> unified
    scrolloff[scrolloff] --> state
    scrolloff --> unified
    folding[folding] --> state
    state --> scroll[scroll: sync scroll]
    state --> cursor[cursor]
    scroll --> layout[layout and geometry]
    folding --> layout
    layout --> ui[jetdiff-ui draws]
    divider[divider: the diff divider] --> ui
    hunk_minimap[hunk_minimap] --> ui
```

- `model`: hunks, lines and syntax per side
- `mode`: Split, Aligned Split or Unified, and switching between them
- `state`: Split. Brings together the cursor, folding and scroll, and carries out `Command`
- `unified`: rows over `FileDiff`, with deleted lines above the added ones or next to them for Aligned Split, and the state for them, folded on one side
- `scrolloff`: where the cursor can be without scrolling, shared by both
- `scroll`: the master side scrolls, and the other is computed in the same frame
- `folding`: unchanged lines are folded, shared by both sides in Split, and over the rows in Unified
- `layout`, `geometry`: vertical and horizontal placement per side, and Unified with two number columns
- `divider`, `fold_paths`, `hunk_minimap`: the diff divider, the fold wave and fold link, and the hunk minimap
- `keys`, `command`: the keymap and the commands it gives
- `theme`: the built-in themes, the diff and the palette around it. The default has the diff in Catppuccin Mocha, and there is a Christmas theme
- `metrics`: line height like IntelliJ

Many modules are ports of specific classes in IntelliJ, and the name is at the top of the file. Research is in [`docs/research/`](../../docs/research).

## Tests

```
cargo test -p jetdiff-viewmodel
```
