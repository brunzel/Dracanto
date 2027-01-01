<div align="center">

[English](README.md) · **Deutsch**

# Dracanto

Karaoke für Songs im UltraStar-Format, für eine bis sechs Stimmen, auf macOS, Windows und Linux.

Mit Dracanto stellt der Entwickler der CMD-Version von [UltraStar Deluxe](https://usdx.eu)
(Challenge, Medley & Duet Mod) diese Version auf eine neue technische Stufe: als neues
Programm in Rust.

![Version](https://img.shields.io/badge/Version-1.5.2-FF82BD)
![Systeme](https://img.shields.io/badge/macOS%20%7C%20Windows%20%7C%20Linux-AD94FF)
![Sprachen](https://img.shields.io/badge/Sprachen-21-71E9CF)
![Lizenz](https://img.shields.io/badge/Lizenz-MIT-FFC857)

[Download](#download) · [Funktionen](#funktionen) · [Songs](#songs) · [Mikrofone](#mikrofone) · [Steuerung](#steuerung) · [Community](#community) · [Handbuch (Englisch)](docs/GUIDE.md) · [Selbst bauen](#selbst-bauen) · [Mit KI erstellt](#mit-ki-erstellt)

**Das Spiel**

https://github.com/user-attachments/assets/d19dc5fc-79ae-46f9-a87d-590e397c7089

**Song-Editor und Duette**

https://github.com/user-attachments/assets/382e48c3-f6b2-41d0-9900-1d32ee552c09

<sub>Den Ton schaltest du im Player ein. In 1920×1080: [das Spiel](promo/Dracanto-de.mp4),
[Song-Editor und Duette](promo/Dracanto-editor-de.mp4). [Mit KI erstellt](#mit-ki-erstellt).</sub>

</div>

## Funktionen

**Neu in 1.5.2** · Die [Ergebnisse in der Party](docs/help/de/scoring.md#ergebnisse-in-der-party)
zeigen nach jeder Runde, wer gewonnen hat und wie die Punkte zustande kommen. Die Top 8
erscheint nur bei gewerteten Ergebnissen. Die vollständige Hilfe gibt es jetzt auch auf
Spanisch und Französisch. [Alle Änderungen auf Englisch](CHANGELOG.md#152)

- 1 bis 6 Stimmen, Schwierigkeit pro Person
- Duette
- Challenge für 2 bis 24 Spieler oder als Liga mit 2 bis 8 Teams und bis zu 6 Sängern gleichzeitig
- Tic Tac Toe, K.-o.-Turniere für 3 bis 16 und Gruppenturniere für 3 bis 32 Spieler
- Wettkämpfe speichern, Sänger auswechseln und an einem anderen Tag weiterspielen
- 2 oder 3 Teams mit je bis zu 10 Spielern
- Open Mic: Gäste suchen am Handy Songs aus
- Handys als Mikrofone, ohne App
- Filtert den Lautsprecherton aus den Mikrofonen und misst ihre Verzögerung beim Singen
- 39 Spielmodi
- Medley: bis zu 90 Songs
- Karaoke: großer Text, ohne Punkte und Mikrofone
- Playlists
- Originalgesang leiser oder aus, optional mit KI, die nur lokal läuft, ohne Cloud (HTDemucs)
- Song-Editor
- Statistiken mit Diagrammen und Rekorden
- Ergebnisse aus UltraStar Deluxe: Import und Export
- Portabel, zum Beispiel auf einem USB-Stick
- Gamepad
- 7 Designs, 21 Sprachen

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/de/song-select.jpg" alt="Songauswahl mit Suche und Vorschau"><br><sub><b>Songauswahl</b></sub></td>
    <td width="50%"><img src="docs/screenshots/de/gameplay.jpg" alt="Zwei singen, mit Noten, Serien und Canti"><br><sub><b>Singen</b></sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/de/results.jpg" alt="Ergebnisse von vier Spielern"><br><sub><b>Ergebnisse</b></sub></td>
    <td width="50%"><img src="docs/screenshots/de/themes.jpg" alt="Die sieben eingebauten Designs"><br><sub><b>Sieben Designs</b></sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/help/de/pictures/party-league.jpg" alt="Drei Teams einer Liga mit ihren Spielern"><br><sub><b>Liga</b></sub></td>
    <td width="50%"><img src="docs/help/de/pictures/party-groups.jpg" alt="Gruppen und Qualifizierte im Turnier"><br><sub><b>Gruppenturnier</b></sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/help/de/pictures/party-table.jpg" alt="Der Zwischenstand der Teams neben dem Plan aller Runden"><br><sub><b>Teams</b></sub></td>
    <td width="50%"><img src="docs/help/de/pictures/six-singers.jpg" alt="Sechs singen auf einem Notenblatt"><br><sub><b>Zu sechst</b></sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/help/de/pictures/open-mic.jpg" alt="Open Mic: der QR-Code für die Handys, die Warteschlange und die Gäste"><br><sub><b>Open Mic</b></sub></td>
    <td width="50%"><img src="docs/help/de/pictures/statistics.jpg" alt="Die Übersicht der Statistiken mit Diagrammen"><br><sub><b>Statistiken</b></sub></td>
  </tr>
</table>

<sub>Songs, Interpreten und Stimmen in den Bildern und Videos sind erfunden und
[mit KI erstellt](#mit-ki-erstellt).</sub>

**Optionale Instrumentalspuren.** Unter **Einstellungen → Ton → Instrumental per KI** kannst du
HTDemucs herunterladen und mit einem lokalen Song testen. Diese KI trennt den Gesang von der Musik,
damit du den Originalgesang auch in Songs ohne Instrumentalspur leiser stellen kannst. Sie läuft nur auf deinem
Computer, nicht in einer Cloud. Die Funktion ist anfangs aus. Es wird kein Modell
mitgeliefert. Siehe [Toneinstellungen](docs/help/de/settings.md#instrumental-per-ki).

## Download

Lade die Datei für deinen Computer bei den
[Releases](https://github.com/brunzel/Dracanto/releases) herunter. Eine
Installation ist nicht nötig: entpacken und starten.

| Dein Computer | Datei |
|---|---|
| Mac mit Apple Silicon, ab macOS 11 | `Dracanto-1.5.2-macos-arm64.zip` |
| Mac mit Prozessor von Intel, ab macOS 11 | `Dracanto-1.5.2-macos-x64.zip` |
| PC mit Prozessor von Intel oder AMD, ab Windows 10 | `Dracanto-1.5.2-windows-x64.zip` |
| Windows 11 auf ARM | `Dracanto-1.5.2-windows-arm64.zip` |
| Linux-PC mit Prozessor von Intel oder AMD | `Dracanto-1.5.2-linux-x64.tar.gz` |
| Linux auf ARM mit 64 Bit | `Dracanto-1.5.2-linux-arm64.tar.gz` |
| NVIDIA Jetson Xavier NX, JetPack 5 | `Dracanto-1.5.2-linux-jetson-r35.tar.gz` |
| NVIDIA Jetson Orin NX, JetPack 7 | `Dracanto-1.5.2-linux-jetson-r39.tar.gz` |

Linux braucht glibc ab 2.31, zum Beispiel Ubuntu 20.04.

Die Programme sind nicht von einem registrierten Entwickler signiert. macOS und Windows
blockieren deshalb möglicherweise den ersten Start:

- **macOS:** Öffne Dracanto einmal und schließe die Meldung. Öffne dann
  **Systemeinstellungen → Datenschutz & Sicherheit** und wähle **Dennoch öffnen**. Erlaube den
  Zugriff auf das Mikrofon, wenn macOS danach fragt.
- **Windows:** Wähle **Weitere Informationen → Trotzdem ausführen**.

Alle Schritte und [Hilfe bei Problemen](docs/GUIDE.md#troubleshooting) stehen im
[Handbuch](docs/GUIDE.md#install) (Englisch).

**Zum Mitnehmen:** Lege eine leere Datei `portable.txt` neben das Programm. Einstellungen, Ergebnisse
und Songs bleiben dann in seinem Ordner. [Mehr dazu](docs/help/de/data.md#das-spiel-mitnehmen)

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

Andere Ordner gehen auch, siehe [Song library](docs/GUIDE.md#song-library).

### Woher bekomme ich Songs?

Dracanto kommt ohne Musik.

- **Freie Songs:** [Performous](https://performous.org/songs) bietet Songs unter Creative Commons
  und ähnlichen Lizenzen an, die meisten nur für nichtkommerzielle Zwecke.
- **Eigene Songs:** Aus einer MIDI-Datei macht Dracanto eine Songdatei (`Strg+M` in der
  Songauswahl). Ohne MIDI-Datei beginnst du zum Beispiel mit
  [Karedi](https://github.com/Nianna/Karedi), einem freien Editor für neue Songs.
- **Notendateien der Community:** [usdb.animux.de](https://usdb.animux.de), mit kostenlosem Konto
  und ohne Musik. Die Seite nennt keine Lizenz für die Songtexte: Prüfe vorher, ob du sie
  benutzen darfst.

Passen Noten und Aufnahme nicht zusammen, korrigierst du das im
[Song-Editor](docs/GUIDE.md#edit-a-song) (`Cmd+E` auf dem Mac, sonst `Strg+E`).

Musik und Texte gehören ihren Urhebern. Auch öffentliches Singen kann eine Erlaubnis brauchen, in
Deutschland zum Beispiel von der GEMA. Bitte teile hier keine geschützten Dateien.

### Ergebnisse aus UltraStar Deluxe

Dracanto liest die Datei `Ultrastar.db`: Zieh sie in den Statistiken auf das Fenster oder wähle
**Statistiken → Import / Export**. Es kann eine solche Datei auch schreiben.
[Mehr dazu](docs/help/de/statistics.md#ergebnisse-aus-ultrastar)

## Mikrofone

Dracanto teilt Mikrofone selbst zu, auch wenn du sie erst nach dem Start ansteckst. Prüfen, ändern,
die Verzögerung messen und Geräte ausblenden, in die niemand singt: **Einstellungen → Mikrofone →
Mikrofone zuordnen und testen**.

Während du singst, misst Dracanto mit dem laufenden Song die Verzögerung jedes Mikrofons und
dämpft den Lautsprecherton vor der Tonhöhenerkennung. Ist der Song im Mikrofon kaum zu hören,
greift Dracanto auf den gespeicherten Wert zurück.

### Handys als Mikrofone

1. Drücke `F10` und scanne den QR-Code. Handy und Computer müssen im selben WLAN sein.
2. Der Browser warnt einmal, weil der Computer seine Seite selbst signiert. Fahre trotzdem fort.
3. Gib deinen Namen ein und schalte das Mikrofon ein.

Deine Stimme bleibt auf dem Handy. Es sendet Tonhöhe, Lautstärke, Zeitstempel und die gemessene Verzögerung an den Computer.

Für einen Abend mit Gästen gibt es unter **Party** den Modus **Open Mic**: Sie suchen am Handy Songs aus, und wer
denselben Song will, singt zusammen. [Mehr dazu](docs/help/de/open-mic.md)

## Steuerung

| Wo | Tasten |
|---|---|
| Menüs | `↑` `↓` wählen · `Enter` bestätigen · `Esc` zurück |
| Songauswahl | `←` `→` blättern · `↑` `↓` Gruppe · tippen zum Suchen · `Tab` Zufall · `Enter` singen · `Cmd+R` (Mac) oder `Strg+R` Songs neu einlesen · `Cmd+E` (Mac) oder `Strg+E` Song bearbeiten |
| Beim Singen | `P` oder `Leertaste` Pause · `S` Gesangspause überspringen · `D` Schwierigkeit für alle · `Esc` beenden |
| Überall | `F1` Hilfe · `F10` Handys · `F11`, am Mac `Cmd+F`: Vollbild · `Bild ↑` `Bild ↓` Lautstärke der Musik |

Mit `F1` siehst du die Tasten und die Gamepad-Belegung für den aktuellen Bildschirm.
Auf dem [Gamepad](docs/help/de/gamepad.md) öffnest du mit **View** oder **Share/Create** die Aktionen und die Hilfe.
Hier findest du die [vollständige Tastenliste](docs/help/de/keys.md).
Die vollständige Hilfe gibt es auf [Deutsch](docs/help/de/getting-started.md),
[Englisch](docs/help/en/getting-started.md), [Spanisch](docs/help/es/getting-started.md)
und [Französisch](docs/help/fr/getting-started.md).

Das Spiel startet auf Englisch. Deutsch stellst du unter
**Settings → General → Language** ein.

## Canti

<p align="center"><img src="docs/screenshots/canti.jpg" alt="Canti hält sein Mikrofon, singt, springt vor Freude und speit Feuer" width="900"></p>

Canti ist ein 3D-Drache mit 18 Animationen. Er singt bei den Vorschauen mit, zählt den Song ein
und springt nach zehn Treffern in Folge. Abschalten und alle Animationen ansehen:
**Einstellungen → Allgemein**.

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
und die Skripte für die Pakete. Die folgenden Dokumente sind auf Englisch.

| Dokument | Inhalt |
|---|---|
| [Handbuch](docs/GUIDE.md) | Installation, erste Schritte und Links zu allen Seiten der Hilfe |
| [Entwicklung](docs/DEVELOPMENT.md) | Bauen, Testen, Pakete |
| [Architektur](docs/ARCHITECTURE.md) | Crates, Regeln und Entscheidungen |
| [Songformat](docs/SONG-FORMAT.md) | das UltraStar-Format und was Dracanto davon liest |
| [Übersetzungen](docs/LOCALIZATION.md) | Texte verbessern und Sprachen ergänzen |
| [Canti](docs/CANTI.md) | das 3D-Modell und seine Animationen |
| [Handys](docs/PHONES.md) | Handys als Mikrofone: wie es funktioniert und was geprüft ist |
| [Arbeitsregeln](AGENTS.md) | für alle, die mitentwickeln, auch für Coding-Agenten |
| [Änderungen](CHANGELOG.md) | was in welcher Version steckt |

## Mit KI erstellt

Programmcode, Tests, Texte, Übersetzungen, Bilder, das 3D-Modell von Canti und die Promo-Videos
samt Musik und Stimmen hat KI erzeugt. Der Autor hat die Vorgaben gemacht, die Entscheidungen
getroffen und die Ergebnisse ausprobiert. Von den Übersetzungen ist nur die deutsche teilweise
von jemandem mit Deutsch als Muttersprache überarbeitet.
[Fehler bitte melden](https://github.com/brunzel/Dracanto/issues).

KI im Spiel selbst dient nur einem Zweck: Sie trennt in einem Song den Gesang von der Musik, damit du den
Originalgesang leiser oder ausschalten und selbst singen kannst. Sie ist optional und läuft nur lokal auf
deinem Computer, nicht in einer Cloud. Sie ist aus, bis du
[Instrumental per KI](docs/help/de/settings.md#instrumental-per-ki) einschaltest; dann lädt das Spiel das KI-Modell
HTDemucs herunter. Songs und Stimmen werden nirgendwohin geschickt.

Die Schriften, der Applaus, die Klaviertöne im Song-Editor, FFmpeg und die Bibliotheken sind das Werk
[anderer Menschen](THIRD-PARTY-NOTICES.md).

## Lizenz

Dracanto steht unter der [MIT-Lizenz](LICENSE). Werke Dritter behalten ihre
[eigenen Lizenzen](THIRD-PARTY-NOTICES.md), die des Applauses ist nicht bekannt.
