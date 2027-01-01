# Hilfe bei Problemen

## Das Spiel zeigt keine Songs

Die Songauswahl nennt den Ordner, in dem sie gesucht hat. Prüfe, ob deine Songs dort liegen, und drücke
`Strg+R` (am Mac `Cmd+R`), oder füge unter **Einstellungen → Songauswahl → Songordner** den richtigen Ordner hinzu. Die üblichen
Ordner stehen unter [Songs](songs.md#die-songsammlung).

## Ein Song fehlt

Seine Textdatei oder seine Musik hat einen Fehler, oder er hat mehr als zwei Stimmen. **Einstellungen →
Songauswahl → Übersprungene Songs** nennt die Datei und den Grund. Du siehst ihn auch, wenn du das Spiel aus einem
Terminal startest.

Am Mac:

```sh
/Applications/Dracanto.app/Contents/MacOS/Dracanto
```

Unter Windows, im Ordner des Spiels. Die Meldungen stehen dann in `log.txt`:

```bat
Dracanto.exe 2> log.txt
```

## Das Spiel hört mich nicht

Achte auf die [Meldung zum Mikrofon](microphones.md#meldungen-zu-mikrofonen). Prüfe dann:

- **macOS:** **Systemeinstellungen → Datenschutz & Sicherheit → Mikrofon** muss Dracanto erlauben, und **Ton →
  Eingabe** muss einen Pegel zeigen. Hast du das Spiel aus einem Terminal gestartet, braucht das Terminal die
  Erlaubnis.
- **Windows:** **Einstellungen → Datenschutz und Sicherheit → Mikrofon** muss Desktop-Apps erlauben.
- **Linux:** Der Eingang darf in den Klangeinstellungen nicht stumm sein.

## Meine Stimme landet beim falschen Spieler

Zwei Mikrofone an einem Gerät benutzen seine zwei Kanäle. Tausche sie unter **Einstellungen → Mikrofone →
Mikrofone zuordnen und testen**.

## Die Lautsprecher machen Punkte

Das Mikrofon hört den Song. Drehe die Lautsprecher weg oder erhöhe die [Rauschschwelle](settings.md#rauschschwelle).
Hast du die [Verstärkung](settings.md#verstärkung) erhöht, verringere sie.

## Meine Stimme erscheint zu spät

[Miss die Mikrofonverzögerung](microphones.md#die-verzögerung-messen) oder erhöhe sie. Kommt das Bild selbst zu spät, wie bei manchen
Fernsehern, stelle den [Bildversatz](settings.md#bildversatz) ein.

## Ein Handy findet das Spiel nicht

- Computer und Handy müssen im selben WLAN sein. Gastnetze trennen Geräte oft voneinander.
- Die Firewall des Computers muss Dracanto erlauben.
- Bei einer Zertifikatswarnung prüfe, ob die Adresse dem QR-Code im Spiel entspricht.
- Kommt vom Handy kein Ton, muss sein Browser das Mikrofon benutzen dürfen. Lade die Seite neu und erlaube es.
- Ist der Computer jetzt in einem anderen Netz, scanne das neue Bild. Namen und Wünsche bleiben.

Fällt das Handy im Song aus, hilft [Wenn ein Handy im Song ausfällt](microphones.md#wenn-ein-handy-im-song-ausfällt).

## Die Kamera zeigt kein Bild

Was dein System erlauben muss, steht auf der Seite
[Kamera und Aufnahmen](camera-and-recording.md#wenn-kein-bild-kommt).

## Der Controller tut nichts

- **Einstellungen → Gamepad → Gamepads verwenden** muss an sein.
- Hol das Spielfenster nach vorn. Im [Song-Editor](editor.md) öffnest du mit **View** oder **Share/Create** die Aktionen.
- Unter Linux braucht der Benutzer Zugriff auf die Eingabegeräte. Startest du das Spiel aus einem Terminal, nennt es
  die Controller, die es findet.

Bestätigt die falsche Taste, schalte
[Bestätigen und Zurück tauschen](settings.md#bestätigen-und-zurück-tauschen) ein.

## Videos ruckeln

- Verringere die [Collage-Anzahl](settings.md#collage-anzahl) oder wähle die Animation als
  [Hintergrund](settings.md#hintergrund).
- Flackern Videos oder bleiben sie schwarz, schalte
  [Videos per Hardware dekodieren](settings.md#videos-per-hardware-dekodieren) aus.
- Starte das Spiel mit `RSING_VIDEO_HWACCEL=none`, um zu sehen, ob es am Grafiktreiber liegt. Siehe
  [Umgebungsvariablen](data.md#umgebungsvariablen).

## Ein Ergebnis lässt sich nicht speichern

Prüfe, ob auf der Festplatte Platz ist, und drücke `F5`.

## Einstellungen oder Playlists lassen sich nicht speichern

Prüfe, ob auf der Festplatte Platz ist und ob du in den [Datenordner](data.md#wo-sie-liegen) schreiben darfst.
Bis dahin gelten deine Änderungen nur, bis du das Spiel beendest.

## Das Spiel sagt, dass beschädigte Einstellungen zurückgesetzt wurden

Die alte Datei bleibt als `settings.json.bak` im [Datenordner](data.md#wo-sie-liegen). Beschädigte Tasten des
Song-Editors bleiben dort als `editor-shortcuts.json.bak`, beschädigte Playlists als `playlists.json.bak`.

## Ich will ganz neu anfangen

Schließe das Spiel und benenne den Datenordner um. Das Spiel legt einen neuen an.

---

*Diese Seite wurde mit KI geschrieben. Siehe [Mit KI erstellt](about.md#mit-ki-erstellt).*
