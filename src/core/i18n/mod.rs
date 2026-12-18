pub mod manager;
pub mod middleware;

pub mod catalog {
    include!(concat!(env!("OUT_DIR"), "/i18n_catalog.rs"));
}

pub use catalog::{active_locale, t, translate_for};
pub use manager::LangManager;
pub use middleware::{localization_middleware, Locale};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compile_time_i18n_lookup_and_jv_fallback() {
        assert_eq!(translate_for("id", "publish.draft"), "Draf");
        assert_eq!(translate_for("jv", "publish.published"), "Wis Metu");
        // Kunci yang belum ada di lang/jv.toml harus fallback ke lang/id.toml
        assert_eq!(
            translate_for("jv", "publish.invalid_action"),
            "Aksi publikasi tidak valid; gunakan 'draft' atau 'publish'"
        );
        // Kunci tak dikenal fallback ke key
        assert_eq!(translate_for("jv", "unknown.key"), "unknown.key");
        let _: &'static str = t("flash.saved");
    }
}
