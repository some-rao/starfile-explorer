//! Entry matching and scoring.


// ---------------------------------------------------------------- scoring

/// Scores a name against the free query terms and returns the byte ranges that
/// matched, so the label can tint them with the accent color.
pub fn score(name_lower: &str, terms: &[String]) -> Option<(i32, Vec<(usize, usize)>)> {
    if terms.is_empty() {
        return Some((0, Vec::new()));
    }
    let mut total = 0i32;
    let mut spans: Vec<(usize, usize)> = Vec::new();
    for term in terms {
        let t = term.to_lowercase();
        if t.is_empty() {
            continue;
        }
        let (s, sp) = match_term(name_lower, &t)?;
        total += s;
        for span in sp {
            if !spans.contains(&span) {
                spans.push(span);
            }
        }
    }
    Some((total, spans))
}

pub(crate) fn match_term(name: &str, term: &str) -> Option<(i32, Vec<(usize, usize)>)> {
    if name == term {
        return Some((1000, vec![(0, name.len())]));
    }
    if name.starts_with(term) {
        return Some((800, vec![(0, term.len())]));
    }

    // Word start (`report` in `yearly-report.pdf`).
    let bytes = name.as_bytes();
    for i in 0..name.len() {
        if i + term.len() > name.len() {
            break;
        }
        let boundary = i == 0
            || matches!(
                bytes[i - 1] as char,
                ' ' | '-' | '_' | '.' | '/' | '\\' | '('
            );
        if boundary && name[i..].starts_with(term) {
            return Some((600, vec![(i, i + term.len())]));
        }
    }

    if let Some(pos) = name.find(term) {
        return Some((400, vec![(pos, pos + term.len())]));
    }

    // Loose subsequence match (`rpt` in `report`).
    let nchars: Vec<char> = name.chars().collect();
    let mut byte_offsets: Vec<usize> = name.char_indices().map(|(b, _)| b).collect();
    byte_offsets.push(name.len());
    let mut matched: Vec<(usize, usize)> = Vec::new();
    let mut ci = 0usize;
    for tc in term.chars() {
        while ci < nchars.len() && nchars[ci] != tc {
            ci += 1;
        }
        if ci >= nchars.len() {
            return None;
        }
        matched.push((byte_offsets[ci], byte_offsets[ci + 1]));
        ci += 1;
    }

    let mut merged: Vec<(usize, usize)> = Vec::new();
    let mut cur: Option<(usize, usize)> = None;
    for (start, end) in matched {
        match cur {
            Some((cs, ce)) if ce == start => cur = Some((cs, end)),
            Some(previous) => {
                merged.push(previous);
                cur = Some((start, end));
            }
            None => cur = Some((start, end)),
        }
    }
    if let Some(last) = cur {
        merged.push(last);
    }
    Some((200, merged))
}

