# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Overview

Wisp is a PopClip-style text selection bar for Windows 11, written in Rust directly on the `windows` crate (Win32, `Windows.UI.Composition`, Direct2D/DirectWrite, UI Automation) without a UI framework or WebView. Selecting text with the mouse, or with the keyboard and a shortcut, opens a small frosted-glass pill whose buttons depend on the selection.

## Commands

```powershell
cargo build --release                            # target\release\wisp.exe
cargo clippy --all-targets -- -D warnings
cargo test                                       # all tests
cargo test follows_turkish_dotted                # one test, by part of its name
cargo test math_evaluation_action                # all tests of one module
cargo test -- --ignored                          # uses the real clipboard and downloads the latest release and exchange rates
```

- Wisp is a single-instance tray application. A running instance locks `wisp.exe`, so exit it from the tray menu before a release build.
- The icon, cursors, manifest, and version details are linked from the precompiled `assets/wisp.res`. After changing one, recompile it with the command in `assets/wisp.rc`.

## Architecture

`main.rs` wires everything together and runs the message loop. `ApplicationController` (`application.rs`) receives the overlay window's messages and connects the modules.

### From selection to edit

1. `MouseSelectionDetector` runs a low-level mouse hook on its own thread, because Windows delivers every mouse event through it. The hook only asks Windows for the cursor and the time of the last input, touches atomics, and posts `WM_APP_*` messages.
2. The controller drops the gesture when Wisp is paused, or when the application is fullscreen or excluded in the settings.
3. `SelectionWorker`, a background thread with its own COM apartment, reads the text through a chain of `SelectionReader`s: UI Automation first, then a simulated copy with the clipboard restored afterwards. Applications report a selection late or without its last letters, so `read_until_new` asks again until it no longer changes. The worker also records whether the text can be edited (`SelectionEditability`) and which window was active.
4. `ActionRegistry` evaluates the enabled `SelectionAction`s against the `SelectionContext` and the `ActionEnvironment`, and the pill opens. `OverlayDismissalWatcher` holds the keyboard and window hooks only while it is visible.
5. A clicked action returns an `ActionEffect` and never touches another application itself. The pill closes first; then copying and opening run on the UI thread, while cutting, pasting, and replacing run on `SelectionWorker`, and only if the recorded window is still active.

### Copying and pasting with the mouse

- "Copy when selecting" writes the clipboard on `SelectionWorker`, because the UI thread could come between a simulated copy and the restored contents of the next selection. `SelectionContext::is_copied` then turns the copy button into a check mark, which still copies when clicked.
- People also select text in a text field to replace it, often with what is on the clipboard. So text that is surely editable is not copied at once: `PendingCopySlot` keeps it until `PendingCopyWatcher` or the mouse hook reports what the user does next. Typing, deleting, and pasting leave the clipboard alone, everything else copies the text (`requires_copy`). A click on the text itself decides nothing, because it can begin a new selection: one that contains the same text replaces the earlier one (`is_corrected_by`), any other copies it first. The keyboard hook exists only until then.
- The button that pastes is a choice: none (the default), the middle, or the right one. The hook holds back its press where the mouse cursor points to text or has not moved since the user was typing, because applications hide it then. It has to wait, since only UI Automation knows whether there is a text field. `PasteButtonPress` keeps the press until `SelectionWorker` has decided, and otherwise passes it on together with its release. With a key such as `Ctrl`, the button keeps its usual meaning, so the menu of the application stays reachable.
- A press on the selected text replaces it. Wisp does not click then, because that would remove the selection (`is_selection_at`).
- Firefox does not know the focused field until the focus moves, so the elements under the mouse are asked too, for the selection as well as for its editability. Until then it does not tell where the selection is either, so the gesture of the mouse has to do (`touched_area`).
- `is_text_field_at` has to correct two answers: Firefox calls its whole window read-only the first time it is asked, and Visual Studio reports the frame around its editor instead of the editor.
- Mouse events and keys that Wisp sends carry `OWN_INPUT_MARKER`, so the hooks do not take them for input of the user.
- Before Wisp clicks into a text field, it waits until the click cannot count as the second one of a double-click, which would select a word that the pasted text replaces.

### Text selected with the keyboard

