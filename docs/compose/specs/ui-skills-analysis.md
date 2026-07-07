# ANKH Kernel UI Skills — Derived from Industry-Standard TUI Frameworks

## Source Frameworks Analyzed

| Framework | Stars | Language | Key Pattern |
|-----------|-------|----------|-------------|
| FrankenTUI | 120+ crates | Rust | 16-byte cells, Bayesian diff, zero-unsafe kernel |
| Ratatui | 21.5k stars | Rust | Constraint layouts, Block/Table/List widgets |
| BubbleTea | 43.6k stars | Go | Elm Architecture (Model-Update-View) |
| Textual | 36.5k stars | Python | CSS styling, widget tree, dev console |

---

## Skill 1: Elm Architecture for Kernel Shell

Every terminal app follows: **Model → Update → View** cycle.

```
Model:  App state (terminal buffer, cursor, command history, cwd)
Update: Process keyboard/serial events → new Model
View:   Render Model to Buffer → flush to VGA framebuffer
```

**Implementation for ANKH:**
- `Model` = ShellApp struct (terminal buffer, cmd_buf, cwd, history)
- `Update` = handle_key() processes bytes → modifies terminal state
- `View` = render() writes to Buffer → flush_full() blits to VGA

---

## Skill 2: Constraint-Based Layout System

From Ratatui — split screen space using constraints, not pixel math.

```
Constraint::Length(n)   — fixed N cells
Constraint::Percentage(n) — N% of parent
Constraint::Min(n)      — at least N cells
Constraint::Max(n)      — at most N cells
```

**Layout splits a Rect into sub-areas:**
```
let layout = split(screen, Direction::Vertical, &[
    Constraint::Length(1),     // status bar: 1 row
    Constraint::Min(0),        // terminal: fill remaining
]);
```

**Key pattern:** Nested splits for complex layouts:
```
// Horizontal split: sidebar | content
let h_split = split(screen, Horizontal, &[Length(20), Min(0)]);
// Content area: header | body | footer
let v_split = split(h_split[1], Vertical, &[Length(3), Min(0), Length(1)]);
```

---

## Skill 3: Dirty-Span Rendering (FrankenTUI)

Only re-render cells that changed. Per-row dirty tracking with interval spans.

```
Row 5: dirty spans = [{start:10, end:25}, {start:40, end:55}]
```

**Algorithm:**
1. Widgets write to Buffer (marks cells dirty)
2. set_cell() merges dirty spans: if new cell is adjacent to existing span, extend it
3. flush() iterates only dirty spans, skips unchanged cells
4. Result: O(changes) instead of O(width × height) per frame

**Already implemented in `buffer.rs`:**
- DirtySpan struct with start/end
- dirty_rows bitmap per row
- mark_cell_dirty() merges adjacent spans
- flush() only processes dirty spans

---

## Skill 4: Block Widget Pattern

Every UI section gets a bordered container with title (Ratatui Block).

```
Block::new()
    .title("Terminal")
    .borders(Borders::ALL)
    .border_color(sapphire)
    .render(area, buf) -> inner_area
```

**Returns inner area** for content rendering. Content never draws on borders.

---

## Skill 5: Table Widget for Structured Data

For `ps`, `ls`, `df` — render data as rows/columns with headers.

```
Table::new()
    .header(TableRow::new().text("PID").colored("STATE", green).text("NAME"))
    .row(TableRow::new().text("0").colored("RUNNING", green).text("kernel"))
    .col_widths(&[8, 12, 20])
    .render(area, buf);
```

---

## Skill 6: Porter-Duff Alpha Compositing

Blend translucent overlays on top of existing content.

```
C_out = C_src * alpha + C_dst * (1 - alpha)
```

**Use cases:** Popup windows, status overlays, selection highlights, focus indicators.

---

## Skill 7: One-Writer Rule (FrankenTUI)

All terminal output goes through Buffer → flush(). No direct framebuffer writes from widgets.

**Benefit:** No cursor corruption, no race conditions, deterministic rendering.

---

## Skill 8: Inline Mode (FrankenTUI)

Stable UI at top/bottom while content scrolls in the middle.

```
┌─ Header (fixed) ──────────┐
│                            │
│   Scrollable content       │
│   ...                      │
│                            │
└─ Status Bar (fixed) ──────┘
```

**Implementation:** Top and bottom areas are redrawn every frame. Middle area only redraws when content changes.

---

## Skill 9: Predefined Themes (Textual-inspired)

Switch entire color scheme with a theme struct.

```
Theme {
    bg: #1e1e2e,
    fg: #cdd6f4,
    accent: #89b4fa,
    border: #45475a,
    error: #f38ba8,
    success: #a6e3a1,
    ...
}
```

**All widgets reference theme colors, never hardcoded values.**

---

## Skill 10: Command Palette (Textual-inspired)

Fuzzy-searchable command list accessible via keyboard shortcut.

```
Ctrl+P → command palette opens
Type to filter commands
Enter to execute selected command
```

**Commands:** help, clear, cd, ls, cat, echo, version, etc.

---

## Skill 11: Event Handling Pattern (BubbleTea)

```
enum Event {
    KeyPress(u8),
    MouseClick(u16, u16),
    Resize(u16, u16),
    TimerTick,
}
```

Each event transforms the Model. No side effects in Update — only state changes.

---

## Skill 12: RAII Cleanup (FrankenTUI)

Terminal state restored even on panic. Critical for bare-metal where we can't afford a broken display.

**Implementation:** VGA text buffer backup at startup, restore on any unexpected exit.

---

## Priority Implementation Order

1. **Buffer abstraction** — DONE (buffer.rs with dirty-span tracking)
2. **Layout system** — DONE (layout.rs with constraints)
3. **Block widget** — DONE (widget_block.rs)
4. **Table widget** — DONE (widget_table.rs)
5. **Paragraph widget** — DONE (widget_paragraph.rs)
6. **Elm Architecture** — Need to refactor shell_app into Model-Update-View
7. **Inline mode** — Fixed header/footer with scrollable terminal
8. **Command palette** — Ctrl+P fuzzy search
9. **Animations** — Spring physics for cursor, fade transitions
10. **Mouse support** — Click on buttons, drag windows
