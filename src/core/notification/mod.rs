use async_trait::async_trait;
use serde_json::Value;

/// Trait Notification — Kontrak untuk class notifikasi.
#[async_trait]
pub trait Notification: Send + Sync {
    /// Judul notifikasi.
    fn subject(&self) -> String {
        "Notification from Pakem".to_string()
    }

    /// Representasi Mail.
    fn to_mail(&self) -> Option<(String, Value)> {
        None
    }

    /// Representasi Database (untuk disimpan di tabel notifications).
    fn to_database(&self) -> Option<Value> {
        None
    }

    /// Representasi WhatsApp.
    fn to_whatsapp(&self) -> Option<String> {
        None
    }
}

/// Notify — Helper untuk mengirim notifikasi ke user.
pub struct Notify;

impl Notify {
    /// Kirim notifikasi ke seluruh channel aktif (`to_mail`, `to_database`, `to_whatsapp`).
    pub async fn send<N>(
        req: &crate::core::request::Request,
        to_email: &str,
        notification: N,
    ) -> Result<(), String>
    where
        N: Notification,
    {
        if let Some((template, data)) = notification.to_mail() {
            req.mail()
                .to(to_email)
                .subject(&notification.subject())
                .send(&template, data)
                .await?;
        }

        if let Some(db_payload) = notification.to_database() {
            if let Some(pool) = &req.state.db {
                let payload_str = serde_json::to_string(&db_payload)
                    .unwrap_or_else(|_| "{}".to_string());
                let subject = notification.subject();
                let now = crate::support::time::now_iso();
                let _ = sqlx::query(
                    "INSERT INTO notifications (recipient, subject, data, created_at) VALUES (?, ?, ?, ?)",
                )
                .bind(to_email)
                .bind(&subject)
                .bind(&payload_str)
                .bind(&now)
                .execute(&pool.pool)
                .await;
            }
        }

        if let Some(wa_message) = notification.to_whatsapp() {
            if let Ok(webhook) = std::env::var("WHATSAPP_WEBHOOK_URL") {
                if !webhook.trim().is_empty() {
                    let client = reqwest::Client::new();
                    let _ = client
                        .post(webhook.trim())
                        .json(&serde_json::json!({
                            "to": to_email,
                            "subject": notification.subject(),
                            "message": wa_message,
                        }))
                        .send()
                        .await;
                }
            } else {
                println!("📱 [WHATSAPP LOG] To: {} | {}", to_email, wa_message);
            }
        }

        Ok(())
    }
}
