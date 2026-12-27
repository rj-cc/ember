# Ember

Ember is a native desktop music player for local audio files. It uses a black-and-orange interface and keeps your music on your computer.

## Description

Choose one main music folder. Songs in the root of that folder stay visible and playable. Each subfolder that contains music becomes a folder playlist named after the folder.

You can also create playlists inside the app. Those playlists point at songs without moving or copying the files.

Ember plays MP3, FLAC, WAV, M4A, AAC, OGG, and Opus files. It watches the main music folder and updates the library when files are added, removed, moved, or renamed.

## Features

- Home, Explore, Library, search, liked songs, listening history, and a play queue
- Folder playlists from subfolders, plus custom playlists created in the app
- Add to Queue and Add to Playlist on each song
- Overlapping crossfade when a song ends and when you press Next or Previous
- DJ mode, which filters the outgoing song and the incoming song during a transition
- Gapless playback when crossfade is off
- Volume leveling
- Previous restarts the current song after a short threshold, otherwise it goes to the previous song

## Stack

- Rust
- egui and eframe for the desktop window and interface
- Symphonia and symphonia-opus for audio decoding
- cpal for audio output
- Lofty for tags and embedded artwork
- SQLite through rusqlite, with SQLite bundled
- notify and walkdir for folder scanning and watching

## How to use

1. Install [Rust](https://www.rust-lang.org/tools/install).
2. Open this folder in your IDE, or open a terminal here.
3. Run the app:

```bash
cargo run --release
```

4. Click **Change Folder** and choose your main music folder.
5. Play a song from Home or Library.
6. Use **Add to Queue** to play a song later, or **Add to Playlist** to put it in a playlist. If you have no playlist yet, **Add to Playlist** can create one.
7. Use the seek bar above the player controls, and the volume slider on the right.
8. Open **Audio Settings** to change crossfade, DJ mode, gapless playback, and volume leveling.

You can also start Ember with a folder or a single file:

```bash
cargo run --release -- --music-dir /path/to/Music
```

### Windows

On Windows, install the MSVC toolchain and Visual Studio Build Tools, then run:

```powershell
cargo build --release
.\target\release\ember.exe
```

## Tests

```bash
cargo test
```

## License

No license has been chosen yet.
