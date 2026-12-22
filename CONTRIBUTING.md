# Contributing

Bug reports, translations, and pull requests are welcome.

## Report a bug

[Open an issue](https://github.com/oypkah/wisp/issues) and describe what you did, what happened, and what you expected. The version of Windows and the application in which you selected the text help a lot. Please report security problems [privately](SECURITY.md).

## Change the code

The README explains how to [build Wisp](README.md#install). [CLAUDE.md](CLAUDE.md) describes the architecture and the conventions of the code. For a larger change, please open an issue first, so that nobody works in vain.

Wisp stays small, so please avoid new dependencies. Run these before you open a pull request:

```powershell
cargo clippy --all-targets -- -D warnings
cargo test
```

## Correct or add a translation

Most translations have not been reviewed by native speakers yet, so corrections are especially welcome. Each language is one file in [`src/localization`](src/localization). To add one:

1. Copy `english.rs`, translate its strings, and set `locale_name` and `translation_language`.
2. Add the file to `mod.rs`.
3. Add the language to `UiLanguage` in `ui_language.rs`, including its `ALL` list.
4. Run `cargo test`, which reports translations that are too long for the settings window.

The settings window is not mirrored yet, so right-to-left languages need layout work first.
