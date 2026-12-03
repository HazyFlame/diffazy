//! Diff theo dong (Myers O(ND)) + diff theo tu o muc ky tu de to mau chi tiet.

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Eq(usize, usize),
    Del(usize),
    Ins(usize),
}

#[derive(Clone, Debug, Serialize)]
pub struct Seg {
    pub t: String,
    /// 0 = giong nhau, 1 = khac nhau
    pub k: u8,
}

// ---------------------------------------------------------------- Myers

pub fn myers(a: &[String], b: &[String]) -> Vec<Op> {
    let n = a.len();
    let m = b.len();
    if n == 0 {
        return (0..m).map(Op::Ins).collect();
    }
    if m == 0 {
        return (0..n).map(Op::Del).collect();
    }

    let mut pre = 0usize;
    while pre < n && pre < m && a[pre] == b[pre] {
        pre += 1;
    }
    let mut suf = 0usize;
    while suf < n - pre && suf < m - pre && a[n - 1 - suf] == b[m - 1 - suf] {
        suf += 1;
    }

    let mut ops: Vec<Op> = Vec::with_capacity(n + m);
    for i in 0..pre {
        ops.push(Op::Eq(i, i));
    }
    for op in myers_core(&a[pre..n - suf], &b[pre..m - suf]) {
        ops.push(match op {
            Op::Eq(i, j) => Op::Eq(i + pre, j + pre),
            Op::Del(i) => Op::Del(i + pre),
            Op::Ins(j) => Op::Ins(j + pre),
        });
    }
    for k in 0..suf {
        ops.push(Op::Eq(n - suf + k, m - suf + k));
    }
    ops
}

fn myers_core(a: &[String], b: &[String]) -> Vec<Op> {
    let n = a.len() as isize;
    let m = b.len() as isize;
    if n == 0 {
        return (0..m as usize).map(Op::Ins).collect();
    }
    if m == 0 {
        return (0..n as usize).map(Op::Del).collect();
    }

    let max = (n + m) as usize;
    // Doan qua dai: danh doi do chinh xac de giu toc do.
    if max > 12_000 {
        let mut ops = Vec::with_capacity(max);
        for i in 0..n as usize {
            ops.push(Op::Del(i));
        }
        for j in 0..m as usize {
            ops.push(Op::Ins(j));
        }
        return ops;
    }

    let off = max as isize;
    let mut v = vec![0isize; 2 * max + 2];
    let mut trace: Vec<Vec<isize>> = Vec::with_capacity(max + 1);
    let mut found = false;

    for d in 0..=(max as isize) {
        trace.push(v.clone());
        let mut k = -d;
        while k <= d {
            let idx = (off + k) as usize;
            let mut x = if k == -d || (k != d && v[idx - 1] < v[idx + 1]) {
                v[idx + 1]
            } else {
                v[idx - 1] + 1
            };
            let mut y = x - k;
            while x < n && y < m && a[x as usize] == b[y as usize] {
                x += 1;
                y += 1;
            }
            v[idx] = x;
            if x >= n && y >= m {
                found = true;
                break;
            }
            k += 2;
        }
        if found {
            break;
        }
    }

    let mut rev: Vec<Op> = Vec::new();
    let mut x = n;
    let mut y = m;
    let mut d = trace.len() as isize - 1;
    while d >= 0 {
        let vprev = &trace[d as usize];
        let k = x - y;
        let idx = (off + k) as usize;
        if d == 0 {
            while x > 0 && y > 0 {
                x -= 1;
                y -= 1;
                rev.push(Op::Eq(x as usize, y as usize));
            }
            break;
        }
        let prev_k = if k == -d || (k != d && vprev[idx - 1] < vprev[idx + 1]) {
            k + 1
        } else {
            k - 1
        };
        let prev_x = vprev[(off + prev_k) as usize];
        let prev_y = prev_x - prev_k;
        while x > prev_x && y > prev_y {
            x -= 1;
            y -= 1;
            rev.push(Op::Eq(x as usize, y as usize));
        }
        if x == prev_x {
            y -= 1;
            rev.push(Op::Ins(y as usize));
        } else {
            x -= 1;
            rev.push(Op::Del(x as usize));
        }
        d -= 1;
    }
    rev.reverse();
    rev
}

