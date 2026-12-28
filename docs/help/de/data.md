# Daten und Startoptionen

## Wo sie liegen

Dracanto bewahrt seine Daten in einem Ordner auf:

| System | Ordner |
|---|---|
| macOS | `~/Library/Application Support/rsing/` |
| Windows | `%APPDATA%\rsing\` |
| Linux | `~/.config/rsing/` |

Alles bleibt auf deinem Computer. Das Spiel schickt nichts ins Internet. Nur wenn du
[Handys](open-mic.md) benutzt, öffnet es eine Seite in deinem eigenen Netz: Wer das Bild gescannt hat,
sieht dort die Songliste, die Namen und Wünsche der Gäste und kann Songs
anhören und ihre Texte lesen.

| Datei | Inhalt |
|---|---|
| `settings.json` | Einstellungen, Favoriten und die Wahl der Mikrofone |
| `playlists.json` | deine [Playlists](playlists.md) |
| `statistics.sqlite3` | Profile, Verlauf und Rekorde |
| `statistics.before-….sqlite3` | eine Kopie aus der Zeit, bevor eine neuere Version des Spiels die Statistiken geändert hat; du kannst sie löschen, wenn alles funktioniert |
| `editor-shortcuts.json` | Tasten, die du im Song-Editor geändert hast |
| `phones` | Schlüssel und Zertifikat für die Seite der [Handys](open-mic.md) und welche Handys Mikrofone sind; löschst du den Ordner, während das Spiel geschlossen ist, gelten gedruckte Bilder nicht mehr |
| `Themes` | ein Ordner für deine eigenen [Designs](themes.md); du legst ihn selbst an |
| `settings.json.bak` | eine Einstellungsdatei, die sich nicht lesen ließ; das Spiel hat dann mit den üblichen Einstellungen begonnen |
| `recovery` | ein Ordner mit nicht gespeicherter Arbeit aus dem Song-Editor; jede Datei ist ab ihrer zweiten Zeile eine vollständige Songdatei; löschst du den Ordner, ist die Arbeit verloren |

[Bilder vom Bildschirm](camera-and-recording.md#bilder-vom-bildschirm), das Sitzungsprotokoll und
[aufgenommene Stimmen](camera-and-recording.md#die-stimmen-aufnehmen) liegen nicht in diesem Ordner. Normalerweise sind
sie in Ordnern namens `Dracanto` bei deinen Bildern und deiner Musik.

## Eine Sicherung machen

Schließe das Spiel und kopiere den ganzen Ordner. Songs, Bilder und Aufnahmen sind darin nicht enthalten. Für
einen Umzug auf einen anderen Computer legst du die Kopie
dort an dieselbe Stelle.

## Startoptionen

Im Alltag brauchst du sie nicht. Sie ändern, wie das Spiel startet. Schreibe sie hinter den Namen des Programms:

| Option | Wirkung |
|---|---|
| ein Ordner oder `--songs ORDNER` | Hauptordner der Songs; der erste zählt, weitere werden auch durchsucht |
| `--fullscreen`, `--windowed` | im Vollbild oder im Fenster starten |
| `--language CODE` | Sprache für diesen Start, zum Beispiel `de` |
| `--data ORDNER` | ein anderer Platz für Einstellungen, Statistiken, Profile und Designs |
| `--help`, `--version` | die Optionen oder die Version zeigen |

```sh
./dracanto --fullscreen --language de ~/Karaoke
```

Die Ordner aus der Einstellung [Songordner](settings.md#songordner) werden auch durchsucht.

## Umgebungsvariablen

Sie haben Vorrang vor den Einstellungen, und eine Option hat Vorrang vor ihnen.

| Variable | Wirkung |
|---|---|
| `RSING_SONGS` | Hauptordner der Songs |
| `RSING_THEMES` | Ordner mit deinen eigenen Designs; an den anderen Orten wird dann nicht gesucht |
| `RSING_RECORDINGS` | Ordner für aufgenommene Stimmen |
| `RSING_FULLSCREEN` | `1` startet im Vollbild, `0` im Fenster |
| `RSING_VIDEO_HWACCEL` | `none` dekodiert Videos ohne die Grafikkarte, `auto` ist normal |
| `RSING_AUDIO_OUTPUT` | Linux: Name des Ausgangs; `default` behält den des Systems |
| `RSING_MIC_FILTER` | Linux: `0` zeigt alle Eingabegeräte, auch solche, die meist keine Mikrofone sind |
| `RSING_FRAME_STATS` | `1` schreibt jede Sekunde die Bildzeiten ins Terminal |

`RSING_VIDEO_HWACCEL` kann auch die Methoden nennen, die versucht werden, getrennt durch Kommas:

| System | Methoden |
|---|---|
| macOS | `videotoolbox` |
| Windows | `d3d11va`, `dxva2`, `qsv`, `cuda`, `vulkan` |
| Linux | `cuda`, `vaapi`, `vdpau`, `drm`, `vulkan` |

Ein Beispiel für Linux:

```sh
RSING_FULLSCREEN=1 RSING_SONGS=~/Karaoke ./dracanto
```

Ein Beispiel für Windows, in der Eingabeaufforderung:

```bat
set RSING_FULLSCREEN=1
Dracanto.exe
```

---

*Diese Seite wurde mit KI geschrieben. Siehe [Mit KI erstellt](about.md#mit-ki-erstellt).*
