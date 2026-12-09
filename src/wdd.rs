//! willdodone (wdd) as a destination: each processed video is captured into
//! the wdd inbox as a draft, through wdd's MCP tool `wdd_item_capture`.
//!
//! wdd marks MCP captures as untrusted and never lets them choose a project or
//! a date: the owner triages them, which suits text that comes from a video.

use crate::mcp::{StdioClient, content_text};
use crate::security;
use crate::types::ProcessedVideo;
use serde_json::json;

/// The capture text: first line is the item title, the rest its notes.
pub fn capture_text(p: &ProcessedVideo) -> String {
    let mut text = format!(
        "[📺] {}\n\n{}\n\n{}",
        security::strip_html(&p.video.title),
        origin_line(p),
        security::strip_html(&p.summary)
    );
    if !p.key_points.is_empty() {
        text.push_str("\n\nKey points:\n");
        for kp in &p.key_points {
            text.push_str(&format!("- {}\n", security::strip_html(kp)));
        }
    }
    text.push_str(&format!(
        "\nSuggested: {}\nhttps://youtube.com/watch?v={}",
        p.classification.suggested_action, p.video.id
    ));
    text
}

/// Context for someone who sees only this item: which video, whose, and
/// when it was published (the note's `published` frontmatter).
fn origin_line(p: &ProcessedVideo) -> String {
    let mut line = format!("Origen: video «{}»", security::strip_html(&p.video.title));
    if !p.video.channel.is_empty() {
        line.push_str(&format!(" de {}", security::strip_html(&p.video.channel)));
    }
    if p.video.published_at.len() >= 10 {
        line.push_str(&format!(", publicado el {}", &p.video.published_at[..10]));
    }
    line.push('.');
    line
}

/// One key per video: reprocessing the same video updates the same wdd item.
pub fn capture_key(video_id: &str) -> String {
    format!("yt2action:{video_id}")
}

/// A connection to wdd, opened once per run.
pub struct WddClient {
    mcp: StdioClient,
    tool: String,
}

impl WddClient {
    pub async fn connect(command: &[String], cwd: Option<&str>) -> anyhow::Result<Self> {
        let mut mcp = StdioClient::start(command, cwd).await?;
        let tool = mcp.find_tool("wdd_item_capture").await?;
        Ok(Self { mcp, tool })
    }

    /// Captures the video; returns wdd's answer (e.g. "Captured as #12, in the inbox.").
    pub async fn capture(&mut self, p: &ProcessedVideo) -> anyhow::Result<String> {
        let r = self
            .mcp
            .call_tool(
                &self.tool,
                json!({"text": capture_text(p), "key": capture_key(&p.video.id)}),
            )
            .await?;
        Ok(content_text(&r))
    }

    pub async fn close(self) {
        self.mcp.close().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::*;

    fn video() -> ProcessedVideo {
        ProcessedVideo {
            video: Video {
                id: "abc".into(),
                playlist_item_id: String::new(),
                title: "Agents <b>at</b> work".into(),
                channel: "c".into(),
                description: String::new(),
                published_at: String::new(),
                duration_seconds: None,
                view_count: None,
                like_count: None,
                dislike_count: None,
                comment_count: None,
            },
            transcript: None,
            summary: "A summary.".into(),
            key_points: vec!["one".into()],
            classification: Classification {
                category: VideoCategory::Tutorial,
                tags: vec![],
                suggested_action: SuggestedAction::SaveForLater,
            },
            target_folder: String::new(),
            local_video_path: None,
            fabric_output: None,
        }
    }

    #[test]
    fn title_first_then_notes_and_link() {
        let t = capture_text(&video());
        assert!(t.starts_with("[📺] Agents at work\n"), "{t}");
        assert!(t.contains("- one"));
        assert!(t.ends_with("https://youtube.com/watch?v=abc"));
        assert_eq!(capture_key("abc"), "yt2action:abc");
    }

    #[test]
    fn origin_names_video_channel_and_publish_date() {
        let mut p = video();
        p.video.title = "Eat the frog".into();
        p.video.channel = "Martell".into();
        p.video.published_at = "2026-12-01T10:00:00Z".into();
        assert_eq!(origin_line(&p), "Origen: video «Eat the frog» de Martell, publicado el 2026-12-01.");
        assert!(capture_text(&p).contains("\n\nOrigen: video «Eat the frog» de Martell, publicado el 2026-12-01.\n\n"));
        p.video.published_at.clear();
        assert_eq!(origin_line(&p), "Origen: video «Eat the frog» de Martell.");
    }
}
