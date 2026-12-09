//! Invidious as the playlist source: no Google account involved.
//!
//! The playlists live in an Invidious user account (IDs start with `IV`).
//! Every call goes to `/api/v1/auth/...` with a Bearer token generated in that
//! account (`/authorize_token`), scopes `GET:playlists*`, `POST:playlists*`
//! and `DELETE:playlists*`. The token is a secret: it comes from an
//! environment variable or a file, never from config.toml.
//!
//! API read from the Invidious source (routes/api/v1/authenticated.cr,
//! misc.cr, playlists/playlists.cr) on 2026-12-09:
//! - a playlist answers with at most 100 videos; `index=N` starts at N, and the
//!   server backs up to 50 positions before N, so pages overlap: dedupe.
//! - each video carries `indexId` (uppercase hex), the handle for DELETE.
//! - videos carry no publish date and no statistics.

use crate::types::Video;
use anyhow::{Context, Result};
use serde_json::Value;
use std::collections::HashSet;

pub const TOKEN_ENV: &str = "YT2ACTION_INVIDIOUS_TOKEN";
const PAGE: usize = 100;

pub struct InvidiousClient {
    base_url: String,
    token: String,
    client: reqwest::Client,
}

impl InvidiousClient {
    pub fn new(base_url: &str, token: &str) -> Self {
        Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            token: token.trim().to_string(),
            client: reqwest::Client::new(),
        }
    }

    /// Token from `YT2ACTION_INVIDIOUS_TOKEN`, else from `token_file`.
    pub fn load_token(token_file: Option<&str>) -> Result<String> {
        if let Ok(t) = std::env::var(TOKEN_ENV)
            && !t.trim().is_empty()
        {
            return Ok(t);
        }
        let path = token_file.with_context(|| {
            format!("Invidious token missing: set {TOKEN_ENV} or invidious.token_file")
        })?;
        let path = shellexpand_home(path);
        std::fs::read_to_string(&path)
            .with_context(|| format!("Cannot read Invidious token file {path}"))
    }

    fn url(&self, path: &str) -> String {
        format!("{}/api/v1/auth/{}", self.base_url, path)
    }

    pub async fn get_playlist_videos(&self, playlist_id: &str) -> Result<Vec<Video>> {
        let mut videos = Vec::new();
        let mut seen = HashSet::new();
        let mut offset = 0usize;
        loop {
            let url = format!("{}?index={offset}", self.url(&format!("playlists/{playlist_id}")));
            let resp = self
                .client
                .get(&url)
                .bearer_auth(&self.token)
                .send()
                .await
                .context("Invidious request failed")?;
            let status = resp.status();
            let body: Value = resp.json().await.context("Invidious: response is not JSON")?;
            if !status.is_success() {
                anyhow::bail!("Invidious error {status}: {}", error_text(&body));
            }
            let total = body["videoCount"].as_u64().unwrap_or(0) as usize;
            let added = collect_page(&body, &mut seen, &mut videos);
            offset += PAGE;
            if added == 0 || videos.len() >= total || offset >= total {
                break;
            }
        }
        Ok(videos)
    }

    /// Publish date of a video as RFC 3339 (`/api/v1/videos/:id`, field
    /// `published`, Unix seconds). Goes through the companion to YouTube.
    pub async fn published_at(&self, video_id: &str) -> Result<String> {
        let url = format!("{}/api/v1/videos/{video_id}?fields=published", self.base_url);
        let resp = self.client.get(&url).send().await.context("Invidious request failed")?;
        let status = resp.status();
        let body: Value = resp.json().await.context("Invidious: response is not JSON")?;
        if !status.is_success() {
            anyhow::bail!("Invidious error {status}: {}", error_text(&body));
        }
        unix_to_rfc3339(body["published"].as_i64()).context("no published field")
    }

    /// The account's playlists as (title, playlistId).
    pub async fn list_playlists(&self) -> Result<Vec<(String, String)>> {
        let resp = self.client.get(self.url("playlists")).bearer_auth(&self.token).send().await
            .context("Invidious request failed")?;
        let status = resp.status();
        let body: Value = resp.json().await.context("Invidious: response is not JSON")?;
        if !status.is_success() {
            anyhow::bail!("Invidious error {status}: {}", error_text(&body));
        }
        Ok(body.as_array().into_iter().flatten()
            .map(|p| (p["title"].as_str().unwrap_or_default().to_string(),
                      p["playlistId"].as_str().unwrap_or_default().to_string()))
            .collect())
    }

    /// Creates a private playlist and returns its ID.
    pub async fn create_playlist(&self, title: &str) -> Result<String> {
        let resp = self.client.post(self.url("playlists")).bearer_auth(&self.token)
            .json(&serde_json::json!({ "title": title, "privacy": "private" }))
            .send().await.context("Invidious: create playlist failed")?;
        let status = resp.status();
        let body: Value = resp.json().await.unwrap_or(Value::Null);
        if !status.is_success() {
            anyhow::bail!("Invidious create failed {status}: {}", error_text(&body));
        }
        body["playlistId"].as_str().map(str::to_string).context("no playlistId returned")
    }

    /// Returns the new item's `indexId`.
    pub async fn add_to_playlist(&self, playlist_id: &str, video_id: &str) -> Result<String> {
        let resp = self
            .client
            .post(self.url(&format!("playlists/{playlist_id}/videos")))
            .bearer_auth(&self.token)
            .json(&serde_json::json!({ "videoId": video_id }))
            .send()
            .await
            .context("Invidious: add to playlist failed")?;
        let status = resp.status();
        let body: Value = resp.json().await.unwrap_or(Value::Null);
        if !status.is_success() {
            anyhow::bail!("Invidious add failed {status}: {}", error_text(&body));
        }
        let id = body["indexId"].as_str().unwrap_or_default().to_string();
        log::info!("Added video {video_id} to playlist {playlist_id} (item: {id})");
        Ok(id)
    }

    /// `item_id` is the `indexId`. The playlist is part of the path, so the
    /// caller passes both.
    pub async fn remove_from_playlist(&self, playlist_id: &str, item_id: &str) -> Result<()> {
        let resp = self
            .client
            .delete(self.url(&format!("playlists/{playlist_id}/videos/{item_id}")))
            .bearer_auth(&self.token)
            .send()
            .await
            .context("Invidious: remove from playlist failed")?;
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            anyhow::bail!("Invidious remove failed: HTTP {status} — {body}");
        }
        log::info!("Removed playlist item {item_id}");
        Ok(())
    }
}

