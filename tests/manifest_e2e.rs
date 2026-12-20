#![cfg(feature = "manifest")]

use pakem::prelude::*;
use pakem::{controller, request};

#[request]
pub struct CreatePostInput {
    #[label("Judul")]
    #[rules("required|min:3|max:120")]
    pub title: String,
    #[rules("nullable|integer")]
    pub category_id: Option<i64>,
}

pub struct PostApiController;

#[controller("/api/posts", api)]
impl PostApiController {
    #[post("/")]
    #[authorize("posts.create")]
    pub async fn store(input: CreatePostInput) -> Reply {
        serde_json::json!({ "title": input.title })
    }
}

#[test]
fn end_to_end_controller_and_request_populate_manifest() {
    let res = build_manifest();
    let json = manifest_to_json(&res.manifest, false).expect("serialize manifest");

    assert!(
        res.manifest.routes.iter().any(|r| {
            r.method == "POST"
                && r.path == "/api/posts"
                && r.controller == "PostApiController"
                && r.handler == "store"
                && r.auth == "posts.create"
                && r.request_type == Some("CreatePostInput")
        }),
        "missing route in manifest: {json}"
    );

    let req_entry = res
        .manifest
        .requests
        .iter()
        .find(|r| r.type_name == "CreatePostInput")
        .expect("CreatePostInput in manifest");
    assert_eq!(req_entry.fields.len(), 2);
    assert_eq!(req_entry.fields[0].name, "title");
    assert_eq!(req_entry.fields[0].ty, "str");
    assert!(req_entry.fields[0].required);
    assert_eq!(req_entry.fields[0].label, "Judul");
    assert_eq!(req_entry.fields[1].name, "category_id");
    assert_eq!(req_entry.fields[1].ty, "int");
    assert!(!req_entry.fields[1].required);

    assert!(!json.contains("password"));
    assert!(!json.contains("DATABASE_URL"));
}
