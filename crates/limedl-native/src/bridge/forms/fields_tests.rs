use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use limedl_types::types::AppSettings;

use super::*;
use crate::bridge::{app_settings_to_form, update_app_settings_from_form};

/// Settings leaves that are intentionally not edited from the settings
/// dialog, with the reason. Each entry is a deliberate statement, which is
/// the point of the list: a new leaf that lands here silently is exactly
/// what this test exists to prevent.
const NOT_ON_THE_FORM: &[&str] = &[
    // Written by the setup wizard, not the settings dialog.
    "setupCompleted",
    "lastSetupStep",
    // Written by the table header (see `ui_sync::apply_sort`), which
    // persists the sort order so it survives a restart.
    "appearance.sortKey",
    "appearance.sortDirection",
    // Engine-only knobs: they have no dialog control in the desktop client
    // and are set through the settings file / the server CLI.
    "scheduler.http3AltSvcEnabled",
    "aria2Rpc.listenAddress",
    "aria2Rpc.corsAllowedOrigins",
    "aria2Rpc.allowAnyOrigin",
    "aria2Rpc.exitOnShutdown",
    // Engine-managed state, not a user preference.
    "bt.trackerList",
    // Edited by their own dialogs: the Labs dialog (CDN + URL rewrite),
    // the Aria2 client list and the speed-limit schedule.
    "speedLimitSchedule",
    "urlRewrite.enabled",
    "urlRewrite.rules",
    "aria2Rpc.clients",
    "cdnAcceleration.enabled",
    "cdnAcceleration.provider",
    "cdnAcceleration.customTestUrl",
    "cdnAcceleration.customCidrs",
    "cdnAcceleration.activeIp",
    "cdnAcceleration.activeSpeedMbps",
    "cdnAcceleration.lastTestAtMs",
    "cdnAcceleration.lastError",
];

fn struct_fields(source: &str, struct_name: &str) -> Vec<(String, String)> {
    let needle = format!("export struct {struct_name}");
    let start = source
        .find(&needle)
        .unwrap_or_else(|| panic!("{needle} declaration in ui/types.slint"));
    let after_brace = &source[start..];
    let body = &after_brace[after_brace.find('{').expect("struct body") + 1..];
    let body = &body[..body.find("\n}").expect("struct end")];

    body.lines()
        .filter_map(|line| {
            let line = line.split("//").next().unwrap_or("").trim();
            if line.is_empty() {
                return None;
            }
            let (name, rest) = line.split_once(':')?;
            let ty = rest.trim().trim_end_matches(',').trim();
            Some((name.trim().to_string(), ty.to_string()))
        })
        .collect()
}

/// `group.field` paths declared across the per-tab sub-structs referenced
/// by `export struct SettingsFormData` in `ui/types.slint`.
fn declared_form_fields() -> Vec<String> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui/types.slint");
    let source = std::fs::read_to_string(&path).expect("read ui/types.slint");
    let mut out = Vec::new();
    for (group, ty) in struct_fields(&source, "SettingsFormData") {
        for (field, _) in struct_fields(&source, &ty) {
            out.push(format!("{group}.{field}"));
        }
    }
    out
}

/// Flatten a settings value into `dotted.path -> rendered value`, treating
/// arrays as a single leaf (the form edits them as one row list).
fn json_leaves(value: &serde_json::Value) -> BTreeMap<String, String> {
    fn walk(value: &serde_json::Value, prefix: &str, out: &mut BTreeMap<String, String>) {
        match value {
            serde_json::Value::Object(map) => {
                for (key, child) in map {
                    let path = if prefix.is_empty() {
                        key.clone()
                    } else {
                        format!("{prefix}.{key}")
                    };
                    walk(child, &path, out);
                }
            }
            other => {
                out.insert(prefix.to_string(), other.to_string());
            }
        }
    }

    let mut out = BTreeMap::new();
    walk(value, "", &mut out);
    out
}

/// Every field of `SettingsFormData` is declared in the table, and vice
/// versa: a field added to `ui/types.slint` without a table row fails here.
#[test]
fn table_covers_every_settings_form_field() {
    let mut declared = declared_form_fields();
    declared.sort();

    let mut table: Vec<String> = FormFields::names()
        .iter()
        .map(|n| (*n).to_string())
        .collect();
    table.sort();

    let missing: Vec<&String> = declared.iter().filter(|f| !table.contains(f)).collect();
    let stale: Vec<&String> = table.iter().filter(|f| !declared.contains(f)).collect();
    assert!(
        missing.is_empty() && stale.is_empty(),
        "ui/types.slint and forms/fields.rs disagree:\n\
         missing from the table: {missing:?}\n\
         not in ui/types.slint: {stale:?}"
    );
}

