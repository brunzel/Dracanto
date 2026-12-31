# Songauswahl

![Die Songauswahl mit Covern in der Mitte, Gruppen oben links und der Suche oben rechts](pictures/song-selection.jpg)

1. **Gruppen** von Songs. `↑` und `↓` wechseln die Gruppe. Halte die Taste, um schneller zu werden.
2. **Suche.** Tippe einfach los, ein Klick ist nicht nötig.
3. **Reihenfolge** der Songs in einer Gruppe. `F6` ändert sie.
4. **Der gewählte Song.** `Enter` startet ihn, `F3` merkt ihn als Favorit, und `F5` nimmt ihn in eine
   [Playlist](playlists.md) auf.
5. **Über den Song:** Jahr, Sprache, Genres und Länge. Wurde er schon gesungen, stehen rechts
   der Rekord mit seinem Halter und der Bestwert des ersten Spielers. Du kannst dort auch
   [andere Ergebnisse](settings.md#bestenliste-am-song) zeigen lassen. Ein Klick darauf öffnet
   [die Rangliste](#die-rangliste).
6. **Schwierigkeit** des Songs selbst, ein bis fünf Punkte. Das Spiel schätzt sie aus Umfang,
   Zahl der verschiedenen Töne, Sprüngen und Tempo. Bei Rap zählt nur das Tempo. Du kannst sie in den
   Einstellungen [ausblenden](settings.md#schwierigkeit-anzeigen).

## Blättern

- `←` und `→` gehen durch die Cover. Halte die Taste, um schneller zu werden.
- `Umschalt+←` und `Umschalt+→` springen zum vorherigen oder nächsten Buchstaben, `Pos1` und `Ende` zum
  ersten oder letzten Song. `Umschalt+↑` und `Umschalt+↓` machen dasselbe mit den Gruppen. Das hilft, wenn du nach
  Interpreten gruppierst.
- `Tab` wählt einen zufälligen Song der Gruppe. Jeder kommt einmal dran, bevor sich einer
  wiederholt. `Umschalt+Tab` wählt einen aus allen Gruppen.
- Bleibst du auf einem Song, spielt eine Vorschau. `Bild ↑` und `Bild ↓` ändern ihre Lautstärke.
- Mit [Zufallswiedergabe](settings.md#zufallswiedergabe) geht die Songauswahl von selbst weiter.
- `F2` singt ein [Medley aus 5 zufälligen Songs](medley.md#aus-der-songauswahl) der Gruppe oder der Suche.
- `F7` [spielt Songs nur ab](#nur-anhören), ohne Singen.
- In [Karaoke](karaoke.md) wählst du Songs genauso. Ergebnisse und Medleys gibt es dort nicht.
- Ein Zeichen mit zwei Personen auf dem Cover steht für ein [Duett](duets.md). Dort siehst du den
  Rekord jeder Stimme.
- `Strg+R` [liest die Songs neu ein](songs.md#neue-songs), am Mac auch `Cmd+R`.

## Suche

Tippe einfach, was du über den Song weißt. Die Suche schaut in alle Gruppen. Mehrere Wörter können in
beliebiger Reihenfolge stehen, und jedes davon kann etwas anderes sein:

| Tippe | Das findet |
|---|---|
| `queen 1984` | einen Interpreten und ein Jahr |
| `deutsch 80er rock` | eine Sprache, ein Jahrzehnt und ein Genre |
| `pop 1990-1999` | ein Genre und einen Zeitraum |
| `weihnachten englisch` | ein Wort aus Titel, Schlagwort oder Liedtext und eine Sprache |

- **Jahrzehnte** kannst du als `80er`, `80s` oder `1980er` schreiben.
- **Sprachen** findest du über ihren deutschen, ihren englischen und ihren eigenen Namen.
- Auch Titel, Interpret, Edition, Schlagwörter und Liedtext zählen. Akzente, Großschreibung und Apostrophe
  sind egal.
- Songs mit deinem Text in Titel oder Interpret stehen vorn, Songs, die ihn nur im Liedtext haben, am Ende.
- Die Zahl der Treffer steht neben deinem Text. Was gefunden wurde, ist farbig. Eine Edition, ein Schlagwort
  oder Wörter aus dem Liedtext erscheinen unter dem Cover.
- `Esc` löscht die Suche.

In den Einstellungen kannst du [den Liedtext weglassen](settings.md#auch-im-liedtext-suchen).

<!-- id: SongMenu -->
## Das Songmenü

`F8` öffnet ein Menü für den gewählten Song. Es zeigt nur, was gerade möglich ist.
Mit `↑` und `↓` oder den Schultertasten wechselst du den Eintrag. Mit `Enter`, der
Bestätigungstaste oder `Start` führst du die markierte Aktion aus. Die angezeigten
Tastenkürzel funktionieren auch im offenen Menü.

![Das Songmenü mit allem, was sich mit dem gewählten Song machen lässt](pictures/song-menu.jpg)

| Eintrag | Was er macht |
|---|---|
| **Singen** | startet den Song |
| **Gemeinsam singen** | Sänger wählen und nur für diesen Song den Durchschnitt teilen, ohne Rekorde |
| **Medley mit diesem Song** | beginnt eine Liste für ein [Medley](medley.md) mit diesem Song, wie `F9` |
| **Medley aus 5 zufälligen Songs** | singt sofort [fünf Songs der Gruppe](medley.md#aus-der-songauswahl), wie `F2` |
| **Medley aus dieser Gruppe** | singt bis zu 90 Songs der Gruppe in zufälliger Reihenfolge, eine Playlist in ihrer eigenen |
| **Playlists** | zeigt alle [Playlists](playlists.md), wie `Umschalt+F5` |
| **Zu den Favoriten** | merkt den Song, wie `F3` |
| **Rangliste** | zeigt [alle, die den Song gesungen haben](#die-rangliste) |
| **Zufälliger Song aus allen Gruppen** | geht zu einem anderen Song, wie `Umschalt+Tab` |
| **Nur anhören** | [spielt zufällige Songs](#nur-anhören), wie `F7` |
| **Songs neu einlesen** | sucht in deinen Ordnern nach [neuen Songs](songs.md#neue-songs), wie `Strg+R` (am Mac `Cmd+R`) |
| **Song aus einer MIDI-Datei** | öffnet den [MIDI-Konverter](editor.md#songs-aus-midi-dateien) |
| **Songdatei prüfen** | [sucht Fehler](editor.md#eine-songdatei-prüfen) in den Noten |
| **Song bearbeiten** | öffnet den [Song-Editor](editor.md), wie `Strg+E` (am Mac `Cmd+E`) |

<!-- id: Ranking -->
## Die Rangliste

Sie zeigt alle, die den Song gesungen haben, jeden einmal mit seinem besten Ergebnis und dem Datum. Du öffnest sie
mit einem Klick auf die Ergebnisse neben dem Song oder im Songmenü. `↑` und `↓` blättern, `←` und `→` wechseln die
Schwierigkeit, bei einem Duett auch die Stimme. Zuerst siehst du die Schwierigkeit des ersten Spielers.

<!-- id: Playback -->
## Nur anhören

`F7` spielt den gewählten Song von Anfang bis Ende und danach die anderen Songs der Gruppe in zufälliger
Reihenfolge. Jeder kommt einmal dran, bevor sich einer wiederholt. Das Video füllt den Bildschirm, ein
Song ohne Video zeigt sein Cover. Es gilt die [Songlautstärke](settings.md#songlautstärke).

- `Tab` oder `→` geht zu einem anderen zufälligen Song.
- `Bild ↑` und `Bild ↓` ändern die Lautstärke.
- `Enter` singt den Song, der gerade läuft.
- `F7` oder `Esc` führt zurück in die Songauswahl.

Über einem Video verschwinden der Name des Songs und die Tasten nach ein paar Sekunden. Bewege die Maus,
um sie wieder zu sehen.

## Gruppen

Diese Gruppen stehen vorn. Leere sind ausgeblendet, ebenso **Neu**, **Nie gesungen** und **Duette**, solange
jeder Song darin wäre. **Alle Songs** gibt es nur, wenn deine Sammlung mehr als eine Gruppe hat.

| Gruppe | Inhalt |
|---|---|
| **Favoriten** | die Songs, die du dir gemerkt hast |
| **Neu** | Songs, deren Textdatei sich in den letzten 30 Tagen geändert hat |
| **Nie gesungen** | Songs, die noch niemand zu Ende gesungen hat |
| **Meistgesungen** | eure 50 meistgesungenen Songs |
| **Duette** | Songs mit zwei Stimmen |
| **Alle Songs** | die ganze Sammlung |

Danach kommen deine [Playlists](playlists.md) und die Gruppen deiner Sammlung. `F4` ändert, wofür sie stehen:

| Gruppieren nach | Woher es kommt |
|---|---|
| **Ordner** | aus den Ordnern deiner Sammlung |
| **Genre**, **Sprache**, **Edition** | aus den Angaben im Song. Ein Song mit zwei Genres ist in beiden Gruppen. |
| **Jahrzehnt** | aus seinem Jahr |
| **Anfangsbuchstabe** | vom Interpreten |
| **Interpret** | vom Interpreten selbst. Jeder hat eine eigene Gruppe. |
| **Medley** | woher der [Ausschnitt für ein Medley](medley.md#die-ausschnitte) kommt: **Mit Marken**, **Automatisch gefunden** oder **Ohne Medley-Teil** |

Songs ohne diese Angabe stehen am Ende in der Gruppe **Unbekannt**.

## Reihenfolge

`F6` sortiert die Songs in einer Gruppe nach Interpret, Titel, Jahr, Länge oder Bestwert
oder bringt sie in eine zufällige Reihenfolge. **Meistgesungen** und die Playlists behalten ihre eigene.

## Einen Song bearbeiten

`Strg+E` (am Mac `Cmd+E`) öffnet den gewählten Song im [Song-Editor](editor.md). Die aktuelle Taste
steht unten und im Songmenü. `Strg+M` öffnet den [MIDI-Konverter](editor.md#songs-aus-midi-dateien).
Am Mac drückst du dafür `Ctrl+M`. `Cmd+M` ist für macOS reserviert.

---

*Diese Seite wurde mit KI geschrieben. Siehe [Mit KI erstellt](about.md#mit-ki-erstellt).*