fn unix_to_rfc3339(secs: Option<i64>) -> Option<String> {
    chrono::DateTime::from_timestamp(secs?, 0).map(|d| d.format("%Y-%m-%dT%H:%M:%SZ").to_string())
}

fn error_text(body: &Value) -> String {
    body["error"].as_str().map(str::to_string).unwrap_or_else(|| body.to_string())
}

fn shellexpand_home(p: &str) -> String {
    match (p.strip_prefix("~/"), std::env::var("HOME")) {
        (Some(rest), Ok(home)) => format!("{home}/{rest}"),
        _ => p.to_string(),
    }
}

/// Adds the page's videos not seen yet (pages overlap). Returns how many.
fn collect_page(body: &Value, seen: &mut HashSet<String>, out: &mut Vec<Video>) -> usize {
    let mut added = 0;
    for v in body["videos"].as_array().into_iter().flatten() {
        let index_id = v["indexId"].as_str().unwrap_or_default().to_string();
        let id = v["videoId"].as_str().unwrap_or_default().to_string();
        if id.is_empty() || !seen.insert(index_id.clone()) {
            continue;
        }
        out.push(Video {
            id,
            playlist_item_id: index_id,
            title: v["title"].as_str().unwrap_or_default().to_string(),
            channel: v["author"].as_str().unwrap_or_default().to_string(),
            description: String::new(),
            published_at: String::new(),
            duration_seconds: v["lengthSeconds"].as_u64(),
            view_count: None,
            like_count: None,
            dislike_count: None,
            comment_count: None,
        });
        added += 1;
    }
    added
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn vid(i: usize) -> Value {
        json!({"type":"video","title":format!("T{i}"),"videoId":format!("vid{i:08}"),
               "author":"Ch","index":i,"indexId":format!("{:X}", 1000 + i),"lengthSeconds":60})
    }

    #[test]
    fn maps_fields() {
        let body = json!({"videoCount":1,"videos":[vid(0)]});
        let mut out = vec![];
        assert_eq!(collect_page(&body, &mut HashSet::new(), &mut out), 1);
        let v = &out[0];
        assert_eq!((v.id.as_str(), v.playlist_item_id.as_str()), ("vid00000000", "3E8"));
        assert_eq!((v.title.as_str(), v.channel.as_str()), ("T0", "Ch"));
        assert_eq!(v.duration_seconds, Some(60));
    }

    #[test]
    fn overlapping_pages_are_deduped() {
        let p1 = json!({"videos":(0..100).map(vid).collect::<Vec<_>>()});
        let p2 = json!({"videos":(50..130).map(vid).collect::<Vec<_>>()});
        let (mut seen, mut out) = (HashSet::new(), vec![]);
        collect_page(&p1, &mut seen, &mut out);
        assert_eq!(collect_page(&p2, &mut seen, &mut out), 30);
        assert_eq!(out.len(), 130);
    }

    /// A one-shot HTTP server that answers with canned bodies, in order.
    async fn serve(bodies: Vec<(u16, String)>) -> (String, tokio::task::JoinHandle<Vec<String>>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let h = tokio::spawn(async move {
            let mut reqs = vec![];
            for (code, body) in bodies {
                let (mut s, _) = l.accept().await.unwrap();
                let mut buf = vec![0u8; 8192];
                let n = s.read(&mut buf).await.unwrap();
                reqs.push(String::from_utf8_lossy(&buf[..n]).to_string());
                let r = format!(
                    "HTTP/1.1 {code} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                s.write_all(r.as_bytes()).await.unwrap();
            }
            reqs
        });
        (base, h)
    }

    #[tokio::test]
    async fn pages_through_a_long_playlist_with_bearer() {
        let p1 = json!({"videoCount":130,"videos":(0..100).map(vid).collect::<Vec<_>>()});
        let p2 = json!({"videoCount":130,"videos":(50..130).map(vid).collect::<Vec<_>>()});
        let (base, h) = serve(vec![(200, p1.to_string()), (200, p2.to_string())]).await;
        let c = InvidiousClient::new(&base, "tok\n");
        let v = c.get_playlist_videos("IVPL1").await.unwrap();
        assert_eq!(v.len(), 130);
        let reqs = h.await.unwrap();
        assert!(reqs[0].starts_with("GET /api/v1/auth/playlists/IVPL1?index=0 "));
        assert!(reqs[1].starts_with("GET /api/v1/auth/playlists/IVPL1?index=100 "));
        assert!(reqs[0].to_lowercase().contains("authorization: bearer tok\r\n"));
    }

    #[tokio::test]
    async fn publish_date_comes_from_the_video_endpoint() {
        let (base, h) = serve(vec![(200, json!({"published":1733702400}).to_string())]).await;
        let d = InvidiousClient::new(&base, "t").published_at("abc").await.unwrap();
        assert_eq!(d, "2024-12-09T00:00:00Z");
        assert!(h.await.unwrap()[0].starts_with("GET /api/v1/videos/abc?fields=published "));
    }

    #[tokio::test]
    async fn errors_carry_the_server_message() {
        let (base, _h) = serve(vec![(403, json!({"error":"Invalid signature"}).to_string())]).await;
        let e = InvidiousClient::new(&base, "t").get_playlist_videos("IVX").await.unwrap_err();
        assert!(e.to_string().contains("Invalid signature"), "{e}");
    }

    #[tokio::test]
    async fn add_returns_index_id_and_remove_uses_it() {
        let (base, h) = serve(vec![(201, vid(7).to_string()), (204, String::new())]).await;
        let c = InvidiousClient::new(&base, "t");
        let id = c.add_to_playlist("IVDONE", "vid00000007").await.unwrap();
        assert_eq!(id, "3EF");
        c.remove_from_playlist("IVSRC", &id).await.unwrap();
        let reqs = h.await.unwrap();
        assert!(reqs[0].starts_with("POST /api/v1/auth/playlists/IVDONE/videos "));
        assert!(reqs[0].contains(r#"{"videoId":"vid00000007"}"#));
        assert!(reqs[1].starts_with("DELETE /api/v1/auth/playlists/IVSRC/videos/3EF "));
    }
}
