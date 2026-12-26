//! Email. Sent through Resend when `RESEND_API_KEY` (or `<NAME>_RESEND_API_KEY`)
//! is set; locally without one, logged and kept in memory so tests can read it.

use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use anyhow::{Context as _, Result, bail};

use crate::{Config, Environment};

#[derive(Debug, Clone)]
pub struct Message {
    pub to: String,
    pub subject: String,
    pub text: String,
    /// The same email as HTML. Clients that can't show it fall back to `text`.
    pub html: Option<String>,
}

/// The logo at the top of every HTML email. Mail clients need an absolute URL
/// to a PNG (no SVG in Gmail); the SSO app serves it.
const LOGO_URL: &str = "https://sso.overbuilt.sh/email-logo.png";

/// One email, written once and rendered as both HTML and plain text:
///
/// ```
/// let message = kit::mail::Template::new("Confirm your email")
///     .text("Hi Ada, confirm your address to finish setting up your account.")
///     .button("Confirm email", "https://sso.overbuilt.sh/verify-email?token=…")
///     .note("The link expires in 3 days.")
///     .message("ada@example.com", "Confirm your email for Overbuilt");
/// assert!(message.html.unwrap().contains("Confirm email"));
/// ```
#[derive(Debug, Clone)]
pub struct Template {
    heading: String,
    blocks: Vec<Block>,
}

#[derive(Debug, Clone)]
enum Block {
    Text(String),
    Code(String),
    Button { label: String, url: String },
    Note(String),
}

impl Template {
    pub fn new(heading: impl Into<String>) -> Self {
        Self {
            heading: heading.into(),
            blocks: Vec::new(),
        }
    }

    /// A paragraph.
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.blocks.push(Block::Text(text.into()));
        self
    }

    /// Something to type in, such as a sign-in code, shown large.
    pub fn code(mut self, code: impl Into<String>) -> Self {
        self.blocks.push(Block::Code(code.into()));
        self
    }

    /// The email's action. The URL is also written out below it, for clients
    /// that block buttons.
    pub fn button(mut self, label: impl Into<String>, url: impl Into<String>) -> Self {
        self.blocks.push(Block::Button {
            label: label.into(),
            url: url.into(),
        });
        self
    }

    /// Small print, such as when a link expires.
    pub fn note(mut self, text: impl Into<String>) -> Self {
        self.blocks.push(Block::Note(text.into()));
        self
    }

    pub fn message(self, to: impl Into<String>, subject: impl Into<String>) -> Message {
        Message {
            to: to.into(),
            subject: subject.into(),
            text: self.text_version(),
            html: Some(self.html_version()),
        }
    }

    fn text_version(&self) -> String {
        let mut parts = vec![self.heading.clone()];
        for block in &self.blocks {
            parts.push(match block {
                Block::Text(text) | Block::Note(text) => text.clone(),
                Block::Code(code) => code.clone(),
                Block::Button { label, url } => format!("{label}:\n{url}"),
            });
        }
        parts.push("Overbuilt · https://overbuilt.sh".into());
        parts.join("\n\n")
    }

    fn html_version(&self) -> String {
        const FONT: &str = "-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,Helvetica,Arial,sans-serif";
        let mut body = format!(
            r#"<h1 style="margin:0 0 16px;font-size:22px;line-height:1.3;font-weight:700;color:#09090b;letter-spacing:-0.01em">{}</h1>"#,
            escape(&self.heading)
        );
        let mut fallback = None;
        for block in &self.blocks {
            body.push_str(&match block {
                Block::Text(text) => format!(
                    r#"<p style="margin:0 0 16px;font-size:15px;line-height:1.6;color:#3f3f46">{}</p>"#,
                    escape(text)
                ),
                Block::Code(code) => format!(
                    r#"<p style="margin:8px 0 24px;padding:16px;border-radius:8px;background:#f4f4f5;text-align:center;font-family:ui-monospace,SFMono-Regular,Menlo,Consolas,monospace;font-size:30px;font-weight:600;letter-spacing:6px;color:#09090b">{}</p>"#,
                    escape(code)
                ),
                Block::Button { label, url } => {
                    fallback = Some(url.clone());
                    format!(
                        r#"<table role="presentation" cellspacing="0" cellpadding="0" border="0" style="margin:8px 0 24px"><tr><td style="border-radius:8px;background:#18181b"><a href="{url}" style="display:inline-block;padding:12px 22px;font-size:15px;font-weight:600;color:#ffffff;text-decoration:none;border-radius:8px">{label}</a></td></tr></table>"#,
                        url = escape(url),
                        label = escape(label)
                    )
                }
                Block::Note(text) => format!(
                    r#"<p style="margin:0 0 12px;font-size:13px;line-height:1.5;color:#71717a">{}</p>"#,
                    escape(text)
                ),
            });
        }
        if let Some(url) = fallback {
            body.push_str(&format!(
                r#"<p style="margin:16px 0 0;padding-top:16px;border-top:1px solid #e4e4e7;font-size:12px;line-height:1.5;color:#a1a1aa">If the button doesn't work, paste this link into your browser:<br><a href="{url}" style="color:#71717a;word-break:break-all">{url}</a></p>"#,
                url = escape(&url)
            ));
        }
        format!(
            r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta name="color-scheme" content="light"><title>{title}</title></head><body style="margin:0;padding:0;background:#f4f4f5"><table role="presentation" width="100%" cellspacing="0" cellpadding="0" border="0" style="background:#f4f4f5"><tr><td align="center" style="padding:40px 16px;font-family:{FONT}"><table role="presentation" width="100%" cellspacing="0" cellpadding="0" border="0" style="max-width:480px"><tr><td style="padding:0 4px 20px"><img src="{LOGO_URL}" width="140" height="28" alt="Overbuilt" style="display:block;border:0;width:140px;height:auto"></td></tr><tr><td style="padding:32px;background:#ffffff;border:1px solid #e4e4e7;border-radius:12px">{body}</td></tr><tr><td style="padding:20px 4px 0;font-size:12px;line-height:1.5;color:#a1a1aa">Overbuilt · <a href="https://overbuilt.sh" style="color:#a1a1aa">overbuilt.sh</a></td></tr></table></td></tr></table></body></html>"#,
            title = escape(&self.heading)
        )
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

#[derive(Clone)]
pub enum Mailer {
    Resend(Arc<Resend>),
    /// Logs instead of sending. Only allowed locally.
    Console,
}

impl Mailer {
    pub fn from_config(config: &Config) -> Result<Self> {
        match config.setting("RESEND_API_KEY") {
            Some(key) => {
                let from = config
                    .setting("MAIL_FROM")
                    .unwrap_or_else(|| "Overbuilt <hello@overbuilt.sh>".into());
                Ok(Self::Resend(Arc::new(Resend::new(key, from)?)))
            }
            None if config.environment == Environment::Local => Ok(Self::Console),
            None => bail!(
                "{}_RESEND_API_KEY (or RESEND_API_KEY) is required outside local development",
                config.service.to_ascii_uppercase()
            ),
        }
    }

    pub async fn send(&self, message: Message) -> Result<()> {
        match self {
            Self::Resend(resend) => resend.send(&message).await,
            // Reserved for addresses that can't exist (RFC 2606), so failing can be tried out.
            Self::Console if message.to.ends_with(".invalid") => bail!("{} can't be reached", message.to),
            Self::Console => {
                tracing::info!(to = %message.to, subject = %message.subject, "email (not sent: no Resend key)\n{}", message.text);
                outbox().lock().expect("outbox lock").push(message);
                Ok(())
            }
        }
    }
}

fn outbox() -> &'static Mutex<Vec<Message>> {
    static OUTBOX: OnceLock<Mutex<Vec<Message>>> = OnceLock::new();
    OUTBOX.get_or_init(Mutex::default)
}

