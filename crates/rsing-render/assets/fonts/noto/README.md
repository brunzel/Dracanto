# Embedded supplemental fonts

Fraunces and [Dracanto Sans](../README.md) are the primary Latin fonts. These unmodified SIL
Open Font License fonts add coverage without installation or network access at
runtime. `sources.json` records the exact download URLs, embedded version
strings, byte sizes and SHA-256 checksums. Each family ships with its complete
upstream license. The CJK URLs are pinned to release Sans2.004; the other files
are pinned by their checksums.

| Font | Version | Use |
|---|---|---|
| Noto Sans | 2.015 | Cyrillic headings and extended Latin fallback |
| Noto Sans Devanagari | 2.007 | Hindi and Marathi |
| Noto Sans Bengali | 3.011 | Bengali |
| Noto Sans Telugu | 2.005 | Telugu |
| Noto Sans Tamil | 2.004 | Tamil |
| Noto Sans CJK JP | 2.004 | Japanese regional glyphs |
| Noto Sans CJK SC | 2.004 | Simplified Chinese regional glyphs |

Font binaries total 37,289,284 bytes (35.56 MiB). The CJK fonts are not reduced to
the characters of the user interface, because song titles, lyrics and player
names may need any of them. For other scripts the game falls back to the fonts of
the system. The tests check all interface languages with the embedded fonts only.

---

*This text was written with AI. See [Made with AI](../../../../../README.md#made-with-ai).*
