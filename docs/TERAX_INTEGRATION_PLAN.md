# Terax AI Features Integration Plan for ANKH Kernel

**Date:** 2026-07-07
**Source:** https://github.com/crynta/terax-ai (v0.8.2, 8.3k stars)
**Target:** ANKH Kernel GPU Shell (`src/kernel/gpu/`)

---

## 1. Executive Summary

Terax is a lightweight (7MB) AI-native terminal/development environment built on Tauri 2 + React 19. This plan maps its features to the ANKH kernel's GPU shell system and defines a phased implementation roadmap.

**Key Insight:** Terax is a desktop app (Tauri+React); ANKH is a bare-metal kernel. We cannot port the web UI directly, but we CAN implement the same UX patterns, features, and AI-native concepts in the kernel's GPU framebuffer shell.

---

## 2. Feature Mapping: Terax → ANKH

### 2.1 Terminal Features

| Terax Feature | ANKH Status | Implementation Path |
|---|---|---|
| Multi-tab terminal | Single terminal | Add tab system to `Model` struct |
| Split panels (horizontal/vertical) | Not implemented | Add panel layout engine |
| WebGL renderer | VGA framebuffer | Already have framebuffer renderer |
| Inline search | Not implemented | Add search mode to line editor |
| Link detection | Not implemented | Detect URLs in output |
| True-color | 8-bit color | Extend `Cell` color to RGB |
| Shell integration (OSC 7, 133) | Basic prompt | Implement OSC escape parsing |

### 2.2 Code Editor Features

| Terax Feature | ANKH Status | Implementation Path |
|---|---|---|
| CodeMirror 6 multi-lang | Not implemented | Build minimal syntax-aware editor |
| Vim mode | Not implemented | Add vim keymap layer |
| Editor themes | 3 themes | Extend theme system |
| Inline AI autocomplete | AI subsystem exists | Wire AI to editor |
| AI edit diffs | Not implemented | Add diff view widget |

### 2.3 File Explorer Features

| Terax Feature | ANKH Status | Implementation Path |
|---|---|---|
| Tree view with icons | `ls` command only | Build tree widget |
| Fuzzy search | Not implemented | Add fuzzy find to palette |
| Keyboard navigation | Basic | Extend keyboard handler |
| Inline rename | Not implemented | Add rename mode |
| Context actions | Not implemented | Add right-click menu |

### 2.4 Source Control (Git)

| Terax Feature | ANKH Status | Implementation Path |
|---|---|---|
| Git status panel | Not implemented | Integrate git commands |
| Commit graph | Not implemented | Build graph renderer |
| Stage/unstage hunks | Not implemented | Add diff staging |
| Branch display | Not implemented | Add branch info to status bar |

### 2.5 AI Features

| Terax Feature | ANKH Status | Implementation Path |
|---|---|---|
| BYOK providers (OpenAI, Anthropic, etc.) | AI subsystem skeleton | Wire API calls |
| Local models (Ollama, LM Studio) | Not implemented | Add local inference |
| Agentic workflow | `agent.rs` skeleton | Implement agent loop |
| Composer with attachments | Not implemented | Build AI input widget |
| Voice input | Not implemented | Add audio pipeline |
| Tools (read/write/edit/grep/glob) | `ai_tools.rs` skeleton | Implement tool handlers |
| Approval flow | `ai_approval.rs` exists | Wire to UI |
| Custom agents | Not implemented | Add agent registry |
| Plan mode | `plan.rs` exists | Wire to UI |
| Project memory (TERAX.md) | `snippets.rs` exists | Extend to project memory |

### 2.6 UI/UX Features

| Terax Feature | ANKH Status | Implementation Path |
|---|---|---|
| Command palette (Ctrl+P) | Exists (basic) | Extend with all commands |
| Status bar | Not implemented | Add bottom bar |
| Window controls | N/A (bare-metal) | N/A |
| Themes (15+ presets) | 3 themes | Add more themes |
| Custom themes | Not implemented | Add theme builder |
| Background images | Not implemented | Add wallpaper support |
| Settings window | Not implemented | Build settings panel |
| Auto-updater | N/A | N/A |

