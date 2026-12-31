# Singen

Nach einem Countdown von drei Sekunden beginnt der Song. Singe die Noten, wenn sie die Linie
erreichen.

![Zwei Spieler während eines Songs: oben die Punkte, in der Mitte die Noten, darunter der Text](pictures/singing.jpg)

1. **Die Linie.** Was auf ihr liegt, wird jetzt gesungen. Die farbige Scheibe jedes Spielers zeigt
   die Tonhöhe seiner Stimme; die Farbe in einer Note zeigt, was er getroffen hat.
2. **Eine goldene Note.** Sie zählt doppelt. Ihre Wörter sind unterstrichen.
3. **Die Punkte** eines Spielers, mit Sternen, die nach und nach leuchten. Eine Krone hat, wer führt. Am Anfang
   zeigt ein Pokal mit einem Namen, wer den Rekord hält; **Neuer Rekord!** erscheint, wenn du ihn schlägst.
4. **Die Anzeige der Zeile.** Sie füllt sich, während du singst. An der zweiten Marke ist der volle
   [Zeilenbonus](scoring.md#punkte) sicher.
5. **Der Text** dieser und der nächsten Zeile.
6. **Der Song** mit den gesungenen Teilen und wie gut sie waren.

## Was du sonst noch siehst

- **Ein weißer Stern** oben rechts an einer Note heißt: ganz getroffen.
- **Eine Sternenexplosion** folgt, wenn du jede Note der Zeile ganz getroffen hast.
- **Goldene Noten** tragen Sterne, die sich drehen. Triffst du eine, sprühen Funken und nehmen
  die Sterne mit. Triffst du sie ganz, folgt eine kleine Explosion.
- **Pfeile** zeigen, ob du höher oder tiefer singen musst.
- **Lob** kommt nach einer Zeile, von *Fast* bis *Makellos*. Du bestimmst,
  [welche Zeilen](settings.md#zeilenlob) es bekommen.
- **Serien** zählen die Noten, die du nacheinander triffst, ab fünf Noten. Du kannst sie
  [ausschalten](settings.md#trefferserie).
- **Deine Stimme** erscheint ein kleines Stück hinter der aktuellen Stelle, weil ein Mikrofon etwas
  Zeit braucht. Was gezeichnet ist, steht fest.
- **Rap-Teile** brauchen deine Stimme, aber keine Tonhöhe.
- **Nach einer längeren Pause** läuft ein Licht auf das erste Wort zu, und Punkte zählen bis zu
  deinem Einsatz.
- **In einer langen Gesangspause** und vor einem langen Intro machen die Noten Platz für das Video. Vier
  Sekunden vor deinem Einsatz sind sie wieder da.
- **Lange Intros, Gesangspausen und Outros** kann das Spiel [von selbst
  überspringen](settings.md#intro-überspringen).

![Sechs Spieler singen denselben Song auf einem Notenblatt](pictures/six-singers.jpg)

In den [Einstellungen](settings.md#singen) gibt es außerdem einen Balken für deine letzten Zeilen,
Notennamen statt Silben, andere Effekte für den Text und eigene Noten für jeden Sänger.

## Retro

Auf dem [Singbildschirm](settings.md#singbildschirm) **Retro** steht jede Zeile still, wie in der CMD-Version von
UltraStar Deluxe. Der Text hat einen festen Balken, und bei einem Duett hat jede Stimme ihren eigenen.
Die Leiste ganz unten zeigt wie auf dem normalen Bildschirm die Gesangsstellen und wie gut sie gelungen sind.

![Zwei Spieler auf dem Singbildschirm Retro: jeder hat eigene Notenlinien, unten steht der Text](pictures/retro.jpg)

## Tasten

| Taste | Wirkung |
|---|---|
| `P` oder `Leertaste` | Pause |
| `S` | eine lange Gesangspause überspringen, nach der letzten Note zu den Ergebnissen |
| `V` | [Ansicht](settings.md#ansicht): alles, Noten und Text oder nur Text |
| `N` | die Noten ausblenden; noch einmal: auch die Punkte, dann den Text, dann die Zeit, dann alles wieder zeigen |
| `L` | nur den Text ausblenden oder zeigen |
| `K` | den Gesang aus dem Song nehmen oder zurückholen |
| `U` `I` | den Originalgesang leiser oder lauter stellen |
| `Bild ↑` `Bild ↓` | Lautstärke des Songs |
| `W` | die [Kamera](camera-and-recording.md) ein- oder ausschalten |
| `A` | das Video anders einpassen; das Spiel merkt es sich für diesen Song |
| `E` | die [Einstellungen](settings.md#mitten-in-einem-song) öffnen; der Song wartet |
| `D` | die Schwierigkeit für alle ändern; das Ergebnis ist dann kein Rekord |
| `Esc` | den Song verlassen |

Auf dem [Gamepad](gamepad.md#beim-singen) pausierst du mit **Menü/Options** und
setzt den Song damit auch fort. **LB/L1** wechselt die Ansicht. **RB/R1** schaltet
den Originalgesang aus und wieder ein. **LT/L2** macht ihn leiser, **RT/R2** lauter.
Den Gesang kannst du auch in der Pause anpassen.

Oben siehst du die aktuelle Ansicht und den Anteil des Originalgesangs in Prozent.
Die Ansichten wechseln in **Normal** und **Retro** in derselben Reihenfolge.
**Alles** zeigt die großen Punktefelder und Effekte. Bei **Noten und Text** stehen
Name und Punkte in einer schmalen Zeile. **Nur Text** blendet Noten und Punkte aus.
Die Wertung läuft in jeder Ansicht weiter.

`N` und `L` gelten bis zum Ende des Songs. Im Wettkampf sind beide Tasten gesperrt.
Mit `V` wechselst du dort zwischen **Alles** und **Noten und Text**.

Sobald die Gesangsreduktion beim Songstart greift, erscheinen unten links für fünf
Sekunden die Quelle und der Anteil **Originalgesang**. Jede Änderung startet die fünf
Sekunden neu. Beim Originalmix (100 %) und während des Ladens entfällt dieser Hinweis.

Mit `U` und `I` stellst du den Gesang in Schritten von fünf Prozentpunkten leiser oder
lauter. Die Songlautstärke bleibt gleich. Auch `Umschalt+Bild ↓` und `Umschalt+Bild ↑`
funktionieren. `K` wechselt vorübergehend zwischen 0 % und deinem Wert. Steht der Regler
auf 0 %, holt `K` den Originalmix zurück.

Bei **HTDemucs** oder einer mitgelieferten **Instrumentalspur** hörst du bei 0 % die
Begleitung. Fehlen separate Spuren und ist [Instrumental per KI](settings.md#instrumental-per-ki)
aus, regelt derselbe Schieber bei **Stereo** die Absenkung der Mitte. Bei 0 % ist der
Filter am stärksten. Manche Instrumente werden dabei ebenfalls leiser.

## Pause

Unter **Originalgesang** bleiben Status, Regler und Prozentwert sichtbar. Klicke auf die
Pfeile oder wähle die Zeile mit `↑` und `↓` und ändere den Wert mit `←` und `→`. Die Kürzel
funktionieren auch hier. Der Song bleibt pausiert. Dracanto merkt sich den Reglerwert.
Bei Mono ohne getrennte Spuren hat der Stereofilter keine Wirkung.

Beim Pausieren stoppt die Wertung sofort. Der Ton klingt kurz aus. In der Pause kannst du die
Mikrofonverzögerung für jeden Sänger und die Textgröße ändern, die
[Einstellungen](settings.md#mitten-in-einem-song) öffnen oder den Song verlassen. Außer in
Challenge, Teams und Medley kannst du auch neu anfangen. Ausgeblendete Punkte bleiben verborgen.

Beim Fortsetzen spielen Ton und Video die letzten drei Sekunden noch einmal ab. Der Ton blendet
sanft ein. Text, Silbenmarkierung und Noten bleiben an der Pausenstelle stehen. Sing dort weiter,
sobald der Countdown endet. Das Mikrofon hört schon beim Einzählen mit. Die Wertung setzt genau
an der Pausenstelle wieder ein. Alle bisherigen Treffer und Fehler bleiben erhalten.

Werden Kopfhörer oder Lautsprecher abgezogen, läuft der Song über den aktuellen Ausgang deines
Systems weiter.

---

*Diese Seite wurde mit KI geschrieben. Siehe [Mit KI erstellt](about.md#mit-ki-erstellt).*
