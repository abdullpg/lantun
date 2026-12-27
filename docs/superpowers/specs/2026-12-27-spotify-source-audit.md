# Audit: how spotifast gets Spotify audio

Read on 2026-12-27 from https://github.com/crmne/spotifast (0.19.0, commit 2463f02, MIT).
Read from its docs and Cargo.toml; the code was not run.

## Two playback paths

| | librespot (built-in) | Spotify Soloist |
|---|---|---|
| What it is | Reverse-engineered client that fetches encrypted audio and asks Spotify for each track key | Spotify's own headless player, run as a child process |
| Official | No | Yes ([docs](https://developer.spotify.com/documentation/soloist)) |
| Needs | Premium | Premium and a personal Soloist key |
| Control | In process | WebSocket on 127.0.0.1 |
| PCM, EQ | Yes | No PCM. On Windows: capture for visuals only, no audible EQ |
| Crossfade | Own | Not exposed |
| Known trouble | Spotify refuses track keys for some accounts | Each build expires 90 days after its build date; no published checksum |

Library, search and playlists use the Web API with the user's own Client ID.

## For Lantun

- **Do not use librespot.** It depends on a reverse-engineered key exchange outside Spotify's terms,
  and users' accounts carry the risk.
- **Soloist is the usable route.** Lantun downloads it from Spotify on the user's request (never bundles
  it), starts it, and sends play, pause, seek and volume over the local socket. The user pairs it once
  from a Spotify app.
- What will not work on Spotify tracks: Lantun's EQ, crossfade, gapless, offline download.
- Lantun's queue would have to hold two kinds of track and hand off between two players. That is the
  main cost of the work.
- Terms changed on 2026-12-08 ([post](https://developer.spotify.com/blog/2026-12-08-updates-to-spotify-for-developers)),
  in force for existing developers from 2027-01-07. **Their text has not been read yet.** Read it before
  building.

## Not verified

- Whether Soloist runs on this machine.
- Whether the new terms allow a music player that mixes Spotify with other sources.
