//! The `pseudo` language: made-up texts that put an interface to the test.
//! See "Testing your UI" in the README, and [`PseudoConfig`].
//!
//! Built once, when the translations are loaded:
//!
//! ```text
//! for each key: the widest of its translations (or the fallback text, longer)
//!     -> accents on the vowels -> brackets
//! ```

use std::collections::{ BTreeSet, HashMap };
use std::sync::LazyLock;

use bevy::prelude::*;
use bevy::text::LineHeight;
use regex::Regex;

use crate::{ ARG_RE, FileMap, I18n, I18nConfig, LangMap, SectionMap, SectionValue };

/// The name of the test language, for `set_lang` and [`LANG_VAR`].
pub const PSEUDO_LANG: &str = "pseudo";

/// The environment variable that forces a language at launch, `pseudo` or a
/// real one. Only read with the feature `pseudo`.
pub const LANG_VAR: &str = "BEVY_INTL_LANG";

/// What the [`pseudo`](PSEUDO_LANG) language does to the texts.
///
/// Everything is on by default, except the line height. Turn an effect off to
/// see which one breaks a screen.
///
/// ```rust
/// use bevy_intl::{ I18nConfig, PseudoConfig };
///
/// let config = I18nConfig {
///     pseudo: PseudoConfig {
///         // No Japanese font in the game yet.
///         ignored_languages: vec!["ja".to_string()],
///         ..Default::default()
///     },
///     ..Default::default()
/// };
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct PseudoConfig {
    /// Width, and height through the lines that wrap: each text is the widest
    /// of its translations. A text with no translation yet is the fallback
    /// one, made longer the way short and long texts usually grow.
    pub widen: bool,
    /// Height of the glyphs: vowels become accented capitals (`NÉw gÀmÉ`), `c`
    /// becomes `Ç`. They show a line that cuts its top or its bottom.
    pub accents: bool,
    /// `[` and `]` around each text. A missing `]` is a text cut short; a text
    /// without brackets does not come from the translations.
    pub brackets: bool,
    /// Multiplies the [`LineHeight`] of every Bevy text while the language is
    /// on. 1.0 (the default) changes nothing. Bevy's line height does not
    /// follow the font: use this if you raise it for some languages, around
    /// 1.25 for Thai or Korean.
    pub line_height_scale: f32,
    /// Languages left out of the widest, by folder name. For those your fonts
    /// cannot draw yet: their missing glyphs are narrower than the real ones.
    pub ignored_languages: Vec<String>,
    /// Texts left as they are, as `"file/key"`: code shown to the player, a
    /// text the game reads. Code between backticks is already left alone.
    pub ignored_keys: Vec<String>,
}

impl Default for PseudoConfig {
    fn default() -> Self {
        Self {
            widen: true,
            accents: true,
            brackets: true,
            line_height_scale: 1.0,
            ignored_languages: Vec::new(),
            ignored_keys: Vec::new(),
        }
    }
}

// ---------- The texts ----------

/// Every text of every language, as the `pseudo` language shows it.
pub(crate) fn build(langs: &LangMap, fallback_lang: &str, config: &PseudoConfig) -> FileMap {
    let empty = FileMap::new();
    let fallback = langs.get(fallback_lang).unwrap_or(&empty);
    // Sorted: the same texts at every launch.
    let mut others: Vec<(&String, &FileMap)> = langs
        .iter()
        .filter(|(lang, _)| *lang != fallback_lang && !config.ignored_languages.contains(lang))
        .collect();
    others.sort_by_key(|(lang, _)| *lang);
    let others: Vec<&FileMap> = others.into_iter().map(|(_, files)| files).collect();

    let files: BTreeSet<&String> = fallback.keys().chain(others.iter().flat_map(|files| files.keys())).collect();
    files
        .into_iter()
        .map(|file| {
            let base = fallback.get(file);
            let others: Vec<&SectionMap> = others.iter().filter_map(|files| files.get(file)).collect();
            let keys: BTreeSet<&String> = base
                .into_iter()
                .chain(others.iter().copied())
                .flat_map(|section| section.keys())
                .collect();
            let section = keys
                .into_iter()
                .filter_map(|key| {
                    let others: Vec<&SectionValue> = others.iter().filter_map(|section| section.get(key)).collect();
                    let base = base.and_then(|section| section.get(key));
                    if config.ignored_keys.contains(&format!("{file}/{key}")) {
                        return Some((key.clone(), base.or(others.first().copied())?.clone()));
                    }
                    Some((key.clone(), pseudo_value(base, &others, config)?))
                })
                .collect();
            (file.clone(), section)
        })
        .collect()
}

