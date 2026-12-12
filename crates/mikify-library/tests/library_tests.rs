use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::time::Instant;

use mikify_library::artwork::ArtworkCache;
use mikify_library::db::LibraryDb;
use mikify_library::metadata::ExtractedMetadata;
use mikify_library::models::{AppSettings, TrackQuery};
use mikify_library::scanner::scan_all_folders;

fn write_minimal_wav(path: &Path) {
    let mut f = File::create(path).unwrap();
    let samples = [0i16; 8820]; // 0.1s @ 44.1kHz stereo
    let data_len = (samples.len() * 2) as u32;
    f.write_all(b"RIFF").unwrap();
    f.write_all(&(36 + data_len).to_le_bytes()).unwrap();
    f.write_all(b"WAVEfmt ").unwrap();
    f.write_all(&16u32.to_le_bytes()).unwrap();
    f.write_all(&1u16.to_le_bytes()).unwrap();
    f.write_all(&2u16.to_le_bytes()).unwrap();
    f.write_all(&44100u32.to_le_bytes()).unwrap();
    f.write_all(&(44100u32 * 4).to_le_bytes()).unwrap();
    f.write_all(&4u16.to_le_bytes()).unwrap();
    f.write_all(&16u16.to_le_bytes()).unwrap();
    f.write_all(b"data").unwrap();
    f.write_all(&data_len.to_le_bytes()).unwrap();
    for s in samples {
        f.write_all(&s.to_le_bytes()).unwrap();
    }
}

#[test]
fn test_10k_tracks_insert_and_fts_search() {
    let db = LibraryDb::open_in_memory().unwrap();
    let folder = db.add_folder("C:\\Music\\Test10k").unwrap();

    let mut batch = Vec::with_capacity(10_000);
    for i in 0..10_000 {
        batch.push((
            format!("C:\\Music\\Test10k\\track_{i:05}.flac"),
            4_000_000,
            1_700_000_000,
            ExtractedMetadata {
                title: format!("Symphony No. {} Movement {}", i % 100, i),
                artist: format!("Artist {}", i % 200),
                album_artist: format!("Artist {}", i % 200),
                album: format!("Album {}", i % 500),
                genre: Some(if i % 2 == 0 { "Classical".into() } else { "Jazz".into() }),
                track_number: Some((i % 20 + 1) as u32),
                disc_number: Some(1),
                year: Some(2020 + (i % 5) as i32),
                duration_ms: 210_000,
                codec: "FLAC".into(),
                sample_rate: Some(96000),
                bit_depth: Some(24),
                channels: Some(2),
                bitrate_kbps: Some(2800),
                artwork_path: None,
                artwork_thumb_path: None,
                replay_gain_track_db: None,
                replay_gain_album_db: None,
            },
        ));
    }

    let (added, _) = db.upsert_tracks_batch(folder.id, &batch).unwrap();
    assert_eq!(added, 10_000);

    let t0 = Instant::now();
    let page = db
        .get_tracks(&TrackQuery {
            search: Some("Symphony".into()),
            limit: Some(100),
            ..Default::default()
        })
        .unwrap();
    let elapsed = t0.elapsed();
    assert_eq!(page.total, 10_000);
    assert_eq!(page.items.len(), 100);
    assert!(elapsed.as_millis() < 500, "FTS5 query took {:?}", elapsed);
}

#[test]
fn test_scanner_incremental_and_playlists_favorites() {
    let tmp = std::env::temp_dir().join("mikify_lib_scan_test");
    let _ = std::fs::remove_dir_all(&tmp);
    let music_dir = tmp.join("music");
    let art_dir = tmp.join("artwork");
    std::fs::create_dir_all(&music_dir).unwrap();

    let wav1 = music_dir.join("song_one.wav");
    let wav2 = music_dir.join("song_two.wav");
    write_minimal_wav(&wav1);
    write_minimal_wav(&wav2);

    let db = LibraryDb::open(&tmp.join("lib.db")).unwrap();
    let cache = ArtworkCache::new(art_dir).unwrap();
    db.add_folder(&music_dir.to_string_lossy()).unwrap();

    let s1 = scan_all_folders(&db, &cache, |_| {}).unwrap();
    assert_eq!(s1.added, 2);
    assert_eq!(s1.unchanged, 0);

    // Rescan without changes -> unchanged == 2
    let s2 = scan_all_folders(&db, &cache, |_| {}).unwrap();
    assert_eq!(s2.added, 0);
    assert_eq!(s2.unchanged, 2);

    // Delete one file -> removed == 1
    std::fs::remove_file(&wav2).unwrap();
    let s3 = scan_all_folders(&db, &cache, |_| {}).unwrap();
    assert_eq!(s3.removed, 1);

    let tracks = db.get_tracks(&TrackQuery::default()).unwrap().items;
    assert_eq!(tracks.len(), 1);
    let tid = tracks[0].id;

    // Favorites & history
    assert!(db.toggle_favorite(tid).unwrap());
    assert_eq!(db.get_favorites().unwrap().len(), 1);
    db.record_play(tid).unwrap();
    assert_eq!(db.get_history(10).unwrap().len(), 1);

    // Playlists
    let pl = db.create_playlist("Audiophile Mix").unwrap();
    db.add_to_playlist(pl.id, &[tid]).unwrap();
    assert_eq!(db.get_playlist_tracks(pl.id).unwrap().len(), 1);
    db.rename_playlist(pl.id, "Lossless Mix").unwrap();
    db.remove_from_playlist(pl.id, 0).unwrap();
    assert_eq!(db.get_playlist_tracks(pl.id).unwrap().len(), 0);
    db.delete_playlist(pl.id).unwrap();

    // Settings
    let mut settings = db.get_settings().unwrap();
    settings.gapless = false;
    db.save_settings(&settings).unwrap();
    assert!(!db.get_settings().unwrap().gapless);

    let _ = std::fs::remove_dir_all(&tmp);
}
