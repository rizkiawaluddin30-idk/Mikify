use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct YoutubeTrack {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_text: String,
    pub duration_ms: u64,
    pub thumbnail_url: Option<String>,
}

#[tauri::command]
pub async fn youtube_search(
    query: String,
    api_key: Option<String>,
) -> Result<Vec<YoutubeTrack>, String> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }

    if let Some(key) = api_key.as_deref().map(str::trim).filter(|k| !k.is_empty()) {
        return search_data_api_v3(q, key).await;
    }

    search_ytm_public(q).await
}

fn build_http_client(ua: Option<&str>) -> Result<reqwest::Client, String> {
    let certs: Vec<reqwest::Certificate> = webpki_root_certs::TLS_SERVER_ROOT_CERTS
        .iter()
        .filter_map(|der| reqwest::Certificate::from_der(der.as_ref()).ok())
        .collect();
    let mut builder = reqwest::Client::builder()
        .tls_certs_only(certs)
        .connect_timeout(std::time::Duration::from_secs(10))
        .timeout(std::time::Duration::from_secs(15));
    if let Some(u) = ua {
        builder = builder.user_agent(u);
    }
    builder.build().map_err(|e| e.to_string())
}

async fn search_data_api_v3(query: &str, api_key: &str) -> Result<Vec<YoutubeTrack>, String> {
    let url = reqwest::Url::parse_with_params(
        "https://www.googleapis.com/youtube/v3/search",
        &[
            ("part", "snippet"),
            ("type", "video"),
            ("videoCategoryId", "10"),
            ("maxResults", "25"),
            ("q", query),
            ("key", api_key),
        ],
    )
    .map_err(|e| e.to_string())?;
    let client = build_http_client(None)?;
    let res = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("YouTube API request failed: {e}"))?;

    if !res.status().is_success() {
        let status = res.status();
        let txt = res.text().await.unwrap_or_default();
        return Err(format!("YouTube Data API {status}: {txt}"));
    }

    let body: Value = res.json().await.map_err(|e| e.to_string())?;
    let mut tracks = Vec::new();
    if let Some(items) = body.get("items").and_then(|v| v.as_array()) {
        for item in items {
            let Some(video_id) = item.pointer("/id/videoId").and_then(|v| v.as_str()) else {
                continue;
            };
            let title = item
                .pointer("/snippet/title")
                .and_then(|v| v.as_str())
                .unwrap_or("Unknown Title")
                .to_string();
            let artist = item
                .pointer("/snippet/channelTitle")
                .and_then(|v| v.as_str())
                .unwrap_or("YouTube Music")
                .to_string();
            let thumb = item
                .pointer("/snippet/thumbnails/high/url")
                .or_else(|| item.pointer("/snippet/thumbnails/medium/url"))
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());

            tracks.push(YoutubeTrack {
                video_id: video_id.to_string(),
                title,
                artist,
                album: "YouTube Music".to_string(),
                duration_text: String::new(),
                duration_ms: 0,
                thumbnail_url: thumb,
            });
        }
    }
    Ok(tracks)
}

async fn search_ytm_public(query: &str) -> Result<Vec<YoutubeTrack>, String> {
    let client = build_http_client(Some(
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
    ))?;

    let payload = json!({
        "context": {
            "client": {
                "clientName": "WEB_REMIX",
                "clientVersion": "1.20241118.01.00",
                "hl": "en",
                "gl": "US"
            }
        },
        "query": query
    });

    let res = client
        .post("https://music.youtube.com/youtubei/v1/search?prettyPrint=false")
        .header("Origin", "https://music.youtube.com")
        .header("Referer", "https://music.youtube.com/")
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("YouTube Music search failed: {e}"))?;

    if !res.status().is_success() {
        return Err(format!("YouTube Music search returned {}", res.status()));
    }

    let root: Value = res.json().await.map_err(|e| e.to_string())?;
    let mut tracks = Vec::new();
    collect_ytm_songs(&root, &mut tracks);
    Ok(tracks)
}

