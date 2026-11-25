//! Formatting helpers shared by models and UI.

/// Human-readable byte size using Turkish unit names and decimal comma.
pub fn format_size(n: u64) -> String {
    const U: [&str; 5] = ["bayt", "KB", "MB", "GB", "TB"];
    if n < 1024 {
        return crate::i18n::tf("{} bayt", &[&n]);
    }
    let mut v = n as f64;
    let mut i = 0;
    while v >= 1024.0 && i < U.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    let s = if v < 10.0 {
        format!("{v:.2}")
    } else if v < 100.0 {
        format!("{v:.1}")
    } else {
        format!("{v:.0}")
    };
    format!("{} {}", s.replace('.', ","), U[i])
}

/// Pre-formatted modification time ("day.month.year hour:minute").
pub fn format_time(t: Option<std::time::SystemTime>) -> String {
    match t {
        Some(t) => chrono::DateTime::<chrono::Local>::from(t)
            .format("%d.%m.%Y %H:%M")
            .to_string(),
        None => String::new(),
    }
}
