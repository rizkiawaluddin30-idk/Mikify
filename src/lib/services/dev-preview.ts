import type {
  Album,
  AppSettings,
  Artist,
  Commands,
  Events,
  PipelineReport,
  PlaybackState,
  QueueState,
  Track,
} from '../types/ipc';

const MOCK_TRACKS: Track[] = [
  {
    id: 1,
    path: 'C:\\Music\\Demo\\01_Nocturne.flac',
    title: 'Nocturne in E-Flat',
    artistId: 1,
    artistName: 'Clara Vance',
    albumId: 1,
    albumTitle: 'Midnight Resonance',
    albumArtistName: 'Clara Vance',
    genre: 'Classical',
    trackNumber: 1,
    discNumber: 1,
    year: 2024,
    durationMs: 245000,
    codec: 'FLAC',
    sampleRate: 96000,
    bitDepth: 24,
    channels: 2,
    bitrateKbps: 2850,
    artworkPath: null,
    artworkThumbPath: null,
    favorite: true,
    playCount: 12,
    replayGainTrackDb: -3.2,
    replayGainAlbumDb: -3.5,
  },
  {
    id: 2,
    path: 'C:\\Music\\Demo\\02_Glass_Echoes.flac',
    title: 'Glass Echoes',
    artistId: 2,
    artistName: 'Kaito Mori',
    albumId: 2,
    albumTitle: 'Analog Horizons',
    albumArtistName: 'Kaito Mori',
    genre: 'Ambient',
    trackNumber: 2,
    discNumber: 1,
    year: 2023,
    durationMs: 198000,
    codec: 'FLAC',
    sampleRate: 44100,
    bitDepth: 16,
    channels: 2,
    bitrateKbps: 920,
    artworkPath: null,
    artworkThumbPath: null,
    favorite: false,
    playCount: 5,
    replayGainTrackDb: null,
    replayGainAlbumDb: null,
  },
];

const MOCK_ALBUMS: Album[] = [
  {
    id: 1,
    title: 'Midnight Resonance',
    artistId: 1,
    artistName: 'Clara Vance',
    year: 2024,
    genre: 'Classical',
    trackCount: 1,
    durationMs: 245000,
    artworkPath: null,
    artworkThumbPath: null,
  },
  {
    id: 2,
    title: 'Analog Horizons',
    artistId: 2,
    artistName: 'Kaito Mori',
    year: 2023,
    genre: 'Ambient',
    trackCount: 1,
    durationMs: 198000,
    artworkPath: null,
    artworkThumbPath: null,
  },
];

const MOCK_ARTISTS: Artist[] = [
  { id: 1, name: 'Clara Vance', albumCount: 1, trackCount: 1, artworkThumbPath: null },
  { id: 2, name: 'Kaito Mori', albumCount: 1, trackCount: 1, artworkThumbPath: null },
];

let mockSettings: AppSettings = {
  dynamicArtwork: true,
  motion: 'system',
  replayGain: 'off',
  gapless: true,
  minimizeToTray: false,
  equalizer: {
    enabled: false,
    mode: 'off',
    preset: 'Flat',
    preampDb: 0,
    bands: Array(10).fill(0),
    peqBands: [
      { enabled: true, filterType: 'lowShelf', frequency: 80, gainDb: 0, q: 0.71 },
      { enabled: true, filterType: 'peaking', frequency: 250, gainDb: 0, q: 1.0 },
      { enabled: true, filterType: 'peaking', frequency: 1000, gainDb: 0, q: 1.0 },
      { enabled: true, filterType: 'peaking', frequency: 4000, gainDb: 0, q: 1.2 },
      { enabled: true, filterType: 'highShelf', frequency: 10000, gainDb: 0, q: 0.71 },
    ],
  },
  audio: { deviceId: null, shareMode: 'shared', fallbackToShared: true, bufferMs: 100 },
};

