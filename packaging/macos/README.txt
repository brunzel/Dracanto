Dracanto @VERSION@ for macOS (@PROCESSOR@, macOS 11 or later)

START
  Move Dracanto.app to your Applications folder and double-click it.
  The app is not notarized by Apple, so macOS stops it the first time. Open
  System Settings > Privacy & Security, scroll down, choose "Open Anyway".
  On macOS 14 and earlier you can also right-click the app and choose Open.
  Allow microphone access when macOS asks: singing needs it.

SONGS
  Dracanto comes without music. Put your UltraStar song folders into
  Music/Dracanto in your home folder (created at the first start). Press
  Command-R in song selection after adding songs. Add other folders in
  Settings > Song selection > Song folders or start the game in Terminal:

    /Applications/Dracanto.app/Contents/MacOS/Dracanto /path/to/songs

KEYS
  Arrows choose, Enter selects, Esc goes back, P pauses a song, Command-F
  switches full screen. The mouse works everywhere.
  F1 shows the keys and gamepad buttons for the current screen.
  With a gamepad, the lower button selects and the right one goes back.
  View or Share/Create opens the actions and help.

UPDATING
  Close Dracanto before replacing the app. Your settings, profiles, scores
  and saved games normally stay in ~/Library/Application Support/rsing/.
  If you use portable.txt, keep it, Data and Songs beside Dracanto.app.

MORE
  Guide and source code: https://github.com/brunzel/Dracanto
  Licenses: Dracanto.app/Contents/Resources/licenses
  Dracanto uses FFmpeg under the LGPL 2.1. Its unchanged source code and the
  build configuration are in Dracanto.app/Contents/Resources/source. You may
  replace the libraries in Dracanto.app/Contents/Frameworks. Sign the app again
  afterwards:

    codesign --force --deep --sign - Dracanto.app

MADE WITH AI
  The program, its texts and translations, its pictures and Canti were made
  with artificial intelligence, as directed by the author. AI in the
  game itself has one purpose: it separates the singing from the music, so
  that you can turn the original vocals down. It is optional and runs only on
  your computer, never in a cloud. It is off until you switch on vocal
  separation; then the game downloads its model. Your songs and voices are
  not sent to the internet.

MIT KI ERSTELLT
  Das Programm, seine Texte und Übersetzungen, seine Bilder und Canti wurden
  mit künstlicher Intelligenz nach Vorgaben des Autors erstellt. KI im
  Spiel selbst dient nur einem Zweck: Sie trennt den Gesang von der Musik,
  damit du den Originalgesang leiser stellen kannst. Sie ist optional und
  läuft nur lokal auf deinem Computer, nicht in einer Cloud. Sie ist aus, bis
  du die Gesangstrennung einschaltest; dann lädt das Spiel ihr Modell
  herunter. Songs und Stimmen werden nicht ins Internet geschickt.
