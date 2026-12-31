# Songs

Dracanto liest Songs im UltraStar-Format, das viele Karaokespiele benutzen. Ein Song
besteht aus einer Textdatei mit Noten und Liedtext und einer Musikdatei.

## Die Songsammlung

Die Sammlung ist ein Ordner auf deiner Festplatte. Wo er liegt, hängt vom System ab:

| System | Ordner |
|---|---|
| macOS, im Finder gestartet | `Dracanto` in deinem Ordner „Musik“; das Spiel legt ihn beim ersten Start an |
| Windows, Linux | `Songs` in dem Ordner, in dem du das Spiel startest, sonst `Songs` neben dem Programm |

Findet das Spiel keine Songs, zeigt die Songauswahl, in welchem Ordner es gesucht hat.

## Neue Songs

Songs, die du hinzufügst, während das Spiel läuft, erscheinen, wenn du in der Songauswahl `Strg+R`
(am Mac `Cmd+R`) drückst.
Dasselbe macht **Songs neu einlesen** im [Songmenü](song-selection.md#das-songmenü) und in den Einstellungen.
Die alte Liste bleibt, bis die neue da ist. Dein Song bleibt gewählt, und eine Liste für ein Medley behält
ihre Songs. Danach sagt das Spiel, wie viele Songs es gibt und wie viele davon neu sind.

Lässt sich ein Ordner nicht lesen, zum Beispiel weil seine Festplatte nicht angeschlossen ist, bleiben seine Songs
in der Liste, und das Spiel nennt den Ordner. Während eines Songs oder Wettkampfs wartet die neue Liste
bis zum Ende.

## Ein anderer Ordner

Deine Songs können auch bleiben, wo sie sind. Öffne **Einstellungen → Songauswahl →
Songordner** und füge ihren Ordner hinzu. Du kannst mehrere Ordner hinzufügen, auch auf anderen
Festplatten. Das Spiel durchsucht sie zusammen mit dem Hauptordner und liest sofort alle Songs neu
ein.

Den Hauptordner kannst du auch beim Start des Spiels nennen:

- **Windows:** Ziehe den Ordner mit deiner Sammlung auf `Dracanto.exe`.
- **macOS und Linux:** Starte das Spiel in einem Terminal und nenne den Ordner.

```sh
# macOS
RSING_SONGS=/pfad/zu/den/songs open Dracanto.app

# Linux
./dracanto /pfad/zu/den/songs
```

## Ein Songordner

Jeder Song hat einen eigenen Ordner. Darin liegen diese Dateien:

| Datei | Inhalt |
|---|---|
| `Interpret - Titel.txt` | Noten und Liedtext, nötig |
| `Interpret - Titel.mp3` | die Musik, nötig; auch OGG Vorbis, FLAC, WAV oder M4A (AAC) |
| `Interpret - Titel.mp4` | ein Video, wenn du eins hast |
| `cover.jpg` | ein Cover, wenn du eins hast |

- Die Textdatei nennt Musik, Video, Cover und Hintergrund. Groß- und Kleinschreibung ist
  egal.
- Die erste Ordnerebene wird zur Gruppe: Ein Song in `Songs/Pop/Interpret - Titel`
  ist in der Gruppe **Pop**. Songs, die direkt in der Sammlung liegen, sind in **Ohne
  Kategorie**. Du kannst auch [nach etwas anderem gruppieren](song-selection.md#gruppen).
- Ein Song pro Ordner, dazu derselbe Song als Duett, falls du eins hast. Gibt es mehrere
  Textdateien einer Art, nimmt das Spiel die, die wie der Ordner heißt, sonst die erste, die
  funktioniert. Mit [Alle Fassungen eines Songs](settings.md#alle-fassungen-eines-songs) zeigt
  es alle.
- Das Spiel ändert deine Dateien nie von selbst. Nur der [Song-Editor](editor.md) schreibt,
  und nur, wenn du speicherst.
- Du kannst einen Song auch [aus einer MIDI-Datei](editor.md#songs-aus-midi-dateien) machen.

## Woher du Songs bekommst

Diese beiden Wege sind sicher:

1. **Songs, deren Urheber es erlauben.** Das Projekt Performous bietet unter
   `performous.org/songs` Songs mit Musik und Noten an, die unter Creative Commons und
   ähnlichen Lizenzen stehen. Die meisten sind nur für nichtkommerzielle Zwecke frei.
2. **Noten, die du selbst schreibst,** zu Musik, die dir gehört oder von dir ist.

Musik und Liedtexte gehören ihren Urhebern. Auch öffentliches Singen kann eine Erlaubnis
brauchen.

## Ein Song fehlt

Ein Song erscheint nicht, wenn seine Textdatei oder seine Musik einen Fehler hat oder wenn er
mehr als zwei Stimmen hat. **Einstellungen → Songauswahl → Übersprungene Songs** nennt jede
Datei, die nicht in der Liste ist, und den Grund. Mehr dazu steht unter
[Hilfe bei Problemen](troubleshooting.md#ein-song-fehlt).

![Die Liste der übersprungenen Songs mit dem Grund für jeden](pictures/skipped-songs.jpg)

---

*Diese Seite wurde mit KI geschrieben. Siehe [Mit KI erstellt](about.md#mit-ki-erstellt).*
