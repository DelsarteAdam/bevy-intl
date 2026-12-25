# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
This project adheres to [Semantic Versioning](https://semver.org/).

## [0.5.2] - 2026-12-25

### Added

- `I18nPartial::t_with_plural_decimal(key, count, args)`: `t_with_plural_args` for a count with decimals (`f64`). The form follows the CLDR rules for decimals: in Polish, `1.4` takes `"other"`, where a count rounded to `2` took `"few"`.

## [0.5.1] - 2026-12-17

### Fixed

- `pseudo`: the brackets, and the words that lengthen a text with no translation, no longer break a Markdown table, image or code block at the start or the end of a text. The brackets go inside the first and last cells of a table, and on their own line next to an image or a code block.

## [0.5.0] - 2026-12-16

### Added

- **The `pseudo` test language**, behind the new `pseudo` feature (off by default). Each text is the widest of its translations, or the fallback text made longer when there is none, with accented capitals and brackets: one look at a screen shows what breaks once translated. Placeholders, code between backticks, link targets and tags are left alone. It is not in `available_languages()`.
- `BEVY_INTL_LANG` (with the feature `pseudo`): forces a language at launch, `pseudo` or a real one, whatever `set_lang` asks for.
- `I18nConfig.pseudo: PseudoConfig` (with the feature `pseudo`): turns each effect on or off, leaves out languages (`ignored_languages`) or texts (`ignored_keys`), and stretches the `LineHeight` of Bevy texts (`line_height_scale`).
- Example `pseudo`.

### Fixed

- Locales with a region such as `pt-BR` or `zh-CN` had no CLDR plural rules, so they fell back to the anglo-centric ones, with a warning. They now follow the rules of their language (`pt`, `zh`).
- `zh-CN`, and any known language with a region missing from the built-in list, is no longer reported as an unrecognized locale code.

## [0.4.1] - 2026-12-07

### Added

- `I18nPartial::t_with_plural_args(key, count, args)`: picks the plural form from `count` like `t_with_plural`, then replaces every named placeholder like `t_with_args` (`"{{count}} files in {{folder}}"`). `t_with_plural` is now this method without args.

## [0.4.0] - 2026-11-10

### Added

- `I18nPartial::try_t` and `try_t_with_args`: return `Option<String>` (`None` for a missing key) and never log a warning. For keys that may be missing on purpose.
- `I18nPartial::has(key)`: whether the key exists in the current or fallback language, whatever its shape.
- `BEVY_INTL_MESSAGES_DIR` build-time variable: tells `build.rs` where the game's `messages/` folder is, for bundled translations (WASM, `bundle-only`). Set it in the game's `.cargo/config.toml` with `relative = true`.

### Changed

- Updated to Bevy 0.20 (no public API changes).
- A relative `messages_folder` is now looked up like Bevy's `assets/`: under `BEVY_ASSET_ROOT`, then `CARGO_MANIFEST_DIR`, then next to the executable, then in the working directory. Absolute paths are unchanged.
- Missing-key and missing-placeholder warnings are logged once per key instead of on every call (a UI redrawn every frame used to flood the console).
- When bundled translations are empty and bevy-intl falls back to the filesystem, it now uses `I18nConfig.messages_folder` instead of a hard-coded `"messages"`.
- `t_with_gender` now logs a warning (once) for a missing key, like the other methods.

### Fixed

- **Bundled translations never worked for projects depending on bevy-intl.** `build.rs` searched for `messages/` from bevy-intl's own folder (and its parent folders), never from the game's, so it bundled an empty JSON and printed "No messages/ folder found … This is normal" on every build. It now reads `BEVY_INTL_MESSAGES_DIR`, only warns when bundling is actually expected (WASM or `bundle-only`), reports the path of invalid JSON files, and watches the right folder for changes.

## [0.3.0] - 2026-05-05

### Added

- `t_with_args(key, &[(name, value)])` — proper **named** placeholder substitution; placeholder names in the JSON are matched against the keys you pass (the previous API silently ignored names and consumed args by position).
- `t_with_gender_and_args` — named-placeholder counterpart for gendered translations.
- `t_with_gender_and_plural(key, gender, count)` — combine gender and CLDR plural in a single call (driven by the new `SectionValue::Nested` JSON shape).
- `try_set_lang` / `try_set_fallback_lang` returning `Result<(), I18nError>`; the public `I18nError` enum (currently `LocaleNotFound(String)`) implements `Display + std::error::Error`.
- `i18n_args!{ name = ..., count = ... }` declarative macro for ergonomic named arg lists.
- **Reactive UI**: `I18nText` component (with `#[require(Text)]`), `I18nMode` enum (`Plain`, `Args`, `Plural`, `Gender`, `GenderArgs`, `GenderPlural`), and an `update_i18n_text` system registered automatically by `I18nPlugin`. The system re-renders all `I18nText` entities when the language changes and incrementally re-renders `Added` / `Changed` ones the rest of the time.
- `LanguageChanged` message broadcast when the active language changes (Bevy 0.18 renamed buffered events to *messages* — read with `MessageReader<LanguageChanged>`).
- CLDR-correct plural rules via `intl_pluralrules`. Polish, Russian, Arabic etc. now resolve `one` / `few` / `many` / `other` correctly per CLDR.
- ISO/CLDR locale validation at startup: warns when a `messages/` folder name is not a recognized locale.
- `I18nConfig.warn_unknown_locales: bool` (default `true`) to silence the above for projects with intentional custom codes.
- Comprehensive unit + integration test suite (placeholder regex, plural fallback, locale validation, fallback-language behaviour, `I18nText` reactivity).

### Changed

- **Breaking** — `I18nPartial` now borrows its sections from `I18n` (zero-copy). Adds a lifetime parameter: `I18nPartial<'_>`. If you stored it in a struct, that struct now needs a lifetime; usually you can inline `i18n.translation("ui")` at the call site.
- **Breaking** — `SectionValue` adds a `Nested(HashMap<String, HashMap<String, String>>)` variant for gender × plural JSON. Order matters for `serde(untagged)`: the new variant is tried before `Map`, so plain string maps still parse as before.
- **Breaking** — `LanguageAppExt` methods now return `&mut Self` so they chain with the `App` builder; the trait is intended for build-time configuration before `app.run()`, not for use inside Bevy systems.
- `available_languages()` now returns an alphabetically-sorted list (was non-deterministic).
- MSRV bumped to **Rust 1.85** (uses `std::sync::LazyLock` and edition 2024).
- Internal field rename: `file_traductions` → `file_translations`, `fallback_traduction` → `fallback_translation` (private fields, no API impact).
- Crate description and various docstrings translated to English.

### Deprecated

- `t_with_arg(key, &[&dyn ToString])` — use `t_with_args` (named tuples or the `i18n_args!` macro) for proper named substitution. The deprecated path still works but uses **positional** order of appearance, ignoring placeholder names.
- `t_with_gender_and_arg` — use `t_with_gender_and_args`.

### Fixed

- **Infinite recursion** when loading translations on WASM with empty bundled data: `load_filesystem_translations` no longer calls `load_bundled_translations` on WASM, and the bundled-data fallback is gated to non-WASM targets.
- `replace_placeholders` produced inconsistent output through `Regex::split`; positional substitution now uses a stable counter via `Regex::replace_all`.
- `LanguageAppExt` example in docs (and README) showed `fn setup_language(mut app: ResMut<App>)`, which never compiled — `App` is not a `Resource`. Replaced with build-time chaining.
- Default and fallback languages are now validated against the loaded translations at startup; a warning is logged if either is missing.
- `t_with_args` (and the new fallible APIs) emit `warn!` when a key is missing or a placeholder name has no matching value, surfacing typos that previously stayed silent.

### Removed

- `once_cell` dependency (replaced by `std::sync::LazyLock`).
- "Hot-reloadable during development" claim from the README — no implementation exists.
- Top-level `#![allow(dead_code)]` from `lib.rs`. The `LOCALES` ISO table is now actively used by the startup locale validation.

[0.4.0]: https://github.com/DelsarteAdam/bevy-intl/releases/tag/v0.4.0
[0.3.0]: https://github.com/DelsarteAdam/bevy-intl/releases/tag/v0.3.0
