# Localization

Dracanto speaks 21 languages. Settings → Language switches at once, without a restart.
All texts and fonts are part of the program.

**The translations were made with AI.** English is the original. Parts of the German
text were revised by a native speaker; no native speaker has read the others. If you speak
one of these languages, your corrections are very welcome, even for a single text. Hausa,
Nigerian Pidgin, Swahili, Telugu, Marathi and Tamil need them most.

## Languages

| Code | Language | Name in the settings | File |
|---|---|---|---|
| `en` | English | English | `i18n.rs` |
| `de` | German | Deutsch | `i18n.rs` |
| `es` | Spanish | Español | `i18n.rs` |
| `fr` | French | Français | `i18n.rs` |
| `it` | Italian | Italiano | `i18n.rs` |
| `zh-Hans` | Chinese, simplified | 简体中文 | `locales/zh-Hans.rs` |
| `hi` | Hindi | हिन्दी | `locales/hi.rs` |
| `bn` | Bengali | বাংলা | `locales/bn.rs` |
| `pt-BR` | Portuguese, Brazil | Português (Brasil) | `locales/pt-BR.rs` |
| `id` | Indonesian | Bahasa Indonesia | `locales/id.rs` |
| `ru` | Russian | Русский | `locales/ru.rs` |
| `ja` | Japanese | 日本語 | `locales/ja.rs` |
| `pcm` | Nigerian Pidgin | Naijá | `locales/pcm.rs` |
| `mr` | Marathi | मराठी | `locales/mr.rs` |
| `vi` | Vietnamese | Tiếng Việt | `locales/vi.rs` |
| `te` | Telugu | తెలుగు | `locales/te.rs` |
| `sw` | Swahili | Kiswahili | `locales/sw.rs` |
| `ha` | Hausa | Hausa | `locales/ha.rs` |
| `tr` | Turkish | Türkçe | `locales/tr.rs` |
| `tl` | Tagalog | Tagalog | `locales/tl.rs` |
| `ta` | Tamil | தமிழ் | `locales/ta.rs` |

The files are in `crates/rsing-ui/src/`. The code is stored in the settings of the players:
never change it, not even its upper and lower case. An unknown code means English.

## How a text is found

The English text is the key. `crates/rsing-ui/src/i18n.rs` offers:

| Function | Use |
|---|---|
| `tr("Settings")` | a fixed text |
| `numbered("Page {n}", 3)` | a text with one number `{n}` |
| `message("{name} picks the song", &[("name", name)])` | a text with named placeholders |

Each of the 21 catalogs holds 584 texts. A text that is in none of them appears in
English. No test reports that.

What goes through the catalog:

- **Yes:** everything the game itself says: titles, buttons, hints, dialogs, empty pages
  and errors. Translate before measuring the text.
- **No:** names of players, songs, artists, folders, devices and themes, and lyrics. They
  could equal a key by chance and would then be translated.
- **No:** numbers, units and times. Only the sentence around them is a text.
- **No:** technical details of an error and other messages for the terminal. They stay
  English; the player sees a translated sentence.
- **No:** the message box of the system when the game cannot start or has to close.

Write whole sentences with placeholders. Never join pieces: the order of words differs.

## Changing texts

**Correct a translation:** change it in the file of the language. For German, Spanish,
French and Italian, that is the column in `MESSAGES` in `i18n.rs`.

**Add a text:**

1. Add a row to `MESSAGES`: English, German, Spanish, French, Italian.
2. Add `("English key", "translation"),` to each of the 16 files in `locales/`. The order
   within a file does not matter.
3. Use the key in the code with `tr`, `numbered` or `message`.

**Change an English text:** it is the key, so change it in `MESSAGES`, in all 16 files and
wherever the code uses it. Then check whether the translations still say the same.

**Remove a text:** delete the row and the entry in all 16 files.

The tests compare the catalogs. They fail for a missing, additional or doubled key, for an
empty text and for different placeholders.

### Placeholders

- A placeholder is a name in braces, such as `{duration}`. Keep the name in English.
- Each translation contains the same placeholders, each as often as in English. Their
  place in the sentence is free.
- The game inserts the content unchanged. It can be long, for example a name.
- There are no plural forms. Choose words that fit every number, such as "Songs: {n}".
- Other braces are not possible in a text.

## Adding a language

1. `crates/rsing-library/src/language.rs`: append the language to `Language`,
   `Language::ALL`, `PERSISTED_LANGUAGE_CODES` and the list in `native_name`, and raise the
   lengths of the arrays. The position links these lists, so append at the end of each.
2. `crates/rsing-ui/src/locales/<code>.rs`: copy a file and translate its texts. Append
   `(Language::X, &include!("locales/<code>.rs")),` to `ADDITIONAL` in `i18n.rs`, in the
   order of `Language`. A test checks that the languages are complete and in order.
3. `language_flag` in `crates/rsing-render/src/icons.rs`: draw a symbol. Without one, the
   language gets that of English.
