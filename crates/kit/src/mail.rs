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
            .json(&serde_json::json!({ "from": self.from, "to": [message.to], "subject": message.subject, "text": message.text }))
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
