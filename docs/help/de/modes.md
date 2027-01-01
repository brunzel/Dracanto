# Alle Modi

Ein Modus ist eine Regel für eine Runde. Für [Teams](party.md) sind am Anfang 19 ausgewählt, für eine
[Challenge](challenge.md) keiner. Ohne Modi sind alle Runden normale Duelle.

Es gibt 39 Modi. Sie werden am Anfang gelost, und jeder ausgewählte kommt einmal dran, bevor sich
einer wiederholt. Name und Regel stehen auf der Seite der Runde.

## Modi auswählen

Öffne beim Einrichten des Wettkampfs **Optionen → Modi auswählen**. In **Einstellungen → Party**
heißen die Zeilen **Modi der Challenge** und **Modi für Teams**. Beide haben ihre eigene
Auswahl, und der Titel der Seite sagt, welche du änderst.

![Die Seite mit allen 39 Modi in sieben Gruppen, für Teams sind 19 ausgewählt](pictures/modes.jpg)

| Taste | Wirkung |
|---|---|
| Pfeiltasten, `Tab` | einen Modus wählen |
| `Enter` oder `Leertaste` | den Modus ein- oder ausschalten |
| `Esc` | zurück |

- **Standardauswahl** schaltet 19 Modi ein: Duell, Blind, Ohne Punktestand, Blind in Führung, Wer hat
  zuerst 5000, Blind bis 5000, 5000 ohne Punktestand, 500 Vorsprung, 1000 Vorsprung, Pitch Perfect, Battle
  Lines, Musik aus und die sieben Medleys.
- **Alle auswählen** schaltet alle 39 ein.
- **Alle abwählen** schaltet alle aus. Dann ist jede Runde ein normales Duell.

## Welche Modi drankommen können

Modi, die sich nicht spielen lassen, fallen weg:

