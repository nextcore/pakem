//! Status publikasi konten dan resolver tanggal terbit yang murni (*pure*).

use chrono::NaiveDate;

use crate::core::error::AppError;
use crate::core::i18n;

/// Status publikasi suatu konten berdasarkan `published_at` dan tanggal hari ini.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PublishStatus {
    Draft,
    Published,
    Scheduled,
}

impl PublishStatus {
    /// Kunci kanonik status publikasi (`"draft"`, `"published"`, atau `"scheduled"`).
    pub const fn key(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Published => "published",
            Self::Scheduled => "scheduled",
        }
    }

    /// Label terlokalisasi melalui katalog i18n compile-time.
    pub fn label(self) -> &'static str {
        match self {
            Self::Draft => i18n::t("publish.draft"),
            Self::Published => i18n::t("publish.published"),
            Self::Scheduled => i18n::t("publish.scheduled"),
        }
    }

    /// Tentukan status publikasi dari `published_at` terhadap `today`.
    pub fn from_date(published_at: Option<NaiveDate>, today: NaiveDate) -> Self {
        match published_at {
            None => Self::Draft,
            Some(d) if d <= today => Self::Published,
            Some(_) => Self::Scheduled,
        }
    }

    /// Apakah konten sudah berstatus terbit (`Published`).
    pub const fn is_publishable(self) -> bool {
        matches!(self, Self::Published)
    }
}

/// Resolver murni untuk menentukan `published_at` dari aksi form (`"draft"` atau `"publish"`).
///
/// Mengembalikan `AppError::ValidationError` bila `action_type` tidak dikenali.
pub fn resolve_publish_date(
    action_type: &str,
    input: Option<NaiveDate>,
    today: NaiveDate,
) -> Result<Option<NaiveDate>, AppError> {
    match action_type.trim() {
        "draft" => Ok(None),
        "publish" => Ok(Some(input.unwrap_or(today))),
        _ => Err(AppError::ValidationError(
            i18n::t("publish.invalid_action").to_string(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_publish_status_from_date_and_labels() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 17).unwrap();
        let past = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        let future = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();

        assert_eq!(PublishStatus::from_date(None, today), PublishStatus::Draft);
        assert_eq!(PublishStatus::Draft.key(), "draft");
        assert!(!PublishStatus::Draft.is_publishable());

        assert_eq!(
            PublishStatus::from_date(Some(past), today),
            PublishStatus::Published
        );
        assert_eq!(
            PublishStatus::from_date(Some(today), today),
            PublishStatus::Published
        );
        assert!(PublishStatus::Published.is_publishable());

        assert_eq!(
            PublishStatus::from_date(Some(future), today),
            PublishStatus::Scheduled
        );
        assert_eq!(PublishStatus::Scheduled.key(), "scheduled");
        assert!(!PublishStatus::Scheduled.is_publishable());
    }

    #[test]
    fn test_resolve_publish_date_rules() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 17).unwrap();
        let custom = NaiveDate::from_ymd_opt(2026, 12, 25).unwrap();

        assert_eq!(resolve_publish_date("draft", Some(custom), today).unwrap(), None);
        assert_eq!(
            resolve_publish_date("publish", None, today).unwrap(),
            Some(today)
        );
        assert_eq!(
            resolve_publish_date("publish", Some(custom), today).unwrap(),
            Some(custom)
        );

        let err = resolve_publish_date("archive", None, today).unwrap_err();
        assert!(matches!(err, AppError::ValidationError(_)));
    }
}
