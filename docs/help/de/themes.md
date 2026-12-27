# Designs und Canti

Ein Design ändert die Farben des Spiels, und Canti bekommt ein anderes Accessoire. Du wählst es unter
**Einstellungen → Bild und Video → Design**.

Dracanto hat sieben Designs: **Starlight**, **Aurora**, **Afterglow**, **Warm Sand**, **Sage**, **Midnight**
und **Retro Blue**. Retro Blue hat einen eigenen Hintergrund mit einem Band aus funkelnden Sternen am unteren
Rand. Es verneigt sich vor den Karaokespielen der 2000er-Jahre.

## Dein eigenes Design

Ein Design ist ein Ordner mit der Datei `base.yaml`. Er heißt so, wie das Design heißen soll.

1. Lege im [Ordner mit deinen Daten](data.md#wo-sie-liegen) einen Ordner `Themes` an. Unter Windows und Linux
   darf er auch neben dem Programm liegen.
2. Lege darin einen Ordner für dein Design an, zum Beispiel `my_theme`.
3. Schreibe die Datei `base.yaml` hinein.
4. Starte das Spiel neu. Jetzt steht das Design in den Einstellungen.

```yaml
BG: "#101820"
SURFACE: "#1B2733"
TEXT: "#F5F1E8"
ACCENT: "#FF7A59"
GOLD: "#FFC857"
```

- Farben schreibst du als `#RRGGBB` oder `#RGB`.
- Farben, die du weglässt, kommen aus Warm Sand. Heißt dein Ordner wie ein eingebautes Design, zum Beispiel
  `aurora`, kommen sie aus diesem.
- Eine zweite Datei ändert nur die Farben einer Seite des Spiels. Sie heißt `splash`, `main_menu`, `settings`,
  `player_select`, `song_select`, `gameplay`, `results`, `stats`, `editor` oder `pitch_test`, mit der Endung
  `.yaml`.
- Zeilen mit Fehlern werden übersprungen. Das Spiel nennt sie im Terminal.

| Farben | Wofür |
|---|---|
| `BG`, `SURFACE`, `SURFACE_SOFT` | Hintergrund und Flächen |
| `PANEL`, `PANEL_SOFT`, `PANEL_BORDER`, `BORDER` | Karten und ihre Ränder |
| `TEXT`, `TEXT_DIM`, `TEXT_MUTED` | Text, von kräftig bis leise |
| `ACCENT`, `ACCENT_2`, `ACCENT_HOT` | Auswahl und Hervorhebungen |
| `SUCCESS`, `GOLD`, `DANGER`, `INFO` | Meldungen, goldene Noten und Sterne |
| `SCRIM`, `ON_SCRIM` | dunkle Schicht über Videos und der Text darauf |
| `LYRICS_NEXT` | die nächste Zeile des Liedtextes |
| `CANTI_GLOW` | das Licht um Canti |

Fünf Farben folgen einer anderen, wenn du sie weglässt: `PANEL` nimmt `SURFACE`, `PANEL_SOFT` nimmt
`SURFACE_SOFT`, `BORDER` nimmt `PANEL_BORDER`, `SUCCESS` nimmt `ACCENT_2`, und `CANTI_GLOW` nimmt dein
`ACCENT`.

## Canti

Canti ist der Plüschdrache, der durch die Show führt. Er singt bei den Vorschauen mit, springt bei deinen Serien
und verbeugt sich nach dem Song. Passiert eine Weile nichts, hält er ein Nickerchen.

Du willst lieber ohne ihn singen? Ändere **Einstellungen → Allgemein → Canti**. Er fragt, ob er wirklich gehen
soll:

- **Bleib hier!** behält ihn.
- **Nur beim Singen** versteckt ihn vom Countdown bis zum Ende des Songs.
- **Ganz weg** versteckt ihn überall. Nur **Lerne Canti kennen** zeigt ihn noch.

<!-- id: MeetCanti -->
## Lerne Canti kennen

**Einstellungen → Allgemein → Lerne Canti kennen** zeigt alle seine 18 Animationen. Du kannst ihn drehen,
heranholen und verlangsamen. Mit **Bewegung: Reduziert** hält er still.

---

*Diese Seite wurde mit KI geschrieben. Siehe [Mit KI erstellt](about.md#mit-ki-erstellt).*