- `KeyboardSelectionMode` decides when the pill opens: never, with a shortcut (the default), or automatically. `SelectionGesture` tells the readers how the text was selected.
- `KeyboardSelectionDetector` is a permanent keyboard hook, so it exists only in the automatic mode and not while Wisp is paused. It reports a selection once the modifiers are released, not for every arrow key, and never keeps a key.
- Only the shortcut may simulate a copy, after its keys are released. In the automatic mode, `Shift` with an arrow also selects cells and files, which nobody wants copied.
- Applications answer UI Automation in their own ways: Chromium returns no text the first time it is asked, Firefox does not know the focused field until the focus moves, and Visual Studio puts the line number in front of a selected line, even if nothing is selected. `UiAutomationSelectionReader` asks twice and removes the line number.
- `query_keyboard_anchor` places the pill above the first visible line of the selection, or else at the text cursor or the mouse.

### Results and buttons

- `ActionPlacement` divides the bar into three parts. A `Result` is something Wisp has found out about the selection, a `Button` is a tool for any text, and `End` is the button that opens the settings.
- Results always come first. Only the first one that applies is shown, in the order of `ActionRegistry::with_default_actions`. The user can turn them off but not move them, so only buttons are in `action_order`.
- A result has to be certain. Text that could mean something else has none, such as `03/04/2027` without a regional order, `5 pounds`, a time in `CST`, or `09.00-18.00`, which is no subtraction.
- `DecimalNumber` knows whether the result of a calculation is exact. A rounded one starts with `≈` instead of `=`.
- `ResultPlacement` decides whether a click replaces a calculation or writes the result behind it. An equals sign that is already there is used.
- `RegionalFormat` holds the formats set in Windows: separators, measurement system, order of dates, and currency. `NumberNotation` reads numbers and writes results in the notation of the selection.
- `language_format.rs` lets Windows write weekdays, relative days, and names of currencies in the language of the interface.

To add a result or a built-in button, implement `SelectionAction` in `src/actions/` and register it in `ActionRegistry::with_default_actions`. The settings window lists it automatically.

### Exchange rates

- `ExchangeRateProvider` downloads the daily file of the European Central Bank when an amount in another currency is selected and there are no rates from today yet. There is no timer.
- Until then the result is a placeholder with `needs_exchange_rates`. `WM_APP_EXCHANGE_RATES_READY` replaces it in place, because `width_sample` has reserved the space.
- The file stays in `%APPDATA%\Wisp` for days without internet. Its modification date is the day of the download. Rates that could not be renewed show their date after a few days and are not used after a month.

### Buttons the user adds

- A `WebButton` opens a web page for the selected text. It is either a `WebSite` from the built-in list or a `CustomPage` with an address the user has typed.
- They live in the settings instead of in `ActionRegistry`, which takes them as a parameter and treats them like its own actions. `ActionIdentifier` names both kinds.
- A `WebSite` can also have an `application_address`. Spotify opens in its application if Windows knows one for `spotify:`, and in the browser otherwise. It decodes the text three times, so the text is encoded three times.
- `complete_address` allows only `http` and `https`, because other schemes can start programs. The selected text is always percent-encoded.
- An address contains `{text}` in the settings file. The dialog shows and accepts the word in `UiText::selection_placeholder` instead.
- An icon outside the private use area of Unicode is drawn as a letter, so a button without an icon shows the first letter of its name.

### Reading text from the screen

- `src/screen_text/` handles text that cannot be selected. A global shortcut or the tray menu starts it, even while Wisp is paused.
- `frame_screen_region` freezes the screen in a `ScreenImage` and blocks in its own message loop until the user has framed a region or cancelled.
- `ScreenTextReader` recognizes the text on a short-lived background thread with `Windows.Media.Ocr`, which works offline and only knows the languages installed in Windows. It also passes the surroundings of the region, because a few tightly cut words are often not recognized.
- The result opens the same pill as a read-only selection, so actions copy instead of replacing.
- `GlobalShortcuts` registers this shortcut and the one for selected text with Windows. If another application already holds the keys, a keyboard hook takes them first; that hook exists only then and while the settings window records a new shortcut.

### Updates

- `Updater` asks GitHub for the latest release on a short-lived background thread: when Wisp starts, and when the menu, the settings, or the bar are used a day after the last successful check. There is no timer.
- `UpdateMode` decides what happens then. An automatic update restarts Wisp only while no bar or window is open and `SelectionWorker` is idle, and its failure is never reported. `attempted_update` in the settings keeps a faulty release from being installed again and again.
- The new file is downloaded next to the running one and verified with the SHA-256 that GitHub lists. The UI thread then swaps both by renaming, because Windows allows neither overwriting nor deleting a running program, and starts the new version with `--replaces-process`. That one waits until the old process has ended.
- A release needs the tag `v` plus the version in `Cargo.toml` and a file named `wisp.exe`. Without them it is ignored.
- `WM_APP_UPDATE_PROGRESS` can get lost while the menu or the region frame is open, so the controller calls `process_update_steps` again afterwards.