// ---------------------------------------------------------------- word diff

fn tokenize(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut cls = 0u8;
    for ch in s.chars() {
        let c = if ch.is_alphanumeric() || ch == '_' {
            1
        } else if ch == ' ' || ch == '\t' {
            2
        } else {
            3
        };
        if c == cls {
            cur.push(ch);
        } else {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            cur.push(ch);
            cls = c;
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn push_seg(v: &mut Vec<Seg>, text: &str, k: u8) {
    if text.is_empty() {
        return;
    }
    if let Some(last) = v.last_mut() {
        if last.k == k {
            last.t.push_str(text);
            return;
        }
    }
    v.push(Seg {
        t: text.to_string(),
        k,
    });
}

/// Tra ve (segments ben trai, segments ben phai) voi cac doan khac nhau duoc danh dau k = 1.
pub fn diff_words(a: &str, b: &str) -> (Vec<Seg>, Vec<Seg>) {
    if a == b {
        return (
            vec![Seg {
                t: a.to_string(),
                k: 0,
            }],
            vec![Seg {
                t: b.to_string(),
                k: 0,
            }],
        );
    }
    // Dong qua dai: chi to mau ca dong cho nhanh.
    if a.chars().count() > 4000 || b.chars().count() > 4000 {
        return (
            vec![Seg {
                t: a.to_string(),
                k: 1,
            }],
            vec![Seg {
                t: b.to_string(),
                k: 1,
            }],
        );
    }

    let ta = tokenize(a);
    let tb = tokenize(b);
    let ops = myers(&ta, &tb);

    let mut left: Vec<Seg> = Vec::new();
    let mut right: Vec<Seg> = Vec::new();
    for op in ops {
        match op {
            Op::Eq(i, j) => {
                push_seg(&mut left, &ta[i], 0);
                push_seg(&mut right, &tb[j], 0);
            }
            Op::Del(i) => push_seg(&mut left, &ta[i], 1),
            Op::Ins(j) => push_seg(&mut right, &tb[j], 1),
        }
    }
    if left.is_empty() {
        left.push(Seg {
            t: String::new(),
            k: 0,
        });
    }
    if right.is_empty() {
        right.push(Seg {
            t: String::new(),
            k: 0,
        });
    }
    (left, right)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn identical_is_all_equal() {
        let a = v(&["x", "y", "z"]);
        let ops = myers(&a, &a);
        assert_eq!(ops.len(), 3);
        assert!(ops.iter().all(|o| matches!(o, Op::Eq(..))));
    }

    #[test]
    fn detects_single_change() {
        let a = v(&["a", "b", "c"]);
        let b = v(&["a", "B", "c"]);
        let ops = myers(&a, &b);
        let dels = ops.iter().filter(|o| matches!(o, Op::Del(_))).count();
        let inss = ops.iter().filter(|o| matches!(o, Op::Ins(_))).count();
        assert_eq!((dels, inss), (1, 1));
    }

    #[test]
    fn detects_insert_and_delete() {
        let a = v(&["a", "b", "c", "d"]);
        let b = v(&["a", "c", "d", "e"]);
        let ops = myers(&a, &b);
        assert_eq!(ops.iter().filter(|o| matches!(o, Op::Del(_))).count(), 1);
        assert_eq!(ops.iter().filter(|o| matches!(o, Op::Ins(_))).count(), 1);
    }

    #[test]
    fn word_diff_marks_only_changed_token() {
        let (l, r) = diff_words("\"id\": 1,", "\"id\": 2,");
        assert!(l.iter().any(|s| s.k == 1 && s.t.contains('1')));
        assert!(r.iter().any(|s| s.k == 1 && s.t.contains('2')));
        // phan chung phai duoc giu lai
        assert!(l.iter().any(|s| s.k == 0 && s.t.contains("id")));
    }
}
