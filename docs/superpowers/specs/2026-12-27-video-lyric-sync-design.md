# Lyrics on a music video with no segment map

Approved in conversation, 2026-12-27.

**Problem.** A music video often has an intro the song has not. Without YouTube's segment map the
song's lyrics ran early.

**Approaches.** (A) line the lyrics up with the video's captions; (B) guess from the difference in
length; (C) find where the voice starts in the audio. Picked A: B is wrong when the extra is not at the
front, C is heavy.

**As built** (`src-tauri/src/vocal/lyrics/align.rs`): matching lines vote for one shift; it is used only
when at least 4 lines and half the matched ones agree. Otherwise, for a paired video whose length differs
from the song's by more than 3 s, the lyrics are shown untimed until nudged by hand.

**Checked** on three real videos against LRCLIB lines: shifts of -0.5 s, +6.3 s and +21.3 s; the share of
matched lines within 1.5 s of the shift was 34/40, 87/88 and 52/69.

**Limits.** One shift per video: a break added mid-song is not followed. No captions, no alignment.
Caption links are fetched with the IOS client; YouTube can change that.
