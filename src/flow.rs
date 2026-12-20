//! Pakem Flow — Opt-In Sandboxed Action Slots (`#[cfg(feature = "flow")]`)
//!
//! Engine aturan bisnis deklaratif native tanpa crate DSL eksternal, tanpa `DB::raw`,
//! tanpa shell/FS/HTTP bebas, dan tanpa lock yang ditahan melewati `.await`.

use crate::manifest::SlotMeta;
use pakem_blade::analyzer::{SafeIncludeRoot, VisitColor};
use pakem_blade::diagnostic::{
    ByteSpan, Diagnostic, DiagnosticBag, FileId, InputType, SourceSpan, SourceTable,
};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

pub const DEFAULT_FLOW_MAX_FILE_BYTES: u64 = 256 * 1024;
pub const DEFAULT_FLOW_MAX_NODES: usize = 4096;
pub const DEFAULT_FLOW_MAX_NESTING_DEPTH: usize = 16;

/// Indeks node datar pada [`CompiledFlow::nodes`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FlowNodeId(pub u32);

/// Indeks slot terkompilasi agar dispatch eksekusi berjalan dalam O(1) via slice index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SlotId(pub u16);

/// 7 token minimal untuk lexer `.flow` zero-copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlowTokenKind {
    Identifier,
    Colon,
    StringLit,
    LBrace,
    RBrace,
    Eof,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlowToken {
    pub kind: FlowTokenKind,
    pub span: ByteSpan,
    pub line: u32,
    pub col: u32,
}

/// Pindai sumber `.flow` menjadi token zero-copy berbasis [`ByteSpan`].
pub fn lex_flow(source: &str) -> Vec<FlowToken> {
    let mut tokens = Vec::new();
    let bytes = source.as_bytes();
    let mut pos = 0usize;
    let mut line = 1u32;
    let mut col = 1u32;

    let advance_chars = |s: &str, pos: &mut usize, line: &mut u32, col: &mut u32, n_bytes: usize| {
        for ch in s[*pos..*pos + n_bytes].chars() {
            if ch == '\n' {
                *line += 1;
                *col = 1;
            } else {
                *col += 1;
            }
        }
        *pos += n_bytes;
    };

    while pos < bytes.len() {
        let b = bytes[pos];
        if b.is_ascii_whitespace() {
            advance_chars(source, &mut pos, &mut line, &mut col, 1);
            continue;
        }
        if b == b'#' || source[pos..].starts_with("//") {
            let nl = source[pos..].find('\n').unwrap_or(source.len() - pos);
            advance_chars(source, &mut pos, &mut line, &mut col, nl);
            continue;
        }
        match b {
            b':' => {
                tokens.push(FlowToken {
                    kind: FlowTokenKind::Colon,
                    span: ByteSpan::new(pos as u32, (pos + 1) as u32),
                    line,
                    col,
                });
                advance_chars(source, &mut pos, &mut line, &mut col, 1);
            }
            b'{' => {
                tokens.push(FlowToken {
                    kind: FlowTokenKind::LBrace,
                    span: ByteSpan::new(pos as u32, (pos + 1) as u32),
                    line,
                    col,
                });
                advance_chars(source, &mut pos, &mut line, &mut col, 1);
            }
            b'}' => {
                tokens.push(FlowToken {
                    kind: FlowTokenKind::RBrace,
                    span: ByteSpan::new(pos as u32, (pos + 1) as u32),
                    line,
                    col,
                });
                advance_chars(source, &mut pos, &mut line, &mut col, 1);
            }
            b'"' => {
                let start = pos;
                let s_line = line;
                let s_col = col;
                advance_chars(source, &mut pos, &mut line, &mut col, 1);
                let mut closed = false;
                while pos < bytes.len() {
                    let ch = source[pos..].chars().next().unwrap();
                    if ch == '\\' {
                        let clen = ch.len_utf8();
                        advance_chars(source, &mut pos, &mut line, &mut col, clen);
                        if pos < bytes.len() {
                            let next_ch = source[pos..].chars().next().unwrap();
                            advance_chars(source, &mut pos, &mut line, &mut col, next_ch.len_utf8());
                        }
                        continue;
                    }
                    if ch == '"' {
                        advance_chars(source, &mut pos, &mut line, &mut col, 1);
                        closed = true;
                        break;
                    }
                    advance_chars(source, &mut pos, &mut line, &mut col, ch.len_utf8());
                }
                tokens.push(FlowToken {
                    kind: if closed {
                        FlowTokenKind::StringLit
                    } else {
                        FlowTokenKind::Error
                    },
                    span: ByteSpan::new(start as u32, pos as u32),
                    line: s_line,
                    col: s_col,
                });
            }
            _ if b.is_ascii_alphabetic() || b == b'_' => {
                let start = pos;
                let i_line = line;
                let i_col = col;
                let len = source[pos..]
                    .bytes()
                    .take_while(|x| x.is_ascii_alphanumeric() || *x == b'_' || *x == b'.')
                    .count();
                advance_chars(source, &mut pos, &mut line, &mut col, len);
                tokens.push(FlowToken {
                    kind: FlowTokenKind::Identifier,
                    span: ByteSpan::new(start as u32, pos as u32),
                    line: i_line,
                    col: i_col,
                });
            }
            _ => {
                let start = pos;
                let e_line = line;
                let e_col = col;
                let clen = source[pos..].chars().next().map(char::len_utf8).unwrap_or(1);
                advance_chars(source, &mut pos, &mut line, &mut col, clen);
                tokens.push(FlowToken {
                    kind: FlowTokenKind::Error,
                    span: ByteSpan::new(start as u32, pos as u32),
                    line: e_line,
                    col: e_col,
                });
            }
        }
    }

    tokens.push(FlowToken {
        kind: FlowTokenKind::Eof,
        span: ByteSpan::new(pos as u32, pos as u32),
        line,
        col,
    });
    tokens
}

