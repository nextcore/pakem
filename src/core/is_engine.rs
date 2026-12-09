#[cfg(feature = "is-engine")]
pub use indonesian_script::{compile_is, IsEngine};

#[cfg(not(feature = "is-engine"))]
pub struct IsEngine;

#[cfg(not(feature = "is-engine"))]
pub fn compile_is(_source: &str) -> Result<String, String> {
    Err("Feature 'is-engine' belum diaktifkan pada Pakem".to_string())
}
