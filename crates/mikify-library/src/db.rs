use std::collections::HashMap;
use std::path::Path;

use parking_lot::Mutex;
use rusqlite::{params, Connection, OptionalExtension};

use crate::error::LibraryError;
use crate::metadata::ExtractedMetadata;
use crate::migrations::apply_migrations;
use crate::models::{
    Album, AlbumDetail, AlbumSort, AppSettings, Artist, ArtistDetail, Genre, HistoryEntry,
    LibraryFolder, LibraryOverview, LibraryStats, Page, Playlist, PlaylistItem, SearchResults,
    Track, TrackQuery, TrackSort, YoutubePlaylistTrack,
};

pub struct LibraryDb {
    conn: Mutex<Connection>,
}

impl LibraryDb {
    pub fn open(db_path: &Path) -> Result<Self, LibraryError> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(db_path)?;
        apply_migrations(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn open_in_memory() -> Result<Self, LibraryError> {
        let conn = Connection::open_in_memory()?;
        apply_migrations(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn get_folders(&self) -> Result<Vec<LibraryFolder>, LibraryError> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, path, added_at, last_scanned_at FROM library_folders ORDER BY added_at ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(LibraryFolder {
                id: r.get(0)?,
                path: r.get(1)?,
                added_at: r.get(2)?,
                last_scanned_at: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn add_folder(&self, path: &str) -> Result<LibraryFolder, LibraryError> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT OR IGNORE INTO library_folders (path) VALUES (?1)",
            params![path],
        )?;
        let folder = conn.query_row(
            "SELECT id, path, added_at, last_scanned_at FROM library_folders WHERE path = ?1",
            params![path],
            |r| {
                Ok(LibraryFolder {
                    id: r.get(0)?,
                    path: r.get(1)?,
                    added_at: r.get(2)?,
                    last_scanned_at: r.get(3)?,
                })
            },
        )?;
        Ok(folder)
    }

    pub fn remove_folder(&self, id: i64) -> Result<(), LibraryError> {
        let conn = self.conn.lock();
        // Delete FTS entries for tracks in this folder first
        conn.execute(
            "DELETE FROM tracks_fts WHERE rowid IN (SELECT id FROM tracks WHERE folder_id = ?1)",
            params![id],
        )?;
        conn.execute("DELETE FROM library_folders WHERE id = ?1", params![id])?;
        Self::prune_orphans(&conn)?;
        Ok(())
    }

    pub fn mark_folder_scanned(&self, folder_id: i64) -> Result<(), LibraryError> {
        let conn = self.conn.lock();
        conn.execute(
            "UPDATE library_folders SET last_scanned_at = datetime('now') WHERE id = ?1",
            params![folder_id],
        )?;
        Ok(())
    }

    pub fn get_existing_file_mtimes(
        &self,
        folder_id: i64,
    ) -> Result<HashMap<String, (i64, i64, i64)>, LibraryError> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, path, file_size, mtime_secs FROM tracks WHERE folder_id = ?1",
        )?;
        let mut map = HashMap::new();
        let rows = stmt.query_map(params![folder_id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })?;
        for row in rows {
            let (id, path, size, mtime) = row?;
            map.insert(path, (id, size, mtime));
        }
        Ok(map)
    }

    pub fn upsert_tracks_batch(
        &self,
        folder_id: i64,
        items: &[(String, i64, i64, ExtractedMetadata)],
    ) -> Result<(usize, usize), LibraryError> {
        let mut conn = self.conn.lock();
        let tx = conn.transaction()?;
        let mut added = 0usize;
        let mut updated = 0usize;

        for (path, file_size, mtime_secs, meta) in items {
            let artist_id = Self::get_or_create_artist(&tx, &meta.artist)?;
            let album_artist_id = Self::get_or_create_artist(&tx, &meta.album_artist)?;
            let genre_id = match &meta.genre {
                Some(g) => Some(Self::get_or_create_genre(&tx, g)?),
                None => None,
            };
            let album_id = Self::get_or_create_album(
                &tx,
                &meta.album,
                album_artist_id,
                meta.year,
                meta.genre.as_deref(),
                meta.artwork_path.as_deref(),
                meta.artwork_thumb_path.as_deref(),
            )?;

            let existing_id: Option<i64> = tx
                .query_row(
                    "SELECT id FROM tracks WHERE path = ?1",
                    params![path],
                    |r| r.get(0),
                )
                .optional()?;

            let track_id = if let Some(id) = existing_id {
                tx.execute(
                    "UPDATE tracks SET folder_id=?1, title=?2, artist_id=?3, album_id=?4, genre_id=?5,
                     track_number=?6, disc_number=?7, year=?8, duration_ms=?9, codec=?10,
                     sample_rate=?11, bit_depth=?12, channels=?13, bitrate_kbps=?14,
                     artwork_path=?15, artwork_thumb_path=?16, replay_gain_track_db=?17,
                     replay_gain_album_db=?18, file_size=?19, mtime_secs=?20
                     WHERE id=?21",
                    params![
                        folder_id,
                        meta.title,
                        artist_id,
                        album_id,
                        genre_id,
                        meta.track_number,
                        meta.disc_number,
                        meta.year,
                        meta.duration_ms as i64,
                        meta.codec,
                        meta.sample_rate,
                        meta.bit_depth,
                        meta.channels,
                        meta.bitrate_kbps,
                        meta.artwork_path,
                        meta.artwork_thumb_path,
                        meta.replay_gain_track_db,
                        meta.replay_gain_album_db,
                        file_size,
                        mtime_secs,
                        id
                    ],
                )?;
                tx.execute("DELETE FROM tracks_fts WHERE rowid = ?1", params![id])?;
                updated += 1;
                id
            } else {
                tx.execute(
                    "INSERT INTO tracks (folder_id, path, title, artist_id, album_id, genre_id,
                     track_number, disc_number, year, duration_ms, codec, sample_rate, bit_depth,
                     channels, bitrate_kbps, artwork_path, artwork_thumb_path,
                     replay_gain_track_db, replay_gain_album_db, file_size, mtime_secs)
                     VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21)",
                    params![
                        folder_id,
                        path,
                        meta.title,
                        artist_id,
                        album_id,
                        genre_id,
                        meta.track_number,
                        meta.disc_number,
                        meta.year,
                        meta.duration_ms as i64,
                        meta.codec,
                        meta.sample_rate,
                        meta.bit_depth,
                        meta.channels,
                        meta.bitrate_kbps,
                        meta.artwork_path,
                        meta.artwork_thumb_path,
                        meta.replay_gain_track_db,
                        meta.replay_gain_album_db,
                        file_size,
                        mtime_secs,
                    ],
                )?;
                added += 1;
                tx.last_insert_rowid()
            };

            tx.execute(
                "INSERT INTO tracks_fts (rowid, title, artist_name, album_title, genre) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    track_id,
                    meta.title,
                    meta.artist,
                    meta.album,
                    meta.genre.as_deref().unwrap_or("")
                ],
            )?;
        }

        tx.commit()?;
        Ok((added, updated))
    }

    pub fn remove_tracks_by_ids(&self, ids: &[i64]) -> Result<usize, LibraryError> {
        if ids.is_empty() {
            return Ok(0);
        }
        let mut conn = self.conn.lock();
        let tx = conn.transaction()?;
        for &id in ids {
            tx.execute("DELETE FROM tracks_fts WHERE rowid = ?1", params![id])?;
            tx.execute("DELETE FROM tracks WHERE id = ?1", params![id])?;
        }
        Self::prune_orphans(&tx)?;
        tx.commit()?;
        Ok(ids.len())
    }

    fn prune_orphans(conn: &Connection) -> Result<(), LibraryError> {
        conn.execute(
            "DELETE FROM albums WHERE id NOT IN (SELECT DISTINCT album_id FROM tracks WHERE album_id IS NOT NULL)",
            [],
        )?;
        conn.execute(
            "DELETE FROM artists WHERE id NOT IN (SELECT DISTINCT artist_id FROM tracks WHERE artist_id IS NOT NULL)
             AND id NOT IN (SELECT DISTINCT artist_id FROM albums WHERE artist_id IS NOT NULL)",
            [],
        )?;
        conn.execute(
            "DELETE FROM genres WHERE id NOT IN (SELECT DISTINCT genre_id FROM tracks WHERE genre_id IS NOT NULL)",
            [],
        )?;
        Ok(())
    }

    fn get_or_create_artist(conn: &Connection, name: &str) -> Result<i64, LibraryError> {
        if let Some(id) = conn
            .query_row(
                "SELECT id FROM artists WHERE name = ?1 COLLATE NOCASE",
                params![name],
                |r| r.get(0),
            )
            .optional()?
        {
            return Ok(id);
        }
        conn.execute("INSERT INTO artists (name) VALUES (?1)", params![name])?;
        Ok(conn.last_insert_rowid())
    }

    fn get_or_create_genre(conn: &Connection, name: &str) -> Result<i64, LibraryError> {
        if let Some(id) = conn
            .query_row(
                "SELECT id FROM genres WHERE name = ?1 COLLATE NOCASE",
                params![name],
                |r| r.get(0),
            )
            .optional()?
        {
            return Ok(id);
        }
        conn.execute("INSERT INTO genres (name) VALUES (?1)", params![name])?;
        Ok(conn.last_insert_rowid())
    }

    fn get_or_create_album(
        conn: &Connection,
        title: &str,
        artist_id: i64,
        year: Option<i32>,
        genre: Option<&str>,
        artwork_path: Option<&str>,
        artwork_thumb_path: Option<&str>,
    ) -> Result<i64, LibraryError> {
        if let Some(id) = conn
            .query_row(
                "SELECT id FROM albums WHERE title = ?1 AND artist_id = ?2",
                params![title, artist_id],
                |r| r.get(0),
            )
            .optional()?
        {
            if artwork_path.is_some() {
                conn.execute(
                    "UPDATE albums SET artwork_path = COALESCE(artwork_path, ?1), artwork_thumb_path = COALESCE(artwork_thumb_path, ?2) WHERE id = ?3",
                    params![artwork_path, artwork_thumb_path, id],
                )?;
            }
            return Ok(id);
        }
        conn.execute(
            "INSERT INTO albums (title, artist_id, year, genre, artwork_path, artwork_thumb_path) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![title, artist_id, year, genre, artwork_path, artwork_thumb_path],
        )?;
        Ok(conn.last_insert_rowid())
    }

    const TRACK_SELECT: &'static str = "
        SELECT t.id, t.path, t.title, t.artist_id, COALESCE(ar.name, 'Unknown Artist'),
               t.album_id, COALESCE(al.title, 'Unknown Album'), COALESCE(alar.name, COALESCE(ar.name, 'Unknown Artist')),
               g.name, t.track_number, t.disc_number, t.year, t.duration_ms, t.codec,
               t.sample_rate, t.bit_depth, t.channels, t.bitrate_kbps,
               COALESCE(t.artwork_path, al.artwork_path),
               COALESCE(t.artwork_thumb_path, al.artwork_thumb_path),
               EXISTS(SELECT 1 FROM favorites f WHERE f.track_id = t.id),
               t.play_count, t.replay_gain_track_db, t.replay_gain_album_db
        FROM tracks t
        LEFT JOIN artists ar ON t.artist_id = ar.id
        LEFT JOIN albums al ON t.album_id = al.id
        LEFT JOIN artists alar ON al.artist_id = alar.id
        LEFT JOIN genres g ON t.genre_id = g.id
    ";

    fn map_track(r: &rusqlite::Row<'_>) -> rusqlite::Result<Track> {
        Ok(Track {
            id: r.get(0)?,
            path: r.get(1)?,
            title: r.get(2)?,
            artist_id: r.get(3)?,
            artist_name: r.get(4)?,
            album_id: r.get(5)?,
            album_title: r.get(6)?,
            album_artist_name: r.get(7)?,
            genre: r.get(8)?,
            track_number: r.get(9)?,
            disc_number: r.get(10)?,
            year: r.get(11)?,
            duration_ms: r.get::<_, i64>(12)?.max(0) as u64,
            codec: r.get(13)?,
            sample_rate: r.get(14)?,
            bit_depth: r.get(15)?,
            channels: r.get(16)?,
            bitrate_kbps: r.get(17)?,
            artwork_path: r.get(18)?,
            artwork_thumb_path: r.get(19)?,
            favorite: r.get(20)?,
            play_count: r.get(21)?,
            replay_gain_track_db: r.get(22)?,
            replay_gain_album_db: r.get(23)?,
        })
    }

    pub fn get_track(&self, id: i64) -> Result<Option<Track>, LibraryError> {
        let conn = self.conn.lock();
        let sql = format!("{} WHERE t.id = ?1", Self::TRACK_SELECT);
        Ok(conn.query_row(&sql, params![id], Self::map_track).optional()?)
    }

    pub fn get_tracks(&self, query: &TrackQuery) -> Result<Page<Track>, LibraryError> {
        let conn = self.conn.lock();
        let offset = query.offset.unwrap_or(0).max(0);
        let limit = query.limit.unwrap_or(200).clamp(1, 5000);
        let desc = query.descending.unwrap_or(false);
        let dir = if desc { "DESC" } else { "ASC" };

        let order_col = match query.sort.unwrap_or_default() {
            TrackSort::Title => "t.title COLLATE NOCASE",
            TrackSort::Artist => "ar.name COLLATE NOCASE, al.title COLLATE NOCASE, t.disc_number, t.track_number",
            TrackSort::Album => "al.title COLLATE NOCASE, t.disc_number, t.track_number",
            TrackSort::Year => "t.year",
            TrackSort::Duration => "t.duration_ms",
            TrackSort::DateAdded => "t.added_at",
            TrackSort::PlayCount => "t.play_count",
        };

        let mut where_clauses = Vec::new();
        let mut bind_params: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();

        if let Some(ref s) = query.search {
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                let fts = format_fts_query(trimmed);
                where_clauses.push("t.id IN (SELECT rowid FROM tracks_fts WHERE tracks_fts MATCH ?)".to_string());
                bind_params.push(Box::new(fts));
            }
        }
        if let Some(gid) = query.genre_id {
            where_clauses.push("t.genre_id = ?".to_string());
            bind_params.push(Box::new(gid));
        }

        let where_sql = if where_clauses.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", where_clauses.join(" AND "))
        };

        let count_sql = format!("SELECT COUNT(*) FROM tracks t {where_sql}");
        let refs: Vec<&dyn rusqlite::ToSql> = bind_params.iter().map(|b| b.as_ref()).collect();
        let total: i64 = conn.query_row(&count_sql, refs.as_slice(), |r| r.get(0))?;

        let list_sql = format!(
            "{} {where_sql} ORDER BY {order_col} {dir} LIMIT ? OFFSET ?",
            Self::TRACK_SELECT
        );
        bind_params.push(Box::new(limit));
        bind_params.push(Box::new(offset));
        let refs2: Vec<&dyn rusqlite::ToSql> = bind_params.iter().map(|b| b.as_ref()).collect();
        let mut stmt = conn.prepare(&list_sql)?;
        let items = stmt
            .query_map(refs2.as_slice(), Self::map_track)?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(Page {
            items,
            total,
            offset,
        })
    }

    pub fn get_albums(&self, sort: AlbumSort, search: Option<&str>) -> Result<Vec<Album>, LibraryError> {
        let conn = self.conn.lock();
        let order = match sort {
            AlbumSort::Title => "al.title COLLATE NOCASE ASC",
            AlbumSort::Artist => "ar.name COLLATE NOCASE ASC, al.year ASC",
            AlbumSort::Year => "al.year DESC, al.title COLLATE NOCASE ASC",
            AlbumSort::DateAdded => "al.added_at DESC",
        };
        let search_filter = search
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(|s| format!("%{s}%"));

        let sql = format!(
            "SELECT al.id, al.title, al.artist_id, COALESCE(ar.name, 'Unknown Artist'),
                    al.year, al.genre,
                    (SELECT COUNT(*) FROM tracks t WHERE t.album_id = al.id),
                    (SELECT COALESCE(SUM(t.duration_ms), 0) FROM tracks t WHERE t.album_id = al.id),
                    al.artwork_path, al.artwork_thumb_path
             FROM albums al
             LEFT JOIN artists ar ON al.artist_id = ar.id
             {}
             ORDER BY {order}",
            if search_filter.is_some() {
                "WHERE al.title LIKE ?1 OR ar.name LIKE ?1"
            } else {
                ""
            }
        );

        let mut stmt = conn.prepare(&sql)?;
        let rows = if let Some(ref pat) = search_filter {
            stmt.query_map(params![pat], Self::map_album)?
                .collect::<Result<Vec<_>, _>>()?
        } else {
            stmt.query_map([], Self::map_album)?
                .collect::<Result<Vec<_>, _>>()?
        };
        Ok(rows)
    }

    fn map_album(r: &rusqlite::Row<'_>) -> rusqlite::Result<Album> {
        Ok(Album {
            id: r.get(0)?,
            title: r.get(1)?,
            artist_id: r.get(2)?,
            artist_name: r.get(3)?,
            year: r.get(4)?,
            genre: r.get(5)?,
            track_count: r.get(6)?,
            duration_ms: r.get::<_, i64>(7)?.max(0) as u64,
            artwork_path: r.get(8)?,
            artwork_thumb_path: r.get(9)?,
        })
    }

    pub fn get_album(&self, id: i64) -> Result<AlbumDetail, LibraryError> {
        let conn = self.conn.lock();
        let album = conn
            .query_row(
                "SELECT al.id, al.title, al.artist_id, COALESCE(ar.name, 'Unknown Artist'),
                        al.year, al.genre,
                        (SELECT COUNT(*) FROM tracks t WHERE t.album_id = al.id),
                        (SELECT COALESCE(SUM(t.duration_ms), 0) FROM tracks t WHERE t.album_id = al.id),
                        al.artwork_path, al.artwork_thumb_path
                 FROM albums al
                 LEFT JOIN artists ar ON al.artist_id = ar.id
                 WHERE al.id = ?1",
                params![id],
                Self::map_album,
            )
            .optional()?
            .ok_or_else(|| LibraryError::NotFound(format!("Album {id}")))?;

        let sql = format!(
            "{} WHERE t.album_id = ?1 ORDER BY COALESCE(t.disc_number, 1) ASC, COALESCE(t.track_number, 9999) ASC, t.title COLLATE NOCASE ASC",
            Self::TRACK_SELECT
        );
        let mut stmt = conn.prepare(&sql)?;
        let tracks = stmt
            .query_map(params![id], Self::map_track)?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(AlbumDetail { album, tracks })
    }

    pub fn get_artists(&self, search: Option<&str>) -> Result<Vec<Artist>, LibraryError> {
        let conn = self.conn.lock();
        let pat = search
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(|s| format!("%{s}%"));

        let sql = format!(
            "SELECT ar.id, ar.name,
                    (SELECT COUNT(*) FROM albums al WHERE al.artist_id = ar.id),
                    (SELECT COUNT(*) FROM tracks t WHERE t.artist_id = ar.id),
                    (SELECT al.artwork_thumb_path FROM albums al WHERE al.artist_id = ar.id AND al.artwork_thumb_path IS NOT NULL LIMIT 1)
             FROM artists ar
             {}
             ORDER BY ar.name COLLATE NOCASE ASC",
            if pat.is_some() { "WHERE ar.name LIKE ?1" } else { "" }
        );
        let mut stmt = conn.prepare(&sql)?;
        let rows = if let Some(ref p) = pat {
            stmt.query_map(params![p], Self::map_artist)?
                .collect::<Result<Vec<_>, _>>()?
        } else {
            stmt.query_map([], Self::map_artist)?
                .collect::<Result<Vec<_>, _>>()?
        };
        Ok(rows)
    }

    fn map_artist(r: &rusqlite::Row<'_>) -> rusqlite::Result<Artist> {
        Ok(Artist {
            id: r.get(0)?,
            name: r.get(1)?,
            album_count: r.get(2)?,
            track_count: r.get(3)?,
            artwork_thumb_path: r.get(4)?,
        })
    }

    pub fn get_artist(&self, id: i64) -> Result<ArtistDetail, LibraryError> {
        let conn = self.conn.lock();
        let artist = conn
            .query_row(
                "SELECT ar.id, ar.name,
                        (SELECT COUNT(*) FROM albums al WHERE al.artist_id = ar.id),
                        (SELECT COUNT(*) FROM tracks t WHERE t.artist_id = ar.id),
                        (SELECT al.artwork_thumb_path FROM albums al WHERE al.artist_id = ar.id AND al.artwork_thumb_path IS NOT NULL LIMIT 1)
                 FROM artists ar WHERE ar.id = ?1",
                params![id],
                Self::map_artist,
            )
            .optional()?
            .ok_or_else(|| LibraryError::NotFound(format!("Artist {id}")))?;

        let mut alb_stmt = conn.prepare(
            "SELECT al.id, al.title, al.artist_id, COALESCE(ar.name, 'Unknown Artist'),
                    al.year, al.genre,
                    (SELECT COUNT(*) FROM tracks t WHERE t.album_id = al.id),
                    (SELECT COALESCE(SUM(t.duration_ms), 0) FROM tracks t WHERE t.album_id = al.id),
                    al.artwork_path, al.artwork_thumb_path
             FROM albums al
             LEFT JOIN artists ar ON al.artist_id = ar.id
             WHERE al.artist_id = ?1
             ORDER BY al.year DESC, al.title COLLATE NOCASE ASC",
        )?;
        let albums = alb_stmt
            .query_map(params![id], Self::map_album)?
            .collect::<Result<Vec<_>, _>>()?;

        let trk_sql = format!(
            "{} WHERE t.artist_id = ?1 ORDER BY al.year DESC, al.title COLLATE NOCASE ASC, COALESCE(t.disc_number,1), COALESCE(t.track_number,9999)",
            Self::TRACK_SELECT
        );
        let mut trk_stmt = conn.prepare(&trk_sql)?;
        let tracks = trk_stmt
            .query_map(params![id], Self::map_track)?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(ArtistDetail {
            artist,
            albums,
            tracks,
        })
    }

    pub fn get_genres(&self) -> Result<Vec<Genre>, LibraryError> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT g.id, g.name, (SELECT COUNT(*) FROM tracks t WHERE t.genre_id = g.id) AS cnt
             FROM genres g ORDER BY cnt DESC, g.name COLLATE NOCASE ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(Genre {
                id: r.get(0)?,
                name: r.get(1)?,
                track_count: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn search_library(&self, query: &str, limit: i64) -> Result<SearchResults, LibraryError> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok(SearchResults {
                tracks: vec![],
                albums: vec![],
                artists: vec![],
            });
        }
        let tracks = self
            .get_tracks(&TrackQuery {
                search: Some(trimmed.to_string()),
                limit: Some(limit),
                ..Default::default()
            })?
            .items;
        let mut albums = self.get_albums(AlbumSort::Title, Some(trimmed))?;
        albums.truncate(limit as usize);
        let mut artists = self.get_artists(Some(trimmed))?;
        artists.truncate(limit as usize);

        Ok(SearchResults {
            tracks,
            albums,
            artists,
        })
    }

    pub fn get_stats(&self) -> Result<LibraryStats, LibraryError> {
        let conn = self.conn.lock();
        Ok(LibraryStats {
            track_count: conn.query_row("SELECT COUNT(*) FROM tracks", [], |r| r.get(0))?,
            album_count: conn.query_row("SELECT COUNT(*) FROM albums", [], |r| r.get(0))?,
            artist_count: conn.query_row("SELECT COUNT(*) FROM artists", [], |r| r.get(0))?,
            genre_count: conn.query_row("SELECT COUNT(*) FROM genres", [], |r| r.get(0))?,
            total_duration_ms: conn
                .query_row("SELECT COALESCE(SUM(duration_ms), 0) FROM tracks", [], |r| {
                    r.get::<_, i64>(0)
                })?
                .max(0) as u64,
            folder_count: conn.query_row("SELECT COUNT(*) FROM library_folders", [], |r| r.get(0))?,
        })
    }

    pub fn get_overview(&self) -> Result<LibraryOverview, LibraryError> {
        let stats = self.get_stats()?;
        let folders = self.get_folders()?;
        let mut recently_added = self.get_albums(AlbumSort::DateAdded, None)?;
        recently_added.truncate(12);

        let mut seen_recent = std::collections::HashSet::new();
        let recently_played = self
            .get_history(36)?
            .into_iter()
            .map(|h| h.track)
            .filter(|t| seen_recent.insert(t.id))
            .take(12)
            .collect();

        let most_played = self
            .get_tracks(&TrackQuery {
                sort: Some(TrackSort::PlayCount),
                descending: Some(true),
                limit: Some(12),
                ..Default::default()
            })?
            .items
            .into_iter()
            .filter(|t| t.play_count > 0)
            .collect();

        Ok(LibraryOverview {
            stats,
            folders,
            recently_added,
            recently_played,
            most_played,
        })
    }

    pub fn toggle_favorite(&self, track_id: i64) -> Result<bool, LibraryError> {
        let conn = self.conn.lock();
        let exists: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM favorites WHERE track_id = ?1)",
            params![track_id],
            |r| r.get(0),
        )?;
        if exists {
            conn.execute("DELETE FROM favorites WHERE track_id = ?1", params![track_id])?;
            Ok(false)
        } else {
            conn.execute(
                "INSERT INTO favorites (track_id) VALUES (?1)",
                params![track_id],
            )?;
            Ok(true)
        }
    }

    pub fn get_favorites(&self) -> Result<Vec<Track>, LibraryError> {
        let conn = self.conn.lock();
        let sql = format!(
            "{} INNER JOIN favorites fav ON fav.track_id = t.id ORDER BY fav.added_at DESC",
            Self::TRACK_SELECT
        );
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt
            .query_map([], Self::map_track)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn record_play(&self, track_id: i64) -> Result<(), LibraryError> {
        let conn = self.conn.lock();
        conn.execute(
            "UPDATE tracks SET play_count = play_count + 1 WHERE id = ?1",
            params![track_id],
        )?;
        conn.execute(
            "INSERT INTO playback_history (track_id) VALUES (?1)",
            params![track_id],
        )?;
        Ok(())
    }

    pub fn get_history(&self, limit: i64) -> Result<Vec<HistoryEntry>, LibraryError> {
        let conn = self.conn.lock();
        let sql = format!(
            "SELECT h.played_at, t.id, t.path, t.title, t.artist_id, COALESCE(ar.name, 'Unknown Artist'),
                    t.album_id, COALESCE(al.title, 'Unknown Album'), COALESCE(alar.name, COALESCE(ar.name, 'Unknown Artist')),
                    g.name, t.track_number, t.disc_number, t.year, t.duration_ms, t.codec,
                    t.sample_rate, t.bit_depth, t.channels, t.bitrate_kbps,
                    COALESCE(t.artwork_path, al.artwork_path),
                    COALESCE(t.artwork_thumb_path, al.artwork_thumb_path),
                    EXISTS(SELECT 1 FROM favorites f WHERE f.track_id = t.id),
                    t.play_count, t.replay_gain_track_db, t.replay_gain_album_db
             FROM playback_history h
             INNER JOIN tracks t ON h.track_id = t.id
             LEFT JOIN artists ar ON t.artist_id = ar.id
             LEFT JOIN albums al ON t.album_id = al.id
             LEFT JOIN artists alar ON al.artist_id = alar.id
             LEFT JOIN genres g ON t.genre_id = g.id
             ORDER BY h.played_at DESC, h.id DESC
             LIMIT ?1"
        );
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(params![limit.clamp(1, 500)], |r| {
            let played_at: String = r.get(0)?;
            let track = Track {
                id: r.get(1)?,
                path: r.get(2)?,
                title: r.get(3)?,
                artist_id: r.get(4)?,
                artist_name: r.get(5)?,
                album_id: r.get(6)?,
                album_title: r.get(7)?,
                album_artist_name: r.get(8)?,
                genre: r.get(9)?,
                track_number: r.get(10)?,
                disc_number: r.get(11)?,
                year: r.get(12)?,
                duration_ms: r.get::<_, i64>(13)?.max(0) as u64,
                codec: r.get(14)?,
                sample_rate: r.get(15)?,
                bit_depth: r.get(16)?,
                channels: r.get(17)?,
                bitrate_kbps: r.get(18)?,
                artwork_path: r.get(19)?,
                artwork_thumb_path: r.get(20)?,
                favorite: r.get(21)?,
                play_count: r.get(22)?,
                replay_gain_track_db: r.get(23)?,
                replay_gain_album_db: r.get(24)?,
            };
            Ok(HistoryEntry { track, played_at })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn get_playlists(&self) -> Result<Vec<Playlist>, LibraryError> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT p.id, p.name,
                    (SELECT COUNT(*) FROM playlist_items pi WHERE pi.playlist_id = p.id),
                    (SELECT COALESCE(SUM(CASE WHEN pi.source_type = 'local' THEN COALESCE(t.duration_ms, 0) ELSE pi.yt_duration_ms END), 0)
                     FROM playlist_items pi LEFT JOIN tracks t ON pi.track_id = t.id WHERE pi.playlist_id = p.id),
                    p.created_at, p.updated_at
             FROM playlists p ORDER BY p.updated_at DESC, p.name COLLATE NOCASE ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(Playlist {
                id: r.get(0)?,
                name: r.get(1)?,
                track_count: r.get(2)?,
                duration_ms: r.get::<_, i64>(3)?.max(0) as u64,
                created_at: r.get(4)?,
                updated_at: r.get(5)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn create_playlist(&self, name: &str) -> Result<Playlist, LibraryError> {
        let conn = self.conn.lock();
        conn.execute("INSERT INTO playlists (name) VALUES (?1)", params![name.trim()])?;
        let id = conn.last_insert_rowid();
        let pl = conn.query_row(
            "SELECT id, name, 0, 0, created_at, updated_at FROM playlists WHERE id = ?1",
            params![id],
            |r| {
                Ok(Playlist {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    track_count: r.get(2)?,
                    duration_ms: r.get::<_, i64>(3)? as u64,
                    created_at: r.get(4)?,
                    updated_at: r.get(5)?,
                })
            },
        )?;
        Ok(pl)
    }

    pub fn rename_playlist(&self, id: i64, name: &str) -> Result<(), LibraryError> {
        let conn = self.conn.lock();
        conn.execute(
            "UPDATE playlists SET name = ?1, updated_at = datetime('now') WHERE id = ?2",
            params![name.trim(), id],
        )?;
        Ok(())
    }

    pub fn delete_playlist(&self, id: i64) -> Result<(), LibraryError> {
        let conn = self.conn.lock();
        conn.execute("DELETE FROM playlists WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn get_playlist_tracks(&self, id: i64) -> Result<Vec<Track>, LibraryError> {
        let conn = self.conn.lock();
        let sql = format!(
            "{} INNER JOIN playlist_items pi ON pi.track_id = t.id WHERE pi.playlist_id = ?1 AND pi.source_type = 'local' ORDER BY pi.position ASC",
            Self::TRACK_SELECT
        );
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt
            .query_map(params![id], Self::map_track)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn get_playlist_items(&self, id: i64) -> Result<Vec<PlaylistItem>, LibraryError> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT pi.id, pi.playlist_id, pi.position, pi.source_type, pi.track_id,
                    pi.yt_video_id, pi.yt_title, pi.yt_artist, pi.yt_album, pi.yt_duration_ms, pi.yt_thumbnail_url
             FROM playlist_items pi
             WHERE pi.playlist_id = ?1
             ORDER BY pi.position ASC",
        )?;
        let raw_rows: Vec<(i64, i64, i64, String, Option<i64>, Option<String>, Option<String>, Option<String>, Option<String>, i64, Option<String>)> =
            stmt.query_map(params![id], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                    r.get(9)?,
                    r.get(10)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        drop(stmt);

        let track_sql = format!("{} WHERE t.id = ?1", Self::TRACK_SELECT);
        let mut items = Vec::with_capacity(raw_rows.len());
        for (item_id, playlist_id, position, source_type, track_id, vid, title, artist, album, dur, thumb) in raw_rows {
            if source_type == "local" {
                if let Some(tid) = track_id {
                    if let Some(t) = conn.query_row(&track_sql, params![tid], Self::map_track).optional()? {
                        items.push(PlaylistItem {
                            id: item_id,
                            playlist_id,
                            position,
                            source_type,
                            track: Some(t),
                            youtube: None,
                        });
                    }
                }
            } else if source_type == "youtube" {
                if let Some(video_id) = vid {
                    items.push(PlaylistItem {
                        id: item_id,
                        playlist_id,
                        position,
                        source_type,
                        track: None,
                        youtube: Some(YoutubePlaylistTrack {
                            video_id,
                            title: title.unwrap_or_else(|| "Unknown".into()),
                            artist: artist.unwrap_or_else(|| "YouTube Music".into()),
                            album: album.unwrap_or_default(),
                            duration_ms: dur.max(0) as u64,
                            thumbnail_url: thumb,
                        }),
                    });
                }
            }
        }
        Ok(items)
    }

    pub fn add_to_playlist(&self, playlist_id: i64, track_ids: &[i64]) -> Result<(), LibraryError> {
        if track_ids.is_empty() {
            return Ok(());
        }
        let mut conn = self.conn.lock();
        let tx = conn.transaction()?;
        let mut next_pos: i64 = tx.query_row(
            "SELECT COALESCE(MAX(position) + 1, 0) FROM playlist_items WHERE playlist_id = ?1",
            params![playlist_id],
            |r| r.get(0),
        )?;
        for &tid in track_ids {
            tx.execute(
                "INSERT INTO playlist_items (playlist_id, position, source_type, track_id) VALUES (?1, ?2, 'local', ?3)",
                params![playlist_id, next_pos, tid],
            )?;
            next_pos += 1;
        }
        tx.execute(
            "UPDATE playlists SET updated_at = datetime('now') WHERE id = ?1",
            params![playlist_id],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn add_youtube_to_playlist(
        &self,
        playlist_id: i64,
        yt: &YoutubePlaylistTrack,
    ) -> Result<(), LibraryError> {
        let mut conn = self.conn.lock();
        let tx = conn.transaction()?;
        let next_pos: i64 = tx.query_row(
            "SELECT COALESCE(MAX(position) + 1, 0) FROM playlist_items WHERE playlist_id = ?1",
            params![playlist_id],
            |r| r.get(0),
        )?;
        tx.execute(
            "INSERT INTO playlist_items (playlist_id, position, source_type, yt_video_id, yt_title, yt_artist, yt_album, yt_duration_ms, yt_thumbnail_url)
             VALUES (?1, ?2, 'youtube', ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                playlist_id,
                next_pos,
                yt.video_id,
                yt.title,
                yt.artist,
                yt.album,
                yt.duration_ms as i64,
                yt.thumbnail_url,
            ],
        )?;
        tx.execute(
            "UPDATE playlists SET updated_at = datetime('now') WHERE id = ?1",
            params![playlist_id],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn remove_from_playlist(&self, playlist_id: i64, position: i64) -> Result<(), LibraryError> {
        let mut conn = self.conn.lock();
        let tx = conn.transaction()?;
        tx.execute(
            "DELETE FROM playlist_items WHERE playlist_id = ?1 AND position = ?2",
            params![playlist_id, position],
        )?;
        Self::compact_playlist_positions(&tx, playlist_id)?;
        tx.execute(
            "UPDATE playlists SET updated_at = datetime('now') WHERE id = ?1",
            params![playlist_id],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn move_playlist_track(
        &self,
        playlist_id: i64,
        from: usize,
        to: usize,
    ) -> Result<(), LibraryError> {
        let mut conn = self.conn.lock();
        let tx = conn.transaction()?;
        let mut ids: Vec<i64> = {
            let mut stmt = tx.prepare(
                "SELECT id FROM playlist_items WHERE playlist_id = ?1 ORDER BY position ASC",
            )?;
            let rows = stmt
                .query_map(params![playlist_id], |r| r.get(0))?
                .collect::<Result<Vec<_>, _>>()?;
            rows
        };
        if from < ids.len() && to < ids.len() && from != to {
            let item = ids.remove(from);
            ids.insert(to, item);
            for (idx, row_id) in ids.iter().enumerate() {
                tx.execute(
                    "UPDATE playlist_items SET position = ?1 WHERE id = ?2",
                    params![idx as i64, row_id],
                )?;
            }
            tx.execute(
                "UPDATE playlists SET updated_at = datetime('now') WHERE id = ?1",
                params![playlist_id],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    fn compact_playlist_positions(conn: &Connection, playlist_id: i64) -> Result<(), LibraryError> {
        let mut stmt = conn.prepare(
            "SELECT id FROM playlist_items WHERE playlist_id = ?1 ORDER BY position ASC",
        )?;
        let ids: Vec<i64> = stmt
            .query_map(params![playlist_id], |r| r.get(0))?
            .collect::<Result<Vec<_>, _>>()?;
        drop(stmt);
        for (idx, row_id) in ids.iter().enumerate() {
            conn.execute(
                "UPDATE playlist_items SET position = ?1 WHERE id = ?2",
                params![idx as i64, row_id],
            )?;
        }
        Ok(())
    }

    pub fn get_settings(&self) -> Result<AppSettings, LibraryError> {
        let conn = self.conn.lock();
        let raw: Option<String> = conn
            .query_row(
                "SELECT value FROM app_settings WHERE key = 'app_settings'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        match raw {
            Some(json) => Ok(serde_json::from_str(&json).unwrap_or_default()),
            None => Ok(AppSettings::default()),
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), LibraryError> {
        let conn = self.conn.lock();
        let json = serde_json::to_string(settings)?;
        conn.execute(
            "INSERT INTO app_settings (key, value) VALUES ('app_settings', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![json],
        )?;
        Ok(())
    }
}

fn format_fts_query(raw: &str) -> String {
    raw.split_whitespace()
        .map(|tok| {
            let clean: String = tok.chars().filter(|c| c.is_alphanumeric() || *c == '_').collect();
            if clean.is_empty() {
                String::new()
            } else {
                format!("{clean}*")
            }
        })
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}