/// One key. It keeps the shape of the fallback value, with every form of every
/// language: whatever form a game asks for is there, with the widest text.
fn pseudo_value(base: Option<&SectionValue>, others: &[&SectionValue], config: &PseudoConfig) -> Option<SectionValue> {
    let shape = base.or(others.first().copied())?;
    let own = texts(shape);
    let known: BTreeSet<String> = own.iter().flat_map(|text| placeholders(text)).collect();
    // A translation with a placeholder of its own would show it unfilled.
    let usable = |text: &&str| placeholders(text).is_subset(&known);
    let translations = others.iter().flat_map(|value| texts(value)).filter(usable);

    let text = if !config.widen {
        None
    } else if base.is_some() && others.is_empty() {
        widest(own.iter().copied()).map(lengthened)
    } else {
        widest(own.iter().copied().chain(translations)).map(str::to_string)
    };
    // Without `widen`, each form keeps its own text.
    let show = |own: &str| decorated(text.as_deref().unwrap_or(own), config);

    Some(match shape {
        SectionValue::Text(own) => SectionValue::Text(show(own)),
        SectionValue::Map(forms) => {
            let mut out: HashMap<String, String> = HashMap::new();
            for value in others.iter().copied().chain([shape]) {
                if let SectionValue::Map(theirs) = value {
                    // Last, so that its own forms win without `widen`.
                    out.extend(theirs.iter().map(|(form, text)| (form.clone(), show(text))));
                }
            }
            debug_assert!(forms.keys().all(|form| out.contains_key(form)));
            SectionValue::Map(out)
        }
        SectionValue::Nested(_) => {
            let mut out: HashMap<String, HashMap<String, String>> = HashMap::new();
            for value in others.iter().copied().chain([shape]) {
                if let SectionValue::Nested(theirs) = value {
                    for (gender, forms) in theirs {
                        let shown = forms.iter().map(|(form, text)| (form.clone(), show(text)));
                        out.entry(gender.clone()).or_default().extend(shown);
                    }
                }
            }
            SectionValue::Nested(out)
        }
    })
}

/// Every text of a value, in a steady order.
fn texts(value: &SectionValue) -> Vec<&str> {
    let mut texts: Vec<&str> = match value {
        SectionValue::Text(text) => vec![text],
        SectionValue::Map(forms) => forms.values().map(String::as_str).collect(),
        SectionValue::Nested(genders) => genders.values().flat_map(|forms| forms.values()).map(String::as_str).collect(),
    };
    texts.sort_unstable();
    texts
}

fn placeholders(text: &str) -> BTreeSet<String> {
    ARG_RE.captures_iter(text).map(|found| found[1].to_string()).collect()
}

fn widest<'a>(texts: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    // The first of equals: the fallback text comes first.
    texts.fold(None, |best: Option<(&str, f32)>, text| {
        let wide = width(text);
        match best {
            Some((_, most)) if wide <= most => best,
            _ => Some((text, wide)),
        }
    }).map(|(text, _)| text)
}

/// About how wide a text is, in font sizes. The font of the game is not known here; with
/// these classes the text picked is within 10 % of the true widest in more
/// than 99 % of 5,842 labels in 11 languages (Arial, Georgia, Segoe UI).
fn width(text: &str) -> f32 {
    ARG_RE.replace_all(text, "0000").chars().map(char_width).sum()
}