/// The completeness test: a sentinel form is pushed through `from_form` and
/// back through `to_form`, and every field and every `AppSettings` leaf must move.
#[test]
fn every_settings_leaf_round_trips_through_the_form() {
    let lang = Language::EnUs;
    let base_settings = AppSettings::default();
    let base_form = app_settings_to_form(&base_settings, false, false, "", "", lang);
    let sentinel = FormFields::sentinel_form(&base_form);

    let mut applied = AppSettings::default();
    update_app_settings_from_form(&mut applied, &sentinel, lang)
        .expect("the sentinel form must pass validation");

    let rendered = app_settings_to_form(&applied, false, false, "", "", lang);
    let lossy = FormFields::changed(&sentinel, &rendered);
    assert!(
        lossy.is_empty(),
        "fields that do not round-trip exactly through `from_form` + `to_form`\n\
         (widen the sentinel, or the conversion is lossy): {lossy:#?}"
    );

    let base_leaves = json_leaves(&serde_json::to_value(&base_settings).expect("serialize"));
    let applied_leaves = json_leaves(&serde_json::to_value(&applied).expect("serialize"));
    let unchanged: Vec<&String> = base_leaves
        .iter()
        .filter(|(path, value)| {
            !NOT_ON_THE_FORM.contains(&path.as_str()) && applied_leaves.get(*path) == Some(value)
        })
        .map(|(path, _)| path)
        .collect();
    assert!(
        unchanged.is_empty(),
        "`AppSettings` leaves with no settings-dialog field, and not listed in\n\
         NOT_ON_THE_FORM: {unchanged:#?}"
    );
}

fn snake_path(path: &str) -> String {
    path.split('.')
        .map(|segment| {
            let mut out = String::new();
            for ch in segment.chars() {
                if ch.is_ascii_uppercase() {
                    out.push('_');
                    out.push(ch.to_ascii_lowercase());
                } else {
                    out.push(ch);
                }
            }
            out
        })
        .collect::<Vec<_>>()
        .join(".")
}

fn skip_line_comment(chars: &[char], mut i: usize) -> usize {
    while i < chars.len() && chars[i] != '\n' {
        i += 1;
    }
    i
}

fn skip_block_comment(chars: &[char], mut i: usize) -> usize {
    i += 2;
    while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
        i += 1;
    }
    i + 2
}

fn skip_string_literal(chars: &[char], mut i: usize) -> usize {
    i += 1;
    while i < chars.len() {
        match chars[i] {
            '\\' => i += 2,
            '"' => return i + 1,
            _ => i += 1,
        }
    }
    i
}

fn strip_comments_and_strings(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let next = chars.get(i + 1).copied();
        match (chars[i], next) {
            ('/', Some('/')) => {
                i = skip_line_comment(&chars, i);
                out.push('\n');
            }
            ('/', Some('*')) => {
                i = skip_block_comment(&chars, i);
                out.push(' ');
            }
            ('\'', _) => {
                i += if chars.get(i + 2) == Some(&'\'') {
                    3
                } else {
                    1
                };
                out.push(' ');
            }
            ('"', _) => {
                i = skip_string_literal(&chars, i);
                out.push(' ');
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

fn strip_cfg_test_blocks(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(pos) = rest.find("#[cfg(test)]") {
        out.push_str(&rest[..pos]);
        let after = &rest[pos + "#[cfg(test)]".len()..];
        let brace = after.find('{');
        let semi = after.find(';');
        let end = match (brace, semi) {
            (Some(b), Some(s)) if s < b => s + 1,
            (Some(b), _) => {
                let mut depth = 0usize;
                let mut end = after.len();
                for (idx, ch) in after[b..].char_indices() {
                    match ch {
                        '{' => depth += 1,
                        '}' => {
                            depth -= 1;
                            if depth == 0 {
                                end = b + idx + 1;
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                end
            }
            (None, Some(s)) => s + 1,
            (None, None) => after.len(),
        };
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}

fn is_access_boundary(c: Option<char>) -> bool {
    c.is_none_or(|c| !(c.is_alphanumeric() || c == '_'))
}

fn has_access(text: &str, needle: &str) -> bool {
    text.match_indices(needle).any(|(index, _)| {
        let after = text[index + needle.len()..].chars().next();
        is_access_boundary(after)
    })
}

fn collect_rs_files(dir: &Path, list: &mut Vec<PathBuf>) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect_rs_files(&path, list);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                list.push(path);
            }
        }
    }
}

#[test]
fn every_settings_leaf_has_a_consumer() {
    let base_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let workspace = base_dir.join("../..");
    let mut files = Vec::new();
    collect_rs_files(&workspace.join("crates"), &mut files);

    let sources: Vec<String> = files
        .iter()
        .filter(|path| {
            let rel = path.to_string_lossy().replace('\\', "/");
            !rel.ends_with("types/settings.rs")
                && !rel.contains("/tests/")
                && !rel.contains("/ui_tests/")
                && !rel.ends_with("tests.rs")
                && !rel.ends_with("_tests.rs")
                && !rel.ends_with("i18n/catalog.rs")
        })
        .map(|path| {
            let text = std::fs::read_to_string(path).expect("read rust source");
            strip_comments_and_strings(&strip_cfg_test_blocks(&text))
        })
        .collect();

    let leaves = json_leaves(&serde_json::to_value(AppSettings::default()).expect("serialize"));
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for path in leaves.keys() {
        let field = path.rsplit('.').next().unwrap_or(path);
        *counts.entry(field).or_default() += 1;
    }

    let mut dead = Vec::new();
    for path in leaves.keys() {
        let field = path.rsplit('.').next().unwrap_or(path);
        let snake_field = snake_path(field);
        let snake = snake_path(path);
        let needle = if counts.get(field).copied().unwrap_or(0) > 1 {
            snake
        } else {
            format!(".{snake_field}")
        };
        if !sources.iter().any(|text| has_access(text, &needle)) {
            dead.push(path.clone());
        }
    }

    dead.sort();
    assert!(
        dead.is_empty(),
        "settings leaves that no code reads outside the settings form (wire them up or \
         remove them): {dead:#?}"
    );
}
