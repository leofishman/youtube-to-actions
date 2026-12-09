//! Where the playlists come from: Invidious when `[invidious]` is configured,
//! otherwise the YouTube Data API with Google OAuth.

use crate::config::Config;
use crate::invidious::InvidiousClient;
use crate::types::Video;
use crate::youtube::YoutubeClient;
use anyhow::Result;
use std::path::PathBuf;

pub enum PlaylistSource {
    Youtube(YoutubeClient),
    Invidious(InvidiousClient),
}

impl PlaylistSource {
    pub async fn connect(cfg: &Config) -> Result<Self> {
        if let Some(iv) = &cfg.invidious {
            let token = InvidiousClient::load_token(iv.token_file.as_deref())?;
            log::info!("Playlist source: Invidious at {}", iv.base_url);
            return Ok(Self::Invidious(InvidiousClient::new(&iv.base_url, &token)));
        }
        let creds = cfg
            .youtube
            .credentials_path
            .as_ref()
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("credentials.json"));
        log::info!("Authenticating with Google...");
        let yt = YoutubeClient::authenticate(&creds).await?;
        log::info!("YouTube: authenticated.");
        Ok(Self::Youtube(yt))
    }

    pub async fn get_playlist_videos(&self, playlist_id: &str) -> Result<Vec<Video>> {
        match self {
            Self::Youtube(c) => c.get_playlist_videos(playlist_id).await,
            Self::Invidious(c) => c.get_playlist_videos(playlist_id).await,
        }
    }

    pub async fn add_to_playlist(&self, playlist_id: &str, video_id: &str) -> Result<String> {
        match self {
            Self::Youtube(c) => c.add_to_playlist(playlist_id, video_id).await,
            Self::Invidious(c) => c.add_to_playlist(playlist_id, video_id).await,
        }
    }

    /// Fills `published_at` when the playlist did not bring it. A failure
    /// only logs: a missing date must not stop the video.
    pub async fn fill_published(&self, v: &mut Video) {
        if !v.published_at.is_empty() {
            return;
        }
        if let Self::Invidious(c) = self {
            match c.published_at(&v.id).await {
                Ok(d) => v.published_at = d,
                Err(e) => log::warn!("No publish date for {}: {e}", v.id),
            }
        }
    }

    /// With Invidious, writes the transcript into `<videos_dir>/<id>/transcript.txt`,
    /// the cache the downloader reads first, so `ytt` and `yt-dlp` are skipped.
    /// Any failure only logs: the downloader then goes on as before.
    pub async fn prefetch_transcript(&self, video_id: &str, videos_dir: &std::path::Path, langs: &[&str]) {
        let Self::Invidious(c) = self else { return };
        let dest = videos_dir.join(video_id).join("transcript.txt");
        if dest.metadata().map(|m| m.len() > 0).unwrap_or(false) {
            return;
        }
        match c.transcript(video_id, langs).await {
            Ok(Some(text)) => {
                let write = std::fs::create_dir_all(videos_dir.join(video_id))
                    .and_then(|_| std::fs::write(&dest, text));
                match write {
                    Ok(()) => log::info!("  📄 Transcript from Invidious"),
                    Err(e) => log::warn!("  Could not save the Invidious transcript: {e}"),
                }
            }
            Ok(None) => log::info!("  No Invidious captions in {langs:?}; trying ytt"),
            Err(e) => log::warn!("  Invidious transcript failed ({e}); trying ytt"),
        }
    }

    /// YouTube needs only the item ID; Invidious needs the playlist too.
    pub async fn remove_from_playlist(&self, playlist_id: &str, item_id: &str) -> Result<()> {
        match self {
            Self::Youtube(c) => c.remove_from_playlist(item_id).await,
            Self::Invidious(c) => c.remove_from_playlist(playlist_id, item_id).await,
        }
    }
}
