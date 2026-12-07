use std::path::PathBuf;
use std::process::Command;

#[tokio::test]
async fn test_canting_make_service_and_make_crud_pass_cargo_check() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let temp_dir = std::env::temp_dir().join(format!("pakem_gen_test_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(temp_dir.join("src/app")).unwrap();

    let pakem_path = manifest_dir.to_string_lossy().replace('\\', "/");
    let pakem_derive_path = manifest_dir
        .parent()
        .unwrap()
        .join("pakem-derive")
        .to_string_lossy()
        .replace('\\', "/");
    let cargo_toml = format!(
        r#"[package]
name = "pakem_gen_smoke"
version = "0.1.0"
edition = "2024"

[dependencies]
pakem = {{ path = "{pakem_path}" }}
serde = {{ version = "1", features = ["derive"] }}
validator = {{ version = "0.18", features = ["derive"] }}

[patch.crates-io]
pakem-derive = {{ path = "{pakem_derive_path}" }}
"#
    );
    std::fs::write(temp_dir.join("Cargo.toml"), cargo_toml).unwrap();
    std::fs::write(temp_dir.join("src/main.rs"), "mod app;\nfn main() {}\n").unwrap();
    std::fs::write(temp_dir.join("src/app/mod.rs"), "").unwrap();

    let prev_dir = std::env::current_dir().unwrap();
    std::env::set_current_dir(&temp_dir).unwrap();

    pakem::cli::handle_make_service("AuditService").await;
    pakem::cli::handle_make_crud("Post", vec![]).await;

    std::env::set_current_dir(&prev_dir).unwrap();

    assert!(temp_dir.join("src/app/services/audit_service.rs").exists());
    assert!(temp_dir.join("src/app/models/post.rs").exists());
    assert!(temp_dir.join("src/app/requests/post_request.rs").exists());
    assert!(temp_dir.join("src/app/services/post_service.rs").exists());
    assert!(temp_dir.join("src/app/controllers/post_controller.rs").exists());
    assert!(temp_dir.join("src/app/controllers/api_post_controller.rs").exists());

    let req_code = std::fs::read_to_string(temp_dir.join("src/app/requests/post_request.rs")).unwrap();
    assert!(req_code.contains("pub struct CreatePostRequest"));
    assert!(req_code.contains("pub struct UpdatePostRequest"));

    let target_dir = manifest_dir.join("target");
    let output = Command::new("cargo")
        .arg("check")
        .arg("--target-dir")
        .arg(&target_dir)
        .current_dir(&temp_dir)
        .env_remove("http_proxy")
        .env_remove("https_proxy")
        .output()
        .expect("failed to execute cargo check");

    let _ = std::fs::remove_dir_all(&temp_dir);

    assert!(
        output.status.success(),
        "Generated project failed cargo check:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}
