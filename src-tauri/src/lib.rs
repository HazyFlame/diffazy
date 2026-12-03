mod canon;
mod diff;

use canon::{canonicalize, Format, NormOpts};
use diff::{diff_words, myers, Op, Seg};
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Options {
    /// auto | json | xml | text
    pub format_mode: String,
    pub sort_keys: bool,
    pub sort_arrays: bool,
    pub array_key: String,
    pub ignore_case: bool,
    pub ignore_whitespace: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            format_mode: "auto".into(),
            sort_keys: true,
            sort_arrays: true,
            array_key: String::new(),
            ignore_case: false,
            ignore_whitespace: false,
        }
    }
}

impl Options {
    fn norm_opts(&self) -> NormOpts {
        NormOpts {
            sort_keys: self.sort_keys,
            sort_arrays: self.sort_arrays,
            array_key: self.array_key.clone(),
            ignore_case: self.ignore_case,
            ignore_ws: self.ignore_whitespace,
        }
    }

    fn forced_format(&self) -> Option<Format> {
        Format::from_mode(&self.format_mode)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SideInfo {
    pub format: String,
    pub line_count: usize,
    pub note: Option<String>,
    pub normalized: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub added: usize,
    pub removed: usize,
    pub modified: usize,
    pub equal: usize,
    pub rows: usize,
    pub left_lines: usize,
    pub right_lines: usize,
    pub identical: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    /// equal | mod | add | del
    pub kind: String,
    pub lno: Option<usize>,
    pub rno: Option<usize>,
    pub l: Vec<Seg>,
    pub r: Vec<Seg>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompareResult {
    pub left: SideInfo,
    pub right: SideInfo,
    pub rows: Vec<Row>,
    pub stats: Stats,
}

fn build_rows(a: &[String], b: &[String]) -> Vec<Row> {
    let ops = myers(a, b);
    let mut rows: Vec<Row> = Vec::with_capacity(ops.len());
    let mut i = 0usize;

    while i < ops.len() {
        if let Op::Eq(li, rj) = ops[i] {
            rows.push(Row {
                kind: "equal".into(),
                lno: Some(li + 1),
                rno: Some(rj + 1),
                l: vec![Seg {
                    t: a[li].clone(),
                    k: 0,
                }],
                r: vec![Seg {
                    t: b[rj].clone(),
                    k: 0,
                }],
            });
            i += 1;
            continue;
        }

        // Gom ca mot khoi thay doi (xoa / them xen ke) roi ghep cap de hien thi "sua".
        let mut dels: Vec<usize> = Vec::new();
        let mut inss: Vec<usize> = Vec::new();
        while i < ops.len() {
            match ops[i] {
                Op::Eq(..) => break,
                Op::Del(x) => {
                    dels.push(x);
                    i += 1;
                }
                Op::Ins(y) => {
                    inss.push(y);
                    i += 1;
                }
            }
        }

        let paired = dels.len().min(inss.len());
        for p in 0..paired {
            let (l, r) = diff_words(&a[dels[p]], &b[inss[p]]);
            rows.push(Row {
                kind: "mod".into(),
                lno: Some(dels[p] + 1),
                rno: Some(inss[p] + 1),
                l,
                r,
            });
        }
        for &d in &dels[paired..] {
            rows.push(Row {
                kind: "del".into(),
                lno: Some(d + 1),
                rno: None,
                l: vec![Seg {
                    t: a[d].clone(),
                    k: 1,
                }],
                r: Vec::new(),
            });
        }
        for &ins in &inss[paired..] {
            rows.push(Row {
                kind: "add".into(),
                lno: None,
                rno: Some(ins + 1),
                l: Vec::new(),
                r: vec![Seg {
                    t: b[ins].clone(),
                    k: 1,
                }],
            });
        }
    }

    rows
}

#[tauri::command]
fn compare(left: String, right: String, options: Options) -> Result<CompareResult, String> {
    let opts = options.norm_opts();
    let forced = options.forced_format();

    let cl = canonicalize(&left, &opts, forced);
    let cr = canonicalize(&right, &opts, forced);

    let la = cl.lines();
    let lb = cr.lines();
    let rows = build_rows(&la, &lb);

    let mut stats = Stats {
        added: 0,
        removed: 0,
        modified: 0,
        equal: 0,
        rows: rows.len(),
        left_lines: la.len(),
        right_lines: lb.len(),
        identical: false,
    };
    for r in &rows {
        match r.kind.as_str() {
            "add" => stats.added += 1,
            "del" => stats.removed += 1,
            "mod" => stats.modified += 1,
            _ => stats.equal += 1,
        }
    }
    stats.identical = stats.added == 0 && stats.removed == 0 && stats.modified == 0;

    Ok(CompareResult {
        left: SideInfo {
            format: cl.format.as_str().to_string(),
            line_count: la.len(),
            note: cl.note,
            normalized: cl.text,
        },
        right: SideInfo {
            format: cr.format.as_str().to_string(),
            line_count: lb.len(),
            note: cr.note,
            normalized: cr.text,
        },
        rows,
        stats,
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![compare])
        .run(tauri::generate_context!())
        .expect("loi khi khoi dong ung dung");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows_for(a: &str, b: &str, opts: Options) -> (Vec<Row>, Stats) {
        let o = opts.norm_opts();
        let f = opts.forced_format();
        let ca = canonicalize(a, &o, f);
        let cb = canonicalize(b, &o, f);
        let la = ca.lines();
        let lb = cb.lines();
        let rows = build_rows(&la, &lb);
        let mut s = Stats {
            added: 0,
            removed: 0,
            modified: 0,
            equal: 0,
            rows: rows.len(),
            left_lines: la.len(),
            right_lines: lb.len(),
            identical: false,
        };
        for r in &rows {
            match r.kind.as_str() {
                "add" => s.added += 1,
                "del" => s.removed += 1,
                "mod" => s.modified += 1,
                _ => s.equal += 1,
            }
        }
        s.identical = s.added == 0 && s.removed == 0 && s.modified == 0;
        (rows, s)
    }

    #[test]
    fn reordered_json_array_is_identical() {
        let a = r#"{"items":[{"id":1,"name":"a"},{"id":2,"name":"b"}]}"#;
        let b = r#"{"items":[{"id":2,"name":"b"},{"id":1,"name":"a"}]}"#;
        let (_, s) = rows_for(a, b, Options::default());
        assert!(s.identical, "sap xep theo param phai loai bo khac biet ve thu tu");
    }

    #[test]
    fn detects_value_change() {
        let a = r#"{"id":1,"name":"a"}"#;
        let b = r#"{"id":1,"name":"z"}"#;
        let (rows, s) = rows_for(a, b, Options::default());
        assert_eq!(s.modified, 1);
        assert_eq!(s.added, 0);
        assert_eq!(s.removed, 0);
        let m = rows.iter().find(|r| r.kind == "mod").unwrap();
        assert!(m.l.iter().any(|x| x.k == 1));
    }

    #[test]
    fn extra_key_is_reported() {
        let a = r#"{"a":1}"#;
        let b = r#"{"a":1,"b":2}"#;
        let (_, s) = rows_for(a, b, Options::default());
        assert!(!s.identical);
        assert!(s.added >= 1);
    }

    #[test]
    fn whitespace_insensitive_mode() {
        let mut o = Options::default();
        o.format_mode = "text".into();
        o.ignore_whitespace = true;
        let (_, s) = rows_for("a   b\nc", "a b\nc", o);
        assert!(s.identical);
    }

    /// Kiem tra hop dong du lieu giua frontend (camelCase) va backend.
    #[test]
    fn frontend_payload_contract() {
        let payload = r#"{
            "formatMode": "auto",
            "sortKeys": true,
            "sortArrays": true,
            "arrayKey": "id",
            "ignoreCase": false,
            "ignoreWhitespace": false
        }"#;
        let opts: Options = serde_json::from_str(payload).expect("payload cua frontend phai deserialize duoc");
        assert!(opts.sort_keys && opts.sort_arrays);
        assert_eq!(opts.array_key, "id");

        let (rows, _) = rows_for(r#"{"a":1}"#, r#"{"a":2}"#, opts);
        let json = serde_json::to_value(&rows[0]).unwrap();
        for key in ["kind", "lno", "rno", "l", "r"] {
            assert!(json.get(key).is_some(), "thieu key {key} trong row");
        }
        let seg = serde_json::to_value(&rows[0].l[0]).unwrap();
        assert!(seg.get("t").is_some() && seg.get("k").is_some());
    }
}
