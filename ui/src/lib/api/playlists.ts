// Rating, saving, editing and collaborating on playlists.

import { online } from './library';
import type { Rating, SongItem } from './types';
import { invoke } from '@tauri-apps/api/core';

/** Like, dislike, or clear the rating. YouTube's three states are mutually exclusive, so a dislike
 *  un-likes in the same call. */
export const rate = (videoId: string, rating: Rating) => online<void>('rate', { videoId, rating });
/** What `addToPlaylist` rejects with when the playlist belongs to someone else. */
export const PLAYLIST_NOT_EDITABLE = 'not_editable';
/** `false` = the playlist already had this track, so YouTube added nothing. */
export const addToPlaylist = (playlistId: string, videoId: string, allowDuplicates = false) =>
	online<boolean>('add_to_playlist', { playlistId, videoId, allowDuplicates });
export const removeFromPlaylist = (playlistId: string, videoId: string, setVideoId: string) =>
	online<void>('remove_from_playlist', { playlistId, videoId, setVideoId });

/** Bulk removal: one request, all or nothing. `tracks` is [videoId, setVideoId] per row. */
export const removeManyFromPlaylist = (playlistId: string, tracks: [string, string][]) =>
	online<void>('remove_many_from_playlist', { playlistId, tracks });
/** Move a playlist row in front of another one (`beforeSetVideoId`), or to the end when null. */
export const moveInPlaylist = (playlistId: string, setVideoId: string, beforeSetVideoId: string | null) =>
	online<void>('move_in_playlist', { playlistId, setVideoId, beforeSetVideoId });
/** `local` keeps it on this machine instead of the account, the only kind there is signed out.
 *  Answers the new id: a `LOCALPLAYLIST:` browseId for a local one, YouTube's playlist id else. */
export const createPlaylist = (title: string, local = false) =>
	online<string>('create_playlist', { title, local }, local);
/** Open a playlist you own to collaborators, or close it. Opening answers a fresh invite link.
 *  `makeUnlisted`: it is private, which takes no collaborators, so it goes unlisted first. */
export const setPlaylistCollaboration = (playlistId: string, enabled: boolean, makeUnlisted = false) =>
	online<string | null>('set_playlist_collaboration', { playlistId, enabled, makeUnlisted });
/** Another invite link for a playlist already open to collaborators. Never closes it. */
export const getPlaylistInviteLink = (playlistId: string) =>
	invoke<string>('playlist_invite_link', { playlistId });
/** Join a collaborative playlist with the `jct` token from its invite link. `false`: YouTube
 *  refused it the way it refuses a collaborator already in, which only the library can confirm. */
export const joinPlaylistCollaboration = (playlistId: string, token: string) =>
	online<boolean>('join_playlist_collaboration', { playlistId, token });
/** What the collaboration commands reject with, codes the UI words: YouTube wouldn't open the
 *  playlist; it wouldn't and the playlist was left unlisted; the invite link no longer works. */
export const COLLAB_REFUSED = 'collab_refused';
export const COLLAB_LEFT_UNLISTED = 'collab_left_unlisted';
export const INVITE_INVALID = 'invite_invalid';
/** Add whole songs to a playlist on this machine, in one write. Answers per song whether it went
 *  in: `false` means the playlist already had it. Local files are fine here. */
export const addToLocalPlaylist = (playlistId: string, items: SongItem[]) =>
	invoke<boolean[]>('add_to_local_playlist', { playlistId, items });
/** Name / description / visibility, from the "Edit playlist" dialog. Leave a field out and
 *  YouTube is never told about it, so an untouched one can't be overwritten. */
export const editPlaylistDetails = (
	playlistId: string,
	changes: { name?: string; description?: string; privacy?: 'PUBLIC' | 'UNLISTED' | 'PRIVATE' }
) => online<void>('edit_playlist_details', { playlistId, ...changes });
/** Custom playlist artwork. `path` is a file the user picked; `null` drops it. Answers where the
 *  local copy went, and on a removal the thumbnail YouTube rebuilt from the tracks (that one is
 *  worth waiting for: YouTube's own thumbnail is the cover being removed until it lands). */
export const setPlaylistCover = (playlistId: string, path: string | null) =>
	online<{ cover?: string; thumbnail?: string }>('set_playlist_cover', { playlistId, path });
export const deletePlaylist = (playlistId: string) =>
	online<void>('delete_playlist', { playlistId });
export const subscribe = (channelId: string, subscribed: boolean) =>
	online<void>('subscribe', { channelId, subscribed });
/** Add a song to Library ▸ Songs, or take it out. `token` is `SongItem.library.add_token` /
 *  `.remove_token`; YouTube mints them per row, so they come from the list the song was shown in. */
export const setSongSaved = (token: string) => online<void>('set_song_saved', { token }, false);
/** Save an album to the library (or remove it). `playlistId` is `AlbumPage.playlistId`. */
export const setAlbumSaved = (playlistId: string, saved: boolean) =>
	online<void>('set_album_saved', { playlistId, saved }, false);