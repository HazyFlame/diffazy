//! Chuan hoa du lieu truoc khi so sanh: tu dong nhan dang & format JSON/XML,
//! sap xep key / phan tu mang theo "param" de tranh lech dong gay so sanh sai.

use quick_xml::events::Event;
use quick_xml::Reader;
use serde_json::Value;
use std::cmp::Ordering;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Format {
    Json,
    Xml,
    Text,
}

impl Format {
    pub fn as_str(self) -> &'static str {
        match self {
            Format::Json => "json",
            Format::Xml => "xml",
            Format::Text => "text",
        }
    }

    pub fn from_mode(mode: &str) -> Option<Format> {
        match mode.to_ascii_lowercase().as_str() {
            "json" => Some(Format::Json),
            "xml" => Some(Format::Xml),
            "text" => Some(Format::Text),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct NormOpts {
    pub sort_keys: bool,
    pub sort_arrays: bool,
    pub array_key: String,
    pub ignore_case: bool,
    pub ignore_ws: bool,
}

impl Default for NormOpts {
    fn default() -> Self {
        Self {
            sort_keys: true,
            sort_arrays: true,
            array_key: String::new(),
            ignore_case: false,
            ignore_ws: false,
        }
    }
}

pub struct Canon {
    pub format: Format,
    pub text: String,
    pub note: Option<String>,
}

impl Canon {
    pub fn lines(&self) -> Vec<String> {
        if self.text.is_empty() {
            Vec::new()
        } else {
            self.text.lines().map(|l| l.to_string()).collect()
        }
    }
}

const AUTO_KEYS: [&str; 9] = [
    "id", "_id", "key", "code", "name", "uuid", "sku", "slug", "username",
];

// ---------------------------------------------------------------- detect

pub fn detect(input: &str) -> Option<Format> {
    let t = input.trim();
    if t.is_empty() {
        return None;
    }
    if t.starts_with('<') && parse_xml(t).is_ok() {
        return Some(Format::Xml);
    }
    if serde_json::from_str::<Value>(t).is_ok() {
        return Some(Format::Json);
    }
    if parse_xml(t).is_ok() {
        return Some(Format::Xml);
    }
    None
}

// ---------------------------------------------------------------- entry

pub fn canonicalize(input: &str, opts: &NormOpts, forced: Option<Format>) -> Canon {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Canon {
            format: forced.unwrap_or(Format::Text),
            text: String::new(),
            note: None,
        };
    }

    let fmt = forced.or_else(|| detect(input)).unwrap_or(Format::Text);

    match fmt {
        Format::Json => match serde_json::from_str::<Value>(trimmed) {
            Ok(mut v) => {
                canon_value(&mut v, opts, 0);
                let pretty = serde_json::to_string_pretty(&v)
                    .unwrap_or_else(|_| trimmed.to_string());
                Canon {
                    format: Format::Json,
                    text: post_process(&pretty, opts, true),
                    note: None,
                }
            }
            Err(e) => Canon {
                format: Format::Text,
                text: post_process(input, opts, false),
                note: Some(format!("JSON không hợp lệ ({}), đã so sánh như text thường", short_err(&e.to_string()))),
            },
        },
        Format::Xml => match parse_xml(trimmed) {
            Ok(mut root) => {
                sort_xml(&mut root, opts);
                let mut out = String::new();
                render_xml(&root, 0, opts, &mut out);
                Canon {
                    format: Format::Xml,
                    text: post_process(out.trim_end(), opts, true),
                    note: None,
                }
            }
            Err(e) => Canon {
                format: Format::Text,
                text: post_process(input, opts, false),
                note: Some(format!("XML không hợp lệ ({}), đã so sánh như text thường", e)),
            },
        },
        Format::Text => Canon {
            format: Format::Text,
            text: post_process(input, opts, false),
            note: None,
        },
    }
}

fn short_err(s: &str) -> String {
    let s = s.replace('\n', " ");
    if s.chars().count() > 90 {
        let t: String = s.chars().take(90).collect();
        format!("{t}…")
    } else {
        s
    }
}

/// Chuan hoa tung dong: trim, gop khoang trang, khong phan biet hoa/thuong.
fn post_process(text: &str, opts: &NormOpts, structured: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for (i, line) in text.lines().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        let mut l = line.to_string();
        if opts.ignore_ws && !structured {
            l = collapse_ws(&l);
        } else {
            l = l.trim_end().to_string();
        }
        if opts.ignore_case {
            l = l.to_lowercase();
        }
        out.push_str(&l);
    }
    out
}

fn collapse_ws(s: &str) -> String {
    let mut acc = String::with_capacity(s.len());
    let mut prev_ws = false;
    for ch in s.chars() {
        if ch == ' ' || ch == '\t' {
            if !prev_ws {
                acc.push(' ');
            }
            prev_ws = true;
        } else {
            acc.push(ch);
            prev_ws = false;
        }
    }
    acc.trim().to_string()
}

// ---------------------------------------------------------------- JSON