fn char_width(c: char) -> f32 {
    match c {
        // Combining marks: over the letter before.
        '\u{300}'..='\u{36f}' | '\u{e31}' | '\u{e34}'..='\u{e3a}' | '\u{e47}'..='\u{e4e}' => 0.0,
        // Hangul, kana, ideographs, full-width forms.
        '\u{1100}'..='\u{115f}' | '\u{2e80}'..='\u{9fff}' | '\u{ac00}'..='\u{d7a3}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ff60}' => 1.0,
        'i' | 'I' | 'l' | 'j' | 'f' | 't' | 'r' | 'ì' | 'í' | 'î' | 'ï' | 'І' | 'і' | 'Ї' | 'ї' => 0.32,
        ' ' | '\u{a0}' | '.' | ',' | ':' | ';' | '\'' | '’' | '!' | '|' | '(' | ')' | '[' | ']' | '-' => 0.32,
        'm' | 'w' | 'M' | 'W' | 'м' | 'ш' | 'щ' | 'ж' | 'ю' | 'ф' | 'ы' | 'Ш' | 'Щ' | 'Ж' | 'Ю' | 'М' | 'Ф' | 'Ы' | '@' | '%' | '—' => 0.85,
        c if c.is_uppercase() => 0.65,
        _ => 0.53,
    }
}

/// Added to a text with no translation: words, so that it wraps like a text.
const FILLER: [&str; 10] = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"];

/// The text, as much longer as translations from English usually are: IBM's
/// figures, quoted by <https://www.w3.org/International/articles/article-text-size>.
fn lengthened(text: &str) -> String {
    if !text.chars().any(char::is_alphabetic) {
        return text.to_string();
    }
    let length = text.chars().count();
    let factor = match length {
        0..=10 => 3.0,
        11..=20 => 2.0,
        21..=30 => 1.8,
        31..=50 => 1.6,
        51..=70 => 1.5,
        _ => 1.3,
    };
    let wanted = (length as f32 * factor).round() as usize;
    let mut out = text.to_string();
    let mut now = length;
    // Glued to a table or an image, the words would break it.
    let last = last_line(text);
    let mut gap = if is_row(last) || is_alone(last) { "\n\n" } else { " " };
    for word in FILLER.iter().cycle() {
        if now >= wanted {
            break;
        }
        out.push_str(std::mem::replace(&mut gap, " "));
        out.push_str(word);
        now += word.len() + 1;
    }
    out
}

/// What accents must leave alone: placeholders, code (`` `…` ``), the target
/// of a Markdown link or image, tags (`<b>`), addresses, and `\n` written out.
static LITERAL_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?s)\{\{.*?\}\}|```.*?```|`[^`]*`|\]\([^)]*\)|</?[A-Za-z][^<>]*>|https?://\S+|\\[a-z]").unwrap()
});

/// A Markdown mark that only counts at the start of a line; `|` opens the row
/// of a table.
static MARK_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:\s+|#{1,6} |> |[-*] |\d+\. |\|)*").unwrap());

/// A Markdown image with nothing else on its line.
static IMAGE_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^!\[[^\]]*\]\([^)]*\)$").unwrap());

/// A line that must stay alone to count: an image, the fence of a code block,
/// the line under the headers of a table.
fn is_alone(line: &str) -> bool {
    let ruler = line.starts_with('|') && line.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '));
    ruler || line.starts_with("```") || IMAGE_RE.is_match(line)
}

/// A row of a Markdown table.
fn is_row(line: &str) -> bool {
    line.len() > 1 && line.starts_with('|') && line.ends_with('|')
}

fn last_line(text: &str) -> &str {
    text.trim_end().lines().last().unwrap_or("").trim()
}

