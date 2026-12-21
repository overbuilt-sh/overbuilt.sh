use chrono::{DateTime, Utc};

use crate::kernel::{Result, TaskId, UploadId, UserId, invalid};

/// Uploads larger than this are refused.
pub const MAX_BYTES: usize = 25 * 1024 * 1024;

/// How long a file may go unused (in neither its task's notes nor its
/// comments) before it's deleted: long enough for a draft to be saved or an
/// edit undone.
pub const KEEP_UNUSED_SECS: u64 = 24 * 60 * 60;

/// The images shown inline in notes and comments. Every other file, SVG
/// included (it can carry script), is only ever downloaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormat {
    Png,
    Jpeg,
    Gif,
    Webp,
}

impl ImageFormat {
    /// The format, judged by the file's first bytes rather than its name or
    /// the type the client claims.
    pub fn sniff(data: &[u8]) -> Option<Self> {
        if data.starts_with(b"\x89PNG\r\n\x1a\n") {
            Some(Self::Png)
        } else if data.starts_with(b"\xff\xd8\xff") {
            Some(Self::Jpeg)
        } else if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
            Some(Self::Gif)
        } else if data.len() >= 12 && &data[..4] == b"RIFF" && &data[8..12] == b"WEBP" {
            Some(Self::Webp)
        } else {
            None
        }
    }

    pub fn content_type(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Gif => "image/gif",
            Self::Webp => "image/webp",
        }
    }

    pub fn from_content_type(content_type: &str) -> Option<Self> {
        [Self::Png, Self::Jpeg, Self::Gif, Self::Webp]
            .into_iter()
            .find(|format| format.content_type() == content_type)
    }
}

/// A file added to a task's notes or comments. Only people who can see the
/// task can get it: it's kept privately and handed out by the api.
#[derive(Debug, Clone)]
pub struct Upload {
    pub id: UploadId,
    pub owner: UserId,
    pub task: TaskId,
    /// Where it is in storage, e.g. `uploads/3f…9a.pdf`.
    pub key: String,
    /// The file's name, for downloads and links.
    pub name: String,
    /// An image's real type; for anything else, the type the uploader gave
    /// (or application/octet-stream).
    pub content_type: String,
    pub bytes: usize,
    pub created_at: DateTime<Utc>,
}

impl Upload {
    pub const PREFIX: &'static str = "uploads/";

    /// `random` is 16 random bytes: the stored file's unguessable name.
    pub fn new(
        owner: UserId,
        task: TaskId,
        name: &str,
        declared_type: &str,
        data: &[u8],
        random: [u8; 16],
        now: DateTime<Utc>,
    ) -> Result<Self> {
        if data.is_empty() {
            return Err(invalid("the file is empty"));
        }
        if data.len() > MAX_BYTES {
            return Err(invalid(format!("files can be up to {} MB", MAX_BYTES / (1024 * 1024))));
        }
        let name = file_name(name);
        let content_type = match ImageFormat::sniff(data) {
            Some(image) => image.content_type().to_owned(),
            // Only real images may be typed as ones, since images show inline.
            None => match content_type(declared_type) {
                claimed if ImageFormat::from_content_type(&claimed).is_some() => "application/octet-stream".into(),
                declared => declared,
            },
        };
        let random: String = random.iter().map(|byte| format!("{byte:02x}")).collect();
        let key = match extension(&name) {
            Some(extension) => format!("{}{random}.{extension}", Self::PREFIX),
            None => format!("{}{random}", Self::PREFIX),
        };
        Ok(Self {
            id: UploadId::generate(),
            owner,
            task,
            key,
            name,
            content_type,
            bytes: data.len(),
            created_at: now,
        })
    }

    /// Images are shown inline; everything else is downloaded.
    pub fn image(&self) -> Option<ImageFormat> {
        ImageFormat::from_content_type(&self.content_type)
    }

    /// How it goes in Markdown: an image, or a link to download the file.
    pub fn markdown(&self, url: &str) -> String {
        let label: String = self.name.chars().filter(|c| !matches!(c, '[' | ']')).collect();
        match self.image() {
            Some(_) => format!("![{label}]({url})"),
            None => format!("[{label}]({url})"),
        }
    }