fn canon_value(v: &mut Value, opts: &NormOpts, depth: usize) {
    match v {
        Value::Object(map) => {
            let keys: Vec<String> = map.keys().cloned().collect();
            for k in keys {
                if let Some(child) = map.get_mut(&k) {
                    canon_value(child, opts, depth + 1);
                }
            }
            if opts.sort_keys {
                let mut items: Vec<(String, Value)> = std::mem::take(map).into_iter().collect();
                items.sort_by(|a, b| a.0.cmp(&b.0));
                for (k, val) in items {
                    map.insert(k, val);
                }
            }
        }
        Value::Array(arr) => {
            for item in arr.iter_mut() {
                canon_value(item, opts, depth + 1);
            }
            if opts.sort_arrays {
                sort_json_array(arr, opts);
            }
        }
        _ => {}
    }
}

fn sort_json_array(arr: &mut [Value], opts: &NormOpts) {
    if arr.len() < 2 {
        return;
    }
    let all_obj = arr.iter().all(|v| v.is_object());
    if all_obj {
        if let Some(key) = pick_key(arr, &opts.array_key) {
            arr.sort_by(|a, b| {
                let ka = a.get(&key).map(scalar_str).unwrap_or_default();
                let kb = b.get(&key).map(scalar_str).unwrap_or_default();
                natural_cmp(&ka, &kb)
            });
        } else {
            arr.sort_by_cached_key(|v| serde_json::to_string(v).unwrap_or_default());
        }
    } else if arr.iter().all(|v| !v.is_object() && !v.is_array()) {
        arr.sort_by(|a, b| natural_cmp(&scalar_str(a), &scalar_str(b)));
    } else {
        arr.sort_by_cached_key(|v| serde_json::to_string(v).unwrap_or_default());
    }
}

/// Tim field dung lam khoa sap xep: uu tien tham so nguoi dung nhap, sau do auto-detect.
fn pick_key(arr: &[Value], hint: &str) -> Option<String> {
    let hint = hint.trim();
    if !hint.is_empty() {
        let found = arr.iter().all(|v| {
            v.as_object()
                .map(|m| m.keys().any(|k| k.eq_ignore_ascii_case(hint)))
                .unwrap_or(false)
        });
        if found {
            return Some(hint.to_string());
        }
    }
    for cand in AUTO_KEYS {
        if arr.iter().all(|v| v.get(cand).is_some()) {
            return Some(cand.to_string());
        }
    }
    None
}

fn scalar_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Null => String::new(),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

/// So sanh "tu nhien": neu ca hai la so thi so sanh theo so, nguoc lai theo chuoi.
fn natural_cmp(a: &str, b: &str) -> Ordering {
    match (a.parse::<f64>(), b.parse::<f64>()) {
        (Ok(x), Ok(y)) => x.partial_cmp(&y).unwrap_or(Ordering::Equal),
        _ => a.cmp(b),
    }
}

// ---------------------------------------------------------------- XML

pub struct XNode {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<XNode>,
    pub text: String,
}

fn local_name(raw: &[u8]) -> String {
    let s = String::from_utf8_lossy(raw).to_string();
    match s.rsplit_once(':') {
        Some((_, local)) => local.to_string(),
        None => s,
    }
}

pub fn parse_xml(src: &str) -> Result<XNode, String> {
    let mut reader = Reader::from_str(src);
    let mut stack: Vec<XNode> = Vec::new();
    let mut root: Option<XNode> = None;
    let mut buf: Vec<u8> = Vec::new();

    loop {
        let ev = reader.read_event_into(&mut buf);
        match ev {
            Err(_e) => return Err(format!("lỗi cú pháp tại vị trí {}", reader.buffer_position())),
            Ok(Event::Eof) => break,
            Ok(Event::Start(e)) => {
                let attrs = read_attrs(&e)?;
                stack.push(XNode {
                    name: local_name(e.name().as_ref()),
                    attrs,
                    children: Vec::new(),
                    text: String::new(),
                });
            }
            Ok(Event::Empty(e)) => {
                let attrs = read_attrs(&e)?;
                let node = XNode {
                    name: local_name(e.name().as_ref()),
                    attrs,
                    children: Vec::new(),
                    text: String::new(),
                };
                attach(&mut stack, &mut root, node);
            }
            Ok(Event::End(_)) => {
                if let Some(node) = stack.pop() {
                    attach(&mut stack, &mut root, node);
                }
            }
            Ok(Event::Text(t)) => {
                let s = t.unescape().map_err(|e| e.to_string())?.to_string();
                if let Some(top) = stack.last_mut() {
                    top.text.push_str(&s);
                }
            }
            Ok(Event::CData(t)) => {
                let s = String::from_utf8_lossy(t.as_ref()).to_string();
                if let Some(top) = stack.last_mut() {
                    top.text.push_str(&s);
                }
            }
            Ok(_) => {}
        }
        buf.clear();
    }

    root.ok_or_else(|| "không tìm thấy phần tử gốc".to_string())
}