### Drawing

- `BubbleShape` is the single source for the outline, clickable region, and entrance animation of the pill and its tooltip.
- `Direct2dCanvas` draws in device-independent pixels onto both the composition surfaces and the settings window. `LogicalRect` and `PhysicalRect` are separate types so that DPI mistakes fail to compile.
- The bar and the windows are drawn in software (WARP and the software target of Direct2D), because the driver of a graphics card takes several times the memory of Wisp and starts dozens of threads. The blur and the animations belong to the compositor of Windows and still run on the graphics card.
- The settings window shows one `SettingsPage` at a time. `SettingsLayout::build` places the elements of that page and the list of pages, which does not scroll, so `visible_bounds` and `content_point` convert between the layout and the window.
- Colors come from `resolve_theme_colors`, called each time a window is drawn. It combines the theme with the accent color, which follows Windows by default, and lightens or darkens the accent until text in that color is readable.
- `show_popup_menu` draws every menu, also the one of the tray icon, because the menus of Windows stay light in the dark theme.
- Menus and dialogs block in `run_modal_loop`, so window procedures can be re-entered. The overlay guards against this with `IS_DISPATCHING_MESSAGE`, the settings window with `try_borrow_mut`.

### Interface languages

- Every user-visible string is a field of `UiText` in `src/localization/`, filled in once per language, so a missing translation does not compile.
- `unit_names` and `currency_names` are the words that are recognized in selections, in addition to symbols and the English words.
- `resolve_ui_text` picks the language: the Windows display language by default, a fixed one if chosen in the settings, and English when Windows uses an unsupported language. This is separate from the regional format, which drives decimal separators and Turkish casing.
- To add a language, add its strings file and a `UiLanguage` variant, including its entry in `UiLanguage::ALL`. The settings list it automatically.
- Controls in the settings window have fixed widths. `every_translation_fits_its_place` measures every translation with the real fonts and lists the ones that are too long.
- `UiText::locale_name` decides which font DirectWrite uses for Chinese, Japanese, and Korean characters.

### Constraints that span modules

- Wisp ignores selections in its own windows. The practice text field of `WelcomeWindow` is the only exception. Its second practice text is part of a picture and needs the shortcut.
- `WelcomeWindow` leads new users through `WelcomeStep::TOUR` and shows everybody else `WelcomeStep::News` once after an update. That happens for each new value of `LATEST_NEWS_VERSION`, which stays the same for versions that only fix mistakes.
- The settings and the welcome window post `WM_APP_BEHAVIOR_CHANGED` after a change that concerns the hooks, the shortcuts, or updates.
- The user's clipboard must survive every operation. If it cannot be backed up, the copy shortcut is not sent. If a slow application copies only after the selection has been given up, `LateClipboardCopy` puts the contents back, unless the user has copied something in the meantime. `protect_copied_text` tells it about text that Wisp itself has copied for the user.
- Editing shortcuts are never sent to terminals or File Explorer (`CLIPBOARD_FALLBACK_BLOCKED_WINDOW_CLASSES`). Chromium windows get `Ctrl+Insert` instead of `Ctrl+C`, which could interrupt an embedded terminal.
- Cutting, pasting, and replacing are offered only for editable text. If an application does not say whether it is (`SelectionEditability::Unknown`), it has to show a text cursor of Windows, as Notepad++ does.
- Replacing goes through the clipboard and `Ctrl+V`, because `ValuePattern.SetValue` in UI Automation replaces the whole field instead of the selection. `DeferredClipboardText` puts the user's clipboard back only after the application has read the text.
- Settings live in `%APPDATA%\Wisp\settings.ini`; "start with Windows" lives only in the registry. Wisp turns it on once per user and notes that in the settings file.

## Conventions

- Everything in the repository is in English: code, comments, tests, and documentation. The exceptions are the translations in `src/localization/` and Turkish letters that a feature or test is about.
- No magic values: constants belong in `src/constants/`, and user-visible strings in `src/localization/`.
- No abbreviations or single-letter names.
- No polling timers. Wisp must use no CPU while idle.
