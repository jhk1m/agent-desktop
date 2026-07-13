# Runbook: Common Usage Cases

Practical recipes for driving agent-desktop from a shell or an agent harness. Every command returns the JSON envelope (`{"version","ok","command","data"|"error"}`) and exits `0` on success, `1` on a structured error, `2` on argument errors. All commands work identically on macOS and Windows unless noted.

For the full contract (ref system, error codes, recovery hints), the canonical source ships with the binary:

```bash
agent-desktop skills get desktop --full
```

## 0. Building and running

Run any command straight from the source tree without installing:

```bash
cargo run --release -p agent-desktop -- status
```

Expect a JSON envelope with `platform`, `version`, and per-permission state. Everything after `--` is the agent-desktop command line, so any recipe below works this way, e.g. `cargo run --release -p agent-desktop -- list-windows`.

Build once and call the binary directly (faster startup, no cargo wrapper):

```bash
cargo build --release
./target/release/agent-desktop status
```

Install onto your PATH so `agent-desktop` works from any directory (idempotent; re-run to update):

```bash
cargo install --path . --locked
```

Verify with `agent-desktop version`. Then run `agent-desktop status` first on a new machine — it reports adapter health and, on macOS, which permissions still need granting.

## 1. The observe-act loop

Every interaction follows the same shape: snapshot → pick a ref → act → re-observe.

```bash
agent-desktop snapshot --app Notepad -i
```

Expect `data.ref_count > 0` and a tree where interactive elements carry refs (`@e1`, `@e2`, ...). Then act on a ref:

```bash
agent-desktop click @e4
```

Expect `data.post_state` with the element's role/states after the click. Refs are only stable per snapshot — if the UI changed, any action returns `STALE_REF`; re-run `snapshot` and retry with the fresh ref.

## 2. Large trees: skeleton first, then drill down

For apps with deep trees (IDEs, browsers, Settings), never pull the full tree first.

```bash
agent-desktop snapshot --app "Visual Studio Code" --skeleton
```

Truncated containers carry `children_count` and receive refs as drill-down targets. Drill into one:

```bash
agent-desktop snapshot --root @e12 -i
```

Only that subtree's refs are replaced; sibling refs from the parent snapshot stay valid.

## 3. Find instead of scan

When you know what you're looking for, skip the tree walk:

```bash
agent-desktop find --app Notepad --role button --name Save --first
```

Returns the matching element with its ref, usable by every action command. `--count` is useful as a cheap existence probe.

## 4. Filling a form

```bash
agent-desktop snapshot --app charmap -i
agent-desktop set-value @e2 "hello"
agent-desktop get @e2 text
agent-desktop check @e4
agent-desktop select @e5 "Calibri"
```

- `set-value` writes the accessibility value directly (headless, no focus steal); `type` inserts text and falls back to focused keyboard input when the field rejects value writes (common in web-backed fields).
- `check`/`uncheck` are idempotent; `toggle` is not.
- Always verify with `get <ref> text` or `is <ref> checked` — a returned `ok:true` means the action dispatched, the readback proves the effect.

## 5. Menus and context menus

```bash
agent-desktop right-click @e3
agent-desktop wait --menu --app Notepad
agent-desktop snapshot --surface menu --app Notepad -i
agent-desktop click @e2
```

If the target has no semantic menu action, physical right-click at coordinates works: `mouse-click --button right` at the element's bounds (get them via `snapshot --include-bounds`). Dismiss a menu with `press escape`, and confirm with `wait --menu-closed --app Notepad`.

## 6. Window management

```bash
agent-desktop launch Notepad --timeout 10000
agent-desktop list-windows --app Notepad
agent-desktop focus-window --app Notepad
agent-desktop resize-window --app Notepad --width 800 --height 600
agent-desktop move-window --app Notepad --x 100 --y 100
agent-desktop close-app Notepad
```

- `launch` blocks until the first window appears and returns its `WindowInfo` — no sleep needed afterward.
- `close-app` is graceful; add `--force` to kill. Verify either with `list-windows --app <name>` returning empty.
- Window `id` values (`w-...`) come from `list-windows` and are only valid while that window exists.

## 7. Keyboard

```bash
agent-desktop press ctrl+a
agent-desktop press delete
agent-desktop key-down shift
agent-desktop key-up shift
```

`press` sends to the focused app. Combos use `+` (`ctrl+shift+s`). On Windows, `cmd` maps to the Win key. If you use `key-down`, always pair it with `key-up` — a stuck modifier corrupts every subsequent input.

## 8. Clipboard

```bash
agent-desktop clipboard-set "payload text"
agent-desktop clipboard-get
agent-desktop clipboard-clear
```

Unicode round-trips correctly. If your workflow overwrites the user's clipboard, read it first and restore it after.

## 9. Screenshots

```bash
agent-desktop screenshot --app Notepad ./notepad.png
agent-desktop screenshot ./screen.png
```

Omit the path to get base64 PNG in the JSON instead. Window capture renders the window itself (Windows: `PrintWindow`), so partially offscreen windows capture fully. Known ceiling on Windows: some GPU-composited apps may capture blank.

## 10. Waiting without sleeping

```bash
agent-desktop wait --window "Save As" --app Notepad --timeout 5000
agent-desktop wait --text "Download complete" --app Firefox
agent-desktop wait --element @e7 --timeout 3000
agent-desktop wait 500
```

Prefer condition waits over fixed pauses; they return as soon as the condition holds and fail with `TIMEOUT` otherwise.

## 11. Batching

One process spawn for a whole sequence; same dispatch path and policy checks as individual commands:

```bash
agent-desktop batch --stop-on-error '[{"command":"launch","args":{"app":"Notepad"}},{"command":"snapshot","args":{"app":"Notepad","interactive_only":true}}]'
```

## 12. Recovering from errors

| Error code | Meaning | Recovery |
| --- | --- | --- |
| `STALE_REF` | UI changed since snapshot | Re-run `snapshot`, use fresh ref |
| `POLICY_DENIED` | Action needs physical input (cursor/focus steal) which the command forbids | Use the physical top-level command (`mouse-click`, `hover`, `drag`) deliberately |
| `PERM_DENIED` | macOS: accessibility/screen-recording TCC; Windows: target app is elevated | macOS: grant in System Settings; Windows: retry from an elevated terminal |
| `APP_NOT_FOUND` / `WINDOW_NOT_FOUND` | Wrong name or app not running | `list-apps` / `list-windows` to discover names |
| `ACTION_NOT_SUPPORTED` | Element lacks the pattern/action | `snapshot` the element and check `available_actions` |
| `TIMEOUT` | Wait/launch deadline hit | Raise `--timeout`, or verify the app is responsive |

`agent-desktop status` reports adapter health and permission state in one call — run it first when anything misbehaves.

## 13. Platform notes

- **Windows**: no permission grant is required (`permissions` reports accessibility granted). Elevated (admin) target apps are invisible to a non-elevated agent-desktop — run from an elevated terminal to automate them. Notification commands (`list-notifications`, `dismiss-*`, `notification-action`) are macOS-only for now and return `PLATFORM_NOT_SUPPORTED`.
- **macOS**: requires Accessibility (and for screenshots, Screen Recording) permission; the error's `suggestion` field carries the exact System Settings path.
- Coordinates are physical pixels on Windows and points on macOS; always source coordinates from `--include-bounds` snapshots on the same platform rather than hardcoding.
