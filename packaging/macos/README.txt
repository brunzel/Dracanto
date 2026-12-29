Dracanto @VERSION@ for macOS (@PROCESSOR@, macOS 11 or later)

START
  Move Dracanto.app to your Applications folder and double-click it.
  The app is not notarized by Apple, so macOS stops it the first time. Open
  System Settings > Privacy & Security, scroll down, choose "Open Anyway".
  On macOS 14 and earlier you can also right-click the app and choose Open.
  Allow microphone access when macOS asks: singing needs it.

SONGS
  Dracanto comes without music. Put your UltraStar song folders into
  Music/Dracanto in your home folder (created at the first start). For another
  folder, start the game in the Terminal:

    /Applications/Dracanto.app/Contents/MacOS/Dracanto /path/to/songs

KEYS
  Arrows choose, Enter selects, Esc goes back, P pauses a song, Command-F
  switches full screen. The mouse works everywhere.
  With a gamepad, the lower button selects and the right one goes back.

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
  with artificial intelligence, as directed by the author. The game comes
  without AI and sends nothing to the internet. Only if you want vocal
  separation, it downloads an AI model that then works on your computer.

MIT KI ERSTELLT
  Das Programm, seine Texte und Übersetzungen, seine Bilder und Canti wurden
  mit künstlicher Intelligenz nach Vorgaben des Autors erstellt. Das Spiel
  kommt ohne KI und schickt nichts ins Internet. Nur wenn du die
  Gesangstrennung willst, lädt es ein KI-Modell herunter, das dann auf deinem
  Computer arbeitet.
