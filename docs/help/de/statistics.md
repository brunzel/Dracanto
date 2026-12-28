# Statistiken

**Statistiken** im Hauptmenü zeigt, was auf diesem Computer gesungen wurde. Für Rekorde und Ranglisten
zählen nur Songs, die zu Ende gesungen wurden. Der Verlauf nennt auch abgebrochene.

![Die Übersicht der Statistiken](pictures/statistics.jpg)

| Reiter | Inhalt |
|---|---|
| **Übersicht** | Summen, der meistgesungene Song, wer am häufigsten singt und das beste Ergebnis |
| **Songrekorde** | das beste Ergebnis jedes Songs, bei Duetten eins für jede Stimme |
| **Meistgesungen** | Songs, geordnet danach, wie oft sie liefen |
| **Aktivste Spieler** | Spieler, geordnet nach der Zahl ihrer Auftritte; öffne einen für die Einzelheiten |
| **Challenge** | Siege und beendete Turniere |
| **Verlauf** | alles, was gesungen wurde |

**Meistgesungen** hat vier Seiten: **Songs**, **Interpreten**, **Nie gesungen** und **Mit Video**. **Aktivste
Spieler** hat zwei: **Meiste Songs** und **Bester Durchschnitt**. Die Knöpfe dafür stehen rechts über der Liste.

## Etwas finden

- Tippe, um zu suchen.
- `Enter` auf einem Spaltentitel sortiert danach, noch einmal dreht die Reihenfolge um.
- `Enter` auf einem Interpreten zeigt seine Songs.
- `F2` zeigt nur einen Spieler.
- **Filter** grenzt die Liste nach Gruppe, Schwierigkeit, Modus und mehr ein. **Filter zurücksetzen** zeigt
  wieder alles.

## Wie gezählt wird

- Ein Song mit vier Sängern ist ein Durchlauf und vier Auftritte.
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
- eine Runde einer Challenge oder [Party](party.md), die ihr [Modus](modes.md) oder das Handicap verändert hat
  oder die vorzeitig verlassen wurde

## Ergebnisse aus UltraStar

UltraStar Deluxe bewahrt seine Ergebnisse in der Datei `Ultrastar.db` auf. Zieh diese Datei im Hauptmenü oder in
den Einstellungen auf das Fenster, oder wähle **Einstellungen → Songs → Ergebnisse aus UltraStar → Ergebnisse
übernehmen**. Die Datei wird nur gelesen.

Du findest sie hier, außer UltraStar wurde nur entpackt. Dann liegt sie neben dem Programm:

| System | Ordner |
|---|---|
| Windows | `%APPDATA%\ultrastardx` |
| macOS | `~/Library/Application Support/UltraStar Deluxe`, bei alten Versionen `UltraStarDeluxe` mit einer Nummer |
| Linux | `~/.ultrastardx` |

Bevor etwas gespeichert wird, siehst du, was passt:

- UltraStar kennt Sänger nur mit Namen. Wähle für jeden Namen eins deiner Profile, ein neues Profil oder
  **Gast**. Ein Profil mit dem gleichen Namen wird vorgeschlagen.
- Songs werden an Interpret und Titel erkannt. Haben mehrere deiner Songs die gleichen Namen, wählst du den
  richtigen.
- Ergebnisse ohne Song bleiben erhalten und warten, bis der Song in deinen Ordnern ist.

Danach zählen die Ergebnisse wie alle anderen: neben dem Song, in den Bestenlisten und als Rekord, den es zu
schlagen gilt. UltraStar vergibt die Punkte nach etwas anderen Regeln. Ein Duett zählt für die Stimme, die gesungen
wurde.

Am Ende öffnet **Ergebnisse ansehen** die übernommenen Ergebnisse. In den Statistiken findest du sie wieder:
**Songrekorde** hat eine Seite **Alle** mit dem besten Ergebnis jedes Songs aus beiden Spielen und eine Seite
**UltraStar** mit allem, was übernommen wurde. Wie oft jemand gesungen hat, der Durchschnitt und der Verlauf
zählen nur, was hier gesungen wurde.

Du kannst dieselbe Datei noch einmal übernehmen, zum Beispiel nach einem weiteren Abend mit UltraStar. Nichts
erscheint doppelt. **Übernommene Ergebnisse entfernen** nimmt alle wieder heraus.

**Ergebnisse exportieren** schreibt alles in eine neue Datei `Ultrastar.db`: was hier gesungen wurde und was aus
UltraStar kam. Darin sind nur Ergebnisse, die hier zählen. Gibt es in dem Ordner schon eine solche Datei, bekommt
die neue eine Nummer, und die alte bleibt, wie sie ist. Um sie zu benutzen, beende UltraStar, hebe eine Kopie
seiner eigenen Datei auf und lege die neue mit dem Namen `Ultrastar.db` an ihre Stelle. Hast du deine Ergebnisse
aus UltraStar vorher nicht übernommen, fehlen sie in der neuen Datei.

## Wenn sich ein Ergebnis nicht speichern lässt

Das Spiel sagt es dir. `F5` versucht es noch einmal, `F6` macht ohne Aufzeichnung weiter. Willst du das Spiel
beenden, solange Ergebnisse nicht gespeichert sind, öffnen sich die Statistiken mit einer Warnung. `Q` beendet
dann, ohne sie zu speichern.

---

*Diese Seite wurde mit KI geschrieben. Siehe [Mit KI erstellt](about.md#mit-ki-erstellt).*
