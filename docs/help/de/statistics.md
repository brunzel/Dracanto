# Statistiken

**Statistiken** im Hauptmenü zeigt, was auf diesem Computer gesungen wurde. Für Rekorde und Ranglisten
zählen nur Songs, die zu Ende gesungen wurden. Der Verlauf nennt auch abgebrochene.

![Die Übersicht der Statistiken](pictures/statistics.jpg)

Die Leiste links führt zu jeder Seite:

| Seite | Inhalt |
|---|---|
| **Übersicht** | Summen, Diagramme, die meistgesungenen Songs, wer am häufigsten singt und die besten Ergebnisse |
| **Songrekorde** | das beste Ergebnis jedes Songs, bei Duetten eins für jede Stimme |
| **Ergebnisse aus UltraStar** | alles, was [importiert](#ergebnisse-aus-ultrastar) wurde; nur nach einem Import da |
| **Meistgesungen** | Songs, geordnet danach, wie oft sie liefen |
| **Interpreten** | Interpreten, geordnet danach, wie oft ihre Songs liefen |
| **Nie gesungen** | Songs, die noch niemand zu Ende gesungen hat |
| **Aktivste Spieler** | Spieler, geordnet nach der Zahl ihrer Auftritte; öffne einen für die Einzelheiten |
| **Bester Durchschnitt** | Spieler, geordnet nach ihrem Durchschnitt, für jede Schwierigkeit |
| **Wettkämpfe** | Siege, pausierte und beendete Wettkämpfe und ihre Ranglisten |
| **Verlauf** | alles, was gesungen wurde |

## Wettkämpfe

![Wettkampfverlauf mit Filtern für Modus und Status](pictures/contests.jpg)

Unter **Wettkämpfe** stehen die Sänger. Wähle einen Namen für die Wettkämpfe dieser Person oder
**Wettkampfverlauf** für die ganze Liste. Öffne einen Wettkampf für seine Rangliste. Beide Listen kannst du
nach Modus und Status filtern. Klicke auf den Filter oder drücke `Enter`, wähle mit `←` und `→` und drücke wieder `Enter`.

- Die fünf Modi sind Jeder gegen jeden, Liga, Teams, Tic Tac Toe und Turnier.
- In der Rangliste von Liga, Teams und Tic Tac Toe seht ihr die Teamnamen aus dem jeweiligen Wettkampf.
- Frühere Challenges stehen unter Jeder gegen jeden und behalten ihre ursprünglichen Ergebnisse.
- Pausierte Wettkämpfe könnt ihr unter **Party** fortsetzen. Beendet ihr einen Wettkampf vorzeitig, gewinnt niemand.
- Übernimmt jemand einen Platz, bleiben die Punkte beim Platz. Jeder Song zählt für die Person, die ihn gesungen hat.

## Die Diagramme

- **Ergebnisse pro Tag, Monat oder Jahr** zeigt, wann ihr gesungen habt. Welches der drei erscheint, hängt vom
  Zeitraum ab. Ergebnisse aus UltraStar sind blasser.
- **Verteilung der Punkte** zeigt, wie viele Ergebnisse in jedem Tausend Punkte liegen.
- Balken neben einer Zahl vergleichen die Zeilen einer Liste.
- Die Seite eines Spielers beginnt mit einer Linie: den Punkten in den letzten Songs, höchstens 40.

Wähle in der Übersicht ein Diagramm aus, um die Seite dazu zu öffnen.

## Etwas finden

- Tippe, um zu suchen.
- Lange Listen scrollst du mit dem Mausrad oder mit dem Balken am rechten Rand. `Bild ↑` und `Bild ↓` springen
  zehn Zeilen weit.
- `↑` und `↓` in der Leiste links wechseln die Seite, `→` führt hinein, `←` zurück.
- `Enter` auf einem Spaltentitel sortiert danach, noch einmal dreht die Reihenfolge um.
- `Enter` auf einem Interpreten zeigt seine Songs.
- `F2` zeigt nur einen Spieler.
- **Filter** grenzt die Liste nach Gruppe, Schwierigkeit, Modus und mehr ein. **Filter zurücksetzen** zeigt
  wieder alles.

## Wie gezählt wird

- Ab **100 Punkten** zählt das Ergebnis eines Spielers für die Songstatistik. Das gilt für
  neue Ergebnisse. Frühere Ergebnisse und Importe bleiben erhalten.
- Singen vier Personen und eine erreicht nur 99 Punkte, zählt ein Durchlauf mit drei Auftritten.
  Bleiben alle unter 100, zählt auch der Durchlauf nicht.
- Für die laufende Party und die Wettkampfwertung gelten weiter die Regeln des jeweiligen Modus.
- Sind zwei Ergebnisse gleich, hält das frühere den Rekord.
- In einem [Duett](duets.md) hat jede Stimme eigene Rekorde.
- Der Verlauf gehört zum Song, nicht zu seinem Platz auf der Festplatte. Du kannst Songordner verschieben
  und umbenennen, ohne ihn zu verlieren.

Diese Ergebnisse sind keine Rekorde:

- ein Song, in dem jemand die Schwierigkeit geändert hat
- ein [Medley](medley.md)
- das Ergebnis eines Spielers, dessen Mikrofon nicht funktioniert hat
- ein Song ohne [Zeilenbonus](settings.md#zeilenbonus) oder mit
  [Gemeinsam singen](settings.md#gemeinsam-singen)
- eine vorzeitig beendete Runde, eine Runde mit wirksamem Handicap oder eine Runde
  außerhalb der [zwölf Modi mit Songrekorden](modes.md#songrekorde)

## Ergebnisse aus UltraStar

UltraStar Deluxe bewahrt seine Ergebnisse in der Datei `Ultrastar.db` auf. Zieh diese Datei in den
Statistiken, im Hauptmenü mit seinen Seiten oder in den Einstellungen auf das Fenster, oder wähle am Ende der Leiste links
**Import / Export** und dann **Ergebnisse importieren**. Den gleichen Dialog öffnet **Einstellungen →
Songauswahl → Ergebnisse aus UltraStar**. Die Datei wird nur gelesen.

Du findest sie hier, außer UltraStar wurde nur entpackt. Dann liegt sie neben dem Programm:

| System | Ordner |
|---|---|
| Windows | `%APPDATA%\ultrastardx` |
| macOS | `~/Library/Application Support/UltraStar Deluxe`, bei alten Versionen `UltraStarDeluxe` mit einer Nummer |
| Linux | `~/.ultrastardx` |

Bevor etwas gespeichert wird, siehst du, was passt:

- UltraStar kennt Sänger nur mit Namen. Wähle für jeden Namen eins deiner Profile oder ein neues Profil, oder
  behalte den Namen. In den Statistiken zählt ein Name genauso wie ein Profil. Ein Profil mit dem gleichen Namen
  wird vorgeschlagen.
- Songs werden an Interpret und Titel erkannt. Haben mehrere deiner Songs die gleichen Namen, wählst du den
  richtigen.
- Ergebnisse ohne Song bleiben erhalten und warten, bis der Song in deinen Ordnern ist.
- Hat die Datei Zeilen, die kein brauchbares Ergebnis sind, zum Beispiel ohne Punkte, siehst du, wie viele. Sie
  werden ausgelassen.

Danach zählen die Ergebnisse wie alle anderen: neben dem Song, in den Bestenlisten und als Rekord, den es zu
schlagen gilt. UltraStar vergibt die Punkte nach etwas anderen Regeln. Ein Duett zählt für die Stimme, die gesungen
wurde.

Am Ende öffnet **Ergebnisse ansehen** die importierten Ergebnisse. In den Statistiken haben sie eine eigene
Seite. Rekorde, Durchschnitte, Diagramme und die Zahlen, wie oft ein Song lief und wie oft jemand gesungen hat,
umfassen beide Spiele. Ergebnisse eines Songs mit der gleichen Zeit gehören dabei zu einer Runde. **Verlauf** enthält
nur, was hier gesungen wurde. Auf der Seite eines Spielers oder Songs stehen auch die Ergebnisse aus UltraStar.

Du kannst dieselbe Datei noch einmal importieren, zum Beispiel nach einem weiteren Abend mit UltraStar. Nichts
erscheint doppelt, und deine Antworten vom letzten Mal sind schon gewählt. **Importierte Ergebnisse entfernen** nimmt alle wieder heraus.

**Import / Export → Ergebnisse exportieren** schreibt alles in eine neue Datei `Ultrastar.db`: was hier gesungen
wurde und was aus UltraStar kam. Darin sind nur Ergebnisse, die hier zählen. Gibt es in dem Ordner schon eine solche
Datei, bekommt die neue eine Nummer, und die alte bleibt, wie sie ist. Am Ende siehst du den Namen der neuen Datei
und ihren Ordner. Um sie zu benutzen, beende UltraStar, hebe eine Kopie
seiner eigenen Datei auf und lege die neue mit dem Namen `Ultrastar.db` an ihre Stelle. Hast du deine Ergebnisse
aus UltraStar vorher nicht importiert, fehlen sie in der neuen Datei. Bewertungen von Songs stehen auch nicht
darin, und wie oft ein Song lief, steht dort so, wie es die Ergebnisse ergeben.

<!-- id: DeleteResults -->
## Ergebnisse löschen

Wähle eine Zeile aus und drücke `Entf`, oder öffne in der Leiste links **Ergebnisse löschen**. Mit der Maus
klickst du dich bis zu der Runde durch und dort auf den Sänger. Du siehst, was sich zu dieser Zeile löschen lässt
und wie viele Ergebnisse das sind:

- nur dieses Ergebnis
- alle dieses Tages
- alle dieses Songs; ein Duett und die Fassung für einen Sänger sind zwei Songs
- alle dieses Sängers
- alle Ergebnisse

Danach fragt das Spiel noch einmal nach.

- Wer mitgesungen hat, behält sein Ergebnis und auch, was er in einem Wettkampf gewonnen oder verloren hat. Eine
  Runde ohne Ergebnisse verschwindet, und mit seiner letzten Runde auch ein Wettkampf. Bis dahin bleibt sein Endstand.
- In Challenges, die ihr mit Version 1.4.2 oder älter gesungen habt, zählt ein Duell nur, solange beide Ergebnisse da sind.
- Profile bleiben. Wie du sie löschst, steht unter [Profile](players.md#profile).
- Ergebnisse aus UltraStar gehen mit. Ein neuer Import derselben Datei holt sie zurück.

Vor dem ersten Löschen nach jedem Start kopiert das Spiel alle Statistiken in die Datei
`statistics.before-delete.sqlite3`. Sie ersetzt die Kopie vom letzten Mal. Lässt sich die Kopie nicht schreiben,
wird nichts gelöscht. So holst du alles zurück: Beende das Spiel, lösche in seinem
[Datenordner](data.md#wo-sie-liegen) die Datei `statistics.sqlite3` und, falls vorhanden, die beiden
Dateien mit `-wal` und `-shm` am Ende. Gib dann der Kopie den Namen `statistics.sqlite3`. Was seit der Kopie
gesungen wurde, fehlt danach.

## Wenn sich ein Ergebnis nicht speichern lässt

Das Spiel sagt es dir. `F5` versucht es noch einmal, `F6` macht ohne Aufzeichnung weiter. Willst du das Spiel
beenden, solange Ergebnisse nicht gespeichert sind, öffnen sich die Statistiken mit einer Warnung. `Q` beendet
dann, ohne sie zu speichern.

---

*Diese Seite wurde mit KI geschrieben. Siehe [Mit KI erstellt](about.md#mit-ki-erstellt).*
