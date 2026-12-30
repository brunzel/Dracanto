# Kamera und Aufnahmen

## Euch selbst hinter den Noten zeigen

`W` schaltet beim Singen die Kamera ein und aus. Ihr Bild füllt den Bildschirm hinter den Noten, anstelle des
Songvideos. Das gilt, bis der Song oder das Medley vorbei ist.

Von selbst öffnet das Spiel nie eine Kamera, außer du schaltest
[Bei Songs ohne Video zeigen](settings.md#bei-songs-ohne-video-zeigen) ein. Es speichert die Bilder nicht und
schickt sie nirgendwohin. Nur ein Bild vom Bildschirm (`F12`) zeigt sie. Auf die Punkte hat die Kamera keinen Einfluss.

Welche Kamera benutzt wird, ihre Auflösung und ob das Bild gespiegelt ist, steht in den
[Einstellungen](settings.md#kamera).

## Wenn kein Bild kommt

Das Spiel sagt unter dem Titel, woran es liegt. Vielleicht muss dein System die Kamera erst erlauben:

- **macOS:** Beim ersten Mal fragt das System. Später findest du es unter **Systemeinstellungen → Datenschutz &
  Sicherheit → Kamera**.
- **Windows:** **Einstellungen → Datenschutz und Sicherheit → Kamera** muss Desktop-Apps erlauben. Windows N
  braucht das Media Feature Pack von Microsoft.
- **Linux:** Der Benutzer braucht Zugriff auf `/dev/video*`, meist über die Gruppe `video`.

Manche Kameras kann nur ein Programm zur selben Zeit benutzen. Schließe das andere und drücke noch einmal `W`.

## Die Stimmen aufnehmen

Schalte **Einstellungen → Mikrofone → Stimmen aufnehmen** ein. Dann behält das Spiel, was alle singen. Solange es
aufnimmt, zeigt der Bildschirm einen roten Punkt und **Stimmen werden aufgenommen**.

- Jeder Sänger bekommt eine eigene Datei, eine WAV ohne den Song. Alle Dateien einer Runde beginnen mit dem Song
  und passen deshalb zusammen. Pausen fehlen darin.
- Wer in ein [Handy](open-mic.md#singen) singt, bekommt keine, weil die Stimme auf dem Handy bleibt.
- Die Dateien bleiben nur, wenn ihr den Song zu Ende singt. Medleys werden nicht aufgenommen.
- In den Ergebnissen spielt `V` die Stimmen zusammen mit dem Song ab und stoppt sie wieder.
- Lassen sich die Stimmen nicht speichern, steht das nach dem Song auf dem Bildschirm.

Die Aufnahmen liegen in einem Ordner `Dracanto` in deinem Musikordner oder in dem
[Ordner für Bilder und Protokolle](settings.md#ordner-für-bilder-und-protokolle), wenn du dort einen gewählt hast. Jede Runde hat
dort einen Ordner mit Datum, Uhrzeit, Interpret und Titel. Fertige Aufnahmen löscht das Spiel nie.

> Der Ordner Dracanto kann am Mac derselbe sein, in dem deine [Songs](songs.md#die-songsammlung) liegen. Ein Ordner
> mit Aufnahmen enthält keine Textdatei mit Noten, deshalb zeigt ihn die Songliste nicht.

## Bilder vom Bildschirm

`F12` oder `Druck` speichert als PNG-Datei, was gerade auf dem Bildschirm ist. An einem Laptop brauchst du
vielleicht `Fn+F12`, und Windows behält die Taste `Druck` manchmal für sich.

Die Datei heißt zum Beispiel `Dracanto 2026-12-27 20.15.30.png` und liegt in einem Ordner `Dracanto` bei deinen
Bildern. Du kannst [einen anderen Ordner](settings.md#ordner-für-bilder-und-protokolle) wählen.

## Eine Liste des Abends

Mit **Einstellungen → Erweitert → Sitzungsprotokoll** schreibt das Spiel eine Textdatei mit einer Zeile für jeden
fertigen Song: Uhrzeit, Modus, Song und jeder Sänger mit Punkten und Schwierigkeit. Sie heißt zum Beispiel
`Session 2026-12-27 20.15.30.txt` und liegt im selben Ordner wie die Bilder. Die Namen der Sänger stehen darin.
In einer Challenge oder bei Teams sind es die Punkte, die in der Runde zählen, und beim Teamsingen steht das ganze
Team in der Zeile.

---

*Diese Seite wurde mit KI geschrieben. Siehe [Mit KI erstellt](about.md#mit-ki-erstellt).*
