# Mikrofone

Du kannst Mikrofone vor oder nach dem Start des Spiels anschließen. Dracanto sucht sie in der
Spielerauswahl und auf der Mikrofonseite und teilt sie selbst zu: Jedes Gerät bekommt zuerst
einen Spieler. Ein zweiter Kanal wird nur benutzt, wenn es mehr Spieler als Geräte gibt.
Reichen die Kanäle nicht, können sich Spieler den ersten automatisch zugewiesenen Kanal teilen.
Drei Funksets mit je zwei Mikrofonen reichen für sechs Sänger.

## Zuordnen und testen

Öffne **Einstellungen → Mikrofone → Mikrofone zuordnen und testen**.

![Die Seite, die Pegel und Tonhöhe jedes Mikrofons zeigt](pictures/microphones.jpg)

1. Wähle den Spieler mit `1`–`6`.
2. Wähle das Gerät mit `↑` und `↓`.
3. Wähle den Kanal mit `←` und `→`. Ein Funkset mit zwei Mikrofonen sendet oft beide über
   dasselbe Gerät, jedes auf einem Kanal.
4. Singe einen Ton. Die Seite zeigt Pegel und Tonhöhe. Grün heißt, dass du höchstens 10 Cent
   neben einem sauberen Ton liegst, Gold höchstens 25. Ein Cent ist ein Hundertstel eines
   Halbtons.

Ist ein Kanal belegt, fragt Dracanto vor dem Wechsel nach. **Abbrechen** lässt alles
wie bisher. Mit **Übernehmen** bekommt der gewählte Spieler den Kanal. Beim bisherigen
Spieler steht dann **Kein Mikrofon**, bis du ihm wieder einen Kanal zuweist.
Das gilt auch nach einem Neustart.

Mit **Esc**, Rechtsklick oder der Zurück-Taste am Gamepad brichst du die Übernahme ab.
Mit den Pfeiltasten oder dem Steuerkreuz kannst du danach zum nächsten Kanal weitergehen.
Das Spiel merkt sich deine Wahl, auch wenn ein Gerät gerade nicht angeschlossen ist.

Mikrofone am Rechner bleiben auf **P1** bis **P6**, auch wenn die Sänger wechseln.
Nur Handymikrofone folgen der Person. Bei Open Mic können Gäste auch ein Mikrofon
am Rechner wählen. Ist in älteren Einstellungen ein Kanal doppelt belegt, bekommt
nur der erste Platz Ton. Wähle den Platz aus, den du ändern möchtest, und stelle
einen anderen Kanal ein.

Auch in der Spielerauswahl kannst du die Mikrofone prüfen: Das Zeichen jedes Spielers füllt
sich mit seiner Stimme.

### Geräte ausblenden

Viele Programme legen Mikrofone an, in die niemand singt, etwa für Fernsteuerung oder
Videokonferenzen. Klicke auf das Auge neben so einem Gerät, oder wähle es mit `↑` und `↓` und
drücke `Entf`. Es bekommt dann nie mehr einen Spieler und steht auch bei
[Open Mic](open-mic.md) und auf den Handys nicht zur Wahl.

Ausgeblendete Geräte stehen auf dieser Seite grau am Ende der Liste. Dort holst du sie auf
demselben Weg zurück. Hatte ein Spieler das Gerät, bekommt er es dann wieder.

## Drei Werte unter dem Kanal

