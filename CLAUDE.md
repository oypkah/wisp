# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Overview

Wisp is a PopClip-style text selection bar for Windows 11, written in Rust directly on the `windows` crate (Win32, `Windows.UI.Composition`, Direct2D/DirectWrite, UI Automation) without a UI framework or WebView. Selecting text with the mouse opens a small frosted-glass pill whose buttons depend on the selection.

## Commands

```powershell
cargo build --release                            # target\release\wisp.exe
cargo clippy --all-targets -- -D warnings
cargo test                                       # all tests
cargo test follows_turkish_dotted                # one test, by part of its name
cargo test math_evaluation_action                # all tests of one module
cargo test -- --ignored                          # uses the real clipboard and downloads the latest release
```

- Wisp is a single-instance tray application. A running instance locks `wisp.exe`, so exit it from the tray menu before a release build.
- The icon, cursors, manifest, and version details are linked from the precompiled `assets/wisp.res`. After changing one, recompile it with the command in `assets/wisp.rc`.

## Architecture

`main.rs` wires everything together and runs the message loop. `ApplicationController` (`application.rs`) receives the overlay window's messages and connects the modules.

### From selection to edit

1. `MouseSelectionDetector` runs a low-level mouse hook on its own thread, because Windows delivers every mouse event through it. The hook only touches atomics and posts `WM_APP_*` messages.
2. The controller drops the gesture when Wisp is paused, or when the application is fullscreen or excluded in the settings.
3. `SelectionWorker`, a background thread with its own COM apartment, reads the text through a chain of `SelectionReader`s: UI Automation first, then a simulated copy with the clipboard restored afterwards. It also records whether the text can be edited (`SelectionEditability`) and which window was active.
4. `ActionRegistry` evaluates the enabled `SelectionAction`s against the `SelectionContext`, and the pill opens. `OverlayDismissalWatcher` holds the keyboard and window hooks only while it is visible.
5. A clicked action returns an `ActionEffect` and never touches another application itself. The pill closes first; then copying and opening run on the UI thread, while cutting, pasting, and replacing run on `SelectionWorker`, and only if the recorded window is still active.

To add a button, implement `SelectionAction` in `src/actions/` and register it in `ActionRegistry::with_default_actions`. The settings window lists it automatically.

### Reading text from the screen

- `src/screen_text/` handles text that cannot be selected. A global shortcut or the tray menu starts it, even while Wisp is paused.
- `frame_screen_region` freezes the screen in a `ScreenImage` and blocks in its own message loop until the user has framed a region or cancelled.
- `ScreenTextReader` recognizes the text on a short-lived background thread with `Windows.Media.Ocr`, which works offline and only knows the languages installed in Windows. It also passes the surroundings of the region, because a few tightly cut words are often not recognized.
- The result opens the same pill as a read-only selection, so actions copy instead of replacing.
- `GlobalShortcut` registers the shortcut with Windows. If another application already holds the keys, a keyboard hook takes them first; that hook exists only then and while the settings window records a new shortcut.

### Updates

- `Updater` asks GitHub for the latest release on a short-lived background thread: when Wisp starts, and when the menu or the settings are opened a day after the last successful check. There is no timer.
- The new file is downloaded next to the running one and verified with the SHA-256 that GitHub lists. The UI thread then swaps both by renaming, because Windows allows neither overwriting nor deleting a running program, and starts the new version with `--replaces-process`. That one waits until the old process has ended.
- A release needs the tag `v` plus the version in `Cargo.toml` and a file named `wisp.exe`. Without them it is ignored.
- `WM_APP_UPDATE_PROGRESS` can get lost while the menu or the region frame is open, so the controller calls `process_update_steps` again afterwards.

### Drawing

- `BubbleShape` is the single source for the outline, clickable region, and entrance animation of the pill and its tooltip.
- `Direct2dCanvas` draws in device-independent pixels onto both the composition surfaces and the settings window. `LogicalRect` and `PhysicalRect` are separate types so that DPI mistakes fail to compile.
- Colors come from `resolve_theme_colors`, called each time a window is drawn. It combines the theme with the accent color, which follows Windows by default, and lightens or darkens the accent until text in that color is readable.
- Menus and dialogs run their own message loops, so window procedures can be re-entered. The overlay guards against this with `IS_DISPATCHING_MESSAGE`, the settings window with `try_borrow_mut`.

### Interface languages

- Every user-visible string is a field of `UiText` in `src/localization/`, filled in once per language, so a missing translation does not compile.
- `resolve_ui_text` picks the language: the Windows display language by default, a fixed one if chosen in the settings, and English when Windows uses an unsupported language. This is separate from the regional format, which drives decimal separators and Turkish casing.
- To add a language, add its strings file and a `UiLanguage` variant, including its entry in `UiLanguage::ALL`. The settings list it automatically.
- Controls in the settings window have fixed widths. `every_translation_fits_its_place` measures every translation with the real fonts and lists the ones that are too long.
- `UiText::locale_name` decides which font DirectWrite uses for Chinese, Japanese, and Korean characters.

### Constraints that span modules

- Wisp ignores selections in its own windows. The practice text field of `WelcomeWindow` is the only exception. Its second practice text is part of a picture and needs the shortcut.
- The user's clipboard must survive every operation. If it cannot be backed up, the copy shortcut is not sent.
- Editing shortcuts are never sent to terminals or File Explorer (`CLIPBOARD_FALLBACK_BLOCKED_WINDOW_CLASSES`). Chromium windows get `Ctrl+Insert` instead of `Ctrl+C`, which could interrupt an embedded terminal.
- Replacing goes through the clipboard and `Ctrl+V`, because `ValuePattern.SetValue` in UI Automation replaces the whole field instead of the selection. `DeferredClipboardText` puts the user's clipboard back only after the application has read the text.
- Settings live in `%APPDATA%\Wisp\settings.ini`; "start with Windows" lives only in the registry. Wisp turns it on once per user and notes that in the settings file.

## Conventions

- Everything in the repository is in English: code, comments, tests, and documentation. The exceptions are the translations in `src/localization/` and Turkish letters that a feature or test is about.
- No magic values: constants belong in `src/constants/`, and user-visible strings in `src/localization/`.
- No abbreviations or single-letter names.
- No polling timers. Wisp must use no CPU while idle.
