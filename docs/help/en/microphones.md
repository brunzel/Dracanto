# Microphones

You can connect microphones before or after the start of the game. Dracanto looks for
them in the player selection and on the microphone page, and assigns them on its own:
every device gets one player first. A second channel is used only if there are more
players than devices. When channels run out, players can share the first automatic input.
Three wireless sets with two microphones each are enough for six singers.

## Assign and test

Open **Settings → Microphones → Assign and test microphones**.

![The page that shows the level and pitch of every microphone](pictures/microphones.jpg)

1. Choose the player with `1`–`6`.
2. Choose the device with `↑` and `↓`.
3. Choose the channel with `←` and `→`. A wireless set with two microphones often
   sends one on each channel of a single device.
4. Sing a note. The page shows the level and the pitch. Green means that you are
   within 10 cents of a clean note, gold within 25. A cent is a hundredth of a
   semitone.

If a channel is already in use, Dracanto asks before switching. **Cancel** keeps all
assignments. **Take over** gives the channel to the selected player. The previous
player has **No microphone** until you assign one, even after restarting the game.

Press **Esc**, right-click or press Back on the gamepad to cancel. You can then use
the arrow keys or D-pad to move past that channel. The game remembers your choice,
even while a device is unplugged.

Computer microphones stay on **P1** to **P6** when singers change places. Only phone
microphones follow their singers. In Open Mic, guests can also choose a local input.
If older settings give two places the same channel, only the first receives sound.
Select the place you want to change and choose a different channel.

In the player selection you can check the microphones as well: the symbol of each
singer fills with their voice.

### Hide devices

Many programs add microphones that nobody sings into, for example for remote control or video
calls. Click the eye beside such a device, or choose it with `↑` and `↓` and press `Delete`. It is
never given to a player again, and it is no choice in [Open Mic](open-mic.md) or on the phones
either.

Hidden devices stand in gray at the end of the list on this page. Bring them back there in the same
way. A player who had the device gets it again.

## Three values below the channel

`Tab` moves from the channel to three values below it. The **mic delay** belongs to the microphone
of the selected player: every microphone has its own. The other two hold for everybody and are also
in the [settings](settings.md#microphones).

| Value | Range | Change it when |
|---|---|---|
| **Noise gate** | −60 to −20 dB, normally −40 | The loudspeakers score points: raise it. A quiet voice is not heard: lower it. |
| **Mic delay** | 0 to 500 ms for each microphone, at first 200 | Your voice appears too late on the notes, for example with a wireless microphone: raise it. |
| **Picture offset** | −300 to +300 ms, normally 0 | The picture does not fit the sound, for example on a television. |

**How to set the picture offset:** press `Tab` until **Picture offset** is selected.
Then watch the flashing disc and listen to the click.
Raise the value if the disc flashes too late, lower it if it flashes too early. The
offset moves notes, lyrics and video. It never changes the scoring.

If all microphones are too quiet for the game, raise the
[microphone gain](settings.md#microphone-gain). After a song, the game may suggest a better [mic delay](scoring.md#mic-delay).

### Automatic adjustment while singing

Dracanto listens for the playing song in each microphone. When it finds a clear match, it
reduces the loudspeaker sound before detecting pitch. Consistent measurements gradually adjust
the timing of the score. This leaves your saved delay intact. It applies at the start, after a
pause, and when the game does not find the song in the microphone, for example with headphones.

Each phone used as a microphone receives short stereo samples of the song over Wi-Fi and
filters the sound on the phone. Your microphone audio stays there. Other singers in the room
can still be heard, so hold the microphone close to your mouth.

### Measure the delay

1. Choose the player whose microphone you want to measure, with `1`–`6`.
2. Hold the microphone as if you were singing, and be quiet. Do not use headphones.
3. Press `Enter`. The loudspeakers play twelve tones for about ten seconds.

The game then sets the delay of this microphone and of no other one. `Enter` stops a running
measurement. Do the same for each of your microphones. The game remembers the delay with the device
and the channel, so it stays right when another player takes the microphone.

If it hears too few tones, turn up the [sound effects](settings.md#sound-effects) or the
loudspeakers, or go closer to them.

<!-- id: Phones -->
## Phones

Press `F10` to show the QR code. On the microphone page or during setup, use **Y** or **Triangle**.
Connect to the same Wi-Fi, scan the code, enter your name and sign in. Turn on the microphone
on your phone to sing. In [contest setup](party.md#players) you can see who has joined and fill
free places. For an evening of song requests, choose [Open Mic](open-mic.md).

The saved delay is shared by phones of the same model. It starts at 120 ms. Use the test
tones above to change it. During a song each phone measures its own delay independently.

You can give somebody another microphone here, also the phone of somebody else. This holds until
somebody changes it. All phones stay in the list, and each of them says who sings into it. Whoever
wants the own phone back taps **Sing with this phone** there.

A phone that has been a microphone once stays in the list and keeps its person, also when it is
switched off and after the next start of the game. Until it is back, the list says what is missing.
You no longer need it? Click the cross beside it, or press `Delete` for the phone of the chosen player.

In [Open Mic](open-mic.md#start-automatically), songs can start automatically as soon as everybody is ready. A
phone is ready when its microphone is on, a microphone at the computer only after a voice was heard in it.

### When a phone is gone during a song

If nothing comes from a phone for two seconds, for example because somebody has locked it, the song
pauses and says whose phone it is. Unlock the phone, open the page if it is not there, and go on with
**Resume**. The game never gives the singer another microphone by itself: you can choose one under
**Settings** in the pause. If you go on without the phone, this result does not count for
records and statistics, and the song does not pause for this phone again until it was back.

## Messages about microphones

| Message | Meaning | What to do |
|---|---|---|
| **Microphone is muted** | The device sends complete silence. | Check the switch of the microphone, the input volume and the permission in the settings of your system. |
| **Microphone not working** | The device could not be opened, or it stopped sending. | Plug it in again or choose another one. The game tries again by itself. |
| **Phone microphone is off** | The page is open on the phone, but its microphone is off. | Tap **Turn the microphone on** on the phone. |
| **Phone not connected** | The phone is locked, the page is closed or the Wi-Fi is gone. | Unlock the phone and open the page again. |

These messages disappear as soon as the microphone works. If a microphone was **not
working** during a song, the result of its player does not count for records and
statistics.

---

*This page was written with AI. See [Made with AI](about.md#made-with-ai).*
