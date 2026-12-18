use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::Path;

fn parse_flat_toml(path: &Path) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let Ok(content) = fs::read_to_string(path) else {
        return map;
    };
    for (line_no, raw_line) in content.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((raw_k, raw_v)) = line.split_once('=') else {
            println!(
                "cargo::warning=Format tidak valid di {} baris {}",
                path.display(),
                line_no + 1
            );
            continue;
        };
        let key = unquote(raw_k.trim());
        let val = unquote(raw_v.trim());
        if !key.is_empty() {
            map.insert(key, val);
        }
    }
    map
}

fn unquote(s: &str) -> String {
    if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
        s[1..s.len() - 1]
            .replace("\\\"", "\"")
            .replace("\\n", "\n")
            .replace("\\\\", "\\")
    } else if s.len() >= 2 && s.starts_with('\'') && s.ends_with('\'') {
        s[1..s.len() - 1].to_string()
    } else {
        s.to_string()
    }
}

fn write_match_arms(out: &mut String, map: &BTreeMap<String, String>) {
    for (k, v) in map {
        out.push_str(&format!("        {:?} => Some({:?}),\n", k, v));
    }
}

fn main() {
    println!("cargo::rerun-if-changed=lang/id.toml");
    println!("cargo::rerun-if-changed=lang/jv.toml");
    println!("cargo::rerun-if-changed=lang/en.toml");
    println!("cargo::rerun-if-env-changed=APP_LOCALE");

    let id_map = parse_flat_toml(Path::new("lang/id.toml"));
    let jv_map = parse_flat_toml(Path::new("lang/jv.toml"));
    let en_map = parse_flat_toml(Path::new("lang/en.toml"));

    for key in id_map.keys() {
        if !jv_map.contains_key(key) {
            println!(
                "cargo::warning=Kunci i18n '{}' ada di lang/id.toml tetapi belum tersedia di lang/jv.toml",
                key
            );
        }
    }

    let mut code = String::new();
    code.push_str("/// Locale aktif pada waktu kompilasi (`APP_LOCALE`), default `\"id\"`.\n");
    code.push_str("pub const fn active_locale() -> &'static str {\n");
    code.push_str("    match option_env!(\"APP_LOCALE\") {\n");
    code.push_str("        Some(loc) => loc,\n");
    code.push_str("        None => \"id\",\n");
    code.push_str("    }\n");
    code.push_str("}\n\n");

    code.push_str("fn lookup_id(key: &str) -> Option<&'static str> {\n    match key {\n");
    write_match_arms(&mut code, &id_map);
    code.push_str("        _ => None,\n    }\n}\n\n");

    code.push_str("fn lookup_jv(key: &str) -> Option<&'static str> {\n    match key {\n");
    write_match_arms(&mut code, &jv_map);
    code.push_str("        _ => None,\n    }\n}\n\n");

    code.push_str("fn lookup_en(key: &str) -> Option<&'static str> {\n    match key {\n");
    write_match_arms(&mut code, &en_map);
    code.push_str("        _ => None,\n    }\n}\n\n");

    code.push_str("/// Ambil terjemahan compile-time tanpa alokasi heap.\n");
    code.push_str("/// Rantai fallback: `locale` -> `\"id\"` -> `key`.\n");
    code.push_str("pub fn translate_for<'a>(locale: &str, key: &'a str) -> &'a str {\n");
    code.push_str("    let found = match locale {\n");
    code.push_str("        \"jv\" => lookup_jv(key),\n");
    code.push_str("        \"en\" => lookup_en(key),\n");
    code.push_str("        \"id\" => lookup_id(key),\n");
    code.push_str("        _ => None,\n");
    code.push_str("    };\n");
    code.push_str("    if let Some(v) = found {\n");
    code.push_str("        return v;\n");
    code.push_str("    }\n");
    code.push_str("    if locale != \"id\" {\n");
    code.push_str("        if let Some(v) = lookup_id(key) {\n");
    code.push_str("            return v;\n");
    code.push_str("        }\n");
    code.push_str("    }\n");
    code.push_str("    key\n");
    code.push_str("}\n\n");

    code.push_str("/// Ambil terjemahan compile-time untuk `active_locale()`.\n");
    code.push_str("pub fn t(key: &str) -> &str {\n");
    code.push_str("    translate_for(active_locale(), key)\n");
    code.push_str("}\n");

    let out_dir = env::var("OUT_DIR").expect("OUT_DIR harus tersedia di build.rs");
    let dest = Path::new(&out_dir).join("i18n_catalog.rs");
    fs::write(dest, code).expect("Gagal menulis i18n_catalog.rs");
}
