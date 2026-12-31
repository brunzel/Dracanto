Dracanto @VERSION@ for Linux (@VARIANT@)

START
  You need a desktop session (X11 or Wayland), a graphics driver with Vulkan or
  OpenGL, ALSA, libudev, and a distribution with glibc 2.31 or later, for
  example Ubuntu 20.04 or Debian 11.

    ./dracanto                     songs from the folder Songs
    ./dracanto /path/to/songs      songs from another folder

SONGS
  Dracanto comes without music. Put your UltraStar song folders into the
  folder Songs beside the program, or name another folder as shown above.
  Press Ctrl-R in song selection after adding songs.

UPDATING
  Close the game and unpack the new version into a separate folder. Keep
  your Songs folder. For a portable copy, also keep portable.txt and Data
  beside the new program.

KEYS
  Arrows choose, Enter selects, Esc goes back, P pauses a song, F11 switches
  full screen. The mouse works everywhere.
  F1 shows the keys and gamepad buttons for the current screen.
  With a gamepad, the lower button selects and the right one goes back.
  View or Share/Create opens the actions and help.

VIDEO
  Videos are decoded by the graphics card if its driver offers this: NVIDIA
  through its own driver, other cards through Vulkan. Otherwise the processor
  does it. If videos flicker or stay black, switch off "Hardware video
  decoding" in the settings.

MORE
  Guide and source code: https://github.com/brunzel/Dracanto
  Licenses: folder licenses
  Dracanto uses FFmpeg under the LGPL 2.1. Its unchanged source code and the
  build configuration are in the folder source. You may replace the libraries
  in lib/. That folder also holds libxkbcommon, libxkbcommon-x11 and libxcb-xkb
  from Ubuntu for the keyboard.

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
