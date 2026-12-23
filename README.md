<div align="center">

<img src="assets/readme/logo.png" width="88" alt="The Wisp logo">

# Wisp

**Select text anywhere in Windows 11 and act on it right there.**

[![License: MIT](https://img.shields.io/badge/license-MIT-FFD640)](LICENSE)
![Windows 11](https://img.shields.io/badge/Windows-11-2B2D31)
![Written in Rust](https://img.shields.io/badge/written%20in-Rust-2B2D31)

![Selecting a sentence opens the bar. One click turns it into capitals, another replaces a calculation with its result.](assets/readme/hero.gif)

</div>

Wisp opens a small frosted-glass bar above the text you select with the mouse. Its buttons depend on what you selected: a calculation gets its result, a color gets a preview, a link can be opened. You can add buttons of your own too. It is inspired by [PopClip](https://www.popclip.app/) on macOS.

- **Light.** One file of less than a megabyte that uses no CPU while you are not using it.
- **Private.** No account and no telemetry. Wisp itself goes online only to look for a new version, and you can turn that off.
- **Out of the way.** The bar never takes the focus from your text and closes as soon as you click elsewhere.

## Contents

[What it does](#what-it-does) · [Text you cannot select](#text-you-cannot-select) · [Your own buttons](#your-own-buttons) · [Make it yours](#make-it-yours) · [Install](#install) · [What goes online](#what-goes-online) · [Questions](#questions) · [Contributing](#contributing) · [License](#license)

## What it does

| | |
| --- | --- |
| **Calculate**<br>Select a calculation and replace it with the result.<br><br>![Two calculations in a note are replaced with their results](assets/readme/calculate.gif) | **Change case**<br>Switch between UPPERCASE and Title Case.<br><br>![A sentence is turned into capitals](assets/readme/case.gif) |
| **Remove extra spaces**<br>Clean up text copied from a PDF or a web page.<br><br>![Extra spaces disappear from a sentence](assets/readme/tidy.gif) | **Preview colors**<br>See a color code and copy it in the other notation.<br><br>![The bar shows the selected color codes](assets/readme/color.gif) |

If the text cannot be edited, the result is copied instead. There are buttons for these as well:

| Button | When it appears |
| --- | --- |
| Copy, Search Google | For any text |
| Cut, Paste | When the text can be edited |
| Translate with Google | For text with letters. It translates into the language of Wisp |
| Ask ChatGPT, Gemini, or Claude | For any text. You choose one of them in the settings |
| Open link | For web addresses |
| Open map | For coordinates such as `41.0082, 28.9784` or `41°00'29.5"N 28°58'42.2"E` |
| Show in File Explorer | For file and folder paths |

## Text you cannot select

![The text on a poster is framed, and the bar opens for it](assets/readme/picture.gif)

Press <kbd>Win</kbd> + <kbd>Shift</kbd> + <kbd>W</kbd> and frame a part of the screen, such as a picture, a video, or an error message. Wisp reads the text in it and opens the same bar. This works offline, for the languages installed in Windows. You can change the shortcut in the settings.

## Your own buttons

Open **Buttons** in the settings and click **Add button** to put more buttons on the bar.

- **Pick one from the list.** YouTube, Spotify, Google Maps, Wikipedia, Amazon, GitHub, or parcel tracking, which appears only for text that looks like a tracking number. In Turkish, there are Trendyol and Hepsiburada as well.
- **Or make your own.** Give it a name and the address of a page, and write `{text}` where the selected text belongs. This works for any site that has its search in the address, such as a shop, a dictionary, or a system at work.

For example, this button looks up a customer, and you can let it appear for numbers only:

```
https://crm.example.com/customers?number={text}
```

## Make it yours

<img src="assets/readme/settings.gif" width="340" align="right" alt="Changing the accent color and dragging a button to another place">

Click the gear at the right end of the bar, or the Wisp icon next to the clock.

- **Buttons.** Turn them on or off, drag them into the order you like, and [add your own](#your-own-buttons).
- **AI assistant.** ChatGPT, Gemini, or Claude.
- **Theme.** Light, dark, or the same as Windows.
- **Accent color.** The one in Windows, one of the suggested colors, or your own.
- **Applications.** Choose where Wisp should stay closed.
- **Start with Windows.** On by default.
- **Check for updates.** On by default.
- **Language.** Wisp follows Windows and speaks Chinese (Simplified), Dutch, English, French, German, Italian, Japanese, Korean, Polish, Portuguese (Brazil), Russian, Spanish, Turkish, and Ukrainian.

Right-click the icon next to the clock to update, pause, or quit Wisp.

<br clear="right">

## Install

1. Download [**wisp.exe**](https://github.com/oypkah/wisp/releases/latest/download/wisp.exe). You need Windows 11.
2. Put it in a folder where it can stay, because Windows starts it from there.
3. Start it. There is nothing to install.

Wisp is not signed, so Windows may show "Windows protected your PC" the first time. Click **More info** and then **Run anyway**, or build Wisp yourself.

**To update it,** click **Update** in the settings, or right-click the icon next to the clock. Both offer it when there is a new version. Wisp downloads it, checks that the file is intact, and starts again with your settings. If it cannot replace its own file, it opens the download page instead.

**To remove it,** turn off "Start with Windows" in the settings, quit Wisp, and delete the file and the folder `%APPDATA%\Wisp`.

<details>
<summary><b>Build it from source</b></summary>
<br>

You need the current stable [Rust](https://www.rust-lang.org/tools/install) toolchain and the "Desktop development with C++" workload of the [Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/).

```powershell
cargo build --release
```

The result is `target\release\wisp.exe`.

</details>

## What goes online

Wisp looks for a new version on GitHub when it starts, and at most once a day when you open its menu or settings. Like every website, GitHub sees your IP address. Wisp sends nothing about you or your text, and you can turn this off with "Check for updates" in the settings. A new version is downloaded only when you click **Update**.

These buttons open your browser, and only when you click them:

| Button | What your browser gets |
| --- | --- |
| Translate with Google | The selected text, for Google Translate |
| Search Google | The selected text, for a Google search |
| Ask ChatGPT or Claude | The selected text, which opens in a new chat. ChatGPT sends it right away if you are not signed in |
| Copy and open Gemini | Nothing. Wisp copies the text and you paste it yourself |
| Open link | The selected address |
| Open map | The selected coordinates, for Google Maps |
| Buttons you have added | The selected text, for the site of that button |

<details>
<summary><b>How does Wisp read the selected text?</b></summary>
<br>

It asks the application through UI Automation, the interface of Windows that screen readers use. If an application does not support it, Wisp briefly simulates a copy and then puts your clipboard back.

Replacing text goes through the clipboard too. Wisp waits until the application has pasted the text and then puts your own contents back.

</details>

## Questions

**Why does the bar not open?**<br>
Wisp reacts to the mouse, not to text selected with the keyboard. It also stays closed over fullscreen applications, and over applications running as administrator unless Wisp runs as administrator too.

**Why are some buttons missing in the terminal and in File Explorer?**<br>
Wisp never sends the copy, cut, or paste shortcuts to them, because they can have other effects there.

**Why does Wisp misread some text on the screen?**<br>
It uses the text recognition of Windows. Very small text and unusual fonts are harder to read, and the language of the text has to be installed in Windows.

**Can I use Wisp with a keyboard or a screen reader?**<br>
Only in part. The settings work with the keyboard, but the bar opens only for text selected with the mouse, and screen readers cannot read its buttons yet. Wisp also does not follow the high contrast, text size, and animation settings of Windows yet.

## Contributing

Bug reports, translations, and pull requests are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) explains how to start. Please report security problems [privately](SECURITY.md).

## License

Wisp is available under the [MIT License](LICENSE).
