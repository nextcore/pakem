use crate::core::application::AppState;
use axum::{
    extract::{Request, State},
    middleware::Next,
    response::Response,
};

#[derive(Clone, Debug)]
pub struct Locale(pub String);

pub async fn localization_middleware(
    State(state): State<AppState>,
    mut req: Request,
    next: Next,
) -> Response {
    // 1. Cek Query Parameter (?lang=id)
    let locale = if let Some(lang) = req
        .uri()
        .query()
        .and_then(|q| q.split('&').find_map(|p| p.strip_prefix("lang=")))
    {
        lang.to_string()
    }
    // 2. Cek Accept-Language Header
    else if let Some(accept_lang) = req
        .headers()
        .get("accept-language")
        .and_then(|h| h.to_str().ok())
    {
        accept_lang
            .split(',')
            .next()
            .unwrap_or("en")
            .split('-')
            .next()
            .unwrap_or("en")
            .to_string()
    } else {
        state.config.get_or("APP_LOCALE", "en")
    };

    // Simpan locale ke dalam request extension agar bisa diakses oleh ViewEngine atau Handler
    req.extensions_mut().insert(Locale(locale));

    next.run(req).await
}
