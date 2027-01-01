<div align="center">

<img src="assets/readme/logo.png" width="88" alt="The Wisp logo">

# Wisp

**Select text anywhere in Windows 11 and act on it right there.**

[![License: MIT](https://img.shields.io/badge/license-MIT-FFD640)](LICENSE)
![Windows 11](https://img.shields.io/badge/Windows-11-2B2D31)
![Written in Rust](https://img.shields.io/badge/written%20in-Rust-2B2D31)

![Selecting a sentence opens the bar. One click turns it into capitals, another replaces a calculation with its result.](assets/readme/hero.gif)

</div>

Wisp opens a small frosted-glass bar above the text you select. It shows what it can find out about the text, such as the result of a calculation or an amount in your currency, and buttons for everything else. You can add buttons of your own too. It is inspired by [PopClip](https://www.popclip.app/) on macOS.

- **Light.** One file of less than a megabyte that uses no CPU while you are not using it.
- **Private.** No account and no telemetry. Wisp itself goes online only to look for a new version and for exchange rates, and you can turn both off.
- **Out of the way.** The bar never takes the focus from your text and closes as soon as you click elsewhere.

## Contents

[What it does](#what-it-does) · [Copy and paste with the mouse](#copy-and-paste-with-the-mouse) · [Instant results](#instant-results) · [Text selected with the keyboard](#text-selected-with-the-keyboard) · [Text you cannot select](#text-you-cannot-select) · [Your own buttons](#your-own-buttons) · [Make it yours](#make-it-yours) · [Install](#install) · [What goes online](#what-goes-online) · [Questions](#questions) · [Contributing](#contributing) · [License](#license)

## What it does

| | |
| --- | --- |
| **Calculate**<br>Select a calculation and replace it with the result.<br><br>![Two calculations in a note are replaced with their results](assets/readme/calculate.gif) | **Change case**<br>Switch between UPPERCASE and Title Case.<br><br>![A sentence is turned into capitals](assets/readme/case.gif) |
| **Remove extra spaces**<br>Clean up text copied from a PDF or a web page.<br><br>![Extra spaces disappear from a sentence](assets/readme/tidy.gif) | **Preview colors**<br>See a color code and copy it in the other notation.<br><br>![The bar shows the selected color codes](assets/readme/color.gif) |

If the text cannot be edited, or Wisp cannot tell, the result is copied instead. There are buttons for these as well:

| Button | When it appears |
| --- | --- |
| Copy, Search Google | For any text |
| Cut, Paste | When the text can be edited |
| Translate with Google | For text with letters. It translates into the language of Wisp |
| Ask ChatGPT, Gemini, or Claude | For any text. You choose one of them in the settings |

## Copy and paste with the mouse

![Selecting a booking code copies it, and a click with the middle button pastes it into another line](assets/readme/copy.gif)

Two settings bring the habits of a terminal to every application. Both are off until you turn them on, in the welcome window or in the settings.

- **Copy when selecting.** Text you select with the mouse is on the clipboard at once. The bar opens as usual, with a check mark on the copy button. Text you select in a text field to type over it or to paste over it does not replace what you have copied before.
- **Paste with the mouse.** Choose the middle or the right button, click a text field with it, and Wisp pastes there. Click the selected text to replace it. Everywhere else, the button does what it always did, such as opening a link in a new tab or a menu. If you choose the right button, <kbd>Ctrl</kbd> + right-click opens the usual menu in text fields. Terminals and File Explorer are left alone.

## Instant results

Some text has an answer. Wisp shows it at the left end of the bar, and one click puts it in place of the text or copies it.

| Select | And the bar shows |
| --- | --- |
| `129 * 3` or `1,250 + 20%` | The result |
| Numbers on separate lines | Their sum |
| `5 mi`, `72 °F`, or `5'11"` | The same in the units of your region |
| `$50` or `50 dollars` | The amount in your currency, with the daily rates of the European Central Bank |
| `March 15, 2027` | The weekday, and how many days away it is |
| `3 PM ET` or `15:00 UTC+3` | Your local time |
| `#FFD166` or `rgb(255, 209, 102)` | A preview, and the code in the other notation |
| An IBAN | Whether it has a typing mistake |
| A web address, an e-mail address, coordinates, or a file path | A button that opens it, writes an e-mail, shows it on a map, or finds it in File Explorer |

A calculation is replaced with its result. If you want to keep it, choose **After it** in the settings, and `100+25` becomes `100+25=125`.

Wisp follows the region set in Windows, so in Germany `1.250` is a thousand and `5 km` stays as it is.

## Text selected with the keyboard

Press <kbd>Win</kbd> + <kbd>Shift</kbd> + <kbd>Q</kbd> after you select text with the keyboard, and the bar opens above it. You can change the shortcut in the settings.

If you set **Keyboard selection** to **Automatic**, the bar opens by itself as soon as you release the keys, for example after <kbd>Shift</kbd> with the arrow keys or <kbd>Ctrl</kbd> + <kbd>A</kbd>. For this, Wisp has to listen to the keyboard the whole time, so it is off by default. [SECURITY.md](SECURITY.md) explains what it looks at. Some applications do not tell Wisp what is selected; the shortcut works there too.

## Text you cannot select

![The text on a poster is framed, and the bar opens for it](assets/readme/picture.gif)

Press <kbd>Win</kbd> + <kbd>Shift</kbd> + <kbd>W</kbd> and frame a part of the screen, such as a picture, a video, or an error message. Wisp reads the text in it and opens the same bar. This works offline, for the languages installed in Windows. You can change the shortcut in the settings.

## Your own buttons

Open **Buttons** in the settings and click **Add button** to put more buttons on the bar.

- **Pick one from the list.** YouTube, Spotify, Google Maps, Wikipedia, Amazon, GitHub, or parcel tracking, which appears only for text that looks like a tracking number. In Turkish, there are Trendyol and Hepsiburada as well. Spotify opens in its app if you have it, and in the browser if not.
- **Or make your own.** Give it a name and the address of a page, and write `{text}` where the selected text belongs. This works for any site that has its search in the address, such as a shop, a dictionary, or a system at work.

For example, this button looks up a customer, and you can let it appear for numbers only:

```
https://crm.example.com/customers?number={text}
```

## Make it yours

<img src="assets/readme/settings.gif" width="640" alt="Turning on copying and pasting with the mouse, changing the accent color, and adding a Wikipedia button and dragging it to another place">

Click the gear at the right end of the bar, or the Wisp icon next to the clock.

- **Buttons.** Turn them on or off, drag them into the order you like, and [add your own](#your-own-buttons).
- **Results.** Turn off the ones you do not need, and choose the currency for conversions and whether a calculation stays in front of its result.
- **AI assistant.** ChatGPT, Gemini, or Claude.
- **Keyboard selection.** With a shortcut, automatically, or not at all.
- **Theme.** Light, dark, or the same as Windows.
- **Accent color.** The one in Windows, one of the suggested colors, or your own.
- **Applications.** Choose where Wisp should stay closed.
- **Start with Windows.** On by default.
- **Copy when selecting** and **paste with the mouse.** [Off by default](#copy-and-paste-with-the-mouse).
- **Updates.** Automatically, only after you agree, or not at all.
- **Language.** Wisp follows Windows and speaks Chinese (Simplified), Dutch, English, French, German, Italian, Japanese, Korean, Polish, Portuguese (Brazil), Russian, Spanish, Turkish, and Ukrainian.

Right-click the icon next to the clock to update, pause, or quit Wisp.

## Install

1. Download [**wisp.exe**](https://github.com/oypkah/wisp/releases/latest/download/wisp.exe). You need Windows 11.
2. Put it in a folder where it can stay, because Windows starts it from there.
3. Start it. There is nothing to install.

Wisp is not signed, so Windows may show "Windows protected your PC" the first time. Click **More info** and then **Run anyway**, or build Wisp yourself.

**Updates** install themselves. Wisp downloads the new version, checks that the file is intact, and starts again with your settings while you are not using it. If you would rather decide yourself, set **Updates** to **Ask first** in the settings. They then show an **Update** button when there is a new version, and so does the menu of the icon next to the clock. If Wisp cannot replace its own file, that button opens the download page instead.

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

Wisp looks for a new version on GitHub when it starts, and at most once a day while you use it. If there is one, Wisp downloads it. Like every website, GitHub sees your IP address. Wisp sends nothing about you or your text. Set "Updates" to "Ask first" in the settings, and a new version is downloaded only when you click **Update**, or to "Off", and Wisp does not look for one.

When you select an amount in another currency, Wisp downloads the [daily rates](https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml) of the European Central Bank, at most once a day. It gets the same list for everyone and converts on your computer, so the amount never leaves it. Turn off "Currency conversion" in the settings, and nothing is downloaded.

These buttons open your browser, or Spotify if you have the app, and only when you click them:

| Button | What it gets |
| --- | --- |
| Translate with Google | The selected text, for Google Translate |
| Search Google | The selected text, for a Google search |
| Ask ChatGPT or Claude | The selected text, which opens in a new chat. ChatGPT sends it right away if you are not signed in |
| Copy and open Gemini | Nothing. Wisp copies the text and you paste it yourself |
| Open link | The selected address |
| Open map | The selected coordinates, for Google Maps |
| Buttons you have added | The selected text, for the site or app of that button |

<details>
<summary><b>How does Wisp read the selected text?</b></summary>
<br>

It asks the application through UI Automation, the interface of Windows that screen readers use. If an application does not support it, Wisp briefly simulates a copy and then puts your clipboard back.

Replacing text goes through the clipboard too. Wisp waits until the application has pasted the text and then puts your own contents back.

</details>

## Questions

**Why does the bar not open?**<br>
For text selected with the keyboard, it opens only when you press [the shortcut](#text-selected-with-the-keyboard), unless you choose otherwise. Wisp also stays closed over fullscreen applications, and over applications running as administrator unless Wisp runs as administrator too.

**Why are some buttons missing in the terminal and in File Explorer?**<br>
Wisp never sends the copy, cut, or paste shortcuts to them, because they can have other effects there.

**Why does Wisp misread some text on the screen?**<br>
It uses the text recognition of Windows. Very small text and unusual fonts are harder to read, and the language of the text has to be installed in Windows.

**Can I use Wisp with a keyboard or a screen reader?**<br>
Only in part. The settings work with the keyboard, and the bar can open for text selected with it. Its buttons still need the mouse, though, and screen readers cannot read them yet. Wisp also does not follow the high contrast, text size, and animation settings of Windows yet.

## Contributing

Bug reports, translations, and pull requests are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) explains how to start. Please report security problems [privately](SECURITY.md).

## License

Wisp is available under the [MIT License](LICENSE).