---

## 3. Implementation Phases

### Phase 1: Core UX Foundation (Week 1-2)

**Goal:** Match Terax's terminal UX quality

#### 1.1 Multi-Tab System
- **Files:** `shell_app.rs`, new `tabs.rs`
- **Changes:**
  - Add `Tab` struct with id, title, content buffer, cwd
  - Add tab bar rendering at top of screen
  - Tab switching with Ctrl+T (new), Ctrl+W (close), Ctrl+Tab (next)
  - Each tab has its own command history and scrollback
- **Estimated effort:** 3-4 days

#### 1.2 Improved Line Editor
- **Files:** `line_editor.rs`
- **Changes:**
  - Line wrapping for long commands
  - Cursor movement: Home/End, Ctrl+A/E, Ctrl+Left/Right word movement
  - Ctrl+U/K/Y for kill/yank
  - History search with Ctrl+R
  - Tab completion with visual menu
- **Estimated effort:** 2-3 days

#### 1.3 Status Bar
- **Files:** new `statusbar.rs`, `shell_app.rs`
- **Changes:**
  - Bottom bar showing: cwd, git branch, AI status, memory usage
  - Clock display
  - Keyboard shortcut hints
- **Estimated effort:** 1-2 days

#### 1.4 Enhanced Command Palette
- **Files:** `shell_app.rs` (palette section)
- **Changes:**
  - Fuzzy search filtering
  - Category grouping (Files, System, AI, Settings)
  - Keyboard navigation (↑/↓, Enter to select)
  - Preview panel showing command description
- **Estimated effort:** 1-2 days

### Phase 2: Editor & File Explorer (Week 3-4)

**Goal:** Add code editing and file browsing

#### 2.1 Minimal Code Editor
- **Files:** new `editor.rs`, `shell_app.rs`
- **Changes:**
  - Buffer-based text editing with cursor
  - Syntax highlighting for Rust, Python, JS (basic keyword matching)
  - Line numbers
  - Save/load files to RAMFS
  - Open with `edit <filename>` command
- **Estimated effort:** 4-5 days

#### 2.2 File Explorer Widget
- **Files:** new `explorer.rs`, `shell_app.rs`
- **Changes:**
  - Tree view rendering with indent guides
  - File/folder icons (using box-drawing chars)
  - Expand/collapse directories
  - Keyboard navigation (↑/↓/←/→/Enter)
  - Fuzzy file search (Ctrl+P in explorer mode)
- **Estimated effort:** 3-4 days

#### 2.3 Vim Mode (Optional)
- **Files:** `editor.rs`, `line_editor.rs`
- **Changes:**
  - Modal editing (Normal/Insert/Visual)
  - Common vim motions (h/j/k/l, w/b/e, dd, yy, p)
  - Command mode (:w, :q, :e)
- **Estimated effort:** 3-4 days

### Phase 3: AI Integration (Week 5-6)

**Goal:** Wire existing AI subsystem to the shell

#### 3.1 AI Chat Interface
- **Files:** new `ai_chat.rs`, `shell_app.rs`
- **Changes:**
  - Side panel for AI conversation
  - Message history display
  - Input area with Ctrl+A to toggle
  - Streaming response display
- **Estimated effort:** 3-4 days

#### 3.2 AI Tools Integration
- **Files:** `ai_tools.rs`, `ai_approval.rs`, `shell_app.rs`
- **Changes:**
  - Wire existing tool definitions to execution
  - Approval dialog for dangerous operations (write, exec)
  - Tool result display in chat
  - File read/write tools using RAMFS
- **Estimated effort:** 3-4 days

#### 3.3 AI Autocomplete
- **Files:** `completer.rs`, `ai_chat.rs`
- **Changes:**
  - Tab completion suggestions from AI
  - Context-aware completions (current file, directory)
  - Inline ghost text suggestions