/// `[` and `]` around a text, where they leave its Markdown standing: inside
/// the first and last cells of a table, on their own line next to an image or
/// a block of code.
fn bracketed(text: &str) -> String {
    let end = text.trim_end().len();
    let last = last_line(text);
    let (close, closing) = if is_alone(last) {
        (end, "\n]")
    } else if is_row(last) {
        (text[..end - 1].trim_end().len(), "]")
    } else {
        (end, "]")
    };
    let first = text.trim_start();
    let (open, opening) = if is_alone(first.lines().next().unwrap_or("").trim_end()) {
        (text.len() - first.len(), "[\n")
    } else {
        (MARK_RE.find(text).map_or(0, |mark| mark.end()), "[")
    };
    let mut out = text.to_string();
    // The end first: it does not move the start.
    out.insert_str(close, closing);
    out.insert_str(open, opening);
    out
}

/// The accents and the brackets. A text without a letter (`.`, `{{count}}`,
/// `1/2`) is data more than text: it stays as it is.
fn decorated(text: &str, config: &PseudoConfig) -> String {
    let mut literals = LITERAL_RE.find_iter(text).map(|found| found.range()).peekable();
    let mut out = String::with_capacity(text.len() + 8);
    let mut letters = false;
    for (at, c) in text.char_indices() {
        while literals.next_if(|range| range.end <= at).is_some() {}
        if literals.peek().is_some_and(|range| range.contains(&at)) {
            out.push(c);
            continue;
        }
        letters |= c.is_alphabetic();
        out.push(if config.accents { accented(c) } else { c });
    }
    if !letters {
        return text.to_string();
    }
    if config.brackets { bracketed(&out) } else { out }
}

/// The tallest usual form of a letter. Only Latin-1 and basic Cyrillic: nearly
/// every font has them.
fn accented(c: char) -> char {
    match c {
        'a' | 'A' => 'À',
        'e' | 'E' => 'É',
        'i' | 'I' => 'Î',
        'o' | 'O' => 'Ö',
        'u' | 'U' => 'Û',
        'y' | 'Y' => 'Ý',
        // Below the line.
        'c' | 'C' => 'Ç',
        'е' | 'Е' => 'Ё',
        'и' | 'И' => 'Й',
        // Already accented: the capital is taller. `ß` has none in one letter.
        c if !c.is_ascii() && c.is_lowercase() && matches!(c, '\u{c0}'..='\u{24f}') => {
            let mut upper = c.to_uppercase();
            match (upper.next(), upper.next()) {
                (Some(upper), None) => upper,
                _ => c,
            }
        }
        c => c,
    }
}

// ---------- The line height ----------

/// On a text whose line height is changed: its own one, and the one set.
#[derive(Component, Clone, Copy)]
pub(crate) struct Stretched {
    own: LineHeight,
    set: LineHeight,
}

