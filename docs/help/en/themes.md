# Themes and Canti

A theme changes the colors of the game, and Canti gets another accessory. You choose it
under **Settings → Picture and video → Theme**.

Dracanto has seven themes: **Starlight**, **Aurora**, **Afterglow**, **Warm Sand**,
**Sage**, **Midnight** and **Retro Blue**. Retro Blue has a background of its own, with a
band of twinkling stars at the lower edge. It is a bow to the karaoke games of the 2000s.

## Your own theme

A theme is a folder with the file `base.yaml`. Its name is the name of the theme.

1. Make a folder `Themes` in the [folder with your data](data.md#where-it-is). On Windows
   and Linux it may also be beside the program.
2. Make a folder for your theme in it, for example `my_theme`.
3. Write the file `base.yaml` in it.
4. Start the game again. The theme is now in the settings.

```yaml
BG: "#101820"
SURFACE: "#1B2733"
TEXT: "#F5F1E8"
ACCENT: "#FF7A59"
GOLD: "#FFC857"
```

- Colors are written as `#RRGGBB` or `#RGB`.
- Colors that you leave out come from Warm Sand. If your folder has the name of a
  built-in theme, such as `aurora`, they come from that theme.
- A second file changes the colors of one screen only. It is named `splash`, `main_menu`,
  `settings`, `player_select`, `song_select`, `gameplay`, `results`, `stats`, `editor` or
  `pitch_test`, with the ending `.yaml`.
- Lines with mistakes are skipped. The game names them in the terminal.

| Colors | Used for |
|---|---|
| `BG`, `SURFACE`, `SURFACE_SOFT` | background and areas |
| `PANEL`, `PANEL_SOFT`, `PANEL_BORDER`, `BORDER` | cards and their edges |
| `TEXT`, `TEXT_DIM`, `TEXT_MUTED` | text, from strong to quiet |
| `ACCENT`, `ACCENT_2`, `ACCENT_HOT` | selection and highlights |
| `SUCCESS`, `GOLD`, `DANGER`, `INFO` | messages, golden notes and stars |
| `SCRIM`, `ON_SCRIM` | dark layer over videos, and the text on it |
| `LYRICS_NEXT` | the next line of the lyrics |
| `CANTI_GLOW` | the light around Canti |

Five colors follow another one if you leave them out: `PANEL` takes `SURFACE`,
`PANEL_SOFT` takes `SURFACE_SOFT`, `BORDER` takes `PANEL_BORDER`, `SUCCESS` takes
`ACCENT_2`, and `CANTI_GLOW` takes your `ACCENT`.

## Canti

Canti is the plush dragon who hosts the show. He sings along with previews, jumps for your
streaks and bows after the song. If nothing happens for a while, he takes a nap.

You would rather sing without him? Change **Settings → General → Canti**. He asks whether
he really has to go:

- **Stay!** keeps him.
- **Only while singing** hides him from the countdown to the end of the song.
- **Completely** hides him everywhere. Only **Meet Canti** still shows him.

<!-- id: MeetCanti -->
## Meet Canti

**Settings → General → Meet Canti** shows all of his 18 animations. You can turn him, zoom
in and slow him down. With **Motion: Reduced** he keeps still.

---

*This page was written with AI. See [Made with AI](about.md#made-with-ai).*
