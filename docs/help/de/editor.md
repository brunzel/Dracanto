# Song-Editor

Der Editor verbessert Noten und Text eines Songs. Wähle den Song in der Songauswahl und drücke
`Strg+E` (am Mac `Cmd+E`) oder wähle unten **bearbeiten**. Auch mit dem Controller kommst du über
**Songmenü → Song bearbeiten** in den Editor. In den Listen von Medley und Challenge geht das nicht.

Er funktioniert wie der Editor der *UltraStar Deluxe Challenge, Medley & Duet Mod*, mit denselben Tasten. `F1` oder
`Tab` zeigt die Befehle mit ihren Tastenkürzeln und Gamepad-Tasten. Das Symbol für
Ansicht oder Share/Create steht für Befehle im Menü **Aktionen und Hilfe**.

Im [Songmenü](song-selection.md#das-songmenü) heißt er **Song bearbeiten**. Du kannst schon bearbeiten, während
die Musik noch
lädt, und auch, wenn sie sich nicht abspielen lässt.

## Was du siehst

- **Oben:** der Song mit BPM, GAP und VideoGap und die Zahlen der gewählten Note. **Zeilenwechsel** ist der Beat, an
  dem ihre Zeile erscheint. Ein Balken zeigt, was du singst. Das Schild **Ungespeichert** steht für Änderungen, die
  noch nicht gespeichert sind.
- **In der Mitte:** die Noten der aktuellen Zeile. Goldene Noten haben einen Stern, Freestyle-Noten sind ein schmaler
  Umriss, und Rap-Noten sind in Blöcke geteilt. Eine Note ohne Länge ist ein schmaler, hoher Strich. Auf oder über
  jeder Note steht ihr Name (C, C#, D …), die Oktave steht am linken Rand. Fahnen zeigen den Anfang der Vorschau und das
  Medley.
- **Darunter:** eine Leiste mit allen Zeilen des Songs und die Silben der Zeile. Auf der Leiste zeigt ein Pfeil, wo die
  Vorschau anfängt, und zwei eckige Klammern zeigen Anfang und Ende des Medleys. Fehlt eine Marke, ist sie nicht gesetzt.
- **Ganz unten:** Knöpfe mit ihren Tasten und Meldungen.

![Der Song-Editor mit den Noten einer Zeile und den Werkzeugen darum herum](pictures/editor.jpg)

## Mit dem Gamepad

Wähle im Songmenü **Song bearbeiten**. **View** auf der Xbox oder **Share/Create** auf der PlayStation
öffnet die Aktionen. Wähle einen Befehl und bestätige ihn. Welche Tasten der Editor anzeigt,
richtet sich nach deinen [Gamepad-Einstellungen](gamepad.md).

| Xbox | PlayStation | Wirkung |
|---|---|---|
| Steuerkreuz, linker Stick | Steuerkreuz, linker Stick | zwischen Noten und Zeilen wechseln |
| A | Kreuz | Note abspielen |
| X | Quadrat | Zeile abspielen |
| LT, RT | L2, R2 | Tonhöhe senken oder anheben, beim Anschauen des Videos den VideoGap ändern |
| LB, RB | L1, R1 | rückgängig machen, wiederholen |
| Einen Stick drücken | Einen Stick drücken | Silbe eingeben |
| Menü | Options | speichern |
| Y | Dreieck | **Befehle und Tasten** öffnen |
| B | Kreis | abbrechen oder verlassen |

Für das Tempo wählst du in den Aktionen **BPM eintippen**. **Menü** oder **Options** schließt
die Eingabe ab. Zurück blendet die Tastatur aus. Drücke einen Stick zum Weitertippen, bestätige
zum Übernehmen oder gehe noch einmal zurück, um die Änderung zu verwerfen.

In **Befehle und Tasten** führt die Bestätigung den gewählten Befehl aus. Mit **Ändern** oder
**Hinzufügen** legst du seine Tastenkombination fest. Links und rechts wählen eine Taste,
auf und ab springen zehn Tasten weiter. Die Zeichen oben zeigen, wie du Umschalt, Strg und
Alt ein- und ausschaltest. Bestätige die Kombination zum Zuweisen. Die Belegung des Gamepads
bleibt dabei gleich.

## Navigation

`←` und `→` gehen zur nächsten Note, `↑` und `↓` zur nächsten Zeile. Halte eine Taste, um weiterzugehen. Du kannst auch
eine Note, eine Silbe oder eine Zeile der Leiste anklicken, und das Mausrad wechselt die Zeile. Nach einem Doppelklick
auf eine Silbe kannst du tippen.

## Noten ziehen

Halte eine Note mit der Maus fest und ziehe sie zur Seite, oder nach oben und unten, um ihre Tonhöhe zu ändern. Fasse sie
am linken oder rechten Ende an, um nur dieses Ende zu bewegen. Die erste Richtung zählt, und die Note geht in ganzen Beats
und Halbtönen.

- `Esc` oder ein Rechtsklick legt die Note zurück, solange du sie hältst. Danach nimmt `Strg+Z` das ganze Ziehen zurück.
- Die Enden einer kurzen Note lassen sich leichter fassen, wenn sie gewählt ist: Klicke sie zuerst an.
- Am Rand des Bildschirms geht die Note von selbst weiter.

## Anhören

`P` spielt die aktuelle Zeile ab ihrer ersten Note, mit einem Klick am Anfang jeder Note. Die Leertaste oder ein
Doppelklick spielt nur die gewählte Note. Mit `Umschalt` hörst du die Noten als [Klavier](settings.md#noten-im-editor)
statt des Songs, mit `Strg+Umschalt` beides. `Alt+P` spielt von dieser Zeile bis zum Ende des Songs, `Alt+J` spielt
das Medley.

Eine weiße Linie zeigt, wo der Song ist, und der Cursor geht mit:

- Zeichen wie `G` für Gold gelten für die Note, die du gerade hörst, und der Song läuft weiter.
- Das erste `←` oder `→` hält nur an. In der Zeile, in der du angefangen hast, geht der Cursor zu seiner Note zurück. In
  einer anderen bleibt er auf der Note, die du zuletzt gehört hast.
- `↑` und `↓` halten auch an und wechseln sofort die Zeile.

Der Song beginnt mit halber Lautstärke. `Bild ↑` und `Bild ↓` ändern sie; Klicks und Töne bleiben, wie sie sind.
Der [Bildversatz](settings.md#bildversatz) verschiebt hier nur das Bild: Jede Taste meint die Note, die du hörst.

## Das Video an den Song anpassen

`V` spielt den Song ab dieser Zeile und zeigt oben rechts das Video. `Umschalt+V` spielt dazu die Klicks. Noch ein `V`
beginnt wieder in der Zeile, in der du es zuerst gedrückt hast.

- `8` und `7` ändern den VideoGap um 10 ms, während du zusiehst, mit `Umschalt` um 100 ms und mit `Strg` um eine ganze
  Sekunde. Bewegen sich die Lippen zu spät, drücke `8`; bewegen sie sich zu früh, drücke `7`.
- `N` schließt das Video, und der Song läuft weiter.

## Tonhöhen einsingen

Der Editor hört auf das Mikrofon von Spieler 1, solange der Song offen ist. Handys benutzt er nicht. Der Balken oben rechts zeigt die Tonhöhe, die
du singst, mit Zahl und Namen. Die kleinen Striche unter dem Balken sind die gewählte Note in jeder Oktave, damit du siehst,
wie weit du weg bist.

- `N` gibt der gewählten Note die Tonhöhe, die du zuletzt gesungen hast. Die Oktave ist egal: Die Note nimmt die, die ihrer
  alten Höhe am nächsten ist.
- `Umschalt+N` spielt die Zeile und nimmt deine Stimme auf, `Alt+N` macht das von hier bis zum Ende des Songs. Deine Stimme
  erscheint als Spur hinter den Noten. Sie ändert keine Noten und bleibt bis zur nächsten Aufnahme.
- Am Ende der Zeile läuft der Song noch einen Moment weiter, weil deine Stimme später ankommt als der Song.
- Jede Taste beendet die Aufnahme, nur `Umschalt`, `Strg` und `Alt` allein, die Vollbildtaste und `F12` oder
  `Druck` für ein Bild nicht.

> Setze dafür Kopfhörer auf. Sonst hört das Mikrofon den Song aus den Lautsprechern. Hast du keine, mach den Song mit
> `Bild ↓` leiser und erhöhe die [Rauschschwelle](settings.md#rauschschwelle). Manche Bluetooth-Kopfhörer klingen
> schlechter, während ihr eigenes Mikrofon benutzt wird. Wähle dann ein anderes Mikrofon für Spieler 1.

Kommt die Spur immer etwas zu spät, erhöhe die [Verzögerung dieses Mikrofons](microphones.md#drei-werte-unter-dem-kanal).
Ist das Mikrofon [stumm oder defekt](microphones.md#meldungen-zu-mikrofonen), steht an der Stelle des Balkens eine Meldung.

## Text schreiben

Mit `F4` schreibst du den Text der gewählten Note; `F4` oder `Enter` beendet das. Ein Leerzeichen vor oder hinter einer
Silbe trennt Wörter. Punkte zeigen die Leerzeichen, während du tippst.

## Duette

Ein Duett zeigt beide Stimmen, Stimme 1 oben und Stimme 2 unten. Die Tasten wirken in der hellen Stimme. `Umschalt+↑` und
`Umschalt+↓` wechseln die Stimme, und ein Klick in die andere auch. Klicks und Töne kommen nur von der hellen Stimme. Was zum
ganzen Song gehört, wie BPM und GAP, ändert sich für beide.

- `Strg+Umschalt+D` macht aus einem Song ein Duett. Beide Stimmen singen zuerst dasselbe. Ändere sie dann, oder lösche Zeilen
  in einer von ihnen. Als Duett kommt der Song in Wettkämpfen und Medleys nicht mehr vor.
- `Strg+Umschalt+D` macht aus einem Duett wieder einen normalen Song. Nur Stimme 1 bleibt. `Strg+Z` holt Stimme 2 zurück.
- Rekorde aus der Zeit vor dem Duett gehören zu Stimme 1. Speicherst du ein Duett als normalen Song, behält er
  die Rekorde von
  Stimme 1.
- Normalerweise benutzt Dracanto aus jedem Ordner einen normalen Song und ein Duett. Liegt im Ordner schon ein
  anderes Duett, sagt der Editor, welches die Songliste zeigen wird. Willst du beide behalten, lege eins in
  einen eigenen Ordner oder schalte [Alle Fassungen eines Songs](settings.md#alle-fassungen-eines-songs) ein.

<!-- id: SaveAndLeave -->
## Speichern und verlassen

`S` speichert den Song. Der Editor schreibt nur die Zeilen, die du geändert hast.

- Beim ersten Speichern bleibt die Datei von vorher als `Interpret - Titel.txt.bak` erhalten. Diese Kopie wird
  nie überschrieben.
  Willst du zu ihr zurück, lösche die `.txt`-Datei und entferne `.bak` aus dem Namen der Kopie.
- Hat der Song Fehler, zum Beispiel eine Note, die in die nächste hineinreicht, wird er trotzdem gespeichert.
  Die Meldung sagt,
  wie viele es sind und wo der erste ist.
- Hat ein anderes Programm die Datei inzwischen geändert, fragt der Editor, bevor er sie überschreibt.
- Sind die Datei oder ihr Ordner schreibgeschützt, sagt der Editor das, sobald du den Song öffnest.
- Rekorde, Ergebnisse und die Markierung als Favorit gehen zum geänderten Song. Liegt noch eine Kopie des alten
  Songs in deiner
  Sammlung, bleiben die Ergebnisse bei ihr. Dasselbe geschieht, wenn du die Datei mit einem anderen Programm
  änderst: Das Spiel merkt es, wenn es deine Songs das nächste Mal liest, solange die Datei ihren Namen und der
  Song seinen Titel oder Interpreten behält.

`Esc` oder ein Rechtsklick fragt, ob du den Editor verlassen willst. Änderungen, die du nicht gespeichert hast,
sind nicht weg:
Der Editor bietet sie an, wenn du den Song das nächste Mal öffnest, und `Strg+Y` holt sie zurück. Das geht auch
nach einem Absturz;
dann fehlen höchstens die letzten fünf Sekunden. Neue Änderungen eines Songs ersetzen ältere. Speicherst du die
neuen oder nimmst
sie zurück, bietet der Editor die älteren wieder an, bis du sie einmal zurückgeholt hast.

<!-- id: Midi -->
## Songs aus MIDI-Dateien

Aus einer MIDI-Datei mit einer Melodie kann ein Song werden. Wähle **Song aus einer MIDI-Datei** im
Songmenü oder drücke in der Songauswahl `Strg+M`. Am Mac heißt die Taste `Ctrl`. Drücke dort `Ctrl+M`,
weil macOS `Cmd+M` reserviert. Du kannst auch eine Datei mit der Endung `.mid`, `.midi` oder `.kar`
auf das Fenster ziehen.

1. **Datei wählen.** Die Pfeiltasten bewegen die Auswahl, `Enter` öffnet eine Datei oder einen Ordner, `Rücktaste` geht zum
   Ordner darüber. Über dem obersten Ordner findest du deine eigenen Ordner und die Laufwerke.
2. **Interpret und Titel prüfen.** Du kannst beide ändern. Ein Song braucht beides.
3. **Die Spuren markieren.** Markiere in der Spalte **Noten** die mit der Melodie und unter **Gesungener Text** die mit dem
   Text. Das Spiel markiert, was am besten passt. **Abspielen** spielt eine einzelne Spur, **Melodie
   abspielen** das, was im Song stehen wird.
4. **Als Song speichern** schreibt die Textdatei neben die MIDI-Datei. Eine vorhandene Datei ersetzt das Spiel nie.

Am Gamepad geht **X** oder **Quadrat** zum Ordner darüber. Mit den Triggern blätterst du, mit
den Schultertasten springst du zum Anfang oder Ende. Zum Eingeben wählst du den Interpreten
oder Titel und bestätigst oder drückst einen Stick.

Der Song braucht noch eine Aufnahme im selben Ordner, die wie die MIDI-Datei heißt, zum Beispiel als MP3. Ist
sie da und liegt
der Ordner in deinem Songordner, steht der Song sofort in der Songliste. Öffne ihn dann hier und stelle den GAP ein, denn die
MIDI-Datei sagt nicht, wann die Aufnahme beginnt.

Enthält der Ordner jetzt mehrere normale Songs, sagt die Seite, welchen davon die Songliste ab dem nächsten Start
zeigt. Mit [Alle Fassungen eines Songs](settings.md#alle-fassungen-eines-songs) zeigt sie alle.

Ein Sänger kann immer nur einen Ton singen: Von einem Akkord bleibt der höchste. Die Seite liest MIDI-Dateien der Formate 0
und 1 bis 16 MB.

<!-- id: ChartCheck -->
## Eine Songdatei prüfen

**Songdatei prüfen** im Songmenü (`F8`) sucht Fehler in den Noten des gewählten Songs. Es ändert nichts.

- **Qualität** ist ein Wert von 0 bis 100 %. Er entsteht aus fünf anderen: **Keine Fehler in den Noten**, **Feine Beats
  (BPM)**, **Pausen zwischen den Noten**, **Keine Sprünge ohne Pause** und **Beste Ergebnisse bisher**. Feine Beats zählen am
  meisten.
- **Rechts** stehen die Zahlen des Songs: BPM, Zeilen, Noten, goldene Noten, Noten ohne Pause und Sprünge.
- **Darunter** steht jeder Fehler mit seiner Stelle, auch fehlende Dateien, fehlende Angaben und Angaben, die das Spiel nicht
  kennt.

`↑` `↓` und `Bild ↑` `Bild ↓` blättern. `Enter` öffnet den Song im Editor, und `Esc` führt zurück zur Songliste.
Am Gamepad blätterst du mit den Triggern und bestätigst zum Bearbeiten. Während du ein Medley
zusammenstellst, ist der Editor nicht verfügbar.

## Alle Tasten

Das sind die üblichen Tasten. Gemeint sind Plätze auf einer US-Tastatur: Nimm auf anderen Tastaturen die Taste
am selben Platz. Nur
Rückgängig und Wiederholen richten sich nach den Buchstaben `Z` und `Y`. Am Mac wirkt `Cmd` wie `Strg`, außer wo
das System es selbst
braucht. Hat deine Tastatur kein `Entf`, nimm die `Rücktaste`.

| Taste | Wirkung |
|---|---|
| `F1` oder `Tab` | die Befehle und ihre Tasten zeigen |
| `←` `→` | vorherige oder nächste Note |
| `↑` `↓` | vorherige oder nächste Zeile |
| `S` | speichern |
| `Umschalt+S` | mit `#RELATIVE` speichern |
| `R` | den Song neu aus der Datei laden |
| `Strg+Z`, `Strg+Y` | rückgängig, wiederholen |
| `Esc` | verlassen |

### Tasten zum Anhören

| Taste | Wirkung |
|---|---|
| `Leertaste` | die Note spielen |
| `P` | die Zeile spielen, mit einem Klick auf jeder Note |
| `Alt+P` | von dieser Zeile bis zum Ende des Songs spielen |
| dasselbe mit `Umschalt` | Töne statt des Songs |
| dasselbe mit `Strg+Umschalt` | der Song und Töne |
| `V`, `Umschalt+V` | mit dem Video spielen, mit Video und Klicks |
| `Alt+J` | das Medley spielen |
| `Umschalt+N`, `Alt+N` | die Zeile oder den Rest des Songs spielen und deine Stimme aufnehmen |
| `Bild ↑` `Bild ↓` | Lautstärke des Songs |
| `←` `→` | anhalten |

### Tasten für Noten

| Taste | Wirkung |
|---|---|
| `Strg+↑` `Strg+↓` | Tonhöhe der Note |
| `N` | der Note die Tonhöhe geben, die du zuletzt gesungen hast |
| `Strg+Bild ↑` `Strg+Bild ↓` | Tonhöhe der Zeile, mit `Umschalt` eine ganze Oktave |
| `Strg+Alt+Bild ↑` `Strg+Alt+Bild ↓` | Tonhöhe der ganzen Stimme, mit `Umschalt` eine ganze Oktave; auch `+` und `-` des Ziffernblocks |
| `Umschalt+←` `Umschalt+→` | die Note verschieben |
| `Strg+←` `Strg+→` | den Anfang der Note verschieben |
| `Alt+←` `Alt+→` | das Ende der Note verschieben |
| die Taste links von `1` | die Note verlängern |
| `Strg+Alt+Umschalt+←` `Strg+Alt+Umschalt+→` | alle Noten ab hier verschieben |
| `G`, `F` | goldene Note, Freestyle-Note |
| `Strg+/` | die Note teilen |
| `Strg+Entf`, `Umschalt+Entf` | die Note löschen, die Zeile löschen |

### Tasten für Text und Zeilen

| Taste | Wirkung |
|---|---|
| `F4` | den Text schreiben |
| `.` | den Text ab hier auf die nächsten Noten der Zeile verschieben |
| `/` | hier eine neue Zeile beginnen |
| `Umschalt+/` | die Zeile mit der nächsten verbinden |
| `T` | alle Zeilenwechsel neu setzen |
| `C`, `Umschalt+C` | Großbuchstaben am Anfang der Zeilen, überflüssige Leerzeichen entfernen |
| `Strg+C` | die Zeile zum Einfügen markieren |
| `Strg+V` | ihren Text einfügen |
| `Strg+Alt+V` | ihre Noten einfügen |
| `Strg+Umschalt+V` | beides einfügen |
| `Strg+Umschalt+4` `Strg+Umschalt+5` | 4 oder 5 Zeilen über die Zeilen ab hier einfügen |
| `Strg+Alt+Umschalt+4` `Strg+Alt+Umschalt+5` | dasselbe, aber über diese Zeile und neue Zeilen dahinter |

### Song

| Taste | Wirkung |
|---|---|
| `F5` | die BPM eintippen; die Noten behalten ihre Zeit; ein Klick auf die BPM macht dasselbe |
| `=` `-` | BPM um 0,05 rauf oder runter, mit `Umschalt` 1, mit `Strg` 0,01 |
| `Umschalt+M`, `Umschalt+D` | die BPM verdoppeln oder halbieren; die Noten behalten ihre Zeit |
| `0` `9` | GAP um 10 ms rauf oder runter, mit `Umschalt` 1000 ms |
| `8` `7` | VideoGap um 10 ms rauf oder runter, mit `Umschalt` 100 ms, mit `Strg` 1000 ms |
| `K`, `Umschalt+K` | den Anfang der Vorschau setzen oder entfernen, dorthin springen |
| `A`, `Umschalt+A` | Anfang und Ende des Medleys setzen oder entfernen |
| `J`, `Umschalt+J` | zum Anfang oder Ende des Medleys springen |

### Tasten für Duette

| Taste | Wirkung |
|---|---|
| `Strg+Umschalt+D` | ein Duett machen, oder aus einem Duett einen normalen Song |
| `Umschalt+↑` `Umschalt+↓` | zu Stimme 1, zu Stimme 2 |
| `Strg+Umschalt+↑` `Strg+Umschalt+↓` | die Zeile in Stimme 1, in Stimme 2 kopieren |
| `Strg+Alt+Umschalt+↑` `Strg+Alt+Umschalt+↓` | die Zeile in Stimme 1, in Stimme 2 verschieben |

## Deine eigenen Tasten

Drücke im Editor `F1` oder `Tab` und wähle einen Befehl. Jede Änderung wird sofort gespeichert.

| Taste | Wirkung |
|---|---|
| `↑` `↓`, `Bild ↑` `Bild ↓`, `Pos1` `Ende` | einen Befehl wählen |
| `F2` | neue Tasten dafür drücken, statt der alten |
| `Umschalt+F2` | weitere Tasten dafür drücken; die alten bleiben |
| `Entf` | seine Tasten entfernen; fehlt dir diese Taste, klicke auf **Entfernen**, denn die `Rücktaste` schließt die Liste |
| `F9`, `Umschalt+F9` | diesem Befehl oder allen Befehlen wieder die üblichen Tasten geben |
| `F1`, `Tab` oder `Esc` | die Liste schließen |

- **Tasten, die schon vergeben sind:** Die Liste nennt den anderen Befehl. `Enter` nimmt ihm die Tasten weg,
  `Esc` lässt alles,
  wie es ist.
- **Tasten, die sich nicht ändern lassen:** `Tab` öffnet immer die Liste, `Esc` verlässt immer den Editor, `F12`
  speichert immer ein Bild vom Bildschirm, und die Vollbildtaste bleibt, was sie ist.
- **Der Befehl, der den Editor öffnet,** braucht mindestens eine Taste, und es darf keine sein, die die Songauswahl benutzt.
- **Es passiert nichts, wenn du die neuen Tasten drückst?** Dann benutzt sie dein System selbst. Nimm andere, oder ändere das
  Tastenkürzel in den Einstellungen deines Systems. Unter Linux mit GNOME verschiebt `Strg+Alt+Umschalt` mit
  einem Pfeil oft das
  Fenster auf eine andere Arbeitsfläche. macOS behält einige Kombinationen aus `Strg` und einem Pfeil für sich;
  `Cmd` geht dort.
- **Zeichen in der Liste:** Ein Punkt steht vor einem Befehl, dessen Tasten du geändert hast. Durchgestrichene
  Tasten machen auf
  deiner Tastatur etwas anderes.
- **Unter Linux** lernt das Spiel erst beim Drücken, was auf einer Taste steht. Bis dahin nennt die Liste sie wie auf einer
  US-Tastatur.

---

*Diese Seite wurde mit KI geschrieben. Siehe [Mit KI erstellt](about.md#mit-ki-erstellt).*
