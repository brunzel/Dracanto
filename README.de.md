<div align="center">

[English](README.md) · **Deutsch**

# Dracanto

Karaoke für Songs im UltraStar-Format, für eine bis sechs Stimmen (vier in Version 1.1.1),
auf macOS, Windows und Linux.

Mit Dracanto stellt der Entwickler der CMD-Version von [UltraStar Deluxe](https://usdx.eu)
(Challenge, Medley & Duet Mod) diese Version auf eine neue technische Stufe. Dracanto ist ein
neues Programm in Rust: Die Grafikkarte zeichnet das Bild und dekodiert die Videos, wo sie das
kann. Übernommen sind Regeln und Funktionen der Mod, nicht ihr Code. Vom selben Entwickler
stammt [Vocaluxe](https://vocaluxe.org). An beiden früheren Projekten haben auch andere mitgewirkt.

![Version](https://img.shields.io/badge/Version-1.1.1-FF82BD)
![Systeme](https://img.shields.io/badge/macOS%20%7C%20Windows%20%7C%20Linux-AD94FF)
![Sprachen](https://img.shields.io/badge/Sprachen-21-71E9CF)
![Lizenz](https://img.shields.io/badge/Lizenz-MIT-FFC857)

[Download](#download) · [Funktionen](#funktionen) · [Songs](#songs) · [Steuerung](#steuerung) · [Community](#community) · [Handbuch (Englisch)](docs/GUIDE.md) · [Selbst bauen](#selbst-bauen) · [Mit KI erstellt](#mit-ki-erstellt)

https://github.com/user-attachments/assets/d19dc5fc-79ae-46f9-a87d-590e397c7089

**Neu in 1.1: Song-Editor und Duette**

https://github.com/user-attachments/assets/382e48c3-f6b2-41d0-9900-1d32ee552c09

<sub>GitHub spielt die Videos zuerst ohne Ton ab: Schalte ihn im Player ein. Beide gibt es
hier auch in 1920×1080: [das Spiel](promo/Dracanto-de.mp4), [Song-Editor und
Duette](promo/Dracanto-editor-de.mp4). Programm, Texte, Bilder, Musik und Videos wurden
[mit KI erstellt](#mit-ki-erstellt).</sub>

</div>

## Funktionen

Einträge mit **(neu)** sind nicht in Version 1.1.1. Sie stehen im Quelltext und kommen mit der
nächsten Version.

**Singen**

- 1 bis 4 Leute gleichzeitig, 5 und 6 **(neu)**. Alle haben ihre eigene Schwierigkeit: *Leicht*
  lässt Töne gelten, die bis zu zwei Halbtöne danebenliegen, *Mittel* einen, *Schwer* keinen.
  Die Oktave ist egal. Jeder Song bringt bis zu 10.000 Punkte.
- Pfeile zeigen, ob du höher oder tiefer singen musst. Eine Anzeige zeigt, wie viel vom Bonus
  für die Zeile du hast. Ein Pokal erscheint, wenn du den gespeicherten Rekord deiner
  Schwierigkeit schlägst.
- Duette: zwei Stimmen mit eigenen Noten und eigenem Text, übereinander. Wer welche singt,
  wählt ihr während des Countdowns.
- Ein Notenblatt für alle oder eines für jede Person **(neu)**. Mit `V` zeigt der Song nur noch
  den Text. `N` blendet Noten, Punkte, Text und Zeit nacheinander aus **(neu)**.
- Ein Kamerabild anstelle des Videos und eine Aufnahme jeder Stimme als WAV-Datei. Beides ist
  aus, bis du es einschaltest **(neu)**.
- Die Ergebnisse zeigen die Punkte für Noten, goldene Noten und Zeilenbonus, wie gut jede Zeile
  gesungen war, und bei mehreren Leuten, wer wann vorne lag.

**Songauswahl**

- Die Suche findet Titel, Interpreten und Songtexte. Es gibt Gruppen für Favoriten, Duette, die
  50 meistgesungenen Songs, Songs, die noch niemand zu Ende gesungen hat, und Songs, deren
  Textdatei sich in den letzten 30 Tagen geändert hat.
- Danach kommen die Ordner deiner Bibliothek. Statt für Ordner können die Gruppen auch für Genre,
  Jahrzehnt, Sprache, Edition oder Anfangsbuchstabe stehen **(neu)**.
- Playlists, mit Import und Export von `.upl`-Dateien **(neu)**.

**Zusammen spielen**

- Challenge: ein Turnier für 2 bis 9 Leute mit zwei Mikrofonen. Normalerweise trifft jeder
  zweimal auf jeden. Die Songs werden ausgelost, mit Jokern zieht ihr neu. Ein Sieg bringt
  2 Punkte, ein Unentschieden 1. Die Regeln folgen der Mod für UltraStar Deluxe, die
  Reihenfolge der Paare ist anders.
- Party: zwei oder drei Teams mit je einer bis vier Personen, 2 bis 32 Runden **(neu)**.
- 35 Modi für Party und Challenge, zum Beispiel ohne sichtbare Noten, wer zuerst 5.000 Punkte
  hat, oder mit einem Bewertungsbalken, der nicht zu tief fallen darf. Ihr wählt, welche davon
  drankommen **(neu)**.
- Medley: Ausschnitte aus mehreren Songs hintereinander. Es nimmt den Teil, den die Songdatei
  markiert, sonst 20 bis 75 Sekunden, die das Spiel aussucht. Bis zu 90 Songs **(neu)**, in
  Version 1.1.1 bis zu 20.

**Werkzeuge und Einstellungen**

- Song-Editor: Noten, Text und Timing ändern, während der Song läuft. Sing einen Ton und drücke
  `N`: Die gewählte Note bekommt die gesungene Tonhöhe, in ihrer eigenen Oktave. Aus einem Song
  lässt sich ein Duett machen. Beim ersten Speichern bleibt eine Kopie der alten Datei erhalten.
- Aus einer MIDI-Datei wird eine Songdatei, und eine Prüfung nennt die Fehler in einer Songdatei
  **(neu)**.
- Statistiken auf deinem Computer: Rekorde für jeden Song, ein Verlauf für Leute mit Profil und
  die Siege in der Challenge.
- Sechs Designs, ein siebtes **(neu)** oder ein eigenes in einer YAML-Datei. 21 Sprachen, mit
  KI übersetzt.
- Einstellungen in zwölf Kategorien, Steuerung mit dem Gamepad überall außer im Song-Editor und
  eine Hilfe mit Bildern unter `F1`, auf Deutsch und Englisch **(neu)**.

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/de/song-select.jpg" alt="Songauswahl mit Suche und Vorschau"><br><sub><b>Auswählen</b>: Cover, Gruppen, Schwierigkeit und eine Vorschau</sub></td>
    <td width="50%"><img src="docs/screenshots/de/gameplay.jpg" alt="Zwei singen, mit Noten, Serien und Canti"><br><sub><b>Singen</b>: Noten, Stimmen, Sterne und Serien</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/de/results.jpg" alt="Ergebnisse von vier Leuten"><br><sub><b>Vergleichen</b>: Punkte, Sterne und der Verlauf der Runde</sub></td>
    <td width="50%"><img src="docs/screenshots/de/themes.jpg" alt="Die sechs eingebauten Designs"><br><sub><b>Sechs Designs</b>: Starlight, Aurora, Afterglow, Midnight, Warm Sand und Sage</sub></td>
  </tr>
</table>

<sub>Songs, Interpreten und Stimmen in den Bildern und Videos sind erfunden und
[mit KI erstellt](#mit-ki-erstellt).</sub>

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

Linux braucht glibc ab 2.31, zum Beispiel Ubuntu 20.04.

Die Programme sind nicht von einem registrierten Entwickler signiert. macOS und Windows
blockieren deshalb möglicherweise den ersten Start:

- **macOS:** Öffne Dracanto einmal und schließe die Meldung. Öffne dann
  **Systemeinstellungen → Datenschutz & Sicherheit** und wähle **Dennoch öffnen**. Erlaube den
  Zugriff auf das Mikrofon, wenn macOS danach fragt.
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

Nur der [Song-Editor](docs/GUIDE.md#edit-a-song) ändert Songdateien, und nur, wenn du
speicherst. Andere Ordner gehen auch, siehe [Song library](docs/GUIDE.md#song-library).

### Woher bekomme ich Songs?

Dracanto kommt ohne Musik. Zwei Quellen:

1. **Songs, deren Urheber es erlauben.** Das Projekt Performous bietet
   [Songs](https://performous.org/songs) mit Musik und Noten unter Creative Commons
   und ähnlichen Lizenzen an. Die meisten sind nur für nichtkommerzielle Zwecke frei.
2. **Noten, die du selbst schreibst,** zu Musik, die von dir ist oder die du
   benutzen darfst.
   Einen neuen Song beginnst du zum Beispiel mit dem Editor von
   [UltraStar Deluxe](https://usdx.eu).

Stimmen die Noten irgendwo nicht, oder beginnt deine Aufnahme früher oder später als
sie, verbessere sie im [Song-Editor](docs/GUIDE.md#edit-a-song) von Dracanto: `Strg+E`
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

Du kannst Mikrofone vor oder nach dem Start anstecken. Dracanto teilt sie selbst zu. Pegel und
Tonhöhe jedes Mikrofons stehen unter **Einstellungen → Mikrofone**, ab der nächsten Version unter
**Einstellungen → Mikrofone → Mikrofone zuordnen und testen**.

## Steuerung

| Wo | Tasten |
|---|---|
| Menüs | `↑` `↓` wählen · `Enter` bestätigen · `Esc` zurück |
| Songauswahl | `←` `→` blättern · `↑` `↓` Gruppe · tippen zum Suchen · `Tab` Zufall · `Enter` singen · `Strg+E` Song bearbeiten |
| Beim Singen | `P` oder `Leertaste` Pause · `S` Gesangspause überspringen · `D` Schwierigkeit für alle · `Esc` beenden |
| Überall | `F1` Hilfe (nächste Version, nicht im Song-Editor) · `F11`, am Mac `Cmd+F`: Vollbild |

Die Maus geht auf jeder Seite. Weitere Tasten stehen im [Handbuch](docs/GUIDE.md#controls)
(Englisch) und in der [Tastenliste](docs/help/de/keys.md).

Das Spiel startet auf Englisch. Deutsch stellst du unter **Settings → Language**
ein, ab der nächsten Version unter **Settings → General → Language**. Es gilt sofort.

## Canti

<p align="center"><img src="docs/screenshots/canti.jpg" alt="Canti hält sein Mikrofon, singt, springt vor Freude und speit Feuer" width="900"></p>

Canti ist ein animierter 3D-Drache mit 18 Animationen. Er erscheint in den Menüs und, bei einer
oder zwei Stimmen, neben den Noten. Er singt bei den Vorschauen mit, zählt den Song ein, springt
nach zehn Treffern in Folge und verbeugt sich bei den Ergebnissen. Nach 45 Sekunden ohne Eingabe
schläft er in den meisten Menüs ein. In jedem eingebauten Design trägt er etwas anderes.

Du kannst ihn in den Einstellungen abschalten. Alle Animationen stehen unter **Einstellungen →
Lerne Canti kennen**, ab der nächsten Version unter **Einstellungen → Allgemein → Lerne Canti
kennen**.

## Community

Fragen und Ideen: auf Discord, in der
[UltraStar / Vocaluxe / Performous Community](https://discord.gg/M9FuYY3gCr).
Fehler meldest du unter [Issues](https://github.com/brunzel/Dracanto/issues),
gern auch auf Deutsch.

## Selbst bauen

Auf einem Mac brauchst du [Rust](https://rustup.rs) ab Version 1.89,
[Homebrew](https://brew.sh) und die Kommandozeilenwerkzeuge von Apple
(`xcode-select --install`):

```sh
brew install ffmpeg pkg-config
git clone https://github.com/brunzel/Dracanto.git
cd Dracanto
cargo run --release -p rsing-bin -- /pfad/zu/den/songs
```

[docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) beschreibt Windows und Linux, die Tests
und die Skripte für die Pakete. Diese Dokumente sind auf Englisch, die
[Hilfe](docs/help/de/getting-started.md) gibt es auch auf Deutsch:

| Dokument | Inhalt |
|---|---|
| [Handbuch](docs/GUIDE.md) | Installation, erste Schritte und Links zu allen Seiten der Hilfe |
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
- die Texte: diese Seite, die Dokumente und die 21 Sprachen des Spiels. Die Abschnitte 1 bis 7 im
  [Songformat](docs/SONG-FORMAT.md) beruhen auf dem Projekt UltraStar Format,
- die Bilder: das 3D-Modell von Canti, die Symbole und das Aussehen des Spiels,
- die Promo-Videos samt Songs: Musik, Texte, Singstimmen, Cover. Die Interpreten
  und die Leute, deren Punkte du siehst, sind erfunden.

Der Autor hat die Vorgaben gemacht, die Entscheidungen getroffen und die Ergebnisse
ausprobiert. KI macht Fehler, auch beim Übersetzen: Teile des deutschen Textes hat
jemand mit Deutsch als Muttersprache überarbeitet, bei den anderen Übersetzungen ist das nicht
geschehen. Wenn du einen Fehler findest,
[sag uns bitte Bescheid](https://github.com/brunzel/Dracanto/issues).

Im Spiel selbst steckt keine KI. Es misst die Tonhöhe deiner Stimme auf deinem Computer mit dem
YIN-Algorithmus und verschickt keine Daten. Die Schriften, der Applaus, FFmpeg
und die Bibliotheken sind das Werk [anderer Menschen](THIRD-PARTY-NOTICES.md).

## Lizenz

Dracanto steht unter der [MIT-Lizenz](LICENSE). Schriften, FFmpeg und andere Werke
Dritter behalten ihre eigenen Lizenzen; die Lizenz des Applauses ist nicht bekannt. Siehe
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
