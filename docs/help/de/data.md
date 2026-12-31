# Daten und Startoptionen

## Wo sie liegen

Dracanto bewahrt seine Daten in einem Ordner auf:

| System | Ordner |
|---|---|
| macOS | `~/Library/Application Support/rsing/` |
| Windows | `%APPDATA%\rsing\` |
| Linux | `~/.config/rsing/` |

Alles bleibt auf deinem Computer. Das Spiel schickt nichts ins Internet. Es lädt eine einzige Datei
herunter, und das nur, wenn du es bestätigst: das Modell für [Instrumental per KI](settings.md#instrumental-per-ki).

Wenn du [Handys](open-mic.md) benutzt, öffnet das Spiel eine Seite in deinem eigenen Netz: Wer das Bild
gescannt hat, sieht dort die Songliste, die Namen und Wünsche der Gäste und kann Songs anhören und ihre
Texte lesen.

| Datei | Inhalt |
|---|---|
| `settings.json` | Einstellungen, Favoriten, die Wahl der Mikrofone und ihre Verzögerungen |
| `playlists.json` | deine [Playlists](playlists.md) |
| `statistics.sqlite3` | Profile, Verlauf und Rekorde |
| `contests` | Spielstände für Challenge, Liga, Teams, Tic Tac Toe und Turnier. Jede Spielart hat eine eigene Datei. [So spielst du weiter](party.md#später-weiterspielen) |
| `statistics.before-….sqlite3` | eine Kopie aus der Zeit, bevor eine neuere Version des Spiels die Statistiken geändert hat; du kannst sie löschen, wenn alles funktioniert |
| `statistics.before-delete.sqlite3` | eine Kopie aus der Zeit, bevor du [Ergebnisse gelöscht](statistics.md#ergebnisse-löschen) hast |
| `song-files.json` | welche Songs in deinen Dateien standen, als das Spiel sie zuletzt gelesen hat; damit bleiben deine Ergebnisse bei einem Song, den du in einem anderen Programm änderst |
| `editor-shortcuts.json` | Tasten, die du im Song-Editor geändert hast |
| `phones` | Schlüssel und Zertifikat für die Seite der [Handys](open-mic.md) und welche Handys Mikrofone sind, dazu der [letzte Abend](open-mic.md#an-einem-anderen-tag-weitermachen) von Open Mic (`evening.json`); löschst du den Ordner, während das Spiel geschlossen ist, gelten gedruckte Bilder nicht mehr |
| `models` | das Modell für [Instrumental per KI](settings.md#instrumental-per-ki), 84 MB, wenn du es heruntergeladen hast |
| `backing-cache` | Songs ohne ihren Gesang, erzeugt von **Instrumental per KI**, bis zu 2 GiB; schließe das Spiel, bevor du den Ordner löschst; das Spiel erzeugt sie neu |
| `Themes` | ein Ordner für deine eigenen [Designs](themes.md); du legst ihn selbst an |
| `settings.json.bak` | eine Einstellungsdatei, die sich nicht lesen ließ; das Spiel hat dann mit den üblichen Einstellungen begonnen |
| `recovery` | ein Ordner mit nicht gespeicherter Arbeit aus dem Song-Editor; jede Datei ist ab ihrer zweiten Zeile eine vollständige Songdatei; löschst du den Ordner, ist die Arbeit verloren |

[Bilder vom Bildschirm](camera-and-recording.md#bilder-vom-bildschirm), das Sitzungsprotokoll und
[aufgenommene Stimmen](camera-and-recording.md#die-stimmen-aufnehmen) liegen nicht in diesem Ordner. Normalerweise sind
sie in Ordnern namens `Dracanto` bei deinen Bildern und deiner Musik.

<!-- id: Portable -->
## Das Spiel mitnehmen

Dracanto kann alles neben dem Programm aufbewahren, zum Beispiel auf einem USB-Stick:

1. Entpacke das Spiel in einen Ordner, in den du schreiben darfst, also nicht nach `Programme`.
2. Lege neben das Programm eine leere Textdatei mit dem Namen `portable.txt`. Auf dem Mac kommt sie neben
   `Dracanto.app`.
3. Starte das Spiel.

Alles aus der Tabelle oben liegt jetzt im Ordner `Data` neben dem Programm. Wenn du keinen anderen
[Ordner für Bilder und Protokolle](settings.md#ordner-für-bilder-und-protokolle) wählst, kommen auch Bilder,
Aufnahmen und das Sitzungsprotokoll dorthin. Der Hauptordner deiner Songs ist `Songs` neben dem Programm.

Hast du auf diesem Computer schon gespielt, fragt das Spiel beim ersten Start, ob es deine
Einstellungen, Profile und Ergebnisse kopieren soll. Das Original bleibt, wo es ist. Songs werden nicht kopiert. Danach startet
das Spiel neu.

[Songordner](settings.md#songordner) auf demselben Laufwerk werden auch dann gefunden, wenn das Laufwerk am
nächsten Computer einen anderen Buchstaben oder Namen bekommt.

Kann das Spiel in seinem Ordner nicht schreiben, sagt es das und startet nicht. Verschiebe dann den Ordner des
Spiels an einen anderen Ort oder lösche `portable.txt`. Die Option `--data` hat Vorrang vor `portable.txt`.

**Mac:** macOS führt eine App aus dem Internet manchmal an einem versteckten Ort aus, bis du sie verschoben
hast. Bemerkt das Spiel `portable.txt` nicht, verschiebe `Dracanto.app` im Finder in einen anderen Ordner und
wieder zurück.

## Eine Sicherung machen

Schließe das Spiel und kopiere den ganzen Ordner von [oben](#wo-sie-liegen) oder den Ordner `Data` eines
[Spiels zum Mitnehmen](#das-spiel-mitnehmen). Songs, Bilder und Aufnahmen sind darin nicht enthalten. Für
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
| NVIDIA Jetson | `jetson` |

Die Pakete von der Download-Seite kennen unter Windows `d3d11va` und `dxva2`, unter Linux `cuda` (NVIDIA)
und `vulkan`. Auf einem Jetson kennt jedes Paket für ARM `jetson`. Die anderen Methoden brauchen ein
selbst gebautes Spiel.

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