- **Estimated effort:** 2-3 days

#### 3.4 Agent System
- **Files:** `agent.rs`, new `agent_ui.rs`
- **Changes:**
  - Agent creation/management UI
  - Custom system prompts
  - Tool permission settings per agent
  - Agent notifications in status bar
- **Estimated effort:** 3-4 days

### Phase 4: Advanced Features (Week 7-8)

**Goal:** Polish and advanced features

#### 4.1 Theme System Expansion
- **Files:** `theme.rs`, new `themes/` module
- **Changes:**
  - 10+ built-in themes (Catppuccin, Dracula, Nord, Tokyo Night, etc.)
  - Custom theme creation (color picker)
  - Theme import/export
  - Background image support with opacity/blur
- **Estimated effort:** 2-3 days

#### 4.2 Settings Panel
- **Files:** new `settings.rs`, `shell_app.rs`
- **Changes:**
  - Settings window/modal
  - Sections: General, Appearance, AI, Keybindings, About
  - Persistent settings in RAMFS
  - Live preview of changes
- **Estimated effort:** 3-4 days

#### 4.3 Split Panels
- **Files:** new `panels.rs`, `shell_app.rs`
- **Changes:**
  - Horizontal/vertical split layout
  - Drag to resize
  - Terminal + Editor side-by-side
  - Terminal + AI chat side-by-side
- **Estimated effort:** 3-4 days

#### 4.4 Git Integration
- **Files:** new `git_ui.rs`, `shell_app.rs`
- **Changes:**
  - Git status display in status bar
  - Stage/unstage files
  - Commit with message
  - Branch switching
  - Log viewer with graph
- **Estimated effort:** 4-5 days (requires git commands in kernel)

---

## 4. Technical Architecture

### 4.1 New Module Structure

```
src/kernel/gpu/
├── shell_app.rs          # Main app (modified)
├── tabs.rs               # Tab management
├── statusbar.rs          # Status bar
├── editor.rs             # Code editor widget
├── explorer.rs           # File explorer widget
├── panels.rs             # Split panel layout
├── ai_chat.rs            # AI chat interface
├── agent_ui.rs           # Agent management UI
├── settings.rs           # Settings panel
├── git_ui.rs             # Git integration UI
├── themes.rs             # Theme definitions
├── search.rs             # Search functionality
├── keybindings.rs        # Keyboard shortcut system
├── buffer.rs             # Text buffer (existing)
├── terminal.rs           # Terminal emulator (existing)
├── line_editor.rs        # Line editor (existing)
├── completer.rs          # Tab completion (existing)
├── widget.rs             # Widget traits (existing)
├── widget_block.rs       # Block widget (existing)
├── widget_paragraph.rs   # Paragraph widget (existing)
├── widget_table.rs       # Table widget (existing)
├── compositor.rs         # Window compositor (existing)
├── window.rs             # Window management (existing)
├── font.rs               # Font rendering (existing)
├── framebuffer.rs        # Framebuffer driver (existing)
├── draw.rs               # Drawing primitives (existing)
├── dirty.rs              # Dirty rect tracking (existing)
├── display.rs            # Display init (existing)
├── double_buffer.rs      # Double buffering (existing)
├── desktop.rs            # Desktop environment (existing)
├── vesa.rs               # VESA/VBE init (existing)
├── theme.rs              # Theme engine (existing)
├── buffer.rs             # Buffer management (existing)
├── layout.rs             # Layout engine (existing)
├── animation.rs          # Animation system (existing)
├── starfield.rs          # Starfield effect (existing)
├── surface.rs            # Surface abstraction (existing)
└── vt100.rs              # VT100 parser (existing)
```

### 4.2 Widget Trait System

