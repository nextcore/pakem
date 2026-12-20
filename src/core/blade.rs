//! Re-export engine Blade dari crate mandiri `pakem-blade` dengan integrasi runtime Pakem.

#[cfg(feature = "blade")]
pub use pakem_blade::*;

#[cfg(feature = "blade")]
use std::sync::Arc;

/// Ekstensi builder untuk BladeEngine di ekosistem Pakem Framework
#[cfg(feature = "blade")]
pub trait PakemBladeEngineExt {
    fn with_pakem_sandbox(self, manager: Arc<crate::core::sandbox::PakemPluginManager>) -> Self;
}

#[cfg(feature = "blade")]
impl PakemBladeEngineExt for BladeEngine {
    fn with_pakem_sandbox(self, manager: Arc<crate::core::sandbox::PakemPluginManager>) -> Self {
        self.with_plugin_runner(manager)
    }
}

#[cfg(not(feature = "blade"))]
#[derive(Clone, Default)]
pub struct BladeContext(pub std::collections::HashMap<String, serde_json::Value>);

#[cfg(not(feature = "blade"))]
impl BladeContext {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn contains_key(&self, key: &str) -> bool {
        self.0.contains_key(key.trim().trim_start_matches('$'))
    }
    pub fn insert(&mut self, key: impl Into<String>, value: impl serde::Serialize) {
        if let Ok(v) = serde_json::to_value(value) {
            self.0.insert(key.into(), v);
        }
    }
}

#[cfg(not(feature = "blade"))]
#[derive(Clone, Default)]
pub struct BladeEngine;

#[cfg(not(feature = "blade"))]
impl BladeEngine {
    pub fn new() -> Self {
        Self
    }
    pub fn render_cached_v2(
        &self,
        _template_name: &str,
        _cache: &cache::TemplateCache,
        _context: &BladeContext,
    ) -> Result<String, lexer::BladeError> {
        Err(lexer::BladeError {
            kind: lexer::BladeErrorKind::Other,
            message: "Feature 'blade' belum diaktifkan pada Pakem".to_string(),
        })
    }
    pub fn render(&self, _template_name: &str, _context: &BladeContext) -> String {
        "<!-- Feature 'blade' belum diaktifkan pada Pakem -->".to_string()
    }
    pub fn format_rupiah(amount: &str) -> String {
        format!("Rp {}", amount)
    }
}

#[cfg(not(feature = "blade"))]
pub mod cache {
    #[derive(Clone, Copy)]
    pub enum CacheMode {
        Production,
        Development,
    }
    #[derive(Clone)]
    pub struct TemplateCache;
    impl TemplateCache {
        pub fn new(_mode: CacheMode) -> Self {
            Self
        }
        pub fn render(
            &self,
            _engine: &super::BladeEngine,
            _template_name: &str,
            _context: &super::BladeContext,
        ) -> Result<String, super::lexer::BladeError> {
            Err(super::lexer::BladeError {
                kind: super::lexer::BladeErrorKind::Other,
                message: "Feature 'blade' belum diaktifkan pada Pakem".to_string(),
            })
        }
    }
}

#[cfg(not(feature = "blade"))]
pub mod lexer {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum BladeErrorKind {
        TemplateNotFound,
        Other,
    }
    #[derive(Debug)]
    pub struct BladeError {
        pub kind: BladeErrorKind,
        pub message: String,
    }
    impl std::fmt::Display for BladeError {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "{}", self.message)
        }
    }
}