fn collect_ytm_songs(val: &Value, out: &mut Vec<YoutubeTrack>) {
    if out.len() >= 30 {
        return;
    }
    match val {
        Value::Object(map) => {
            if let Some(card) = map.get("musicCardShelfRenderer") {
                if let Some(track) = parse_ytm_card(card) {
                    if !out.iter().any(|t| t.video_id == track.video_id) {
                        out.push(track);
                    }
                }
            }
            if let Some(renderer) = map.get("musicResponsiveListItemRenderer") {
                if let Some(track) = parse_ytm_renderer(renderer) {
                    if !out.iter().any(|t| t.video_id == track.video_id) {
                        out.push(track);
                    }
                }
            }
            for v in map.values() {
                collect_ytm_songs(v, out);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                collect_ytm_songs(v, out);
            }
        }
        _ => {}
    }
}

fn parse_ytm_card(c: &Value) -> Option<YoutubeTrack> {
    let video_id = c
        .pointer("/onTap/watchEndpoint/videoId")
        .or_else(|| c.pointer("/title/runs/0/navigationEndpoint/watchEndpoint/videoId"))
        .and_then(|v| v.as_str())?
        .to_string();
    let title = c
        .pointer("/title/runs/0/text")
        .and_then(|v| v.as_str())
        .unwrap_or("Unknown")
        .to_string();
    let artist = c
        .pointer("/subtitle/runs/0/text")
        .and_then(|v| v.as_str())
        .unwrap_or("YouTube Music")
        .to_string();
    let thumbnail_url = c
        .pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.last())
        .and_then(|t| t.get("url"))
        .and_then(|u| u.as_str())
        .map(|s| s.to_string())
        .or_else(|| Some(format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg")));
    Some(YoutubeTrack {
        video_id,
        title,
        artist,
        album: "Top Result".to_string(),
        duration_text: String::new(),
        duration_ms: 0,
        thumbnail_url,
    })
}

fn parse_ytm_renderer(r: &Value) -> Option<YoutubeTrack> {
    let video_id = r
        .pointer("/playlistItemData/videoId")
        .or_else(|| r.pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId"))
        .and_then(|v| v.as_str())?
        .to_string();

    let title = r
        .pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text/runs/0/text")
        .and_then(|v| v.as_str())
        .unwrap_or("Unknown")
        .to_string();

    let mut artist = String::new();
    let mut album = String::new();
    let mut duration_text = String::new();

    if let Some(runs) = r
        .pointer("/flexColumns/1/musicResponsiveListItemFlexColumnRenderer/text/runs")
        .and_then(|v| v.as_array())
    {
        let parts: Vec<&str> = runs
            .iter()
            .filter_map(|run| run.get("text").and_then(|t| t.as_str()))
            .map(str::trim)
            .filter(|s| !s.is_empty() && *s != "•" && *s != "·")
            .collect();

        if let Some(first) = parts.first() {
            artist = (*first).to_string();
        }
        if parts.len() >= 2 {
            let last = *parts.last().unwrap();
            if last.contains(':') && last.chars().all(|c| c.is_ascii_digit() || c == ':') {
                duration_text = last.to_string();
                if parts.len() >= 3 {
                    album = parts[1].to_string();
                }
            } else {
                album = parts[1].to_string();
            }
        }
    }

    if artist.is_empty() {
        artist = "YouTube Music".to_string();
    }

    let duration_ms = parse_duration_ms(&duration_text);
    let thumbnail_url = r
        .pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.last())
        .and_then(|t| t.get("url"))
        .and_then(|u| u.as_str())
        .map(|s| s.to_string())
        .or_else(|| Some(format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg")));

    Some(YoutubeTrack {
        video_id,
        title,
        artist,
        album,
        duration_text,
        duration_ms,
        thumbnail_url,
    })
}

fn parse_duration_ms(text: &str) -> u64 {
    let parts: Vec<u64> = text
        .split(':')
        .filter_map(|p| p.trim().parse::<u64>().ok())
        .collect();
    match parts.as_slice() {
        [m, s] => (m * 60 + s) * 1000,
        [h, m, s] => (h * 3600 + m * 60 + s) * 1000,
        _ => 0,
    }
}
