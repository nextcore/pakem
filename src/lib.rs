extern crate self as pakem;

#[cfg(feature = "fast-alloc")]
#[global_allocator]
static PAKEM_GLOBAL_ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[cfg(feature = "cli")]
pub mod cli;
pub mod config;
pub mod core;
pub mod helpers;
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

#[cfg(feature = "upload")]
pub mod upload;
pub mod view_composer;

#[cfg(feature = "jawa")]
pub mod jawa;
#[cfg(feature = "manifest")]
pub mod manifest;
#[cfg(feature = "flow")]
pub mod flow;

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
    pub use crate::support::media::{data_url, sniff_mime, strip_ole_header};
    pub use crate::helpers::{
        date_id, date_iso, date_long, date_short, day_name, digits, digits_to_int, first_number,
        limit, mask, month_name, now_in, now_wib, pad_left, parse_date, parse_datetime,
        parse_decimal, parse_decimal_id, render_pattern, resolve_publish_date, roman_month, rupiah,
        slug, terbilang, terbilang_rupiah, thousands, today, today_wib, Number, NumberError,
        PublishStatus, RowsExt, Search, SearchMode, Zone,
    };
    pub use crate::core::request::{ApiRequest, AppSession, ExtractDb, HttpResult, OptionalUser, PakemResult, Request, RequestLike};
    pub use crate::core::request_rules::{RequestValidationErrors, Rules};
    pub use crate::core::filter_resource::{Applies, DateRange, JsonResourceValue, ModelResourceExt, Page, PaginatorResourceExt, ResourcePage};
    pub use crate::core::runtime::{back, db, redirect, spawn, user, view, Ctx, CurrentUser, FromContext, FromRoute, IntoReply, PakemController, Policy, Reply, Routes};
    pub use crate::core::response::ApiResponse;
    pub use crate::core::validation::{ValidatedForm, ValidatedJson};
    pub use crate::core::view::View;
    pub use crate::core::storage::{Storage, StorageDriver};
    #[cfg(feature = "http-client")]
    pub use crate::core::storage::S3Config;
    pub use crate::core::cache::{Cache, CacheManager, CacheDriver};
    pub use crate::database::connection::{DatabasePool, Db};
    pub use crate::database::expr::{
        cast, coalesce, col, concat, len, lower, ltrim, rtrim, string_agg, substr, trim, upper, val,
        Expr, Func, SqlType, VarcharLen,
    };
    pub use crate::database::facade::{compile_raw_placeholders, IntoRawBinds, RawQueryBuilder, DB};
    pub use crate::database::transaction::{Transaction, TableQueryBuilder};
    pub use crate::database::row::Row;
    pub use crate::database::model::{Model, IntoForeignKey};
    pub use crate::database::native::{batch_load_belongs_to, batch_load_has_many, IntoNativeBind, NativeQueryBuilder};
    pub use crate::database::orm::{
        CursorPaginator, LengthAwarePaginator, OrmResult, PublishStats, QueryBuilder,
        RelationFilter,
    };
    pub use crate::database::pivot::{find_or_create_by_names, PivotSync, SyncReport};
    pub use crate::database::typed::{Column, ColumnValue, Condition, Order};
    pub use crate::database::factory::{Factory, FactoryBuilder, HasFactory};
    pub use crate::database::faker::Faker;
    pub use crate::database::audit::{Audit, AuditLog, AuditRecordBuilder};
    pub use crate::database::observer::{AutoSlug, AutoHash, ModelLifecycle, Observer};
    pub use crate::database::seeder::{Seeder, DatabaseSeeder, SeederRegistry, call_seeder};
    pub use pakem_orm::{belongs_to, belongs_to_many, has_many, has_one};
    pub use crate::core::service_tx::{current_tx, table, tx_on_commit, tx_on_rollback, TxHook};
    pub use crate::core::middleware_provider::{App, MiddlewareNext};
    pub use pakem_derive::{audit, authorize, can, controller, delete, filter, get, label, middleware, pakem_form, patch, post, provider, public, put, repository, request, rules, service, transactional, view_composer, PakemModel, Resource};
    #[cfg(feature = "upload")]
    pub use crate::upload::{storage_delete_after_commit, store_image_to_root, Upload, UploadConfig};
    pub use crate::view_composer::{boot_view_composers, clear_composer_cache, register_composer};
    // financial & enterprise types
    pub use uuid::Uuid;
    pub use rust_decimal::Decimal;
    pub use rust_decimal_macros::dec;
    // middleware helpers
    pub use axum::middleware::{from_fn, from_fn_with_state, Next};
    pub use crate::http::middleware;
    // background queue jobs
    pub use crate::core::queue::{Job, Dispatchable, QueueManager, JobRegistry};
    pub use crate::core::auth::{Auth, AuthUser, HasRolesAndPermissions, Hash, UserId};
    #[cfg(feature = "manifest")]
    pub use crate::manifest::{
        InputMeta, ManifestBuildResult, ManifestEntry, PakemManifest, SlotKind, SlotMeta,
        build_manifest, build_manifest_from_entries, export_manifest_json,
        export_manifest_markdown, manifest_to_json, manifest_to_markdown,
    };
    #[cfg(feature = "flow")]
    pub use crate::flow::{
        CompiledFlow, FlowActionFuture, FlowActionHandler, FlowCompilerLimits, FlowControl,
        FlowEngine, FlowLimits, FlowNode, FlowNodeId, FlowRegistry, FlowScope, FlowToken,
        FlowTokenKind, FlowValue, SlotId, compile_flow_file, interpolate_plain_escaped, lex_flow,
    };
    #[cfg(feature = "blade")]
    pub use pakem_blade::{
        AnalysisResult, AnalyzerConfig, ArenaLimits, ArenaNode, ArenaTemplate, AttrKind, AttrSpan,
        ByteSpan, ComponentContract, Diagnostic, DiagnosticBag, DiagnosticError, FileId, InputType,
        IntoSafeHtml, NodeId, NodeKind, SafeHtml, SafeIncludeRoot, Severity, SourceSpan,
        SourceTable, VisitColor, analyze_dir, analyze_dir_with_config, line_col_utf8,
        parse_arena, render_arena_into,
    };
    pub use crate::core::security::{BruteForceGuard, SandiAN, LegacyAuthAdapter, PasswordHashDialect};
    pub use crate::core::sandbox::{PakemPluginManager, WasmPlugin, PluginHook, PluginStats, PluginMetricsTracker};
    pub use crate::core::tinker::{Tinker, TinkerEvaluator, TinkerResult, TinkerFormatter};
    pub use crate::core::hardware::{EscPosBuilder, BarcodeScanEvent, FingerprintTemplate, CameraConfig, DeviceMessage, DeviceResponse, device_bridge_script};
    #[cfg(feature = "http-client")]
    pub use crate::core::ai::Ai;
    pub use async_trait;
    pub use sqlx;
    pub use serde_json;
