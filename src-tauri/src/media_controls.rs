use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;

use mikify_library::Track;
use parking_lot::Mutex;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, PlatformConfig};
use tauri::{AppHandle, Emitter, Manager};

use crate::state::AppState;

static COVER_PORT: OnceLock<u16> = OnceLock::new();
static CURRENT_COVER_PATH: Mutex<Option<PathBuf>> = Mutex::new(None);
static COVER_GEN: AtomicU64 = AtomicU64::new(1);

// 1x1 dark PNG fallback so Windows SMTC clears stale thumbnails when a track has no artwork
const EMPTY_PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
    0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x08, 0xD7, 0x63, 0x60, 0x60, 0x60, 0x00,
    0x00, 0x00, 0x04, 0x00, 0x01, 0x27, 0x34, 0x27, 0x0A, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E,
    0x44, 0xAE, 0x42, 0x60, 0x82,
];

fn ensure_cover_server() -> Option<u16> {
    if let Some(&port) = COVER_PORT.get() {
        return Some(port);
    }
    let listener = TcpListener::bind("127.0.0.1:0").ok()?;
    let port = listener.local_addr().ok()?.port();
    let _ = COVER_PORT.set(port);
    std::thread::Builder::new()
        .name("mikify-smtc-cover".into())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut stream = stream;
                let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(1)));
                let mut req_buf = [0u8; 512];
                let _ = stream.read(&mut req_buf);

                let path_opt = CURRENT_COVER_PATH.lock().clone();
                let (bytes, mime) = match path_opt.as_deref().and_then(|p| std::fs::read(p).ok().map(|b| (b, p.to_path_buf()))) {
                    Some((b, p)) => {
                        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
                        let m = match ext.as_str() {
                            "png" => "image/png",
                            "webp" => "image/webp",
                            _ => "image/jpeg",
                        };
                        (b, m)
                    }
                    None => (EMPTY_PNG.to_vec(), "image/png"),
                };
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
                    bytes.len()
                );
                let _ = stream.write_all(header.as_bytes());
                let _ = stream.write_all(&bytes);
                let _ = stream.flush();
            }
        })
        .ok()?;
    Some(port)
}

fn resolve_cover_url(path: Option<&str>) -> Option<String> {
    if let Some(p) = path {
        if p.starts_with("http://") || p.starts_with("https://") {
            return Some(p.to_string());
        }
        let local_path = p.strip_prefix("file:///").unwrap_or(p);
        if Path::new(local_path).is_file() {
            *CURRENT_COVER_PATH.lock() = Some(PathBuf::from(local_path));
            let gen = COVER_GEN.fetch_add(1, Ordering::Relaxed);
            if let Some(port) = ensure_cover_server() {
                return Some(format!("http://127.0.0.1:{port}/cover/{gen}.jpg"));
            }
        }
    }
    *CURRENT_COVER_PATH.lock() = None;
    let gen = COVER_GEN.fetch_add(1, Ordering::Relaxed);
    ensure_cover_server().map(|port| format!("http://127.0.0.1:{port}/cover/empty-{gen}.png"))
}

pub fn init_media_controls(app: &AppHandle) -> Option<MediaControls> {
    let win = app.get_webview_window("main")?;
    let handle = win.window_handle().ok()?;
    let hwnd = match handle.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get() as *mut std::ffi::c_void),
        _ => None,
    };

    let config = PlatformConfig {
        dbus_name: "mikify",
        display_name: "Mikify",
        hwnd,
    };

    let mut controls = MediaControls::new(config).ok()?;
    let app_handle = app.clone();
    controls
        .attach(move |event: MediaControlEvent| {
            let action = match event {
                MediaControlEvent::Play => Some("play"),
                MediaControlEvent::Pause => Some("pause"),
                MediaControlEvent::Toggle => Some("toggle"),
                MediaControlEvent::Next => Some("next"),
                MediaControlEvent::Previous => Some("prev"),
                MediaControlEvent::Stop => Some("pause"),
                _ => None,
            };
            if let Some(act) = action {
                let _ = app_handle.emit("media_control_action", act);
            }
        })
        .ok()?;

    Some(controls)
}

pub fn update_smtc_metadata(state: &AppState, track: Option<&Track>) {
    let mut guard = state.media_controls.lock();
    if let Some(ref mut controls) = *guard {
        if let Some(t) = track {
            let cover = resolve_cover_url(
                t.artwork_path
                    .as_deref()
                    .or(t.artwork_thumb_path.as_deref()),
            );
            if controls
                .set_metadata(MediaMetadata {
                    title: Some(&t.title),
                    artist: Some(&t.artist_name),
                    album: Some(&t.album_title),
                    duration: Some(std::time::Duration::from_millis(t.duration_ms)),
                    cover_url: cover.as_deref(),
                })
                .is_err()
            {
                let _ = controls.set_metadata(MediaMetadata {
                    title: Some(&t.title),
                    artist: Some(&t.artist_name),
                    album: Some(&t.album_title),
                    duration: Some(std::time::Duration::from_millis(t.duration_ms)),
                    cover_url: None,
                });
            }
            let _ = controls.set_playback(MediaPlayback::Playing { progress: None });
        } else {
            let _ = controls.set_playback(MediaPlayback::Stopped);
        }
    }
}

pub fn update_smtc_custom(
    state: &AppState,
    title: Option<&str>,
    artist: Option<&str>,
    album: Option<&str>,
    cover_url: Option<&str>,
    is_playing: bool,
    duration_ms: Option<u64>,
) {
    let mut guard = state.media_controls.lock();
    if let Some(ref mut controls) = *guard {
        if let Some(t) = title {
            let cover = resolve_cover_url(cover_url);
            if controls
                .set_metadata(MediaMetadata {
                    title: Some(t),
                    artist,
                    album,
                    duration: duration_ms.map(std::time::Duration::from_millis),
                    cover_url: cover.as_deref(),
                })
                .is_err()
            {
                let _ = controls.set_metadata(MediaMetadata {
                    title: Some(t),
                    artist,
                    album,
                    duration: duration_ms.map(std::time::Duration::from_millis),
                    cover_url: None,
                });
            }
            if is_playing {
                let _ = controls.set_playback(MediaPlayback::Playing { progress: None });
            } else {
                let _ = controls.set_playback(MediaPlayback::Paused { progress: None });
            }
        } else {
            let _ = controls.set_playback(MediaPlayback::Stopped);
        }
    }
}