const mockPlayback: PlaybackState = {
  status: 'stopped',
  track: MOCK_TRACKS[0],
  positionMs: 0,
  durationMs: MOCK_TRACKS[0].durationMs,
  volume: 1.0,
  muted: false,
  shuffle: false,
  repeat: 'off',
  queueIndex: 0,
  queueLength: MOCK_TRACKS.length,
};

const mockPipeline: PipelineReport = {
  state: 'inactive',
  source: null,
  output: null,
  shareMode: null,
  deviceId: null,
  deviceName: 'Dev Preview Output',
  bufferFrames: null,
  latencyMs: null,
  verifiedFrames: 0,
  mismatchedSamples: 0,
  underruns: 0,
  checks: [],
  notes: ['Running in browser dev preview — backend not connected.'],
};

export async function devInvoke<K extends keyof Commands>(
  cmd: K,
  args?: Commands[K][0],
): Promise<Commands[K][1]> {
  const a = (args ?? {}) as Record<string, unknown>;
  switch (cmd) {
    case 'get_library':
      return {
        stats: {
          trackCount: MOCK_TRACKS.length,
          albumCount: MOCK_ALBUMS.length,
          artistCount: MOCK_ARTISTS.length,
          genreCount: 2,
          totalDurationMs: 443000,
          folderCount: 0,
        },
        folders: [],
        recentlyAdded: MOCK_ALBUMS,
        recentlyPlayed: MOCK_TRACKS,
        mostPlayed: MOCK_TRACKS,
      } as Commands[K][1];
    case 'get_tracks':
      return { items: MOCK_TRACKS, total: MOCK_TRACKS.length, offset: 0 } as Commands[K][1];
    case 'get_albums':
      return MOCK_ALBUMS as Commands[K][1];
    case 'get_album':
      return {
        album: MOCK_ALBUMS.find((al) => al.id === a.id) ?? MOCK_ALBUMS[0],
        tracks: MOCK_TRACKS.filter((t) => t.albumId === a.id),
      } as Commands[K][1];
    case 'get_artists':
      return MOCK_ARTISTS as Commands[K][1];
    case 'get_artist':
      return {
        artist: MOCK_ARTISTS.find((ar) => ar.id === a.id) ?? MOCK_ARTISTS[0],
        albums: MOCK_ALBUMS.filter((al) => al.artistId === a.id),
        tracks: MOCK_TRACKS.filter((t) => t.artistId === a.id),
      } as Commands[K][1];
    case 'get_genres':
      return [
        { id: 1, name: 'Classical', trackCount: 1 },
        { id: 2, name: 'Ambient', trackCount: 1 },
      ] as Commands[K][1];
    case 'search_library':
      return { tracks: MOCK_TRACKS, albums: MOCK_ALBUMS, artists: MOCK_ARTISTS } as Commands[K][1];
    case 'get_library_folders':
    case 'get_playlists':
    case 'get_history':
      return [] as unknown as Commands[K][1];
    case 'get_favorites':
      return MOCK_TRACKS.filter((t) => t.favorite) as Commands[K][1];
    case 'get_playback_state':
      return mockPlayback as Commands[K][1];
    case 'get_queue':
      return { tracks: MOCK_TRACKS, currentIndex: 0 } as QueueState as Commands[K][1];
    case 'get_audio_devices':
      return [
        {
          id: 'default',
          name: 'Default Audio Device (Preview)',
          isDefault: true,
          mixFormat: {
            sampleRate: 48000,
            containerBits: 32,
            validBits: 32,
            sampleType: 'float',
            channels: 2,
          },
        },
      ] as Commands[K][1];
    case 'get_audio_status':
      return mockPipeline as Commands[K][1];
    case 'get_settings':
      return mockSettings as Commands[K][1];
    case 'update_settings':
      mockSettings = a.settings as AppSettings;
      return mockSettings as Commands[K][1];
    default:
      return undefined as Commands[K][1];
  }
}

export async function devListen<K extends keyof Events>(
  _event: K,
  _handler: (payload: Events[K]) => void,
): Promise<() => void> {
  return () => {};
}
