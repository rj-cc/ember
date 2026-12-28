<p align="center">
  <img src="assets/ember-fire-256.png" width="96" alt="Ember Mega Charizard Y logo">
</p>

<h1 align="center">Ember</h1>

<p align="center">
  A portable desktop music player for the songs already on your computer.
</p>

<p align="center">
  <img src="screenshots/modernized/ember_final_logo.png" alt="Ember home screen with the modernized interface and Mega Charizard Y logo" width="860">
</p>

## Description

Ember plays local audio files in a black-and-orange desktop window. Your music stays in your own folders.

Choose one main music folder. Songs in the root of that folder stay visible and playable. Each subfolder that contains music becomes a folder playlist named after the folder.

You can also create playlists inside the app. Those playlists point at songs without moving or copying the files.

Ember plays MP3, FLAC, WAV, M4A, AAC, OGG, and Opus files. It watches the main music folder and updates the library when files are added, removed, moved, or renamed.

## Download

Ember is a portable Windows app. Download the `.exe` and open it.

1. Open the [Ember releases](https://github.com/rj-cc/ember/releases) page and download [ember.exe](https://github.com/rj-cc/ember/releases/download/v0.1.2/ember.exe).
2. Put the file in any folder you like.
3. Double-click `ember.exe` to open Ember.

There is no installer and no setup wizard. To remove Ember, delete `ember.exe`.

## How to use

1. Click **Change Folder** and choose your main music folder.
2. Play a song from **Home** or **Library**.
3. Use **Add to Queue** to play a song later.
4. Use **Add to Playlist** to put a song in a playlist. If you have no playlist yet, this can create one.
5. Use the seek bar above the player controls to move through a song, and the volume slider on the right.
6. Open **Audio Settings** to change crossfade, DJ mode, gapless playback, and volume leveling.

## Features

| Feature | What it does |
| --- | --- |
| Local library | Plays songs from one main music folder |
| Folder playlists | Turns each subfolder with music into a playlist |
| In-app playlists | Saves playlists without moving or copying files |
| Library views | Home, Explore, Library, search, liked songs, history, and queue |
| Crossfade | Blends songs when one ends, and when you press Next or Previous |
| DJ mode | Filters the outgoing song and the incoming song during a transition |
| Gapless playback | Plays the next song without a gap when crossfade is off |
| Volume leveling | Evens out loudness between songs |

## Stack

| Part | Used for |
| --- | --- |
| Rust | The application |
| egui and eframe 0.38 | The desktop window and interface |
| shadcn-egui | Interface components and Phosphor icons |
| Symphonia and symphonia-opus | Audio decoding |
| cpal | Audio output |
| Lofty | Tags and embedded artwork |
| SQLite, through rusqlite | Saved library data, playlists, and settings |
| notify and walkdir | Folder scanning and watching |

## License

Ember's own code is under the MIT License. See [LICENSE](LICENSE).

The MIT License covers Ember's own code only. It does not relicense third-party libraries. Those libraries keep the licenses declared by their authors. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
