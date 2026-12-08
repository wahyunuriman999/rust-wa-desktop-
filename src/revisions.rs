use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use crate::json::Json;
use crate::store::{RevisionEntry, WorkspaceStore};
use crate::xlsx::{self, SheetData, WorkbookData};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevisionGroup {
    pub group_key: String,
    pub display_name: String,
    pub versions: Vec<RevisionVersionInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevisionVersionInfo {
    pub id: String,
    pub file_name: String,
    pub file_path: String,
    pub sha256: String,
    pub chat_title: String,
    pub sender: String,
    pub timestamp_ms: i64,
    pub relation: String, // "initial" | "identical_copy" | "revision"
    pub identical_to: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellChange {
    pub sheet: String,
    pub key_column: Option<String>,
    pub row_key: String,
    pub row_old: usize,
    pub row_new: usize,
    pub column_name: String,
    pub old_value: String,
    pub new_value: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowSummary {
    pub sheet: String,
    pub row_key: String,
    pub row_index: usize,
    pub values: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XlsxDiffReport {
    pub identical_bytes: bool,
    pub old_file: String,
    pub new_file: String,
    pub sheet_diffs: Vec<SheetDiffSummary>,
    pub cell_changes: Vec<CellChange>,
    pub added_rows: Vec<RowSummary>,
    pub removed_rows: Vec<RowSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetDiffSummary {
    pub sheet: String,
    pub key_column: Option<String>,
    pub modified_cells: usize,
    pub added_rows: usize,
    pub removed_rows: usize,
}

/// Normalizes revision suffixes like `_fix`, `_final`, `_baru`, `_v2`, `(1)` so files such as
/// `PJP.xlsx`, `PJP_fix.xlsx`, and `PJP_final_baru.xlsx` group together naturally.
pub fn normalize_document_family(file_name: &str) -> String {
    let lower = file_name.trim().to_ascii_lowercase();
    let (stem, ext) = match lower.rsplit_once('.') {
        Some((s, e)) => (s, format!(".{e}")),
        None => (lower.as_str(), String::new()),
    };

    const REVISION_TOKENS: &[&str] = &[
        "fix", "fixed", "final", "baru", "new", "revisi", "rev", "update", "updated", "edit",
        "edited", "copy", "salinan", "ok", "oke", "acc", "approved", "latest", "terbaru",
    ];

    let mut kept = Vec::new();
    for part in stem.split(|c: char| matches!(c, '_' | '-' | ' ' | '(' | ')')) {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }
        if REVISION_TOKENS.contains(&p) {
            continue;
        }
        // Strip version markers like v1, v2, rev3, or standalone copy index "1", "2".
        if (p.starts_with('v') && p.len() >= 2 && p[1..].chars().all(|c| c.is_ascii_digit()))
            || (p.starts_with("rev") && p.len() >= 4 && p[3..].chars().all(|c| c.is_ascii_digit()))
            || (p.len() <= 2 && p.chars().all(|c| c.is_ascii_digit()))
        {
            continue;
        }
        kept.push(p);
    }

    let base = if kept.is_empty() {
        stem.to_string()
    } else {
        kept.join("_")
    };
    format!("{base}{ext}")
}

pub fn register_file_version(
    store: &mut WorkspaceStore,
    file_path: &Path,
    chat_id: &str,
    chat_title: &str,
    sender: &str,
    timestamp_ms: i64,
) -> Result<String, String> {
    let bytes = std::fs::read(file_path).map_err(|e| format!("gagal baca file: {e}"))?;
    let sha = xlsx::sha256_hex(&bytes);
    let file_name = file_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("dokumen.xlsx")
        .to_string();
    let id = format!("rev-{}-{}", timestamp_ms, store.revisions.len() + 1);
    store.revisions.push(RevisionEntry {
        id: id.clone(),
        file_name,
        file_path: file_path.to_string_lossy().into_owned(),
        sha256: sha,
        chat_id: chat_id.to_string(),
        chat_title: chat_title.to_string(),
        sender: sender.to_string(),
        timestamp_ms,
        manual_group: None,
    });
    Ok(id)
}

pub fn set_manual_group(store: &mut WorkspaceStore, revision_id: &str, group_name: &str) -> bool {
    let Some(entry) = store.revisions.iter_mut().find(|r| r.id == revision_id) else {
        return false;
    };
    let trimmed = group_name.trim();
    entry.manual_group = if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    };
    true
}

pub fn build_revision_groups(store: &WorkspaceStore) -> Vec<RevisionGroup> {
    let mut grouped: BTreeMap<String, Vec<&RevisionEntry>> = BTreeMap::new();
    for entry in &store.revisions {
        let key = entry
            .manual_group
            .clone()
            .unwrap_or_else(|| normalize_document_family(&entry.file_name));
        grouped.entry(key).or_default().push(entry);
    }

    let mut groups = Vec::new();
    for (key, mut list) in grouped {
        list.sort_by_key(|e| e.timestamp_ms);
        let mut seen_hashes: HashMap<&str, String> = HashMap::new();
        let mut versions = Vec::new();
        for (i, e) in list.iter().enumerate() {
            let (relation, identical_to) = if i == 0 {
                ("initial".into(), None)
            } else if let Some(orig) = seen_hashes.get(e.sha256.as_str()) {
                ("identical_copy".into(), Some(orig.clone()))
            } else {
                ("revision".into(), None)
            };
            seen_hashes
                .entry(e.sha256.as_str())
                .or_insert_with(|| e.file_name.clone());
            versions.push(RevisionVersionInfo {
                id: e.id.clone(),
                file_name: e.file_name.clone(),
                file_path: e.file_path.clone(),
                sha256: e.sha256.clone(),
                chat_title: e.chat_title.clone(),
                sender: e.sender.clone(),
                timestamp_ms: e.timestamp_ms,
                relation,
                identical_to,
            });
        }
        groups.push(RevisionGroup {
            display_name: key.clone(),
            group_key: key,
            versions,
        });
    }
    groups
}

/// Compares two XLSX files. Uses an identity column (like `ID TOKO`) when detected so row
/// reordering never triggers false cell diffs.
pub fn diff_xlsx_files(old_path: &Path, new_path: &Path) -> Result<XlsxDiffReport, String> {
    let old_bytes = std::fs::read(old_path).map_err(|e| format!("gagal baca file lama: {e}"))?;
    let new_bytes = std::fs::read(new_path).map_err(|e| format!("gagal baca file baru: {e}"))?;
    let old_name = old_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("lama.xlsx")
        .to_string();
    let new_name = new_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("baru.xlsx")
        .to_string();

    if xlsx::sha256_hex(&old_bytes) == xlsx::sha256_hex(&new_bytes) {
        return Ok(XlsxDiffReport {
            identical_bytes: true,
            old_file: old_name,
            new_file: new_name,
            sheet_diffs: Vec::new(),
            cell_changes: Vec::new(),
            added_rows: Vec::new(),
            removed_rows: Vec::new(),
        });
    }

    let old_wb = xlsx::read_xlsx_bytes(&old_bytes)?;
    let new_wb = xlsx::read_xlsx_bytes(&new_bytes)?;
    Ok(diff_workbooks(&old_name, &old_wb, &new_name, &new_wb))
}

pub fn diff_workbooks(
    old_name: &str,
    old_wb: &WorkbookData,
    new_name: &str,
    new_wb: &WorkbookData,
) -> XlsxDiffReport {
    let mut sheet_diffs = Vec::new();
    let mut cell_changes = Vec::new();
    let mut added_rows = Vec::new();
    let mut removed_rows = Vec::new();

    let mut all_sheet_names = Vec::new();
    for s in &old_wb.sheets {
        if !all_sheet_names.contains(&s.name) {
            all_sheet_names.push(s.name.clone());
        }
    }
    for s in &new_wb.sheets {
        if !all_sheet_names.contains(&s.name) {
            all_sheet_names.push(s.name.clone());
        }
    }

    for sheet_name in all_sheet_names {
        let old_sheet = old_wb.sheets.iter().find(|s| s.name == sheet_name);
        let new_sheet = new_wb.sheets.iter().find(|s| s.name == sheet_name);

        let (key_col_name, mod_cnt, add_cnt, rem_cnt) = match (old_sheet, new_sheet) {
            (Some(os), Some(ns)) => diff_two_sheets(
                &sheet_name,
                os,
                ns,
                &mut cell_changes,
                &mut added_rows,
                &mut removed_rows,
            ),
            (None, Some(ns)) => {
                let mut added = 0;
                for (r_idx, row) in ns.rows.iter().enumerate() {
                    added_rows.push(RowSummary {
                        sheet: sheet_name.clone(),
                        row_key: format!("Baris {}", r_idx + 1),
                        row_index: r_idx + 1,
                        values: row.clone(),
                    });
                    added += 1;
                }
                (None, 0, added, 0)
            }
            (Some(os), None) => {
                let mut removed = 0;
                for (r_idx, row) in os.rows.iter().enumerate() {
                    removed_rows.push(RowSummary {
                        sheet: sheet_name.clone(),
                        row_key: format!("Baris {}", r_idx + 1),
                        row_index: r_idx + 1,
                        values: row.clone(),
                    });
                    removed += 1;
                }
                (None, 0, 0, removed)
            }
            (None, None) => (None, 0, 0, 0),
        };

        sheet_diffs.push(SheetDiffSummary {
            sheet: sheet_name,
            key_column: key_col_name,
            modified_cells: mod_cnt,
            added_rows: add_cnt,
            removed_rows: rem_cnt,
        });
    }

    XlsxDiffReport {
        identical_bytes: false,
        old_file: old_name.to_string(),
        new_file: new_name.to_string(),
        sheet_diffs,
        cell_changes,
        added_rows,
        removed_rows,
    }
}

fn detect_identity_column(old_header: &[String], new_header: &[String]) -> Option<(usize, usize, String)> {
    const PRIORITY_KEYS: &[&str] = &[
        "id toko",
        "kode toko",
        "outlet id",
        "id_toko",
        "kode_toko",
        "store id",
        "sku",
        "kode",
        "id",
        "nik",
    ];
    for key in PRIORITY_KEYS {
        let old_idx = old_header
            .iter()
            .position(|h| h.trim().eq_ignore_ascii_case(key));
        let new_idx = new_header
            .iter()
            .position(|h| h.trim().eq_ignore_ascii_case(key));
        if let (Some(oi), Some(ni)) = (old_idx, new_idx) {
            return Some((oi, ni, old_header[oi].trim().to_string()));
        }
    }
    None
}

fn diff_two_sheets(
    sheet_name: &str,
    old_sheet: &SheetData,
    new_sheet: &SheetData,
    cell_changes: &mut Vec<CellChange>,
    added_rows: &mut Vec<RowSummary>,
    removed_rows: &mut Vec<RowSummary>,
) -> (Option<String>, usize, usize, usize) {
    let old_header = old_sheet.rows.first().map(Vec::as_slice).unwrap_or(&[]);
    let new_header = new_sheet.rows.first().map(Vec::as_slice).unwrap_or(&[]);
    let mut mod_cnt = 0;
    let mut add_cnt = 0;
    let mut rem_cnt = 0;

    if let Some((old_key_col, new_key_col, key_label)) =
        detect_identity_column(old_header, new_header)
    {
        // Build unique key maps (skip header row 0).
        let mut old_by_key: HashMap<String, (usize, &Vec<String>)> = HashMap::new();
        for (idx, row) in old_sheet.rows.iter().enumerate().skip(1) {
            let key = row.get(old_key_col).map(|s| s.trim()).unwrap_or("");
            if !key.is_empty() {
                old_by_key.insert(key.to_string(), (idx + 1, row));
            }
        }
        let mut new_by_key: HashMap<String, (usize, &Vec<String>)> = HashMap::new();
        for (idx, row) in new_sheet.rows.iter().enumerate().skip(1) {
            let key = row.get(new_key_col).map(|s| s.trim()).unwrap_or("");
            if !key.is_empty() {
                new_by_key.insert(key.to_string(), (idx + 1, row));
            }
        }

        // Compare rows present in new sheet.
        for (idx, new_row) in new_sheet.rows.iter().enumerate().skip(1) {
            let key = new_row.get(new_key_col).map(|s| s.trim()).unwrap_or("");
            if key.is_empty() {
                continue;
            }
            if let Some(&(old_row_num, old_row)) = old_by_key.get(key) {
                let max_cols = old_header.len().max(new_header.len()).max(old_row.len()).max(new_row.len());
                for col in 0..max_cols {
                    let col_name = new_header
                        .get(col)
                        .or_else(|| old_header.get(col))
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| format!("Kolom {}", col + 1));
                    let ov = old_row.get(col).map(String::as_str).unwrap_or("");
                    let nv = new_row.get(col).map(String::as_str).unwrap_or("");
                    if ov != nv {
                        cell_changes.push(CellChange {
                            sheet: sheet_name.to_string(),
                            key_column: Some(key_label.clone()),
                            row_key: key.to_string(),
                            row_old: old_row_num,
                            row_new: idx + 1,
                            column_name: col_name,
                            old_value: ov.to_string(),
                            new_value: nv.to_string(),
                        });
                        mod_cnt += 1;
                    }
                }
            } else {
                added_rows.push(RowSummary {
                    sheet: sheet_name.to_string(),
                    row_key: key.to_string(),
                    row_index: idx + 1,
                    values: new_row.clone(),
                });
                add_cnt += 1;
            }
        }

        for (idx, old_row) in old_sheet.rows.iter().enumerate().skip(1) {
            let key = old_row.get(old_key_col).map(|s| s.trim()).unwrap_or("");
            if !key.is_empty() && !new_by_key.contains_key(key) {
                removed_rows.push(RowSummary {
                    sheet: sheet_name.to_string(),
                    row_key: key.to_string(),
                    row_index: idx + 1,
                    values: old_row.clone(),
                });
                rem_cnt += 1;
            }
        }

        return (Some(key_label), mod_cnt, add_cnt, rem_cnt);
    }

    // Fallback: positional row-by-row comparison when no identity column exists.
    let max_rows = old_sheet.rows.len().max(new_sheet.rows.len());
    for r in 0..max_rows {
        match (old_sheet.rows.get(r), new_sheet.rows.get(r)) {
            (Some(orow), Some(nrow)) => {
                let max_cols = orow.len().max(nrow.len());
                for c in 0..max_cols {
                    let ov = orow.get(c).map(String::as_str).unwrap_or("");
                    let nv = nrow.get(c).map(String::as_str).unwrap_or("");
                    if ov != nv {
                        let col_name = new_header
                            .get(c)
                            .or_else(|| old_header.get(c))
                            .cloned()
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| format!("Kolom {}", c + 1));
                        cell_changes.push(CellChange {
                            sheet: sheet_name.to_string(),
                            key_column: None,
                            row_key: format!("Baris {}", r + 1),
                            row_old: r + 1,
                            row_new: r + 1,
                            column_name: col_name,
                            old_value: ov.to_string(),
                            new_value: nv.to_string(),
                        });
                        mod_cnt += 1;
                    }
                }
            }
            (None, Some(nrow)) => {
                added_rows.push(RowSummary {
                    sheet: sheet_name.to_string(),
                    row_key: format!("Baris {}", r + 1),
                    row_index: r + 1,
                    values: nrow.clone(),
                });
                add_cnt += 1;
            }
            (Some(orow), None) => {
                removed_rows.push(RowSummary {
                    sheet: sheet_name.to_string(),
                    row_key: format!("Baris {}", r + 1),
                    row_index: r + 1,
                    values: orow.clone(),
                });
                rem_cnt += 1;
            }
            (None, None) => {}
        }
    }

    (None, mod_cnt, add_cnt, rem_cnt)
}

pub fn groups_to_json(groups: &[RevisionGroup]) -> Json {
    Json::Arr(
        groups
            .iter()
            .map(|g| {
                Json::obj(vec![
                    ("group_key", Json::Str(g.group_key.clone())),
                    ("display_name", Json::Str(g.display_name.clone())),
                    (
                        "versions",
                        Json::Arr(
                            g.versions
                                .iter()
                                .map(|v| {
                                    Json::obj(vec![
                                        ("id", Json::Str(v.id.clone())),
                                        ("file_name", Json::Str(v.file_name.clone())),
                                        ("file_path", Json::Str(v.file_path.clone())),
                                        ("sha256", Json::Str(v.sha256.clone())),
                                        ("chat_title", Json::Str(v.chat_title.clone())),
                                        ("sender", Json::Str(v.sender.clone())),
                                        ("timestamp_ms", Json::Num(v.timestamp_ms as f64)),
                                        ("relation", Json::Str(v.relation.clone())),
                                        (
                                            "identical_to",
                                            v.identical_to
                                                .as_ref()
                                                .map(|s| Json::Str(s.clone()))
                                                .unwrap_or(Json::Null),
                                        ),
                                    ])
                                })
                                .collect(),
                        ),
                    ),
                ])
            })
            .collect(),
    )
}

pub fn diff_to_json(d: &XlsxDiffReport) -> Json {
    Json::obj(vec![
        ("identical_bytes", Json::Bool(d.identical_bytes)),
        ("old_file", Json::Str(d.old_file.clone())),
        ("new_file", Json::Str(d.new_file.clone())),
        (
            "sheet_diffs",
            Json::Arr(
                d.sheet_diffs
                    .iter()
                    .map(|s| {
                        Json::obj(vec![
                            ("sheet", Json::Str(s.sheet.clone())),
                            (
                                "key_column",
                                s.key_column
                                    .as_ref()
                                    .map(|k| Json::Str(k.clone()))
                                    .unwrap_or(Json::Null),
                            ),
                            ("modified_cells", Json::Num(s.modified_cells as f64)),
                            ("added_rows", Json::Num(s.added_rows as f64)),
                            ("removed_rows", Json::Num(s.removed_rows as f64)),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "cell_changes",
            Json::Arr(
                d.cell_changes
                    .iter()
                    .map(|c| {
                        Json::obj(vec![
                            ("sheet", Json::Str(c.sheet.clone())),
                            ("row_key", Json::Str(c.row_key.clone())),
                            ("row_old", Json::Num(c.row_old as f64)),
                            ("row_new", Json::Num(c.row_new as f64)),
                            ("column_name", Json::Str(c.column_name.clone())),
                            ("old_value", Json::Str(c.old_value.clone())),
                            ("new_value", Json::Str(c.new_value.clone())),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "added_rows",
            Json::Arr(
                d.added_rows
                    .iter()
                    .map(|r| {
                        Json::obj(vec![
                            ("sheet", Json::Str(r.sheet.clone())),
                            ("row_key", Json::Str(r.row_key.clone())),
                            ("row_index", Json::Num(r.row_index as f64)),
                            (
                                "values",
                                Json::Arr(r.values.iter().cloned().map(Json::Str).collect()),
                            ),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "removed_rows",
            Json::Arr(
                d.removed_rows
                    .iter()
                    .map(|r| {
                        Json::obj(vec![
                            ("sheet", Json::Str(r.sheet.clone())),
                            ("row_key", Json::Str(r.row_key.clone())),
                            ("row_index", Json::Num(r.row_index as f64)),
                            (
                                "values",
                                Json::Arr(r.values.iter().cloned().map(Json::Str).collect()),
                            ),
                        ])
                    })
                    .collect(),
            ),
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_pjp_variants_distinguishes_copies_and_aligns_by_id_toko() {
        let dir = std::env::temp_dir().join("wad_test_revisions_pjp");
        let _ = std::fs::create_dir_all(&dir);

        let wb_v1 = WorkbookData {
            sheets: vec![SheetData {
                name: "PJP".into(),
                rows: vec![
                    vec!["ID TOKO".into(), "OUTLET".into(), "TARGET".into()],
                    vec!["ID-101".into(), "Indomaret Bekasi".into(), "100".into()],
                    vec!["ID-102".into(), "Alfamart Tambun".into(), "200".into()],
                    vec!["ID-103".into(), "Superindo Cikarang".into(), "300".into()],
                ],
            }],
        };

        // Reordered rows + only ONE cell value changed (ID-102 TARGET 200 -> 250) + 1 added row.
        let wb_v2 = WorkbookData {
            sheets: vec![SheetData {
                name: "PJP".into(),
                rows: vec![
                    vec!["ID TOKO".into(), "OUTLET".into(), "TARGET".into()],
                    vec!["ID-103".into(), "Superindo Cikarang".into(), "300".into()],
                    vec!["ID-101".into(), "Indomaret Bekasi".into(), "100".into()],
                    vec!["ID-102".into(), "Alfamart Tambun".into(), "250".into()],
                    vec!["ID-104".into(), "Alfamidi Cibitung".into(), "180".into()],
                ],
            }],
        };

        let f1 = dir.join("PJP.xlsx");
        let f2 = dir.join("PJP_fix.xlsx");
        let f3 = dir.join("PJP_final_baru.xlsx");
        xlsx::write_xlsx(&f1, &wb_v1).unwrap();
        xlsx::write_xlsx(&f2, &wb_v1).unwrap(); // Identical copy!
        xlsx::write_xlsx(&f3, &wb_v2).unwrap(); // Actual revision!

        let mut store = WorkspaceStore::default();
        register_file_version(&mut store, &f1, "g1", "Grup MD", "Devira", 1000).unwrap();
        register_file_version(&mut store, &f2, "g1", "Grup MD", "Budi", 2000).unwrap();
        let r3 = register_file_version(&mut store, &f3, "g1", "Grup MD", "Devira", 3000).unwrap();

        let groups = build_revision_groups(&store);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].group_key, "pjp.xlsx");
        assert_eq!(groups[0].versions.len(), 3);
        assert_eq!(groups[0].versions[0].relation, "initial");
        assert_eq!(groups[0].versions[1].relation, "identical_copy");
        assert_eq!(groups[0].versions[2].relation, "revision");

        // Key-aligned diff must NOT produce spurious diffs for reordered ID-101 / ID-103!
        let diff = diff_xlsx_files(&f1, &f3).unwrap();
        assert!(!diff.identical_bytes);
        assert_eq!(diff.cell_changes.len(), 1);
        assert_eq!(diff.cell_changes[0].row_key, "ID-102");
        assert_eq!(diff.cell_changes[0].column_name, "TARGET");
        assert_eq!(diff.cell_changes[0].old_value, "200");
        assert_eq!(diff.cell_changes[0].new_value, "250");
        assert_eq!(diff.added_rows.len(), 1);
        assert_eq!(diff.added_rows[0].row_key, "ID-104");
        assert!(diff.removed_rows.is_empty());

        // User can manually regroup a version.
        assert!(set_manual_group(&mut store, &r3, "PJP Khusus Bekasi"));
        assert_eq!(build_revision_groups(&store).len(), 2);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
