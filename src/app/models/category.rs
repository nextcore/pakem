use pakem_derive::PakemModel;
use serde::{Serialize, Deserialize};

#[derive(Debug, Serialize, Deserialize, PakemModel, Clone)]
#[table("categories")]
pub struct Category {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
}
