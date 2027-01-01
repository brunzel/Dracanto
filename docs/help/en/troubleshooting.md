# Troubleshooting

## The game shows no songs

The song selection names the folder in which it looked. Check that your songs are there
and press `Ctrl+R` (`Cmd+R` on a Mac), or add the right folder under **Settings → Song selection → Song folders**.
[Songs](songs.md#the-song-library) names the usual folders.

## One song is missing

Its text file or its music has a mistake, or it has more than two voices. **Settings → Song selection →
Skipped songs** names the file and the reason. You also see it when you start the game from a terminal.

On a Mac:

```sh
/Applications/Dracanto.app/Contents/MacOS/Dracanto
```

On Windows, in the folder of the game. The messages are in `log.txt` then:

```bat
Dracanto.exe 2> log.txt
```

## The game does not hear me

Look for the [message about the microphone](microphones.md#messages-about-microphones).
Then check:

- **macOS:** **System Settings → Privacy & Security → Microphone** must allow Dracanto,
  and **Sound → Input** must show a level. If you started the game from a terminal, the
  terminal needs the permission.
- **Windows:** **Settings → Privacy & security → Microphone** must allow desktop apps.
- **Linux:** the input must not be muted in the sound settings.

## My voice reaches the wrong player

Two microphones on one device use its two channels. Swap them under **Settings →
Microphones → Assign and test microphones**.

## The loudspeakers score points

The microphone hears the song. Turn the loudspeakers away from it or raise the
[noise gate](settings.md#noise-gate). If you have raised the [microphone gain](settings.md#microphone-gain),
lower it.

## My voice appears too late

[Measure the mic delay](microphones.md#measure-the-delay) or raise it. If the picture itself comes late, as on some
televisions, set the [picture offset](settings.md#picture-offset).

## A phone does not find the game

- The computer and the phone must be in the same Wi-Fi. Guest networks often keep devices apart from each other.
- The firewall of the computer must let Dracanto in.
- The game signs its own local certificate. If you see a warning, check that the address matches the QR code you just scanned.
- Without sound from the phone, its browser must be allowed to use the microphone. Reload the page and allow it.
- If the computer is in another network now, scan the new picture. Names and wishes stay.

If the phone is lost during a song, see [When a phone is gone during a song](microphones.md#when-a-phone-is-gone-during-a-song).

## The camera shows no picture

The page [Camera and recordings](camera-and-recording.md#if-no-picture-comes) says what your system has to
allow.

## The controller does nothing

- **Settings → Gamepad → Use gamepads** must be on.
- Bring the game window to the front. In the [song editor](editor.md), press **View** or **Share/Create** to open the actions.
- On Linux the user needs access to the input devices. When you start the game from a terminal, it names the
  controllers that it finds.

If the wrong button confirms, switch on
[Swap confirm and back](settings.md#swap-confirm-and-back).

## Videos stutter

- Lower the [collage count](settings.md#collage-count), or choose the animation as
  [background](settings.md#background).
- If videos flicker or stay black, switch off
  [Hardware video decoding](settings.md#hardware-video-decoding).
- Start the game with `RSING_VIDEO_HWACCEL=none` to see whether the graphics driver is the
  reason. See [Environment variables](data.md#environment-variables).

## A result cannot be saved

Check that the disk has free space and press `F5`.

## Settings or playlists cannot be saved

Check that the disk has free space and that you may write to the [data folder](data.md#where-it-is). Until
then, your changes last only until you quit.

## The game says that damaged settings were reset

It keeps the old file as `settings.json.bak` in the [data folder](data.md#where-it-is).
Damaged keys of the song editor are kept there as `editor-shortcuts.json.bak`, damaged playlists as
`playlists.json.bak`.

## I want to start fresh

Close the game and rename the data folder. The game creates another one.

---

*This page was written with AI. See [Made with AI](about.md#made-with-ai).*
