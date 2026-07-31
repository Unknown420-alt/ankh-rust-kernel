# Terax-AI UI/UX Port — Design Spec

## [S1] Problem

The ANKH kernel's GPU/GUI subsystem has solid rendering primitives (framebuffer, double buffering, animation engine, themes) but the shell_app.rs UI layout is dated — it looks like a terminal emulator with panels, not a modern IDE-like experience. The goal is to port terax-ai's visual design language, layout model, widget system, and interaction patterns into the bare-metal framebuffer renderer.

## [S2] Design Philosophy

Port terax-ai's visual language pixel-for-pixel where possible:
- **Dark-first**: Default dark theme matching terax-ai's `oklch(0.148 0.004 228.8)` background
- **Rounded everything**: 10px base radius, scaled variants (6/8/10/14/18px)
- **Subtle borders**: 10% white opacity in dark mode
- **Layered depth**: bg_base → bg_surface → bg_overlay → bg_elevated
- **Smooth transitions**: 160ms/240ms/320ms durations, cubic-bezier easing

## [S3] Layout Model — The Screen

```
┌──────────────────────────────────────────────────────┐
│ Header (40px)                                        │
│ [≡] [⌘K] │ [Tab1] [Tab2] [+]    [🔍] [⚙] [─□×]   │
├────────┬─────────────────────────────────────────────┤
│ Sidebar│  Workspace (resizable panels)               │
│ Rail   │  ┌─────────────────────────────────────────┐│
│ (36px) │  │ Active tab content                      ││
│        │  │ (Terminal / Editor / AI Chat / etc)      ││
│ [📁]   │  │                                         ││
│ [git]  │  │                                         ││
│        │  │                                         ││
│        │  ├─────────────────────────────────────────┤│
│        │  │ Input Bar (collapsible)                 ││
│        │  │ [Shell|AI] [input field...] [send]      ││
│        │  └─────────────────────────────────────────┘│
├────────┴─────────────────────────────────────────────┤
│ StatusBar (32px)                                     │
│ [ankh] [/home/user] [agent: idle]        [v0.1.0]   │
└──────────────────────────────────────────────────────┘
```

### Key Dimensions (from terax-ai)
| Element | Height | Notes |
|---------|--------|-------|
| Header | 40px | bg_card, border-b |
| Tab bar | 28px | Inside header, tabs h-7 |
| StatusBar | 32px | bg_card/60, border-t |
| Sidebar Rail | 36px | bg_card/85, border-t |
| File row | 24px | Virtual scroll |
| Button (default) | 36px | rounded-4xl |
| Input | 36px | rounded-3xl |
| Badge | 20px | rounded-3xl |

## [S4] Theme System Upgrade

Replace current flat RGB themes with terax-ai's 27-slot color system:

```
background, foreground, card, cardForeground,
popover, popoverForeground, primary, primaryForeground,
secondary, secondaryForeground, muted, mutedForeground,
accent, accentForeground, destructive, border, input, ring,
sidebar, sidebarForeground, sidebarPrimary, sidebarPrimaryForeground,
sidebarAccent, sidebarAccentForeground, sidebarBorder, sidebarRing
```

Plus terminal ANSI palette (16 colors).

Default dark theme converts terax-ai's OKLCH values to RGB:
- background: `oklch(0.148 0.004 228.8)` → `rgb(24, 24, 32)` (already ANKH_DARK)
- foreground: `oklch(0.987 0.002 197.1)` → `rgb(252, 252, 254)`
- card: `oklch(0.218 0.008 223.9)` → `rgb(40, 40, 56)`
- border: `oklch(1 0 0 / 10%)` → `rgba(255,255,255, 25)`
- primary: `oklch(0.925 0.005 214.3)` → `rgb(220, 220, 228)`

## [S5] Widget System

New interactive widgets needed:

### Button
- Variants: filled, outline, ghost, destructive
- Sizes: xs(24px), sm(32px), default(36px), lg(40px)
- Rounded: 4xl (26px radius)
- Hover: bg lighten, transition 160ms

### Input
- Height: 36px, rounded: 3xl (18px radius)
- Border: input color, focus: ring color
- Placeholder text: muted_foreground

### Dropdown
- Rounded: 3xl, shadow, bg: popover
- Items: rounded: 2xl, hover: accent
- Animation: scale 0.95→1.0, fade 0→1, 100ms

### Tooltip
- Rounded: xl, bg: foreground, text: background
- Arrow: 6px triangle
- Animation: fade + slight scale, 100ms

### Badge
- Height: 20px, rounded: 3xl
- Variants: default, secondary, destructive, outline

### Tab
- Height: 28px
- Active: bg foreground/7%, shadow-sm, ring inset
- Active pill: animated width/position via spring
- Close button: opacity-0 → opacity-60 on hover

### Scrollbar
- Width: 6px, rounded: full
- Thumb: bg border, hover: bg muted_foreground
- Track: transparent

## [S6] Header Bar

40px height, flex row:
- Left: Sidebar toggle (≡ icon), Command palette trigger (⌘K)
- Separator (1px vertical)
- Center: Tab bar (flex, scrollable, draggable tabs)
- Right: Search, Settings gear, Window controls (─□×)

Tab bar features:
- Active tab has animated pill (spring transition)
- New tab button (+) at end
- Close button appears on hover
- Drag reorder with gap indicators

## [S7] Status Bar

32px height, flex row:
- Left: OS icon, CWD breadcrumb, diagnostics
- Right: Agent status pill, version

## [S8] Sidebar

Resizable panel (0-300px), with bottom rail (36px):
- File explorer with virtual scroll (24px rows)
- Source control panel
- Rail buttons: 📁 Explorer, 🔀 Git, 🤖 Agents

## [S9] AI Chat Window

Floating window (not docked):
- Rounded: 2xl, shadow: 24px blur
- Header: model name, minimize/close
- Messages: user (rounded-2xl, bg-muted/70, max-w-85%), assistant (full width)
- Input bar at bottom with file attach, voice, model selector, send
- Reasoning steps: collapsible
- Tool calls: inline display

## [S10] Command Palette

Modal overlay:
- w: 448px (28rem), rounded: 2xl
- Backdrop: black/30 + blur
- Search input at top
- Results list: keyboard navigable
- Fuzzy matching

## [S11] Animation Port

Directly port terax-ai's animation tokens:
```
dur-fast: 160ms, dur-base: 240ms, dur-slow: 320ms
ease-premium: cubic-bezier(0.16, 1, 0.3, 1)
ease-soft: cubic-bezier(0.4, 0, 0.2, 1)
```

Named animations:
- Panel slide-in: translateX(-40px)→0, opacity 0→1, dur-slow
- Tab entrance: scale(0.86)→1, opacity 0→1, dur-base
- Dropdown: scale(0.95)→1, fade, 100ms
- Dialog: scale(0.95)→1, fade, 100ms
- Collapsible: height 0→auto, opacity, dur-base

## [S12] Font Strategy

Keep 8x16 bitmap font but add:
- 2x scaled variant (16x32) for headers/emphasis
- Anti-aliased text rendering via alpha blending at glyph edges
- Monospace-only (acceptable for kernel UI)

## [S13] Scope Boundaries

**In scope:**
- Theme system upgrade (27 slots)
- Layout rewrite (header/status/sidebar/workspace)
- Widget library (button, input, dropdown, tooltip, badge, tab)
- Animation integration
- Shell app Elm architecture rewrite
- AI chat window
- Command palette
- Settings panel

**Out of scope (future):**
- File explorer virtual scroll (keep existing)
- Source control panel (keep existing)
- Window drag/resize (hardware limitation)
- Multi-window support
