# Security

Wisp reads the text you select, uses the clipboard, and listens to the mouse, so reports about its security are very welcome.

## Report a problem

Please do not open a public issue. [Report it privately](https://github.com/oypkah/wisp/security/advisories/new) on GitHub instead, and describe what happens, how to reproduce it, and which version you use.

Only the [latest version](https://github.com/oypkah/wisp/releases/latest) receives fixes.

## What Wisp has access to

- **Selected text.** It is read after you select it with the mouse, press the shortcut for selected text, or, if you have chosen that, select it with the keyboard. It is not stored or logged.
- **Clipboard.** Wisp uses it for some applications and for replacing text, and then puts your own contents back. In applications where it has to simulate a copy, the selected text can also appear in the clipboard history of Windows. If you turn on "Copy when selecting", all text you select with the mouse replaces what is on the clipboard, except text in a text field that you then type over, delete, or replace by pasting. This is off by default.
- **Mouse.** Wisp listens to it while it runs, to notice when you have selected something. If you turn on "Paste with the mouse", it holds back a click with the middle or the right button on text for a moment, asks the application whether there is a text field, and passes the click on if not.
- **Keyboard.** Wisp listens to it only while the bar is open, while you record a new shortcut, while another application holds one of the shortcuts of Wisp, and, with "Copy when selecting", after you have selected text in a text field until the next key or a click elsewhere. It then only checks whether that key replaces the text. If you set "Keyboard selection" to "Automatic", it listens the whole time, except while it is paused. It then only checks whether a key selects text, such as <kbd>Shift</kbd> with an arrow key, and keeps nothing you type. This is off by default.
- **Buttons you add.** They can open web pages only, not programs or files, and only when you click them. The one exception is the Spotify button from the list, which searches in the Spotify app if it is installed.
- **Internet.** Wisp asks GitHub for the latest version, downloads it, and replaces itself. It asks you before that if you set "Updates" to "Ask first". When you select an amount in another currency, it downloads the daily rates of the European Central Bank, without telling anyone the amount. You can turn both off. Wisp connects only through HTTPS and installs a file only if its SHA-256 matches the one GitHub lists. The README lists [what your browser gets](README.md#what-goes-online) when you click a button that opens it.
