<div align="center">

[English](README.md) · **Deutsch**

# Dracanto

### Canti bringt das Feuer. Du bringst die Stimme.

Ein Karaokespiel für deine UltraStar-Songs, für eine bis vier Stimmen. Gastgeber
ist **Canti**, ein Plüschdrache, der mitsingt, deine Serien bejubelt, sich nach
jedem Song verbeugt und ab und zu die Deko in Brand setzt.

Vom Entwickler von [Vocaluxe](https://vocaluxe.org) und der Challenge-Mod für
[UltraStar Deluxe](https://usdx.eu).

![Version](https://img.shields.io/badge/Version-1.1.1-FF82BD)
![Systeme](https://img.shields.io/badge/macOS%20%7C%20Windows%20%7C%20Linux-AD94FF)
![Sprachen](https://img.shields.io/badge/Sprachen-21-71E9CF)
![Lizenz](https://img.shields.io/badge/Lizenz-MIT-FFC857)

[Download](#download) · [Funktionen](#funktionen) · [Songs](#songs) · [Steuerung](#steuerung) · [Community](#community) · [Handbuch (Englisch)](docs/GUIDE.md) · [Selbst bauen](#selbst-bauen) · [Mit KI erstellt](#mit-ki-erstellt)

https://github.com/user-attachments/assets/d19dc5fc-79ae-46f9-a87d-590e397c7089

**Neu in 1.1: Song-Editor und Duette**

https://github.com/user-attachments/assets/382e48c3-f6b2-41d0-9900-1d32ee552c09

<sub>GitHub spielt die Videos zuerst ohne Ton ab: Schalte ihn im Player ein. Beide gibt es
hier auch in voller Qualität: [das Spiel](promo/Dracanto-de.mp4), [Song-Editor und
Duette](promo/Dracanto-editor-de.mp4). Programm, Texte, Bilder, Musik und Videos wurden
[mit KI erstellt](#mit-ki-erstellt).</sub>

</div>

## Funktionen

- **Zusammen singen.** 1 bis 4 Leute mit Tonhöhenerkennung in Echtzeit, goldenen
  Noten, Serien und bis zu 10.000 Punkten für jeden. Alle wählen ihre eigene
  Schwierigkeit.
- **Duette.** Zwei Stimmen, jede mit eigenen Noten und eigenem Text. Ihr wählt, wer
  welche singt.
- **Eine Bühne, die reagiert.** Die Noten folgen der Melodie, jede Zeile bekommt
  eine Antwort, Sterne und Rekorde warten auf dich, und im Refrain geht das Licht
  auf.
- **Ergebnisse, die etwas erzählen.** Punkte, Sterne, eine Übersicht aller Zeilen
  und das Rennen von der ersten bis zur letzten Note.
- **Den passenden Song finden.** Favoriten, nie gesungen, meistgesungen, Duette,
  Sortierung und eine Suche in Titeln, Interpreten und Songtexten.
- **Challenge.** Ein Turnier für 2 bis 9 Leute an zwei Mikrofonen, mit ausgelosten
  Songs, Jokern und Tabelle.
- **Medley.** Kurze Ausschnitte hintereinander, ausgelost oder selbst gewählt.
- **Song-Editor.** Verbessere Noten, Text und Timing beim Hören, singe die richtige
  Tonhöhe ein oder mach aus einem Song ein Duett.
- **Statistiken und Profile.** Dein Verlauf und deine Rekorde, gespeichert nur auf
  deinem Computer.
- **Dein Stil.** Sechs Themes, eigene Themes, drei Bewegungsstufen und 21
  Sprachen, von Deutsch und Español bis 日本語, हिन्दी und Kiswahili.

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/de/song-select.jpg" alt="Songauswahl mit Suche und Vorschau"><br><sub><b>Auswählen</b>: Cover, Kategorien, Schwierigkeit und eine Vorschau</sub></td>
    <td width="50%"><img src="docs/screenshots/de/gameplay.jpg" alt="Zwei singen, mit Noten, Serien und Canti"><br><sub><b>Singen</b>: Noten, Stimmen, Sterne und Serien</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/de/results.jpg" alt="Ergebnisse von vier Leuten"><br><sub><b>Vergleichen</b>: Punkte, Sterne und der Verlauf der Runde</sub></td>
    <td width="50%"><img src="docs/screenshots/de/themes.jpg" alt="Die sechs eingebauten Themes"><br><sub><b>Sechs Themes</b>: Starlight, Aurora, Afterglow, Midnight, Warm Sand und Sage</sub></td>
  </tr>
</table>

<sub>Bilder und Videos zeigen Songs, Interpreten und Stimmen, die erfunden und
[mit KI erstellt](#mit-ki-erstellt) sind. Dracanto kommt ohne Musik.</sub>

## Download

Lade die Datei für deinen Computer bei den
[Releases](https://github.com/brunzel/Dracanto/releases) herunter. Eine
Installation ist nicht nötig: entpacken und starten.

| Dein Computer | Datei |
|---|---|
| Mac mit Apple Silicon, ab macOS 11 | `Dracanto-1.1.1-macos-arm64.zip` |
| Mac mit Prozessor von Intel, ab macOS 11 | `Dracanto-1.1.1-macos-x64.zip` |
| PC mit Prozessor von Intel oder AMD, ab Windows 10 | `Dracanto-1.1.1-windows-x64.zip` |
| Windows 11 auf ARM | `Dracanto-1.1.1-windows-arm64.zip` |
| Linux-PC mit Prozessor von Intel oder AMD | `Dracanto-1.1.1-linux-x64.tar.gz` |
| Linux auf ARM mit 64 Bit | `Dracanto-1.1.1-linux-arm64.tar.gz` |

Die Programme sind nicht von einem registrierten Entwickler signiert, deshalb
fragt das System vor dem ersten Start nach:

- **macOS:** Öffne **Systemeinstellungen → Datenschutz & Sicherheit** und wähle
  **Dennoch öffnen**. Erlaube den Zugriff auf das Mikrofon, wenn macOS danach fragt.
- **Windows:** Wähle **Weitere Informationen → Trotzdem ausführen**.

Alle Schritte und [Hilfe bei Problemen](docs/GUIDE.md#troubleshooting) stehen im
[Handbuch](docs/GUIDE.md#install) (Englisch).

## Songs

Dracanto spielt Songs im [UltraStar-Format](docs/SONG-FORMAT.md): eine Textdatei
mit den Noten und eine Audiodatei. Video, Cover und Hintergrund sind optional. Die
Song-Ordner gehören hierhin:

| System | Ordner |
|---|---|
| macOS | `Musik/Dracanto` in deinem Benutzerordner |
| Windows, Linux | `Songs` neben dem Programm |

```text
Songs/
├── Pop/
│   └── Interpret - Titel/
│       ├── Interpret - Titel.txt     Noten und Text
│       ├── Interpret - Titel.mp3     Audio
│       ├── Interpret - Titel.mp4     Video (optional)
│       └── cover.jpg                 Cover (optional)
└── Rock/
    └── …
```

Das Spiel liest deine Dateien nur. Verändert werden sie allein durch den
[Song-Editor](docs/GUIDE.md#edit-a-song), wenn du speicherst. Beim Start kannst du
auch einen anderen Ordner angeben, siehe [Song library](docs/GUIDE.md#song-library).

### Woher bekomme ich Songs?

Dracanto kommt ohne Musik. Diese zwei Wege sind sicher:

1. **Songs, deren Urheber es erlauben.** Das Projekt Performous bietet
   [Songs](https://performous.org/songs) mit Musik und Noten unter Creative Commons
   und ähnlichen Lizenzen an. Die meisten sind nur für nichtkommerzielle Zwecke frei.
2. **Noten, die du selbst schreibst,** zu Musik, die dir gehört oder von dir ist.
   Einen neuen Song beginnst du zum Beispiel mit dem Editor von
   [UltraStar Deluxe](https://usdx.eu). Nimm den Ton von deiner eigenen CD oder aus
   einem gekauften Download ohne Kopierschutz.

Stimmen die Noten irgendwo nicht, oder beginnt deine Aufnahme früher oder später als
sie, verbessere sie im [Song-Editor](docs/GUIDE.md#edit-a-song) von Dracanto: `Ctrl+E`
öffnet den gewählten Song, und `9` und `0` verschieben den Anfang (GAP).

Die Community sammelt außerdem Notendateien in der UltraStar Song Database,
[usdb.animux.de](https://usdb.animux.de). Du brauchst ein kostenloses Konto, und die
Musik ist nicht dabei. Die Dateien enthalten die Songtexte, und die Seite nennt
dafür keine Lizenz. Ob du sie benutzen darfst, hängt vom Recht deines Landes ab.
Informiere dich bitte vorher.

Musik und Texte gehören ihren Urhebern. Öffentliches Singen braucht unter Umständen
auch eine Erlaubnis, in Deutschland zum Beispiel von der GEMA. Bitte teile in diesem
Projekt keine geschützten Dateien.

### Mikrofone

Stecke deine Mikrofone vor dem Start an. Dracanto teilt sie selbst zu;
**Einstellungen → Mikrofone** zeigt, ob jedes dich hört.

## Steuerung

| Wo | Tasten |
|---|---|
| Menüs | `↑` `↓` wählen · `Enter` bestätigen · `Esc` zurück |
| Songauswahl | `←` `→` blättern · `↑` `↓` Kategorie · tippen zum Suchen · `Tab` Zufall · `Enter` singen · `Ctrl+E` Song bearbeiten |
| Beim Singen | `P` oder `Leertaste` Pause · `S` Gesangspause überspringen · `D` Schwierigkeit · `Esc` beenden |
| Überall | `F11`, am Mac `Cmd+F`: Vollbild |

Die Maus geht auf jeder Seite. Im Handbuch stehen
[alle Tasten](docs/GUIDE.md#controls).

Das Spiel startet auf Englisch. Deutsch stellst du unter **Settings → Language**
ein, es gilt sofort.

## Canti

<p align="center"><img src="docs/screenshots/canti.jpg" alt="Canti hält sein Mikrofon, singt, springt vor Freude und speit Feuer" width="900"></p>

Canti singt bei den Vorschauen mit, zählt dich ein, springt bei deinen Serien und
verbeugt sich am Ende. Lässt du ihn eine Weile allein, setzt er sich hin und hält
ein Nickerchen. In jedem eingebauten Theme trägt er etwas anderes. Alle 18
Animationen siehst du unter **Einstellungen → Lerne Canti kennen**. Wer lieber
ohne ihn singt, schickt ihn in den Einstellungen weg. Er fragt aber vorher nach.

## Community

Triff andere, stell Fragen und erzähl uns deine Ideen auf Discord, in der
[UltraStar / Vocaluxe / Performous Community](https://discord.gg/M9FuYY3gCr).
Fehler meldest du unter [Issues](https://github.com/brunzel/Dracanto/issues),
gern auch auf Deutsch.

## Selbst bauen

Du brauchst [Rust](https://rustup.rs) ab Version 1.89 und die Entwicklungsdateien
von FFmpeg. Auf einem Mac mit [Homebrew](https://brew.sh):

```sh
brew install ffmpeg pkg-config
git clone https://github.com/brunzel/Dracanto.git
cd Dracanto
cargo run --release -p rsing-bin -- /pfad/zu/den/songs
```

[docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) beschreibt Windows und Linux, die Tests
und die Skripte für die Pakete. Alle weiteren Dokumente sind auf Englisch:

| Dokument | Inhalt |
|---|---|
| [Handbuch](docs/GUIDE.md) | alle Modi, Einstellungen und Tasten |
| [Entwicklung](docs/DEVELOPMENT.md) | Bauen, Testen, Pakete |
| [Architektur](docs/ARCHITECTURE.md) | Crates, Regeln und Entscheidungen |
| [Songformat](docs/SONG-FORMAT.md) | das UltraStar-Format und was Dracanto davon liest |
| [Übersetzungen](docs/LOCALIZATION.md) | Texte verbessern und Sprachen ergänzen |
| [Canti](docs/CANTI.md) | das 3D-Modell und seine Animationen |
| [Vergleich](docs/COMPARISON.md) | Dracanto und andere Karaokespiele |
| [Arbeitsregeln](AGENTS.md) | für alle, die mitentwickeln, auch für Coding-Agenten |
| [Änderungen](CHANGELOG.md) | was in welcher Version steckt |

## Mit KI erstellt

Dracanto wurde mit künstlicher Intelligenz erstellt. KI-Werkzeuge haben erzeugt:

- den Programmcode und die Tests,
- die Texte: diese Seite, die Dokumente und die 21 Sprachen des Spiels,
- die Bilder: das 3D-Modell von Canti, die Symbole und das Aussehen des Spiels,
- die Promo-Videos samt Songs: Musik, Texte, Singstimmen, Cover, Interpreten und die
  Leute, deren Punkte du siehst. Nichts davon ist echt.

Der Autor hat die Vorgaben gemacht, die Entscheidungen getroffen und die Ergebnisse
ausprobiert. KI macht Fehler, auch beim Übersetzen. Wenn du einen findest,
[sag uns bitte Bescheid](https://github.com/brunzel/Dracanto/issues).

Im Spiel selbst steckt keine KI: Es misst deine Stimme mit gewöhnlicher Mathematik
auf deinem Computer und schickt nichts weg. Die Schriften, der Applaus, FFmpeg
und die Bibliotheken sind das Werk [anderer Menschen](THIRD-PARTY-NOTICES.md).

## Lizenz

Dracanto steht unter der [MIT-Lizenz](LICENSE). Schriften, FFmpeg und andere Werke
Dritter behalten ihre eigenen Lizenzen, siehe
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

## Dracanto und andere Karaokespiele

**Das ist kein Wettbewerb.** Dracanto verdankt UltraStar Deluxe und Vocaluxe
viel. Alle diese Spiele sind frei und quelloffen, und sie lesen dieselbe Art von
Songs, du kannst also mehrere nebeneinander benutzen. Die Tabelle soll dir helfen,
das Spiel zu finden, das zu deinem Abend passt.

|  | Dracanto | [UltraStar Deluxe](https://usdx.eu) | [Vocaluxe](https://vocaluxe.org) | [UltraStar Play](https://ultrastar-play.com) | [Performous](https://performous.org) | [UltraStar WorldParty](https://github.com/ultrastares/ultrastar-worldparty) |
|---|---|---|---|---|---|---|
| **Highlights** | Canti, ein Drache, der mitsingt; eine Bühne, die auf deinen Gesang reagiert; Ergebnisse, die zeigen, wie sich die Punkte im Lauf des Songs entwickelt haben | lange Geschichte, Song-Editor, Party-Plugins | sechs Stimmen, Gäste wählen Songs am Handy | Handys als Mikrofon, Spiel übers Netz, Mods | Gesang, Gitarre, Schlagzeug und Tanz in einer Band | Turniere, viele Songmenüs |
| **Lizenz** | MIT | GPL 2+ | GPL 3 | MIT | GPL 2+ | GPL 3 |
| **Systeme** | macOS, Windows, Linux | Windows, macOS, Linux | Windows; Nightly-Versionen auch Linux und macOS | Windows, macOS, Linux, Android | Windows, macOS, Linux | Windows, Linux |
| **Neueste Version** | 1.1.1 | 2026.12.1 (Dez. 2026) | 0.4.1 (März 2020), Nightly-Versionen (Dez. 2026) | 1.7.1 Beta (Sept. 2026) | 1.3.1 (Feb. 2024) | 21.02 (Feb. 2021) |
| **Gleichzeitig singen** | 4 | 6 | 6 | keine feste Grenze | 11 | 6 |
| **Duette** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Partymodi** | Challenge: ein Turnier für 2 bis 9 | Teams und K.-o., 22 Arten von Runden | 6, zum Beispiel Tic-Tac-Toe und Rule Roulette ¹ | Teams und K.-o., 7 Sonderregeln für Runden | – | Teams und K.-o., 18 Arten von Runden |
| **Medley** | ✓ | ✓ | ✓ | ✓ | – | ✓ |
| **Eigene Schwierigkeit für jeden** | ✓ | ✓ | ✓ | eine für alle | eine für alle | ✓ |
| **Statistikseiten** | ✓ | ✓ | ✓ ¹ | Highscores | Highscores | ✓ |
| **Online-Highscores** | – | mit Plugins von Websites | – | – | – | mit Plugins von Websites |
| **Handy als Mikrofon** | – | – | – | ✓ | – | – |
| **Handy als Fernbedienung** | – | – | ✓ | ✓ | ✓ | – |
| **Song-Editor** | ✓ ² | ✓ | – | ✓ | eigenes Programm | – |
| **Webcam** | – | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Andere Songformate** | – | MIDI und KAR, im Editor | – | MIDI und KAR | SingStar, Frets on Fire, StepMania | – |
| **Themes** | 6 | 2 mit 8 Skins | 1 mit 6 Skins ¹ | 6 | 4 | 2 mit 14 Skins |
| **Sprachen** | 21 | 30 | 13 ¹ | 11 | 17 | 31 |

¹ In den Nightly-Versionen. Die stabile Version 0.4.1 hat 3 Partymodi, 11 Sprachen
und ein älteres Theme.

² Für Songs, die du schon hast. Einen neuen kann er nicht beginnen.

Stand: Dezember 2026. [Weitere Spiele, Quellen und Anmerkungen](docs/COMPARISON.md)
(Englisch). Etwas stimmt nicht oder ist veraltet?
[Sag uns bitte Bescheid](https://github.com/brunzel/Dracanto/issues).
