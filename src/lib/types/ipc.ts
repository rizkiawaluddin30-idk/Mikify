// Mikify IPC contract — single source of truth for frontend <-> backend types.
// Rust mirrors these with `#[serde(rename_all = "camelCase")]` models in
// `src-tauri/src/models.rs`, `crates/mikify-library/src/models.rs` and
// `crates/mikify-audio/src/report.rs`. Keep them in sync.

// ───────────────────────────── Library ─────────────────────────────

export interface Track {
  id: number;
  path: string;
  title: string;
  artistId: number | null;
  artistName: string;
  albumId: number | null;
  albumTitle: string;
  albumArtistName: string;
  genre: string | null;
  trackNumber: number | null;
  discNumber: number | null;
  year: number | null;
  durationMs: number;
  codec: string; // e.g. "FLAC", "MP3", "AAC", "ALAC", "Vorbis", "WAV"
  sampleRate: number | null;
  bitDepth: number | null;
  channels: number | null;
  bitrateKbps: number | null;
  artworkPath: string | null; // absolute path to full-size cached artwork
  artworkThumbPath: string | null; // absolute path to ~320px thumbnail
  favorite: boolean;
  playCount: number;
  replayGainTrackDb: number | null;
  replayGainAlbumDb: number | null;
}

export interface Album {
  id: number;
  title: string;
  artistId: number | null;
  artistName: string;
  year: number | null;
  genre: string | null;
  trackCount: number;
  durationMs: number;
  artworkPath: string | null;
  artworkThumbPath: string | null;
}

export interface Artist {
  id: number;
  name: string;
  albumCount: number;
  trackCount: number;
  artworkThumbPath: string | null;
}

export interface Genre {
  id: number;
  name: string;
  trackCount: number;
}

export interface AlbumDetail {
  album: Album;
  tracks: Track[];
}

export interface ArtistDetail {
  artist: Artist;
  albums: Album[];
  tracks: Track[];
}

export interface LibraryFolder {
  id: number;
  path: string;
  addedAt: string; // ISO-8601
  lastScannedAt: string | null;
}

export interface LibraryStats {
  trackCount: number;
  albumCount: number;
  artistCount: number;
  genreCount: number;
  totalDurationMs: number;
  folderCount: number;
}

export interface LibraryOverview {
  stats: LibraryStats;
  folders: LibraryFolder[];
  recentlyAdded: Album[];
  recentlyPlayed: Track[];
  mostPlayed: Track[];
}

export type TrackSort = 'title' | 'artist' | 'album' | 'year' | 'duration' | 'dateAdded' | 'playCount';
export type AlbumSort = 'title' | 'artist' | 'year' | 'dateAdded';

export interface TrackQuery {
  search?: string | null;
  genreId?: number | null;
  sort?: TrackSort;
  descending?: boolean;
  offset?: number;
  limit?: number;
}

export interface Page<T> {
  items: T[];
  total: number;
  offset: number;
}

export interface SearchResults {
  tracks: Track[];
  albums: Album[];
  artists: Artist[];
}

export interface Playlist {
  id: number;
  name: string;
  trackCount: number;
  durationMs: number;
  createdAt: string;
  updatedAt: string;
}

export interface YoutubePlaylistTrack {
  videoId: string;
  title: string;
  artist: string;
  album: string;
  durationMs: number;
  thumbnailUrl: string | null;
}

export interface PlaylistItem {
  id: number;
  playlistId: number;
  position: number;
  sourceType: 'local' | 'youtube';
  track: Track | null;
  youtube: YoutubePlaylistTrack | null;
}

export interface HistoryEntry {
  track: Track;
  playedAt: string;
}

export type ScanPhase = 'discovering' | 'reading' | 'finalizing';

export interface ScanProgress {
  phase: ScanPhase;
  processed: number;
  total: number;
  currentPath: string | null;
}

export interface ScanSummary {
  added: number;
  updated: number;
  removed: number;
  unchanged: number;
  failed: number;
  durationMs: number;
}

// ───────────────────────────── Playback ─────────────────────────────

export type PlaybackStatus = 'stopped' | 'loading' | 'playing' | 'paused';
export type RepeatMode = 'off' | 'all' | 'one';