pub use serde_urlencoded;
}

pub use pakem_derive::{pakem_form, PakemModel};
pub use sqlx;
pub use serde_json;
pub use serde_urlencoded;
pub use validator;
pub use tower_sessions;

pub use crate::core::runtime::spawn;
pub use pakem_derive::{audit, authorize, can, controller, delete, filter, get, middleware, patch, post, provider, put, repository, request, service, transactional, Resource};

#[doc(hidden)]
pub mod __private {
    pub use crate::core::application::AppState;
    pub use crate::core::error::AppError;
    pub use axum::{extract::State, middleware::Next as AxumNext, response::Response};
    pub use crate::core::middleware_provider::{
        build_middleware_ctx, run_all_providers, App, MiddlewareNext, ProviderEntry,
    };
    pub use crate::core::service_tx::{current_tx, record_audit, run_transactional};
    pub use tracing;
    pub use crate::core::filter_resource::{
        apply_sort_whitelisted, Applies, DateRange, JsonResourceValue, Page, PaginatorResourceExt,
        ResourcePage,
    };
    pub use crate::core::request_rules::{
        check_alpha, check_alpha_num, check_date, check_date_format, check_digits, check_email,
        check_exists, check_ip, check_json, check_nik, check_npwp, check_phone_id, check_regex,
        check_unique, check_url, check_uuid, extract_request_body, format_validation_message,
        humanize_attribute, validation_failure_error, RequestValidationErrors, Rules,
    };
    pub use crate::core::runtime::{
        authorize, authorize_policy, discover_routes, mount_routes, reply_data, run, run_with,
        try_current_ctx, Ctx, FromContext, FromRoute, HttpMethod, IntoReply, PakemController,
        Policy, Reply, ResponseMode, RouteSet, Routes,
    };
    #[cfg(feature = "upload")]
    pub use crate::upload::parse_multipart_from_ctx;
    pub use crate::view_composer::{ComposerFut, ViewComposerEntry};
    pub use crate::database;
    pub use async_trait;
    pub use inventory;
    pub use sqlx;
    #[cfg(feature = "manifest")]
    pub use crate::manifest::{InputMeta, ManifestEntry, SlotKind, SlotMeta};
    #[cfg(feature = "manifest")]
    pub use pakem_blade::diagnostic::InputType;
    pub use serde_json;
pub use serde_urlencoded;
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

pub use pakem_orm::{__pakem_if_any_fallback, __pakem_if_not_any_fallback};
