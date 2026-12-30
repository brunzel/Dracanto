# Camera and recordings

## Show yourselves behind the notes

`W` switches the camera on and off while you sing. Its picture fills the screen behind the
notes, in place of the video of the song. This holds until the song or the medley is over.

The game never opens a camera by itself unless you switch on
[Show without a video](settings.md#show-without-a-video). It does not store the pictures and
sends them nowhere. Only a picture of the screen (`F12`) shows them. The camera has no influence on the points.

Which camera is used, its resolution and whether the picture is mirrored stand in the
[settings](settings.md#camera).

## If no picture comes

The game says below the title what is wrong. Your system may have to allow the camera first:

- **macOS:** the system asks the first time. Later you find it under **System Settings →
  Privacy & Security → Camera**.
- **Windows:** **Settings → Privacy & security → Camera** must allow desktop apps. Windows N
  needs the Media Feature Pack of Microsoft.
- **Linux:** the user needs access to `/dev/video*`, usually through the group `video`.

Only one program at a time can use some cameras. Close the other one and press `W` again.

## Record the voices

Switch on **Settings → Microphones → Record the voices**. The game then keeps what everybody
sings. While it records, the screen shows a red dot and **Recording the voices**.

- Every singer gets a file of their own, a WAV without the song. All files of a round begin
  with the song, so they fit together. Pauses are left out.
- Whoever sings into a [phone](open-mic.md#sing) gets none, because the voice stays on the phone.
- The files are kept only if you sing the song to its end. Medleys are not recorded.
- In the results, `V` plays the voices together with the song, and stops them again.
- If the voices cannot be saved, the screen says so after the song.

The recordings are in a folder `Dracanto` inside your music folder, or in the
[folder that you have chosen](settings.md#folder-for-pictures-and-logs) for pictures and logs. Each
round has a folder with date, time, artist and title. The game never deletes finished recordings.

> The folder Dracanto can be the same one that holds your [songs](songs.md#the-song-library) on
> a Mac. A folder with recordings has no text file with notes, so the song list does not show it.

## Pictures of the screen

`F12` or `Print Screen` saves what is on the screen as a PNG file. On a laptop you may need
`Fn+F12`, and Windows may keep the key `Print Screen` for itself.

The file is called like `Dracanto 2026-12-27 20.15.30.png` and is in a folder `Dracanto` inside
your pictures. You can choose [another folder](settings.md#folder-for-pictures-and-logs).

## A list of the evening

With **Settings → Advanced → Session log**, the game writes a text file with one line for each
finished song: the time, the mode, the song and every singer with points and difficulty. It is
called like `Session 2026-12-27 20.15.30.txt` and is in the same folder as the pictures. The
names of the singers are in it. In a Challenge or in Teams, the points are those that count in the
round, and in Team Singing the line names the whole team.

---

*This page was written with AI. See [Made with AI](about.md#made-with-ai).*