    /// A Content-Disposition header value: inline for images, an attachment
    /// otherwise, with the name both plainly (ASCII) and exactly (RFC 5987).
    pub fn disposition(&self) -> String {
        let kind = if self.image().is_some() { "inline" } else { "attachment" };
        let ascii: String = self
            .name
            .chars()
            .map(|c| {
                if c.is_ascii_graphic() && c != '"' && c != '\\' || c == ' ' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let exact: String = self
            .name
            .bytes()
            .map(|byte| match byte {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'.' | b'-' | b'_' => (byte as char).to_string(),
                _ => format!("%{byte:02X}"),
            })
            .collect();
        format!("{kind}; filename=\"{ascii}\"; filename*=UTF-8''{exact}")
    }
}

/// A name safe to show and to send in headers: no path, no control
/// characters, at most 200 characters.
fn file_name(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or_default();
    let clean: String = base.chars().filter(|c| !c.is_control()).take(200).collect();
    let clean = clean.trim().trim_start_matches('.').to_owned();
    if clean.is_empty() { "file".into() } else { clean }
}

/// A short, plain extension for the stored file, if the name has one.
fn extension(name: &str) -> Option<String> {
    let (_, extension) = name.rsplit_once('.')?;
    let ok = (1..=10).contains(&extension.len()) && extension.bytes().all(|byte| byte.is_ascii_alphanumeric());
    ok.then(|| extension.to_ascii_lowercase())
}

/// A declared MIME type kept only if it's well formed, else a generic one.
/// It's a label for downloads; files are never rendered on our origin.
fn content_type(declared: &str) -> String {
    let declared = declared.split(';').next().unwrap_or_default().trim().to_ascii_lowercase();
    let token = |part: &str| {
        !part.is_empty()
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"!#$&-^_.+".contains(&byte))
    };
    match declared.split_once('/') {
        Some((kind, subtype)) if token(kind) && token(subtype) && declared.len() <= 100 => declared,
        _ => "application/octet-stream".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";

    fn upload(name: &str, declared: &str, data: &[u8]) -> Upload {
        Upload::new(UserId::generate(), TaskId::generate(), name, declared, data, [0xab; 16], Utc::now()).unwrap()
    }

    #[test]
    fn images_are_judged_by_their_bytes() {
        assert_eq!(ImageFormat::sniff(PNG), Some(ImageFormat::Png));
        assert_eq!(ImageFormat::sniff(b"\xff\xd8\xff\xe0"), Some(ImageFormat::Jpeg));
        assert_eq!(ImageFormat::sniff(b"GIF89a...."), Some(ImageFormat::Gif));
        assert_eq!(ImageFormat::sniff(b"RIFF\0\0\0\0WEBPVP8 "), Some(ImageFormat::Webp));
        for not_image in [&b""[..], b"<svg xmlns=", b"<html>", b"RIFF\0\0\0\0WAVE", b"\x89PN"] {
            assert_eq!(ImageFormat::sniff(not_image), None);
        }
        // Claiming to be an image doesn't make a file one.
        let fake = upload("pixel.png", "image/png", b"<script>alert(1)</script>");
        assert_eq!(fake.image(), None);
        assert_eq!(fake.content_type, "application/octet-stream");
        assert!(fake.disposition().starts_with("attachment"));
    }

    #[test]
    fn any_file_is_kept_with_a_safe_name_and_type() {
        let pdf = upload("../../Q1 plan (final).PDF", "application/pdf", b"%PDF-1.7");
        assert_eq!(pdf.name, "Q1 plan (final).PDF");
        assert_eq!(pdf.key, format!("uploads/{}.pdf", "ab".repeat(16)));
        assert_eq!(pdf.content_type, "application/pdf");
        assert_eq!(pdf.markdown("https://x/1"), "[Q1 plan (final).PDF](https://x/1)");
        assert_eq!(
            pdf.disposition(),
            "attachment; filename=\"Q1 plan (final).PDF\"; filename*=UTF-8''Q1%20plan%20%28final%29.PDF"
        );

        let image = upload("a [b].png", "", PNG);
        assert_eq!(image.content_type, "image/png");
        assert_eq!(image.markdown("https://x/2"), "![a b.png](https://x/2)");
        assert!(image.disposition().starts_with("inline"));

        let odd = upload("\u{0}.hidden", "text/html; charset=utf-8\r\nX-Evil: 1", b"data");
        assert_eq!(odd.name, "hidden");
        assert_eq!(odd.content_type, "text/html");
        assert_eq!(odd.key, format!("uploads/{}", "ab".repeat(16)));
        assert_eq!(
            upload("résumé.txt", "text/plain", b"hi").disposition(),
            "attachment; filename=\"r_sum_.txt\"; filename*=UTF-8''r%C3%A9sum%C3%A9.txt"
        );
    }

    #[test]
    fn files_have_size_limits() {
        let (owner, task) = (UserId::generate(), TaskId::generate());
        assert!(Upload::new(owner, task, "a", "", b"", [0; 16], Utc::now()).is_err());
        let huge = vec![0; MAX_BYTES + 1];
        assert!(Upload::new(owner, task, "a", "", &huge, [0; 16], Utc::now()).is_err());
    }
}