/// Mail the console mailer has "sent" to an address, oldest first. For tests.
pub fn sent_to(address: &str) -> Vec<Message> {
    let address = address.trim().to_lowercase();
    outbox()
        .lock()
        .expect("outbox lock")
        .iter()
        .filter(|mail| mail.to.to_lowercase() == address)
        .cloned()
        .collect()
}

pub struct Resend {
    client: reqwest::Client,
    api_key: String,
    from: String,
}

impl Resend {
    pub fn new(api_key: String, from: String) -> Result<Self> {
        let client = reqwest::Client::builder().timeout(Duration::from_secs(10)).build()?;
        Ok(Self { client, api_key, from })
    }

    async fn send(&self, message: &Message) -> Result<()> {
        let response = self
            .client
            .post("https://api.resend.com/emails")
            .bearer_auth(&self.api_key)
            .json(&serde_json::json!({
                "from": self.from,
                "to": [message.to],
                "subject": message.subject,
                "text": message.text,
                "html": message.html,
            }))
            .send()
            .await
            .context("Resend is unreachable")?;
        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            bail!("Resend refused the email ({status}): {body}");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_html_and_text_and_escapes() {
        let message = Template::new("Hi <Ada>")
            .text("Tom & Jerry")
            .code("123456")
            .button("Open", "https://x.test/a?b=1&c=2")
            .note("Expires soon")
            .message("ada@example.com", "Subject");
        let html = message.html.unwrap();
        assert!(html.contains("Hi &lt;Ada&gt;"));
        assert!(html.contains("Tom &amp; Jerry"));
        assert!(html.contains(r#"href="https://x.test/a?b=1&amp;c=2""#));
        assert!(html.contains(LOGO_URL));
        assert!(message.text.contains("Open:\nhttps://x.test/a?b=1&c=2"));
        assert!(message.text.contains("123456"));
        assert!(message.text.starts_with("Hi <Ada>"));
    }
}