export interface PlaybackState {
  status: PlaybackStatus;
  track: Track | null;
  positionMs: number;
  durationMs: number;
  volume: number; // 0..1 (1.0 = unity gain, no processing)
  muted: boolean;
  shuffle: boolean;
  repeat: RepeatMode;
  queueIndex: number | null;
  queueLength: number;
}

export interface QueueState {
  tracks: Track[];
  currentIndex: number | null;
}

/** Emitted at most ~4x per second. Interpolate on the frontend using `emittedAt`. */
export interface PositionPayload {
  positionMs: number;
  durationMs: number;
  playing: boolean;
  emittedAt: number; // ms since UNIX epoch
}

// ───────────────────────────── Audio output ─────────────────────────────

export type ShareMode = 'shared' | 'exclusive';
export type SampleType = 'int' | 'float';

export interface AudioFormat {
  sampleRate: number;
  containerBits: number; // bits per sample in the device buffer (16, 24, 32)
  validBits: number; // significant bits (16, 24, 32)
  sampleType: SampleType;
  channels: number;
}

export interface SourceFormat {
  codec: string;
  sampleRate: number;
  bitsPerSample: number | null;
  sampleFormat: string; // decoder output format, e.g. "s16", "s24", "s32", "f32"
  channels: number;
  lossless: boolean;
}

export interface AudioDevice {
  id: string;
  name: string;
  isDefault: boolean;
  mixFormat: AudioFormat | null;
}

export interface AudioOutputConfig {
  deviceId: string | null; // null = follow system default
  shareMode: ShareMode;
  /** If exclusive mode cannot open the source format, fall back to shared mode (resampled by Windows). */
  fallbackToShared: boolean;
  bufferMs: number; // device buffer target, 20..500
}

/**
 * Pipeline verification state. Never derived from exclusive mode alone.
 * - bitPerfectVerified: exclusive, no DSP/gain/resampling, lossless format mapping, and
 *   runtime round-trip verification of the PCM written to the endpoint buffer passed.
 * - exclusiveUnverified: exclusive and configured for bit-perfect, verification still running.
 */
export type BitPerfectState =
  | 'inactive'
  | 'bitPerfectVerified'
  | 'exclusiveUnverified'
  | 'shared'
  | 'dspActive'
  | 'resampling'
  | 'unsupportedFormat'
  | 'deviceError';

export interface PipelineCheck {
  id: string;
  label: string;
  passed: boolean | null; // null = not applicable / pending
  detail: string;
}

export interface PipelineReport {
  state: BitPerfectState;
  source: SourceFormat | null;
  output: AudioFormat | null;
  shareMode: ShareMode | null;
  deviceId: string | null;
  deviceName: string | null;
  bufferFrames: number | null;
  latencyMs: number | null;
  verifiedFrames: number;
  mismatchedSamples: number;
  underruns: number;
  checks: PipelineCheck[];
  notes: string[];
}

export interface AudioErrorPayload {
  kind: 'deviceLost' | 'deviceInUse' | 'unsupportedFormat' | 'decode' | 'io' | 'other';
  message: string;
  recoverable: boolean;
}

// ───────────────────────────── Settings ─────────────────────────────

export type ReplayGainMode = 'off' | 'track' | 'album';
export type MotionPreference = 'system' | 'reduced' | 'full';

export type EqMode = 'off' | 'graphic' | 'parametric';
export type PeqFilterType = 'peaking' | 'lowShelf' | 'highShelf' | 'lowPass' | 'highPass';

export interface PeqBand {
  enabled: boolean;
  filterType: PeqFilterType;
  frequency: number;
  gainDb: number;
  q: number;
}

export interface EqualizerSettings {
  enabled: boolean;
  mode: EqMode;
  preset?: string | null;
  preampDb: number; // -12..+12
  bands: number[]; // 10 bands, gain dB -12..+12 @ 31,62,125,250,500,1k,2k,4k,8k,16k Hz
  peqBands: PeqBand[];
}