```rust
// Extend existing widget.rs
pub trait Widget {
    fn render(&self, buffer: &mut Buffer, area: Rect);
    fn handle_key(&mut self, key: KeyEvent) -> Option<Action>;
    fn size_hint(&self) -> (usize, usize);
    fn is_focusable(&self) -> bool { true }
}

pub trait Focusable: Widget {
    fn focus(&mut self);
    fn unfocus(&mut self);
    fn is_focused(&self) -> bool;
}

pub trait Scrollable: Widget {
    fn scroll_up(&mut self, amount: usize);
    fn scroll_down(&mut self, amount: usize);
    fn scroll_to_top(&mut self);
    fn scroll_to_bottom(&mut self);
}
```

### 4.3 Layout Engine Extension

```rust
// Extend existing layout.rs
pub enum Panel {
    Terminal(TerminalWidget),
    Editor(EditorWidget),
    Explorer(ExplorerWidget),
    AiChat(AiChatWidget),
    Git(GitWidget),
}

pub struct SplitPanel {
    direction: Direction, // Horizontal | Vertical
    ratio: f32,           // 0.0 - 1.0
    left: Panel,
    right: Panel,
}
```

### 4.4 Key Event Flow

```
Keyboard → handle_shell_key() → check mode →
  ├─ Normal mode → command palette / tab switching
  ├─ Command mode → execute_one()
  ├─ Editor mode → editor.handle_key()
  ├─ Explorer mode → explorer.handle_key()
  ├─ AI mode → ai_chat.handle_key()
  └─ Search mode → search.handle_key()
```

---

## 5. UI/UX Design Specifications

### 5.1 Color Palette (Default Theme: Catppuccin Mocha)

```
Background:     #1E1E2E (Surface 0)
Foreground:     #CDD6F4 (Text)
Accent:         #89B4FA (Blue)
Success:        #A6E3A1 (Green)
Warning:        #F9E2AF (Yellow)
Error:          #F38BA8 (Red)
Muted:          #6C7086 (Overlay 0)
Border:         #45475A (Surface 1)
Selection:      #45475A (Surface 1)
```

### 5.2 Layout

```
┌─────────────────────────────────────────────────────────────┐
│ [Tab1] [Tab2] [Tab3]                    [AI] [Settings]    │ ← Tab bar
├─────────────────────────────────────────────────────────────┤
│                                                             │
│  Terminal / Editor / Explorer content area                  │
│                                                             │
│                                                             │
│                                                             │
├─────────────────────────────────────────────────────────────┤
│ ~/projects/ankh │ main │ AI: Ready │ 4096K │ 12:34:56      │ ← Status bar
└─────────────────────────────────────────────────────────────┘
```

### 5.3 Command Palette

```
┌─────────────────────────────────────────┐
│ > search commands...                    │
├─────────────────────────────────────────┤
│ Files                                   │
│   ls          List files                │
│   cd          Change directory          │
│   cat         Read file                 │
│   edit        Open editor               │
│                                       │
│ System                                  │
│   ps          Process list              │
│   mem         Memory info               │
│   uptime      System uptime            │
│                                       │
│ AI                                      │
│   ai          Open AI chat             │
│   agent       Manage agents            │
└─────────────────────────────────────────┘
```

### 5.4 AI Chat Panel

```
┌─ AI Assistant ──────────────────────────┐
│ You: What files are in /src?            │
│                                         │
│ AI: I can see the following files:      │
│ • main.rs - Kernel entry point          │
│ • lib.rs - Library root                 │
│ • arch/ - Architecture code             │
│                                         │
│ You: Edit main.rs to add a comment      │
│                                         │
│ AI: [Tool: read_file] main.rs           │
│     [Tool: edit_file] main.rs           │
│     Done! Added comment to line 5.      │
│                                         │
│ [Need approval: write_file main.rs]     │
│ [Approve] [Reject]                      │
├─────────────────────────────────────────┤
│ > Type a message...              [Send] │
└─────────────────────────────────────────┘
```

---

## 6. File-by-File Implementation Plan

### 6.1 New Files to Create