- **Teamsingen** braucht mindestens zwei Spieler in einem Team. Es gibt den Modus bei
  [Teams](party.md), in der [Liga](challenge.md) und bei [Tic Tac Toe](party.md#tic-tac-toe).
- **Regulator** braucht eine Rangliste. Bei Tic Tac Toe und im Turnier gibt es ihn daher nicht.
- **Die Medleys** brauchen fünf Songs mit einem passenden Ausschnitt. Mit
  [Nur Songs mit Medley-Angaben](settings.md#nur-songs-mit-medley-angaben) muss ihn die Songdatei nennen.
  Sind es weniger, zeigt die Liste die Medleys grau mit einem Schloss, und du kannst sie nicht ankreuzen. Was du
  vorher ausgewählt hattest, gilt wieder, sobald genug Songs da sind.
  Lassen sich einige davon nicht spielen und gibt es keine anderen, wird das Medley kürzer.
- **Jokerbonus** braucht mindestens vier Joker.

## Wer gewinnt

Die Regel des Modus entscheidet. Erfüllen sie mehrere gleich gut, teilen sie sich den Sieg. Erfüllt sie
niemand, bekommt niemand Punkte. Mit **Einstellungen → Party → Wer eine Runde gewinnt →
Höhere Punktzahl** gewinnt immer die höhere Punktzahl.

<!-- id: SongRecords -->
## Songrekorde

Nur in diesen zwölf Modi kannst du einen Songrekord aufstellen.

- **Duell**, **Blind**, **Ohne Punktestand**, **Blind ohne Punkte** und **Blind in Führung**
- **Geheime 5000**, **Mindestens 3500**, **Mindestens 5000**, **Mindestens 7500** und **Erreiche 7000**
- **Sieg mit 500** und **Tausendermarken**

Für alle zwölf gelten die [Regeln der Songstatistik](statistics.md#wie-gezählt-wird).
In den übrigen Modi zählt die Runde für den Wettkampf. Die Top 8 bleiben ausgeblendet,
selbst wenn ihr zum Beispiel bei **500 Vorsprung** bis zum Schluss singt.

## Duell

| Modus | Regel |
|---|---|
| **Duell** | Die höchste Punktzahl gewinnt. |
| **Blind** | Du siehst keine Noten. Die höchste Punktzahl gewinnt. |
| **Ohne Punktestand** | Du siehst bis zum Schluss keine Punkte. Die höchste Punktzahl gewinnt. |
| **Blind ohne Punkte** | Du siehst weder Noten noch Punkte. Die höchste Punktzahl gewinnt. |
| **Blind in Führung** | Bewegte Tinte verdeckt den größten Teil der Noten von dem, der führt, und nur seine. Die höchste Punktzahl gewinnt. |

Bei **Blind in Führung** hat jeder seine eigenen Noten, egal was unter
[Notenblatt](settings.md#notenblatt) steht. Die Tinte kommt und geht am Ende einer Zeile. Bei Gleichstand hat
niemand welche. Den Songtext sehen immer alle.

## Ziel

| Modus | Regel |
|---|---|
| **Wer hat zuerst 5000** | Wer zuerst 5000 Punkte hat, gewinnt, und der Song endet. |
| **Blind bis 5000** | Dasselbe ohne Noten. |
| **5000 ohne Punktestand** | Dasselbe ohne Punkteanzeige. |
| **Geheime 5000** | Du siehst keine Punkte und singst den ganzen Song. Alle mit mindestens 5000 Punkten gewinnen. |
| **Mindestens 3500** | Die höchste Punktzahl gewinnt, aber erst ab 3500 Punkten. |
| **Mindestens 5000** | Die höchste Punktzahl gewinnt, aber erst ab 5000 Punkten. |
| **Mindestens 7500** | Die höchste Punktzahl gewinnt, aber erst ab 7500 Punkten. |
| **Erreiche 7000** | Alle mit mindestens 7000 Punkten gewinnen. |
| **Höchstens 3000** | Du siehst keine Noten. Die höchste Punktzahl bis 3000 gewinnt, mit mehr verlierst du. Mit 0 Punkten kannst du nicht gewinnen. |

## Vorsprung

| Modus | Regel |
|---|---|
| **500 Vorsprung** | Der Song endet, wenn jemand 500 Punkte Vorsprung hat. Sonst gewinnt die höchste Punktzahl. |
| **1000 Vorsprung** | Dasselbe mit 1000 Punkten. |
| **2000 Vorsprung** | Dasselbe mit 2000 Punkten. |
| **3000 Vorsprung** | Dasselbe mit 3000 Punkten. |
| **Sieg mit 500** | Du gewinnst nur, wenn du am Ende des Songs 500 Punkte Vorsprung hast. |
| **1000 Rückstand** | Wer mehr als 1000 Punkte zurückliegt, ist raus. Der Song endet, wenn nur noch einer übrig ist. |

## Balken

In diesen Modi hat jeder einen Balken von 0 bis 99. Er bewegt sich nach jeder Zeile: Eine perfekte hebt ihn
um 14, eine verpasste senkt ihn um 26. Triffst du etwa zwei Drittel einer Zeile, bleibt er stehen. Er
beginnt bei 50.

| Modus | Regel |
|---|---|
| **Pitch Perfect** | Ein voller Balken ist ein Treffer: Eine Glocke klingt, und er beginnt wieder bei 0. Die meisten Treffer gewinnen. Jeder Treffer zählt 1000 Punkte, bis 10.000. |
| **Battle Lines** | Halte deinen Balken über der Marke, sonst bist du raus. Sie liegt erst bei 20, nach zwei Fünfteln der Zeilen bei 50 und nach zwei Dritteln bei 75. Der Song endet, wenn nur noch einer übrig ist. Wer am Ende noch dabei ist, gewinnt. |
| **Zeilenbonus** | Der Song endet bei einer geheimen Punktzahl zwischen 4000 und 8000. Der vollere Balken gewinnt. |
| **Zeilenpunkte** | Neue Punkte zählen nur so viel, wie dein Balken voll ist. Die höchste Punktzahl gewinnt. |

## Ausgleich

In diesen Modi gewinnt die höchste Punktzahl, aber nicht alle bekommen für eine Note gleich viel.

| Modus | Regel |
|---|---|
| **Handicap 5000** | Wer zuerst 5000 Punkte hat, bekommt ab dann 10 % weniger. |
| **Handicap 1000** | Wer 1000 Punkte Vorsprung hat, bekommt ab dann 10 % weniger. |
| **Regulator** | Wer von den Sängern der Runde in der Rangliste allein am weitesten hinten steht, bekommt 10 % mehr. |
| **Jokerbonus** | Wer noch vier oder mehr Joker hat, bekommt 5 % mehr. In einer Challenge kann das nur sein, wer den Song zieht. |

## Spezial

| Modus | Regel |
|---|---|
| **Tausendermarken** | Wer einen neuen Tausender zuerst erreicht, bekommt eine Marke. Die meisten Marken gewinnen. |
| **Punktetausch** | Alle 12 bis 40 Sekunden tauschen zwei Punktestände die Plätze. Die höchste Punktzahl gewinnt. |
| **Teamsingen** | Gib das Mikrofon an den Nächsten im Team weiter, wenn das Spiel es sagt: nach 2 bis 7 Zeilen, je nach Länge des Songs und Größe deines Teams. Sein Name erscheint zwei Zeilen vorher. Die höchste Punktzahl gewinnt. |
| **Musik aus** | Ab und zu ist der Song für eine Zeile stumm, und ihr singt weiter. Die höchste Punktzahl gewinnt. |

Bei **Musik aus** sind auch der Originalgesang und die [Klicks](settings.md#klicks) stumm; Noten, Songtext und
Video laufen weiter. Die erste Zeile ist immer zu hören, ebenso die nach einer stummen. Wie wahrscheinlich eine
stumme Zeile ist, steht in den [Einstellungen](settings.md#musik-aus-chance-pro-zeile).

## Medley

Ihr zieht nacheinander fünf Songs und singt aus jedem einen Ausschnitt. In den beiden Überraschungsmodi
zieht ihr nur den ersten. Das kostet nichts; danach ersetzt ein Joker den letzten Song. Genre, Jahr
und so weiter wählt ihr in diesen Runden einer Challenge nicht. Der höchste Durchschnitt gewinnt.

| Modus | Regel |
|---|---|
| **Medley** | Du siehst alles. |
| **Blindes Medley** | Du siehst keine Noten. |
| **Medley: Blind in Führung** | Tinte verdeckt die Noten von dem, der im ganzen Medley bisher führt. |
| **Medley ohne Punktestand** | Du siehst keine Punkte. |
| **Medley: Musik aus** | Ab und zu ist der Song für eine Zeile stumm. |
| **Überraschungsmedley** | Du kennst nur den ersten Song. |
| **Blindes Überraschungsmedley** | Du kennst nur den ersten Song und siehst keine Noten. |

---

*Diese Seite wurde mit KI geschrieben. Siehe [Mit KI erstellt](about.md#mit-ki-erstellt).*
