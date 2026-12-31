Dracanto @VERSION@ for NVIDIA Jetson (@VARIANT@)

  jetson-r35  Xavier NX, L4T R35 (JetPack 5, Ubuntu 20.04)
  jetson-r39  Orin NX, L4T R39 (JetPack 7, Ubuntu 24.04)
  The two packages are not interchangeable.

START
  In the desktop session (X11):

    ./dracanto                     songs from the folder Songs
    ./dracanto /path/to/songs      songs from another folder

  Over SSH, name the display of the session: DISPLAY=:0 ./dracanto
  Your user needs the groups audio, video and render. The game starts in full
  screen; F11 switches it, RSING_FULLSCREEN=0 starts in a window.

SOUND
  When a display is connected over HDMI, the game plays there and leaves the
  rest of the system alone. This needs pactl; on JetPack 7 install it with

    sudo apt install pulseaudio-utils

  RSING_AUDIO_OUTPUT=<sink> chooses another output and
  RSING_AUDIO_OUTPUT=default the output of the system.

MICROPHONES
  Use a USB microphone or audio interface. The game leaves out the capture
  devices of the Tegra APE, which are no microphones. If your board has an
  audio codec behind it, RSING_MIC_FILTER=0 lists everything.

VIDEO
  The video chip decodes videos. The game reaches it through GStreamer, which
  JetPack normally brings along. If it is missing:

    sudo apt install nvidia-l4t-gstreamer gstreamer1.0-plugins-base

  Without it, and for videos that the chip cannot decode, the processor does
  it. RSING_VIDEO_HWACCEL=none always uses the processor.

SONGS, KEYS
  Dracanto comes without music. Put your UltraStar song folders into the
  folder Songs. Press Ctrl-R in song selection after adding songs.
  Arrows choose, Enter selects, Esc goes back, P pauses a song.
  F1 shows the keys and gamepad buttons for the current screen.
  With a gamepad, the lower button selects and the right one goes back.
  View or Share/Create opens the actions and help. Your user may need
  the group input to use a gamepad.

UPDATING
  Close the game and unpack the new version into a separate folder. Keep
  your Songs folder. For a portable copy, also keep portable.txt and Data
  beside the new program.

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