/// Stretches the lines of every Bevy text while the `pseudo` language is on,
/// and gives them their own height back after.
pub(crate) fn stretch_lines(
    mut commands: Commands,
    i18n: Res<I18n>,
    config: Res<I18nConfig>,
    mut texts: Query<(Entity, &mut LineHeight, Option<&Stretched>)>
) {
    let scale = config.pseudo.line_height_scale;
    let on = i18n.get_lang() == PSEUDO_LANG && scale != 1.0;
    for (entity, mut height, stretched) in &mut texts {
        match (on, stretched) {
            // Still the one set here: nothing to do.
            (true, Some(stretched)) if stretched.set == *height => {}
            // A new text, or one whose height the game has just changed.
            (true, _) => {
                let own = *height;
                let set = match own {
                    LineHeight::Px(px) => LineHeight::Px(px * scale),
                    LineHeight::RelativeToFont(times) => LineHeight::RelativeToFont(times * scale),
                };
                *height = set;
                commands.entity(entity).insert(Stretched { own, set });
            }
            (false, Some(stretched)) => {
                if stretched.set == *height {
                    *height = stretched.own;
                }
                commands.entity(entity).remove::<Stretched>();
            }
            (false, None) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAIN: PseudoConfig = PseudoConfig {
        widen: true,
        accents: false,
        brackets: false,
        line_height_scale: 1.0,
        ignored_languages: Vec::new(),
        ignored_keys: Vec::new(),
    };

    fn langs(json: &str) -> LangMap {
        crate::parse_translation_value(serde_json::from_str(json).unwrap()).unwrap()
    }

    fn text(files: &FileMap, key: &str) -> String {
        match &files["ui"][key] {
            SectionValue::Text(text) => text.clone(),
            other => panic!("{key}: {other:?}"),
        }
    }

    #[test]
    fn the_widest_translation_wins() {
        let langs = langs(
            r#"{ "en": { "ui": { "new": "New game", "thin": "illi" } },
                 "fr": { "ui": { "new": "Nouvelle partie", "thin": "MWMW" } },
                 "de": { "ui": { "new": "Neues Spiel", "thin": "illi" } } }"#
        );
        let pseudo = build(&langs, "en", &PLAIN);
        assert_eq!(text(&pseudo, "new"), "Nouvelle partie");
        // As many letters: the width counts, not the number.
        assert_eq!(text(&pseudo, "thin"), "MWMW");

        let no_french = PseudoConfig { ignored_languages: vec!["fr".into()], ..PLAIN };
        assert_eq!(text(&build(&langs, "en", &no_french), "new"), "Neues Spiel");
    }

    #[test]
    fn an_ignored_key_is_left_alone() {
        let langs = langs(r#"{ "en": { "ui": { "code": "bugs = 99", "go": "Go" } }, "fr": { "ui": { "go": "Partir" } } }"#);
        let config = PseudoConfig { ignored_keys: vec!["ui/code".into()], ..Default::default() };
        let pseudo = build(&langs, "en", &config);
        assert_eq!(text(&pseudo, "code"), "bugs = 99");
        assert_eq!(text(&pseudo, "go"), "[PÀrtÎr]");
    }

    #[test]
    fn a_wide_script_counts_double() {
        assert!(width("選択") > width("abc"));
        assert!(width("選択") < width("Options"));
        // Thai marks sit over their letter.
        assert_eq!(width("ที่"), width("ท"));
    }

    #[test]
    fn an_untranslated_text_is_made_longer() {
        let langs = langs(r#"{ "en": { "ui": { "play": "Play", "dot": ".", "hi": "Hi {{name}}" } } }"#);
        let pseudo = build(&langs, "en", &PLAIN);
        assert_eq!(text(&pseudo, "play"), "Play one two");
        assert_eq!(text(&pseudo, "dot"), ".");
        assert!(text(&pseudo, "hi").starts_with("Hi {{name}} one"));
        // Never glued to a table or an image.
        assert_eq!(lengthened("| a | b |"), "| a | b |\n\none two three four");
        assert!(lengthened("cat\n![](a/b)").starts_with("cat\n![](a/b)\n\none"));
        let long = "word ".repeat(30);
        assert!(lengthened(&long).len() < long.len() * 14 / 10);
    }

    #[test]
    fn every_form_of_every_language_is_there() {
        let langs = langs(
            r#"{ "en": { "ui": { "n": { "one": "One pair", "other": "{{count}} pairs" } } },
                 "pl": { "ui": { "n": { "one": "para", "few": "{{count}} pary wszystkie", "many": "{{count}} par {{oops}} bardzo długie" } } } }"#
        );
        let SectionValue::Map(forms) = &build(&langs, "en", &PLAIN)["ui"]["n"] else { panic!() };
        for form in ["one", "few", "many", "other"] {
            // Not the one whose placeholder English does not know.
            assert_eq!(forms[form], "{{count}} pary wszystkie", "{form}");
        }
    }

    #[test]
    fn genders_and_plurals_keep_their_shape() {
        let langs = langs(
            r#"{ "en": { "ui": { "g": { "male": { "one": "a" }, "female": { "one": "bb" } } } },
                 "fr": { "ui": { "g": { "male": { "one": "cccc", "many": "d" } } } } }"#
        );
        let SectionValue::Nested(genders) = &build(&langs, "en", &PLAIN)["ui"]["g"] else { panic!() };
        assert_eq!(genders["female"]["one"], "cccc");
        assert_eq!(genders["male"]["many"], "cccc");
    }

    #[test]
    fn without_widen_each_form_keeps_its_text() {
        let langs = langs(
            r#"{ "en": { "ui": { "n": { "one": "a", "other": "b" } } }, "fr": { "ui": { "n": { "one": "cc", "other": "dd" } } } }"#
        );
        let SectionValue::Map(forms) = &build(&langs, "en", &PseudoConfig { widen: false, ..PLAIN })["ui"]["n"] else { panic!() };
        assert_eq!((forms["one"].as_str(), forms["other"].as_str()), ("a", "b"));
    }

    #[test]
    fn a_key_missing_in_the_fallback_is_kept() {
        let langs = langs(r#"{ "en": { "ui": {} }, "fr": { "ui": { "only": "Seul" }, "extra": { "k": "v" } } }"#);
        let pseudo = build(&langs, "en", &PLAIN);
        assert_eq!(text(&pseudo, "only"), "Seul");
        assert!(pseudo.contains_key("extra"));
    }

    #[test]
    fn accents_and_brackets_leave_code_alone() {
        let all = PseudoConfig::default();
        let cases = [
            ("New game", "[NÉw gÀmÉ]"),
            ("élan ß", "[ÉlÀn ß]"),
            ("Играть", "[Йграть]"),
            ("Hi {{name}}, use `len(a)`", "[HÎ {{name}}, ÛsÉ `len(a)`]"),
            ("![cat](img/cat.png) ok", "[![ÇÀt](img/cat.png) Ök]"),
            ("<b>bold</b>", "[<b>bÖld</b>]"),
            ("```\ncode\n```\ntext", "[\n```\ncode\n```\ntÉxt]"),
            ("text\n```\ncode\n```", "[tÉxt\n```\ncode\n```\n]"),
            ("![](a/b)\ntext", "[\n![](a/b)\ntÉxt]"),
            ("text\n![](a/b)\n", "[tÉxt\n![](a/b)\n]\n"),
            ("| A | B |\n|---|---|\n| x | `6` |", "| [À | B |\n|---|---|\n| x | `6`] |"),
            ("| | B |\n|---|---|\n| x | y |\n\nEnd", "| | [B |\n|---|---|\n| x | Ý |\n\nÉnd]"),
            ("## Title", "## [TÎtlÉ]"),
            ("- one\n", "- [ÖnÉ]\n"),
            // Data, not text.
            (".", "."),
            ("{{count}}", "{{count}}"),
            ("`x`", "`x`"),
            ("", ""),
        ];
        for (text, wanted) in cases {
            assert_eq!(decorated(text, &all), wanted);
        }
    }

    #[test]
    fn line_heights_are_stretched_then_given_back() {
        let mut app = App::new();
        let mut config = I18nConfig::default();
        config.pseudo.line_height_scale = 1.5;
        let mut i18n = I18n::for_test(langs(r#"{ "en": { "ui": { "a": "A" } } }"#), &config);
        i18n.set_lang(PSEUDO_LANG);
        app.insert_resource(config).insert_resource(i18n).add_systems(Update, stretch_lines);
        let relative = app.world_mut().spawn(LineHeight::RelativeToFont(1.2)).id();
        let pixels = app.world_mut().spawn(LineHeight::Px(20.0)).id();
        let height = |app: &App, entity| *app.world().get::<LineHeight>(entity).unwrap();

        // Twice: not stretched again.
        app.update();
        app.update();
        assert_eq!(height(&app, relative), LineHeight::RelativeToFont(1.2 * 1.5));
        assert_eq!(height(&app, pixels), LineHeight::Px(30.0));

        // Changed by the game meanwhile.
        *app.world_mut().get_mut::<LineHeight>(pixels).unwrap() = LineHeight::Px(40.0);
        app.update();
        assert_eq!(height(&app, pixels), LineHeight::Px(60.0));

        app.world_mut().resource_mut::<I18n>().set_lang("en");
        app.update();
        assert_eq!(height(&app, relative), LineHeight::RelativeToFont(1.2));
        assert_eq!(height(&app, pixels), LineHeight::Px(40.0));
    }
}
