//! Case-insensitive name pattern matching used by filters and search.

/// Every whitespace-separated word must match. If the pattern contains `*` or
/// `?`, wildcard matching is used instead.
#[derive(Clone)]
pub struct Pattern {
    glob: Option<Vec<char>>,
    words: Vec<String>,
}

impl Pattern {
    pub fn new(q: &str) -> Pattern {
        let q = q.trim().to_lowercase();
        if q.contains('*') || q.contains('?') {
            Pattern {
                glob: Some(q.chars().collect()),
                words: vec![],
            }
        } else {
            Pattern {
                glob: None,
                words: q.split_whitespace().map(str::to_owned).collect(),
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.glob.is_none() && self.words.is_empty()
    }

    pub fn matches(&self, name_lower: &str) -> bool {
        match &self.glob {
            Some(g) => wildcard(g, &name_lower.chars().collect::<Vec<_>>()),
            None => self.words.iter().all(|w| name_lower.contains(w.as_str())),
        }
    }
}

fn wildcard(p: &[char], s: &[char]) -> bool {
    let (mut pi, mut si, mut star, mut mark) = (0, 0, None, 0);
    while si < s.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == s[si]) {
            pi += 1;
            si += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            mark = si;
            pi += 1;
        } else if let Some(st) = star {
            pi = st + 1;
            mark += 1;
            si = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}