fn unescape_string_lit(raw_token: &str) -> String {
    let inner = raw_token
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(raw_token);
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some(other) => out.push(other),
                None => {}
            }
        } else {
            out.push(ch);
        }
    }
    out
}

/// Nilai dinamis terisolasi di dalam eksekusi `pakem::flow` (tanpa `Arc<dyn Any>`).
#[derive(Debug, Clone, PartialEq)]
pub enum FlowValue {
    Nil,
    Str(Arc<str>),
    Int(i64),
    Float(f64),
    Bool(bool),
    List(Vec<FlowValue>),
    Map(BTreeMap<String, FlowValue>),
}

/// Scope milik satu eksekusi workflow (dimiliki penuh oleh satu task, tanpa lock).
#[derive(Debug, Clone, Default)]
pub struct FlowScope {
    vars: BTreeMap<String, FlowValue>,
}

impl FlowScope {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set(&mut self, key: impl Into<String>, value: FlowValue) {
        self.vars.insert(key.into(), value);
    }

    pub fn get(&self, key: &str) -> Option<&FlowValue> {
        self.vars.get(key)
    }

    pub fn get_str(&self, key: &str) -> Option<&str> {
        match self.vars.get(key) {
            Some(FlowValue::Str(s)) => Some(s),
            _ => None,
        }
    }
}

/// Interpolasi `${key}` menjadi plain text ter-escape HTML (anti-XSS & anti-SQLi).
pub fn interpolate_plain_escaped(template: &str, scope: &FlowScope) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find("${") {
        push_escaped_plain(&mut out, &rest[..start]);
        let after = &rest[start + 2..];
        if let Some(end) = after.find('}') {
            let key = after[..end].trim();
            if let Some(val) = scope.get(key) {
                let s = match val {
                    FlowValue::Nil => String::new(),
                    FlowValue::Str(v) => v.to_string(),
                    FlowValue::Int(n) => n.to_string(),
                    FlowValue::Float(f) => f.to_string(),
                    FlowValue::Bool(b) => b.to_string(),
                    FlowValue::List(l) => format!("[{} items]", l.len()),
                    FlowValue::Map(m) => format!("{{{} keys}}", m.len()),
                };
                push_escaped_plain(&mut out, &s);
            }
            rest = &after[end + 1..];
        } else {
            push_escaped_plain(&mut out, &rest[start..]);
            rest = "";
            break;
        }
    }
    push_escaped_plain(&mut out, rest);
    out
}

fn push_escaped_plain(out: &mut String, input: &str) {
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            _ => out.push(ch),
        }
    }
}

/// Hasil eksekusi satu langkah action slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlowControl {
    Continue,
    EnterChildren,
    SkipChildren,
}

pub type FlowActionFuture<'a> =
    Pin<Box<dyn Future<Output = Result<FlowControl, Diagnostic>> + Send + 'a>>;

