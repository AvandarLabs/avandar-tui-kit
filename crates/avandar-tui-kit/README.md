# avandar-tui-kit

Reusable building blocks for terminal apps built with
[ratatui](https://ratatui.rs).

This is the umbrella crate. It has no code of its own: each building block is
its own crate, and this one re-exports each behind its own cargo feature, for
example `mouse` for `ratatui-mouse`. Nothing is on by default, so an app
compiles only the parts it turns on. If you need a single block, depend on its
crate directly.

The toolkit is a set of parts an app calls, not a framework. Your app keeps its
own event loop and its own state.

```toml
[dependencies]
avandar-tui-kit = { version = "0.1", features = ["mouse"] }
```

```rust
use avandar_tui_kit::mouse::{HitAreas, MouseController, MouseSettings};

let controller = MouseController::<u8>::new(MouseSettings::default());
let areas = HitAreas::<u8>::new();
assert!(controller.next_deadline().is_none());
assert!(areas.iter().next().is_none());
```

The building blocks, with the feature that turns each one on, are listed in the
[repository's README](https://github.com/AvandarLabs/avandar-tui-kit#how-it-is-organized).

## Requirements

- Rust 1.88 or newer.
- ratatui 0.30 and crossterm 0.29. crossterm is the only supported backend.

iTerm2 and xterm.js, tmux 3.3 or newer inside either, and macOS, Linux and
Windows are all tested. What each terminal can and cannot do is written down in
[`docs/terminals.md`](https://github.com/AvandarLabs/avandar-tui-kit/blob/main/docs/terminals.md).

## License

MIT.
