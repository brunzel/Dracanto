# Contributing to Dracanto

Bug reports, better translations and code are welcome, in English or German.

Please add no protected songs, covers, lyrics or videos, neither to an issue nor to the code.

## Report a bug

Look into [Troubleshooting](docs/help/en/troubleshooting.md) first. If that does not help, fill in the
[form for bugs](https://github.com/brunzel/Dracanto/issues/new?template=bug_report.yml).

Report vulnerabilities [privately](SECURITY.md). Questions and ideas have their place on Discord, in the
[UltraStar / Vocaluxe / Performous Community](https://discord.gg/M9FuYY3gCr).

## Correct a translation

The translations were made with AI, and most of them were never read by a native speaker. A single
corrected text helps. Without programming, [open an issue](https://github.com/brunzel/Dracanto/issues/new)
with the language, the text on the screen and your better one. To change it yourself, see
[Localization](docs/LOCALIZATION.md#changing-texts).

## Change the code

1. For anything larger than a correction, open an issue first, so that nobody works in vain.
2. Read the [working rules](AGENTS.md). They apply to people and coding agents and name the
   documents for each part of the game.
3. Set up your computer as in [Development](docs/DEVELOPMENT.md#requirements).
4. Make small changes, and add a test for every bug you fix and every rule you add. Songs in tests
   are invented.
5. Change the documents together with the behavior they describe. The help in the game is there in
   English and German; change both.
6. Run the [checks](docs/DEVELOPMENT.md#tests-and-checks) and open a pull request. Say what you could
   not check, for example because a device was missing.

Dracanto is published under the [MIT License](LICENSE). This applies to your contribution too.

---

*This text was written with AI. See [Made with AI](README.md#made-with-ai).*