/// Trait handler terketik untuk setiap action slot di `pakem::flow`.
pub trait FlowActionHandler: Send + Sync {
    fn meta(&self) -> SlotMeta;
    fn call<'a>(&'a self, arg: &'a str, scope: &'a mut FlowScope) -> FlowActionFuture<'a>;
}

/// Registry action slot allowlisted yang memetakan nama slot ke [`SlotId`] untuk dispatch O(1).
#[derive(Default)]
pub struct FlowRegistry {
    handlers: Vec<Arc<dyn FlowActionHandler>>,
    by_id: HashMap<&'static str, SlotId>,
}

impl FlowRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, handler: Arc<dyn FlowActionHandler>) -> SlotId {
        let meta = handler.meta();
        if let Some(&existing) = self.by_id.get(meta.id) {
            return existing;
        }
        let id = SlotId(self.handlers.len() as u16);
        self.handlers.push(handler);
        self.by_id.insert(meta.id, id);
        id
    }

    pub fn lookup(&self, id: &str) -> Option<(SlotId, SlotMeta)> {
        let &sid = self.by_id.get(id)?;
        Some((sid, self.handlers[sid.0 as usize].meta()))
    }

    pub fn get(&self, id: SlotId) -> Option<&Arc<dyn FlowActionHandler>> {
        self.handlers.get(id.0 as usize)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct FlowCompilerLimits {
    pub max_file_bytes: u64,
    pub max_nodes: usize,
    pub max_nesting_depth: usize,
}

impl Default for FlowCompilerLimits {
    fn default() -> Self {
        Self {
            max_file_bytes: DEFAULT_FLOW_MAX_FILE_BYTES,
            max_nodes: DEFAULT_FLOW_MAX_NODES,
            max_nesting_depth: DEFAULT_FLOW_MAX_NESTING_DEPTH,
        }
    }
}

#[derive(Debug, Clone)]
pub struct FlowNode {
    pub id: FlowNodeId,
    pub file_id: FileId,
    pub span: ByteSpan,
    pub line: u32,
    pub col: u32,
    pub slot_id: SlotId,
    pub arg: String,
    pub child_start: u32,
    pub child_len: u32,
}

/// Artefak terkompilasi & tervalidasi yang siap dieksekusi di request time tanpa I/O.
#[derive(Debug, Clone, Default)]
pub struct CompiledFlow {
    pub table: SourceTable,
    pub nodes: Vec<FlowNode>,
    pub children: Vec<FlowNodeId>,
    pub roots: Vec<FlowNodeId>,
}

/// Kompilasi entry file `.flow` di bawah `root_dir` dengan 3-color DFS & validasi `SlotMeta`.
pub fn compile_flow_file(
    root_dir: impl AsRef<Path>,
    entry_logical: &str,
    registry: &FlowRegistry,
    limits: FlowCompilerLimits,
) -> Result<CompiledFlow, DiagnosticBag> {
    let mut table = SourceTable::new();
    let mut bag = DiagnosticBag::new();

    let safe_root = match SafeIncludeRoot::new(root_dir) {
        Ok(r) => r,
        Err(d) => {
            bag.push(map_blade_to_flow_diag(d));
            return Err(bag);
        }
    };

    let (entry_path, entry_key) =
        match safe_root.resolve_with_extensions(entry_logical, &[".flow"], limits.max_file_bytes) {
            Ok(v) => v,
            Err(d) => {
                bag.push(map_blade_to_flow_diag(d));
                return Err(bag);
            }
        };

    let entry_id = match table.intern(entry_key) {
        Ok(id) => id,
        Err(e) => {
            bag.push(Diagnostic::error("FLOW-E004", e.to_string()));
            return Err(bag);
        }
    };

    let mut id_to_path: HashMap<FileId, PathBuf> = HashMap::new();
    id_to_path.insert(entry_id, entry_path);
    let mut colors: HashMap<FileId, VisitColor> = HashMap::new();
    let mut file_roots: HashMap<FileId, Vec<FlowNodeId>> = HashMap::new();
    let mut stack: Vec<FileId> = Vec::new();
    let mut flow = CompiledFlow {
        table,
        ..CompiledFlow::default()
    };

    let roots = compile_file_dfs(
        entry_id,
        None,
        &safe_root,
        registry,
        limits,
        &mut id_to_path,
        &mut colors,
        &mut file_roots,
        &mut stack,
        &mut flow,
        &mut bag,
    );
    flow.roots = roots;

    if bag.has_errors() {
        return Err(bag);
    }
    Ok(flow)
}

fn map_blade_to_flow_diag(mut d: Diagnostic) -> Diagnostic {
    d.code = match d.code {
        "BLADE-E002" => "FLOW-E002",
        "BLADE-E003" => "FLOW-E003",
        "BLADE-E004" => "FLOW-E004",
        other => other,
    };
    d
}

#[allow(clippy::too_many_arguments)]
fn compile_file_dfs(
    fid: FileId,
    incoming_span: Option<SourceSpan>,
    safe_root: &SafeIncludeRoot,
    registry: &FlowRegistry,
    limits: FlowCompilerLimits,
    id_to_path: &mut HashMap<FileId, PathBuf>,
    colors: &mut HashMap<FileId, VisitColor>,
    file_roots: &mut HashMap<FileId, Vec<FlowNodeId>>,
    stack: &mut Vec<FileId>,
    flow: &mut CompiledFlow,
    bag: &mut DiagnosticBag,
) -> Vec<FlowNodeId> {
    match colors.get(&fid).copied().unwrap_or(VisitColor::Unvisited) {
        VisitColor::Visited => return file_roots.get(&fid).cloned().unwrap_or_default(),
        VisitColor::Visiting => {
            let mut chain: Vec<String> = stack
                .iter()
                .map(|id| flow.table.get(*id).unwrap_or("<unknown>").to_string())
                .collect();
            chain.push(flow.table.get(fid).unwrap_or("<unknown>").to_string());
            let mut diag = Diagnostic::error(
                "FLOW-E006",
                format!("Siklus include .flow terdeteksi: {}", chain.join(" -> ")),
            );
            if let Some(span) = incoming_span {
                diag = diag.with_span(span);
            }
            bag.push(diag);
            return Vec::new();
        }
        VisitColor::Unvisited => {}
    }

    let Some(path) = id_to_path.get(&fid).cloned() else {
        return Vec::new();
    };
    let source: Arc<str> = match fs::read_to_string(&path) {
        Ok(s) => Arc::from(s),
        Err(e) => {
            bag.push(Diagnostic::error(
                "FLOW-E002",
                format!("Gagal membaca file flow '{}': {}", path.display(), e),
            ));
            return Vec::new();
        }
    };

    stack.push(fid);
    colors.insert(fid, VisitColor::Visiting);

    let tokens = lex_flow(&source);
    let mut cursor = 0usize;
    let nodes = parse_flow_block(
        fid,
        &source,
        &tokens,
        &mut cursor,
        0,
        safe_root,
        registry,
        limits,
        id_to_path,
        colors,
        file_roots,
        stack,
        flow,
        bag,
        false,
    );

    stack.pop();
    colors.insert(fid, VisitColor::Visited);
    file_roots.insert(fid, nodes.clone());
    nodes
}

#[allow(clippy::too_many_arguments)]
fn parse_flow_block(
    fid: FileId,
    source: &str,
    tokens: &[FlowToken],
    cursor: &mut usize,
    depth: usize,
    safe_root: &SafeIncludeRoot,
    registry: &FlowRegistry,
    limits: FlowCompilerLimits,
    id_to_path: &mut HashMap<FileId, PathBuf>,
    colors: &mut HashMap<FileId, VisitColor>,
    file_roots: &mut HashMap<FileId, Vec<FlowNodeId>>,
    stack: &mut Vec<FileId>,
    flow: &mut CompiledFlow,
    bag: &mut DiagnosticBag,
    expect_rbrace: bool,
) -> Vec<FlowNodeId> {
    let mut result_ids = Vec::new();
    if depth > limits.max_nesting_depth {
        bag.push(Diagnostic::error(
            "FLOW-E021",
            format!(
                "Kedalaman blok flow melebihi batas maksimum ({})",
                limits.max_nesting_depth
            ),
        ));
        return result_ids;
    }

    while *cursor < tokens.len() {
        let tok = tokens[*cursor];
        match tok.kind {
            FlowTokenKind::Eof => {
                if expect_rbrace {
                    bag.push(
                        Diagnostic::error("FLOW-E001", "Blok '{' tidak ditutup dengan '}'")
                            .with_span(SourceSpan::new(fid, tok.line, tok.col, tok.span)),
                    );
                }
                break;
            }
            FlowTokenKind::RBrace => {
                if expect_rbrace {
                    *cursor += 1;
                    break;
                }
                bag.push(
                    Diagnostic::error("FLOW-E001", "Token '}' tidak terduga")
                        .with_span(SourceSpan::new(fid, tok.line, tok.col, tok.span)),
                );
                *cursor += 1;
            }
            FlowTokenKind::Error => {
                bag.push(
                    Diagnostic::error("FLOW-E001", "Token tidak valid pada file .flow")
                        .with_span(SourceSpan::new(fid, tok.line, tok.col, tok.span)),
                );
                *cursor += 1;
            }
            FlowTokenKind::Identifier => {
                let ident_str = tok.span.slice(source).unwrap_or("");
                *cursor += 1;

                // Opsional ':' + StringLit
                let mut arg = String::new();
                if tokens.get(*cursor).map(|t| t.kind) == Some(FlowTokenKind::Colon) {
                    *cursor += 1;
                    if let Some(val_tok) = tokens.get(*cursor).copied() {
                        if val_tok.kind == FlowTokenKind::StringLit {
                            arg = unescape_string_lit(val_tok.span.slice(source).unwrap_or(""));
                            *cursor += 1;
                        } else {
                            bag.push(
                                Diagnostic::error(
                                    "FLOW-E001",
                                    format!("Mengharapkan literal string setelah '{ident_str}:'"),
                                )
                                .with_span(SourceSpan::new(
                                    fid,
                                    val_tok.line,
                                    val_tok.col,
                                    val_tok.span,
                                )),
                            );
                        }
                    }
                }

                if ident_str == "include" {
                    let span = SourceSpan::new(fid, tok.line, tok.col, tok.span);
                    match safe_root.resolve_with_extensions(&arg, &[".flow"], limits.max_file_bytes)
                    {
                        Ok((inc_path, inc_key)) => match flow.table.intern(inc_key) {
                            Ok(inc_id) => {
                                id_to_path.entry(inc_id).or_insert(inc_path);
                                let included = compile_file_dfs(
                                    inc_id,
                                    Some(span),
                                    safe_root,
                                    registry,
                                    limits,
                                    id_to_path,
                                    colors,
                                    file_roots,
                                    stack,
                                    flow,
                                    bag,
                                );
                                result_ids.extend(included);
                            }
                            Err(e) => {
                                bag.push(
                                    Diagnostic::error("FLOW-E004", e.to_string()).with_span(span),
                                );
                            }
                        },
                        Err(d) => {
                            bag.push(map_blade_to_flow_diag(d).with_span(span));
                        }
                    }
                    continue;
                }

                // Opsional nested block `{ ... }`
                let child_ids = if tokens.get(*cursor).map(|t| t.kind) == Some(FlowTokenKind::LBrace)
                {
                    *cursor += 1;
                    parse_flow_block(
                        fid,
                        source,
                        tokens,
                        cursor,
                        depth + 1,
                        safe_root,
                        registry,
                        limits,
                        id_to_path,
                        colors,
                        file_roots,
                        stack,
                        flow,
                        bag,
                        true,
                    )
                } else {
                    Vec::new()
                };

                let span = SourceSpan::new(fid, tok.line, tok.col, tok.span);
                let Some((slot_id, meta)) = registry.lookup(ident_str) else {
                    bag.push(
                        Diagnostic::error(
                            "FLOW-E010",
                            format!("Action slot tidak dikenal: '{ident_str}'"),
                        )
                        .with_span(span)
                        .with_hint("Daftarkan handler di FlowRegistry sebelum kompilasi"),
                    );
                    continue;
                };

                // Validasi tipe input terhadap SlotMeta::inputs[0]
                if let Some(first_input) = meta.inputs.first() {
                    if first_input.required && arg.trim().is_empty() {
                        bag.push(
                            Diagnostic::error(
                                "FLOW-E011",
                                format!(
                                    "Slot '{}' membutuhkan input '{}' ({:?})",
                                    ident_str, first_input.name, first_input.ty
                                ),
                            )
                            .with_span(span),
                        );
                    } else if !arg.is_empty() && !matches_input_type(&arg, first_input.ty) {
                        bag.push(
                            Diagnostic::error(
                                "FLOW-E011",
                                format!(
                                    "Input '{}' pada slot '{}' harus bertipe {:?}, mendapat '{}'",
                                    first_input.name, ident_str, first_input.ty, arg
                                ),
                            )
                            .with_span(span),
                        );
                    }
                }

                if flow.nodes.len() >= limits.max_nodes {
                    bag.push(
                        Diagnostic::error(
                            "FLOW-E023",
                            format!(
                                "Jumlah node flow melebihi batas maksimum ({})",
                                limits.max_nodes
                            ),
                        )
                        .with_span(span),
                    );
                    break;
                }

                let nid = FlowNodeId(flow.nodes.len() as u32);
                let child_start = flow.children.len() as u32;
                let child_len = child_ids.len() as u32;
                flow.children.extend(child_ids);
                flow.nodes.push(FlowNode {
                    id: nid,
                    file_id: fid,
                    span: tok.span,
                    line: tok.line,
                    col: tok.col,
                    slot_id,
                    arg,
                    child_start,
                    child_len,
                });
                result_ids.push(nid);
            }
            _ => {
                bag.push(
                    Diagnostic::error("FLOW-E001", "Mengharapkan identifier pada awal statement")
                        .with_span(SourceSpan::new(fid, tok.line, tok.col, tok.span)),
                );
                *cursor += 1;
            }
        }
    }

    result_ids
}

fn matches_input_type(raw: &str, ty: InputType) -> bool {
    match ty {
        InputType::Int => raw.trim().parse::<i64>().is_ok(),
        InputType::Float => raw.trim().parse::<f64>().is_ok(),
        InputType::Bool => matches!(raw.trim(), "true" | "false" | "1" | "0"),
        _ => true,
    }
}

/// Batas eksekusi runtime untuk mencegah infinite loop / runaway workflow.
#[derive(Debug, Clone, Copy)]
pub struct FlowLimits {
    pub max_steps: usize,
    pub max_depth: usize,
    pub timeout: Duration,
}

impl Default for FlowLimits {
    fn default() -> Self {
        Self {
            max_steps: 500,
            max_depth: 16,
            timeout: Duration::from_secs(2),
        }
    }
}

/// Engine eksekusi bounded async dengan hot-reload atomik (drop lock sebelum `.await`).
pub struct FlowEngine {
    registry: Arc<FlowRegistry>,
    compiled: tokio::sync::RwLock<Arc<CompiledFlow>>,
}

impl FlowEngine {
    pub fn new(registry: Arc<FlowRegistry>, compiled: CompiledFlow) -> Self {
        Self {
            registry,
            compiled: tokio::sync::RwLock::new(Arc::new(compiled)),
        }
    }

    /// Reload atomik di atas `spawn_blocking`: mempertahankan `Arc<CompiledFlow>` lama jika gagal.
    pub async fn reload_from_file(
        &self,
        root_dir: PathBuf,
        entry_logical: String,
        limits: FlowCompilerLimits,
    ) -> Result<(), DiagnosticBag> {
        let reg = self.registry.clone();
        let next = tokio::task::spawn_blocking(move || {
            compile_flow_file(root_dir, &entry_logical, &reg, limits)
        })
        .await
        .map_err(|e| {
            let mut bag = DiagnosticBag::new();
            bag.push(Diagnostic::error(
                "FLOW-E001",
                format!("Task kompilasi flow gagal: {e}"),
            ));
            bag
        })??;

        let mut guard = self.compiled.write().await;
        *guard = Arc::new(next);
        Ok(())
    }

    /// Eksekusi workflow terkompilasi pada `FlowScope` terisolasi dengan batas waktu & langkah.
    pub async fn execute(
        &self,
        scope: &mut FlowScope,
        limits: FlowLimits,
    ) -> Result<usize, Diagnostic> {
        // Clone Arc dan langsung lepas read guard sebelum `.await` eksekusi action!
        let compiled = { self.compiled.read().await.clone() };
        let registry = self.registry.clone();

        let fut = async move {
            let mut steps = 0usize;
            execute_slice(
                &compiled,
                &compiled.roots,
                &registry,
                scope,
                0,
                &mut steps,
                limits,
            )
            .await?;
            Ok::<usize, Diagnostic>(steps)
        };

        tokio::time::timeout(limits.timeout, fut)
            .await
            .map_err(|_| {
                Diagnostic::error(
                    "FLOW-E022",
                    format!("Eksekusi workflow melewati batas waktu ({:?})", limits.timeout),
                )
            })?
    }
}

fn execute_slice<'a>(
    compiled: &'a CompiledFlow,
    node_ids: &'a [FlowNodeId],
    registry: &'a FlowRegistry,
    scope: &'a mut FlowScope,
    depth: usize,
    steps: &'a mut usize,
    limits: FlowLimits,
) -> Pin<Box<dyn Future<Output = Result<(), Diagnostic>> + Send + 'a>> {
    Box::pin(async move {
        if depth > limits.max_depth {
            return Err(Diagnostic::error(
                "FLOW-E021",
                format!("Kedalaman eksekusi melebihi batas ({})", limits.max_depth),
            ));
        }

        for &nid in node_ids {
            *steps += 1;
            if *steps > limits.max_steps {
                return Err(Diagnostic::error(
                    "FLOW-E020",
                    format!("Jumlah langkah melebihi batas maksimum ({})", limits.max_steps),
                ));
            }

            let node = &compiled.nodes[nid.0 as usize];
            let handler = registry.get(node.slot_id).ok_or_else(|| {
                Diagnostic::error("FLOW-E010", "Handler slot tidak ditemukan saat eksekusi")
            })?;

            let ctrl = handler.call(&node.arg, scope).await?;
            if ctrl == FlowControl::EnterChildren && node.child_len > 0 {
                let start = node.child_start as usize;
                let end = start + node.child_len as usize;
                execute_slice(
                    compiled,
                    &compiled.children[start..end],
                    registry,
                    scope,
                    depth + 1,
                    steps,
                    limits,
                )
                .await?;
            }
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::{InputMeta, SlotKind};
    use std::time::{SystemTime, UNIX_EPOCH};

    struct SetStatusAction;
    impl FlowActionHandler for SetStatusAction {
        fn meta(&self) -> SlotMeta {
            static INPUTS: [InputMeta; 1] = [InputMeta {
                name: "status",
                ty: InputType::Str,
                required: true,
                rules: "required",
                label: "Status",
                description: "",
            }];
            SlotMeta {
                id: "set_status",
                kind: SlotKind::Action,
                description: "Set status di scope",
                example: "set_status: \"disetujui\"",
                inputs: &INPUTS,
            }
        }

        fn call<'a>(&'a self, arg: &'a str, scope: &'a mut FlowScope) -> FlowActionFuture<'a> {
            Box::pin(async move {
                scope.set("status", FlowValue::Str(Arc::from(arg)));
                Ok(FlowControl::Continue)
            })
        }
    }

    struct WhenAmountGtAction;
    impl FlowActionHandler for WhenAmountGtAction {
        fn meta(&self) -> SlotMeta {
            static INPUTS: [InputMeta; 1] = [InputMeta {
                name: "threshold",
                ty: InputType::Int,
                required: true,
                rules: "required|integer",
                label: "Batas",
                description: "",
            }];
            SlotMeta {
                id: "when_amount_gt",
                kind: SlotKind::Action,
                description: "Cabang jika amount > threshold",
                example: "when_amount_gt: \"1000\"",
                inputs: &INPUTS,
            }
        }

        fn call<'a>(&'a self, arg: &'a str, scope: &'a mut FlowScope) -> FlowActionFuture<'a> {
            Box::pin(async move {
                let threshold: i64 = arg.trim().parse().unwrap_or(0);
                let amt = match scope.get("amount") {
                    Some(FlowValue::Int(n)) => *n,
                    _ => 0,
                };
                if amt > threshold {
                    Ok(FlowControl::EnterChildren)
                } else {
                    Ok(FlowControl::SkipChildren)
                }
            })
        }
    }

    fn test_registry() -> Arc<FlowRegistry> {
        let mut reg = FlowRegistry::new();
        reg.register(Arc::new(SetStatusAction));
        reg.register(Arc::new(WhenAmountGtAction));
        Arc::new(reg)
    }

    fn make_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("pakem_flow_{label}_{nanos}"));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn zero_copy_lexing_tracks_utf8_cols_and_comments() {
        let src = "# Komentar\nset_status: \"Batik 😊 Pekalongan\"";
        let toks = lex_flow(src);
        assert_eq!(toks[0].kind, FlowTokenKind::Identifier);
        assert_eq!(toks[0].line, 2);
        assert_eq!(toks[0].col, 1);
        assert_eq!(toks[2].kind, FlowTokenKind::StringLit);
        assert_eq!(
            unescape_string_lit(toks[2].span.slice(src).unwrap()),
            "Batik 😊 Pekalongan"
        );
    }

    #[test]
    fn diamond_passes_while_cycle_and_traversal_emit_flow_errors() {
        let dir = make_temp_dir("graph");
        fs::write(
            dir.join("main.flow"),
            "include: \"a.flow\"\ninclude: \"b.flow\"",
        )
        .unwrap();
        fs::write(dir.join("a.flow"), "include: \"leaf.flow\"").unwrap();
        fs::write(dir.join("b.flow"), "include: \"leaf.flow\"").unwrap();
        fs::write(dir.join("leaf.flow"), "set_status: \"ok\"").unwrap();

        let reg = test_registry();
        let compiled =
            compile_flow_file(&dir, "main.flow", &reg, FlowCompilerLimits::default()).expect("diamond ok");
        assert_eq!(compiled.roots.len(), 2);

        // Cycle
        fs::write(dir.join("c1.flow"), "include: \"c2.flow\"").unwrap();
        fs::write(dir.join("c2.flow"), "include: \"c1.flow\"").unwrap();
        let err_cycle = compile_flow_file(&dir, "c1.flow", &reg, FlowCompilerLimits::default()).unwrap_err();
        assert!(err_cycle.items.iter().any(|d| d.code == "FLOW-E006"));

        // Traversal
        fs::write(dir.join("evil.flow"), "include: \"../../secret.flow\"").unwrap();
        let err_trav = compile_flow_file(&dir, "evil.flow", &reg, FlowCompilerLimits::default()).unwrap_err();
        assert!(err_trav.items.iter().any(|d| d.code == "FLOW-E003"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn unknown_slot_and_invalid_type_emit_flow_e010_and_e011() {
        let dir = make_temp_dir("validate");
        fs::write(
            dir.join("bad.flow"),
            "unknown_action: \"x\"\nwhen_amount_gt: \"bukan_angka\"",
        )
        .unwrap();
        let reg = test_registry();
        let bag = compile_flow_file(&dir, "bad.flow", &reg, FlowCompilerLimits::default()).unwrap_err();
        assert!(bag.items.iter().any(|d| d.code == "FLOW-E010"));
        assert!(bag.items.iter().any(|d| d.code == "FLOW-E011"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn runtime_bounds_concurrent_runs_and_atomic_failed_reload() {
        let dir = make_temp_dir("exec");
        fs::write(
            dir.join("rule.flow"),
            "when_amount_gt: \"100\" {\n  set_status: \"disetujui\"\n}",
        )
        .unwrap();
        let reg = test_registry();
        let compiled =
            compile_flow_file(&dir, "rule.flow", &reg, FlowCompilerLimits::default()).unwrap();
        let engine = FlowEngine::new(reg, compiled);

        // Concurrent 50 runs without deadlock
        let mut futures = Vec::new();
        for _ in 0..50 {
            let eng = &engine;
            futures.push(async move {
                let mut sc = FlowScope::new();
                sc.set("amount", FlowValue::Int(500));
                let steps = eng.execute(&mut sc, FlowLimits::default()).await.unwrap();
                assert_eq!(steps, 2);
                assert_eq!(sc.get_str("status"), Some("disetujui"));
            });
        }
        futures::future::join_all(futures).await;

        // max_steps abort -> FLOW-E020
        let mut sc_limit = FlowScope::new();
        sc_limit.set("amount", FlowValue::Int(500));
        let err = engine
            .execute(
                &mut sc_limit,
                FlowLimits {
                    max_steps: 1,
                    ..FlowLimits::default()
                },
            )
            .await
            .unwrap_err();
        assert_eq!(err.code, "FLOW-E020");

        // Atomic failed reload keeps previous valid CompiledFlow active
        fs::write(dir.join("rule.flow"), "invalid_slot_after_edit: \"1\"").unwrap();
        let reload_err = engine
            .reload_from_file(
                dir.clone(),
                "rule.flow".to_string(),
                FlowCompilerLimits::default(),
            )
            .await
            .unwrap_err();
        assert!(reload_err.has_errors());

        let mut sc_after = FlowScope::new();
        sc_after.set("amount", FlowValue::Int(500));
        engine.execute(&mut sc_after, FlowLimits::default()).await.unwrap();
        assert_eq!(sc_after.get_str("status"), Some("disetujui"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn interpolate_plain_escaped_neutralizes_xss_and_sql_payloads() {
        let mut sc = FlowScope::new();
        sc.set("name", FlowValue::Str(Arc::from("<script>alert(1)</script>")));
        sc.set("sql", FlowValue::Str(Arc::from("'; DROP TABLE posts; --")));
        let rendered = interpolate_plain_escaped("Halo ${name} | ${sql}", &sc);
        assert!(!rendered.contains("<script>"));
        assert!(rendered.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(rendered.contains("&#x27;; DROP TABLE posts; --"));
    }
}