`Tab` geht vom Kanal zu drei Werten darunter. Die **Mikrofonverzögerung** gehört zum Mikrofon des
gewählten Spielers: Jedes Mikrofon hat seine eigene. Die anderen beiden gelten für alle und stehen
auch in den [Einstellungen](settings.md#mikrofone).

| Wert | Bereich | Ändere ihn, wenn |
|---|---|---|
| **Rauschschwelle** | −60 bis −20 dB, normal −40 | Die Lautsprecher machen Punkte: erhöhen. Eine leise Stimme wird nicht gehört: verringern. |
| **Mikrofonverzögerung** | 0 bis 500 ms je Mikrofon, anfangs 200 | Deine Stimme erscheint zu spät auf den Noten, zum Beispiel mit einem Funkmikrofon: erhöhen. |
| **Bildversatz** | −300 bis +300 ms, normal 0 | Das Bild passt nicht zum Ton, zum Beispiel am Fernseher. |

**So stellst du den Bildversatz ein:** Drücke `Tab`, bis **Bildversatz** gewählt ist. Sieh
dann auf die blinkende Scheibe und höre auf den Klick.
Erhöhe den Wert, wenn die Scheibe zu spät aufblitzt, verringere ihn, wenn sie zu früh
aufblitzt. Der Versatz bewegt Noten, Text und Video. Die Wertung ändert er nie.

Sind alle Mikrofone zu leise für das Spiel, erhöhe die
[Verstärkung](settings.md#verstärkung). Nach einem Song schlägt das Spiel manchmal eine bessere
[Mikrofonverzögerung](scoring.md#mikrofonverzögerung) vor.

### Automatische Anpassung beim Singen

Dracanto sucht in jedem Mikrofon nach dem laufenden Song. Bei einer eindeutigen Übereinstimmung
dämpft es den Lautsprecherton vor der Tonhöhenerkennung. Stimmen mehrere Messungen überein,
passt das Spiel die Zeit für die Wertung schrittweise an. Deine gespeicherte Verzögerung bleibt
erhalten. Sie gilt zu Beginn, nach einer Pause und wenn der Song im Mikrofon nicht erkennbar ist,
etwa bei Kopfhörern.

Jedes als Mikrofon eingesetzte Handy bekommt kurze Stereo-Ausschnitte des Songs über WLAN und
filtert den Ton selbst. Die Mikrofonaufnahme bleibt auf dem Handy. Andere Sänger im Raum können
weiterhin zu hören sein. Halte das Mikrofon deshalb nah an den Mund.

### Die Verzögerung messen

1. Wähle mit `1`–`6` den Spieler, dessen Mikrofon du messen willst.
2. Halte das Mikrofon wie beim Singen und sei leise. Benutze keine Kopfhörer.
3. Drücke `Enter`. Die Lautsprecher spielen etwa zehn Sekunden lang zwölf Töne.

Danach stellt das Spiel die Verzögerung dieses Mikrofons ein, die der anderen bleibt. `Enter` bricht
eine laufende Messung ab. Miss so jedes eurer Mikrofone. Das Spiel merkt sich die Verzögerung zu
Gerät und Kanal. Sie stimmt also auch, wenn ein anderer Spieler das Mikrofon nimmt.

Hört es zu wenige Töne, mache die [Klangeffekte](settings.md#klangeffekte) oder die Lautsprecher
lauter oder geh näher heran.

<!-- id: Phones -->
## Handys

Mit `F10` öffnest du den QR-Code. Auf der Mikrofonseite und in der Vorbereitung geht das
auch mit **Y** oder **Dreieck**. Verbinde dein Handy mit demselben WLAN, scanne den Code,
gib deinen Namen ein und melde dich an. Zum Singen schaltest du auf dem Handy das Mikrofon ein.
In der [Vorbereitung](party.md#spieler) siehst du die angemeldeten Spieler und kannst freie
Plätze füllen. Für einen Abend mit Songwünschen gibt es [Open Mic](open-mic.md).

Handys desselben Modells teilen sich den gespeicherten Wert. Er beträgt anfangs 120 ms.
Du kannst ihn mit den Testtönen oben ändern. Während des Songs misst jedes Handy seine
Verzögerung selbst.

Du kannst hier jemandem ein anderes Mikrofon geben, auch das Handy von jemand anderem. Das gilt, bis
es jemand ändert. Alle Handys bleiben in der Liste, und auf jedem steht, wer hineinsingt. Wer das
eigene Handy zurückwill, tippt dort auf **Mit diesem Handy singen**.

Ein Handy, das einmal Mikrofon war, bleibt in der Liste und behält seine Person, auch wenn es
ausgeschaltet ist und nach dem nächsten Start des Spiels. Bis es zurück ist, steht dort, was fehlt.
Du brauchst es nicht mehr? Klicke auf das Kreuz daneben oder drücke `Entf` für das Handy des
gewählten Spielers.

Bei [Open Mic](open-mic.md#automatisch-starten) können Songs automatisch starten, sobald alle bereit sind. Ein
Handy ist bereit, wenn sein Mikrofon an ist, ein Mikrofon am Computer erst, wenn eine Stimme darin zu hören
war.

### Wenn ein Handy im Song ausfällt

Kommt von einem Handy zwei Sekunden lang nichts, etwa weil es jemand gesperrt hat, macht der Song Pause
und sagt, wessen Handy es ist. Entsperre das Handy, öffne die Seite, falls sie nicht da ist, und mach
mit **Fortsetzen** weiter. Das Spiel gibt niemandem von selbst ein anderes Mikrofon: Eines wählen
kannst du in den **Einstellungen** der Pause. Macht ihr ohne das Handy weiter, zählt dieses Ergebnis
nicht für Rekorde und Statistiken, und der Song macht für dieses Handy erst wieder Pause, wenn es
zwischendurch zurück war.

## Meldungen zu Mikrofonen

| Meldung | Bedeutung | Was du tun kannst |
|---|---|---|
| **Mikrofon ist stumm** | Das Gerät sendet völlige Stille. | Prüfe den Schalter am Mikrofon, die Eingangslautstärke und die Erlaubnis in den Einstellungen deines Systems. |
| **Mikrofon funktioniert nicht** | Das Gerät ließ sich nicht öffnen oder sendet nicht mehr. | Stecke es neu ein oder wähle ein anderes. Das Spiel versucht es von selbst wieder. |
| **Handy-Mikrofon ist aus** | Die Seite ist am Handy offen, aber sein Mikrofon ist aus. | Tippe am Handy auf **Mikrofon einschalten**. |
| **Handy nicht verbunden** | Das Handy ist gesperrt, die Seite ist zu oder das WLAN ist weg. | Entsperre das Handy und öffne die Seite wieder. |

Diese Meldungen verschwinden, sobald das Mikrofon geht. Hat ein Mikrofon während eines Songs
**nicht funktioniert**, zählt das Ergebnis dieses Spielers nicht für Rekorde und Statistiken.

---

*Diese Seite wurde mit KI geschrieben. Siehe [Mit KI erstellt](about.md#mit-ki-erstellt).*