fn read_attrs(e: &quick_xml::events::BytesStart) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    for attr in e.attributes() {
        let attr = attr.map_err(|err| err.to_string())?;
        let k = local_name(attr.key.as_ref());
        let v = attr
            .unescape_value()
            .map_err(|err| err.to_string())?
            .to_string();
        out.push((k, v));
    }
    Ok(out)
}

fn attach(stack: &mut Vec<XNode>, root: &mut Option<XNode>, node: XNode) {
    match stack.last_mut() {
        Some(parent) => parent.children.push(node),
        None => {
            if root.is_none() {
                *root = Some(node);
            }
        }
    }
}

fn sort_xml(node: &mut XNode, opts: &NormOpts) {
    for c in node.children.iter_mut() {
        sort_xml(c, opts);
    }
    if !opts.sort_arrays || node.children.len() < 2 {
        return;
    }
    let key = if opts.array_key.trim().is_empty() {
        "id".to_string()
    } else {
        opts.array_key.trim().to_string()
    };
    let get_key = |n: &XNode| -> String {
        n.attrs
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(&key))
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    };
    // Sap xep theo (ten the, gia tri khoa, chu ky noi dung) de thu tu luon xac dinh
    // du dau vao dao lon the nao.
    node.children.sort_by(|a, b| {
        a.name
            .cmp(&b.name)
            .then_with(|| natural_cmp(&get_key(a), &get_key(b)))
            .then_with(|| signature(a).cmp(&signature(b)))
    });
}

/// Dang rut gon cua mot node, dung lam khoa sap xep on dinh.
fn signature(node: &XNode) -> String {
    let mut attrs = node.attrs.clone();
    attrs.sort_by(|a, b| a.0.cmp(&b.0));
    let mut s = String::new();
    s.push('<');
    s.push_str(&node.name);
    for (k, v) in &attrs {
        s.push_str(&format!(" {}=\"{}\"", k, v));
    }
    s.push('>');
    s.push_str(node.text.trim());
    for c in &node.children {
        s.push_str(&signature(c));
    }
    s.push_str("</>");
    s
}

fn escape_text(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn escape_attr(s: &str) -> String {
    escape_text(s).replace('"', "&quot;")
}

fn render_xml(node: &XNode, indent: usize, opts: &NormOpts, out: &mut String) {
    let pad = "  ".repeat(indent);
    let mut attrs = node.attrs.clone();
    if opts.sort_keys {
        attrs.sort_by(|a, b| a.0.cmp(&b.0));
    }
    let attr_str: String = attrs
        .iter()
        .map(|(k, v)| format!(" {}=\"{}\"", k, escape_attr(v)))
        .collect();
    let text = node.text.trim();

    if node.children.is_empty() {
        if text.is_empty() {
            out.push_str(&format!("{pad}<{}{} />\n", node.name, attr_str));
        } else {
            out.push_str(&format!(
                "{pad}<{}{}>{}</{}>\n",
                node.name,
                attr_str,
                escape_text(text),
                node.name
            ));
        }
        return;
    }

    out.push_str(&format!("{pad}<{}{}>\n", node.name, attr_str));
    if !text.is_empty() {
        out.push_str(&format!("{pad}  {}\n", escape_text(text)));
    }
    for c in &node.children {
        render_xml(c, indent + 1, opts, out);
    }
    out.push_str(&format!("{pad}</{}>\n", node.name));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_sorts_keys_and_arrays() {
        let a = r#"{"b":1,"a":[{"id":2,"v":"x"},{"id":1,"v":"y"}]}"#;
        let b = r#"{"a":[{"v":"y","id":1},{"v":"x","id":2}],"b":1}"#;
        let o = NormOpts::default();
        let ca = canonicalize(a, &o, None);
        let cb = canonicalize(b, &o, None);
        assert_eq!(ca.format, Format::Json);
        assert_eq!(ca.text, cb.text, "hai bieu dien khac thu tu phai ra cung chuan hoa");
    }

    #[test]
    fn json_array_sorted_by_param() {
        let a = r#"[{"id":2},{"id":1}]"#;
        let b = r#"[{"id":1},{"id":2}]"#;
        let o = NormOpts::default();
        assert_eq!(
            canonicalize(a, &o, None).text,
            canonicalize(b, &o, None).text
        );
    }

    #[test]
    fn xml_sorts_children_and_attrs() {
        let a = r#"<r><i b="2" a="1">x</i><i b="1" a="2">y</i></r>"#;
        let b = r#"<r><i a="2" b="1">y</i><i a="1" b="2">x</i></r>"#;
        let o = NormOpts::default();
        let ca = canonicalize(a, &o, None);
        let cb = canonicalize(b, &o, None);
        assert_eq!(ca.format, Format::Xml);
        assert_eq!(ca.text, cb.text);
    }

    #[test]
    fn invalid_json_falls_back_to_text() {
        let o = NormOpts::default();
        // Khi nguoi dung ep che do JSON nhung du lieu hong -> bao loi va so sanh nhu text.
        let c = canonicalize("{ not json", &o, Some(Format::Json));
        assert_eq!(c.format, Format::Text);
        assert!(c.note.is_some());
    }
}
