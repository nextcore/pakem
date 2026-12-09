extern crate self as pakem;

#[cfg(feature = "fast-alloc")]
#[global_allocator]
static PAKEM_GLOBAL_ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[cfg(feature = "cli")]
pub mod cli;
pub mod config;
pub mod core;
pub use pakem_orm::database;
pub mod serde {
    pub use pakem_orm::serde::*;
}
pub mod http;
pub mod support;
pub use crate::support::sql;

pub mod testing {
    pub use crate::core::testing::*;
}

pub mod openapi {
    pub use crate::core::openapi::*;
}

pub mod tinker {
    pub use crate::core::tinker::*;
}

pub mod hardware {
    pub use crate::core::hardware::*;
}

#[cfg(feature = "http-client")]
pub mod ai {
    pub use crate::core::ai::*;
}

pub mod prelude {
    pub use crate::core::application::{Application, AppState};
    pub use crate::core::router::Router;
    pub use crate::core::openapi::{OpenApiSpec, RouteDoc};
    pub use crate::core::testing::{TestApp, TestResponse, TestRequestBuilder};
    pub use crate::http::kernel::HttpKernel;
    // axum re-exports — available in every controller via `use pakem::prelude::*`
    pub use axum::extract::{Path, Query, State};
    pub use axum::response::{Html, IntoResponse, Json, Response};
    pub use axum::Form;
    pub use crate::core::blade::BladeContext as Context;
    pub use crate::core::error::{AppError, OptionExt, ServiceResult, TableQueryBuilderExt};
    pub use crate::core::request::{ApiRequest, AppSession, ExtractDb, HttpResult, OptionalUser, PakemResult, Request, RequestLike};
    pub use crate::core::response::ApiResponse;
    pub use crate::core::validation::{ValidatedForm, ValidatedJson};
    pub use crate::core::view::View;
    pub use crate::core::storage::{Storage, StorageDriver};
    #[cfg(feature = "http-client")]
    pub use crate::core::storage::S3Config;
    pub use crate::core::cache::{Cache, CacheManager, CacheDriver};
    pub use crate::database::connection::{DatabasePool, Db};
    pub use crate::database::expr::{
        cast, coalesce, col, concat, len, lower, ltrim, rtrim, substr, trim, upper, val, Expr,
        Func, SqlType, VarcharLen,
    };
    pub use crate::database::facade::DB;
    pub use crate::database::transaction::{Transaction, TableQueryBuilder};
    pub use crate::database::row::Row;
    pub use crate::database::model::{Model, IntoForeignKey};
    pub use crate::database::native::{batch_load_belongs_to, batch_load_has_many, IntoNativeBind, NativeQueryBuilder};
    pub use crate::database::orm::{CursorPaginator, LengthAwarePaginator, OrmResult, QueryBuilder, RelationFilter};
    pub use crate::database::typed::{Column, ColumnValue, Condition, Order};
    pub use crate::database::factory::{Factory, FactoryBuilder, HasFactory};
    pub use crate::database::faker::Faker;
    pub use crate::database::audit::{Audit, AuditLog, AuditRecordBuilder};
    pub use crate::database::observer::{AutoSlug, AutoHash, ModelLifecycle, Observer};
    pub use crate::database::seeder::{Seeder, DatabaseSeeder, SeederRegistry, call_seeder};
    pub use pakem_orm::{belongs_to, belongs_to_many, has_many, has_one};
    pub use pakem_derive::{pakem_form, PakemModel};
    // financial & enterprise types
    pub use uuid::Uuid;
    pub use rust_decimal::Decimal;
    pub use rust_decimal_macros::dec;
    // middleware helpers
    pub use axum::middleware::{from_fn, from_fn_with_state, Next};
    pub use crate::http::middleware;
    // background queue jobs
    pub use crate::core::queue::{Job, Dispatchable, QueueManager, JobRegistry};
    pub use crate::core::auth::{Auth, AuthUser, HasRolesAndPermissions, Hash};
    pub use crate::core::security::{BruteForceGuard, SandiAN, LegacyAuthAdapter, PasswordHashDialect};
    pub use crate::core::sandbox::{PakemPluginManager, WasmPlugin, PluginHook, PluginStats, PluginMetricsTracker};
    pub use crate::core::tinker::{Tinker, TinkerEvaluator, TinkerResult, TinkerFormatter};
    pub use crate::core::hardware::{EscPosBuilder, BarcodeScanEvent, FingerprintTemplate, CameraConfig, DeviceMessage, DeviceResponse, device_bridge_script};
    #[cfg(feature = "http-client")]
    pub use crate::core::ai::Ai;
    pub use async_trait;
    pub use sqlx;
}

pub use pakem_derive::{pakem_form, PakemModel};
pub use sqlx;
pub use validator;
pub use tower_sessions;

#[doc(hidden)]
pub mod __private {
    pub use crate::database;
    pub use async_trait;
    pub use sqlx;
}

#[cfg(feature = "sqlite")]
#[macro_export]
macro_rules! __pakem_if_sqlite {
    ($($tt:tt)*) => { $($tt)* };
}
#[cfg(not(feature = "sqlite"))]
#[macro_export]
macro_rules! __pakem_if_sqlite {
    ($($tt:tt)*) => {};
}

#[cfg(feature = "postgres")]
#[macro_export]
macro_rules! __pakem_if_postgres {
    ($($tt:tt)*) => { $($tt)* };
}
#[cfg(not(feature = "postgres"))]
#[macro_export]
macro_rules! __pakem_if_postgres {
    ($($tt:tt)*) => {};
}

#[macro_export]
macro_rules! __pakem_if_pg_fast {
    ($($tt:tt)*) => {};
}

#[cfg(feature = "mysql")]
#[macro_export]
macro_rules! __pakem_if_mysql {
    ($($tt:tt)*) => { $($tt)* };
}
#[cfg(not(feature = "mysql"))]
#[macro_export]
macro_rules! __pakem_if_mysql {
    ($($tt:tt)*) => {};
}