| File | Purpose | Lines (est.) |
|------|---------|-------------|
| `src/kernel/gpu/tabs.rs` | Tab management system | 200-300 |
| `src/kernel/gpu/statusbar.rs` | Status bar widget | 150-200 |
| `src/kernel/gpu/editor.rs` | Code editor widget | 400-500 |
| `src/kernel/gpu/explorer.rs` | File explorer widget | 300-400 |
| `src/kernel/gpu/panels.rs` | Split panel layout | 200-300 |
| `src/kernel/gpu/ai_chat.rs` | AI chat interface | 300-400 |
| `src/kernel/gpu/agent_ui.rs` | Agent management UI | 200-300 |
| `src/kernel/gpu/settings.rs` | Settings panel | 250-350 |
| `src/kernel/gpu/git_ui.rs` | Git integration UI | 300-400 |
| `src/kernel/gpu/themes.rs` | Theme definitions | 200-300 |
| `src/kernel/gpu/search.rs` | Search functionality | 150-200 |
| `src/kernel/gpu/keybindings.rs` | Keyboard shortcuts | 200-300 |

**Total new code:** ~2,800-3,800 lines

### 6.2 Existing Files to Modify

| File | Changes | Lines (est.) |
|------|---------|-------------|
| `shell_app.rs` | Tab integration, mode switching, panel layout | +500-700 |
| `line_editor.rs` | Enhanced editing, history search | +200-300 |
| `completer.rs` | AI-powered completions | +100-150 |
| `theme.rs` | More themes, custom theme support | +200-300 |
| `widget.rs` | Extended widget traits | +50-100 |
| `buffer.rs` | Buffer improvements | +50-100 |
| `layout.rs` | Panel layout support | +100-150 |
| `mod.rs` | Module declarations | +20-30 |

**Total modifications:** ~1,200-1,700 lines

### 6.3 Total Estimated Effort

| Phase | Days | Lines |
|-------|------|-------|
| Phase 1: Core UX | 8-11 | ~800-1,200 |
| Phase 2: Editor & Explorer | 10-13 | ~1,000-1,400 |
| Phase 3: AI Integration | 11-15 | ~1,000-1,400 |
| Phase 4: Advanced | 12-16 | ~1,200-1,600 |
| **Total** | **41-55 days** | **~4,000-5,600 lines** |

---

## 7. Priority Order

### Must Have (MVP)
1. ✅ Multi-tab system
2. ✅ Enhanced line editor (history search, word movement)
3. ✅ Status bar
4. ✅ Extended command palette with fuzzy search
5. ✅ 10+ themes
6. ✅ Settings panel

### Should Have (v1.0)
7. Minimal code editor
8. File explorer widget
9. AI chat interface
10. AI tools integration
11. Split panels

### Nice to Have (v1.1+)
12. Vim mode
13. Agent system UI
14. Git integration
15. Background images
16. Custom theme builder

---

## 8. Risks & Mitigations

| Risk | Impact | Mitigation |
|------|--------|------------|
| Heap exhaustion with more widgets | High | Use static allocations, pool buffers |
| VGA framebuffer performance | Medium | Dirty rect tracking, partial updates |
| Keyboard handling complexity | Medium | Centralized keymap, mode-based dispatch |
| AI API calls blocking shell | High | Non-blocking I/O, background tasks |
| Code size growth | Medium | Feature flags, optional compilation |

---

## 9. Success Metrics

- [ ] Tab switching < 16ms (60fps)
- [ ] Command palette search < 50ms
- [ ] Editor opens 1KB file < 100ms
- [ ] AI response streaming starts < 500ms
- [ ] Total kernel binary < 10MB
- [ ] All features work in QEMU VGA mode

---

## 10. References

- Terax Repo: https://github.com/crynta/terax-ai
- Terax Architecture: `TERAX.md` in repo
- Terax Roadmap: `ROADMAP.md` in repo
- ANKH Kernel: `/mnt/hgfs/vmtest/kerneltest1`
- ANKH GPU Shell: `src/kernel/gpu/shell_app.rs`
