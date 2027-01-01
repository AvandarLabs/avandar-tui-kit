# avandar-tui-pty

Terminal panes for [ratatui](https://ratatui.rs) apps: a child program in a
pane, with its keys, its screen and its end.

The crate is built on [`vt100`](https://crates.io/crates/vt100), which turns
output into a screen. What it adds is everything around that: the bytes for a
key and a paste, the child's environment, and the decision what to do about a
child that ended. If you only want to read recorded terminal output, use
`vt100` directly.

It is not published yet. It cannot start a child so far.

| To | Use |
| --- | --- |
| Send a key to a child | `key_to_bytes` |
| Send a paste to a child | `paste_to_bytes` |
| Decide which variables a child gets | `PaneEnvironment` |
| Read a screen, or stand in for one in a test | `PaneScreen` |
| Decide what follows when a child ends | `PaneSupervisor` |

```rust
use avandar_tui_pty::{PaneEnvironment, PaneModes, key_to_bytes, paste_to_bytes};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

let modes = PaneModes::default();
let control_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
assert_eq!(key_to_bytes(&control_c, modes), Some(vec![0x03]));

// Every line break in a paste is one Enter.
assert_eq!(paste_to_bytes("one\r\ntwo\n", modes), b"one\rtwo\r");

// A token in the app's own environment does not reach the child.
let app = [("PATH", "/bin"), ("API_TOKEN", "secret")];
let child = PaneEnvironment::cleared()
    .with_variable("EDITOR", "vi")
    .resolve(app.map(|(name, value)| (name.into(), value.into())));
assert!(child.iter().any(|(name, _)| name == "EDITOR"));
assert!(!child.iter().any(|(name, _)| name == "API_TOKEN"));
```

`Debug` output and errors never show programs, arguments, variables, typed text
or what is on a screen.

Rust 1.88 or newer. macOS, Linux and Windows are all tested.

## License

MIT.