4. Fonts: Fraunces and Dracanto Sans cover Latin letters, Noto Sans adds further Latin
   letters, Cyrillic and Greek, and other Noto fonts add Devanagari, Bengali, Tamil, Telugu,
   Chinese and Japanese. Another script needs a font with a free license in
   `crates/rsing-render/assets/fonts/noto` (with its license, `README.md` and
   `sources.json`), an entry in `SUPPLEMENTAL_FONTS` and its characters in `script_family`,
   both in `crates/rsing-render/src/text.rs`.
5. `tools/localization-scenes.py`: add the code to `CODES`.
6. Add the language to the table above and to the lists in the guide.

The layout runs from left to right. No language written from right to left has been tried.

## Glossary

| Term | Meaning | Translation |
|---|---|---|
| Dracanto, Canti | the game and its dragon (KAN-tee) | never |
| Challenge | tournament of duels between friends | stays "Challenge" in all languages |
| VS | between the two names of a duel | stays "VS" |
| Medley | short parts of several songs in a row | the usual word for it, otherwise "Medley" |
| Joker | draws another song for a round of a Challenge | the word for a wild card |
| Standings | table of a Challenge | as in sports |
| Line | one line of the lyrics | not a queue |
| Line bonus | additional points for well sung lines | |
| Golden notes | notes that count twice | |
| Streak | notes hit in a row | as in games |
| Profile, guest | saved player, player without a profile | |
| Noise gate | loudness below which a sound counts as silence | plain words, no studio term |
| Mic delay | how late the voice arrives in the game | |
| Picture offset | shift between picture and sound | |
| Semitones, cents | musical intervals; 100 cents are a semitone | as in music lessons |
| View | what the singing screen shows | a noun |
| Motion | how much the interface moves | must differ from "Animation" |
| Collage | videos of songs moving behind the menus | |

Tone and form:

- Talk to the singers directly, warmly and briefly, as a friend would. One person gets the
  informal singular where the language has one. Texts with "you all" or "everyone" address
  the whole group.
- Buttons are one or two words. Explanations are whole, simple sentences.
- Keys have the names that the catalog of the language already uses. Most keep `Enter`,
  `Esc` and `PgUp`; French has Entrée and Échap, Spanish Intro, Italian Invio, German
  Bild ↑. Function keys and the letters of shortcuts never change.
- Use the same word for the same thing everywhere. Look for it in the file first.
- Keep `…`, `·` and the spaces between the parts of a hint.
- A translation that equals the English text needs a reason: a name, a key, a unit or a
  word that the language has borrowed.

## Room for long texts

On average, the longest catalogs (Tagalog and Tamil) need a fifth more letters than English;
short words can be two or three times as long. The interface helps itself in two ways, both in
`crates/rsing-ui/src/starlight.rs`:

- `fit` makes a single line smaller and, if that is not enough, cuts it off with "…".
- `paragraph` makes a text of several lines smaller, down to 65 % of its size.

A shorter translation is better than a small one. Tests measure the tight places in all
languages: explanations and measured values on the microphone page, help for a muted
microphone, dialogs, and the buttons while singing, in the song selection and on Canti's
page. The names of the settings must also differ from each other.

## Checking a language

```sh
cargo test -p rsing-library --test settings   # codes and saving
cargo test -p rsing-ui -p rsing-bin           # catalogs, letters in the fonts, layout
```

Then look at the screens. This needs a GPU and uses invented songs and names:

```sh
export RSING_SCENE_LANGUAGE=sw RSING_SCENE_FILTER=acceptance
out="$PWD/target/localization"
RSING_SCENE_OUTPUT="$out/main" \
    cargo test --release -p rsing-bin export_starlight_scenes -- --ignored
RSING_STATS_SCENES="$out/stats" \
    cargo test --release -p rsing-bin export_stats_scenes -- --ignored
RSING_MODEL_OUTPUT="$out/canti" RSING_MODEL_CLIP=language-sw \
    cargo test --release -p rsing-bin export_model_test_scenes -- --ignored
RSING_EDITOR_OUTPUT="$out/editor/sw" RSING_SCENE_FILTER= \
    RSING_SCENE_SIZES=1280x720,1920x1080,2560x1440 \
    cargo test --release -p rsing-bin export_editor_scenes -- --ignored
python3 tools/motion-scenes.py --languages sw --modes normal --sizes 1280x720 \
    --cases countdown-long,run-up,pause-long,pause-muted,results-long,results-delay,duet-results
```

`python3 tools/localization-scenes.py` does the first four for all languages. It writes
123 screens per language in 1280×720, 1920×1080 and 2560×1440. More about the exporters is
in [DEVELOPMENT.md](DEVELOPMENT.md#pictures-of-the-screens).

Look for:

- texts that are cut off, very small, or outside their button or card
- English texts that were forgotten
- empty boxes instead of letters, or wrongly joined letters
- words that mean something else in this place
- names of players, songs and devices, which must be unchanged

---

*This text was written with AI. See [Made with AI](../README.md#made-with-ai).*