export interface AppSettings {
  dynamicArtwork: boolean;
  motion: MotionPreference;
  replayGain: ReplayGainMode;
  gapless: boolean;
  minimizeToTray: boolean;
  equalizer: EqualizerSettings;
  audio: AudioOutputConfig;
}

// ───────────────────────────── Commands ─────────────────────────────
// name -> [args, result]. Args are passed as a camelCase object to `invoke`.

export interface Commands {
  // library
  get_library: [Record<string, never>, LibraryOverview];
  get_tracks: [{ query: TrackQuery }, Page<Track>];
  get_albums: [{ sort?: AlbumSort; search?: string | null }, Album[]];
  get_album: [{ id: number }, AlbumDetail];
  get_artists: [{ search?: string | null }, Artist[]];
  get_artist: [{ id: number }, ArtistDetail];
  get_genres: [Record<string, never>, Genre[]];
  search_library: [{ query: string; limit?: number }, SearchResults];
  get_library_folders: [Record<string, never>, LibraryFolder[]];
  add_library_folder: [{ path: string }, LibraryFolder];
  remove_library_folder: [{ id: number }, void];
  scan_library: [Record<string, never>, void]; // async; completion via `library_scan_completed`
  // favorites / history
  toggle_favorite: [{ trackId: number }, boolean];
  get_favorites: [Record<string, never>, Track[]];
  get_history: [{ limit?: number }, HistoryEntry[]];
  // playlists
  get_playlists: [Record<string, never>, Playlist[]];
  create_playlist: [{ name: string }, Playlist];
  rename_playlist: [{ id: number; name: string }, void];
  delete_playlist: [{ id: number }, void];
  get_playlist_tracks: [{ id: number }, Track[]];
  get_playlist_items: [{ id: number }, PlaylistItem[]];
  add_to_playlist: [{ playlistId: number; trackIds: number[] }, void];
  add_youtube_to_playlist: [{ playlistId: number; youtube: YoutubePlaylistTrack }, void];
  remove_from_playlist: [{ playlistId: number; position: number }, void];
  move_playlist_track: [{ playlistId: number; from: number; to: number }, void];
  // playback
  play_track: [{ trackId: number; context?: number[] | null }, void];
  play_queue_index: [{ index: number }, void];
  pause_playback: [Record<string, never>, void];
  resume_playback: [Record<string, never>, void];
  toggle_playback: [Record<string, never>, void];
  stop_playback: [Record<string, never>, void];
  next_track: [Record<string, never>, void];
  previous_track: [Record<string, never>, void];
  seek_track: [{ positionMs: number }, void];
  set_volume: [{ volume: number }, void];
  set_muted: [{ muted: boolean }, void];
  set_shuffle: [{ enabled: boolean }, void];
  set_repeat: [{ mode: RepeatMode }, void];
  get_playback_state: [Record<string, never>, PlaybackState];
  // queue
  get_queue: [Record<string, never>, QueueState];
  enqueue_tracks: [{ trackIds: number[]; playNext: boolean }, void];
  remove_from_queue: [{ index: number }, void];
  move_queue_item: [{ from: number; to: number }, void];
  clear_queue: [Record<string, never>, void];
  // audio output
  get_audio_devices: [Record<string, never>, AudioDevice[]];
  select_audio_device: [{ deviceId: string | null }, void];
  configure_audio_output: [{ config: AudioOutputConfig }, void];
  get_audio_status: [Record<string, never>, PipelineReport];
  // settings
  get_settings: [Record<string, never>, AppSettings];
  update_settings: [{ settings: AppSettings }, AppSettings];
  // window
  set_mini_player: [{ enabled: boolean }, void];
}

// ───────────────────────────── Events ─────────────────────────────

export interface Events {
  playback_state_changed: PlaybackState;
  playback_position_changed: PositionPayload;
  track_changed: Track | null;
  queue_changed: QueueState;
  audio_device_changed: AudioDevice[];
  audio_error: AudioErrorPayload;
  audio_format_changed: PipelineReport;
  library_scan_progress: ScanProgress;
  library_scan_completed: ScanSummary;
  library_changed: LibraryStats;
  favorites_changed: { trackId: number; favorite: boolean };
  playlists_changed: Playlist[];
}
