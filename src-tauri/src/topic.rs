//! Topic file format: a small YAML-compatible front-matter block followed by
//! the Markdown body. See ARCHITECTURE.md → "Topic file format".
//!
//! We parse a strict subset (`key: value` lines; values plain or JSON-style
//! double-quoted) rather than pulling in a YAML library. Unknown keys are kept
//! and written back, so newer versions of the app can add fields safely.

use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Topic {
    pub id: String,
    pub parent: Option<String>,
    pub pos: String,
    pub title: String,
    pub kind: String,
    pub created: Option<String>,
    pub modified: Option<String>,
    /// Unrecognised front-matter keys, preserved in order.
    #[serde(default)]
    pub extra: Vec<(String, String)>,
    pub body: String,
}

/// New topic id: `t_` + lowercase ULID (unique across machines, sortable by creation).
pub fn new_id() -> String {
    format!("t_{}", ulid::Ulid::new().to_string().to_lowercase())
}

/// Current UTC time as RFC 3339 with second precision, e.g. `2026-11-25T17:40:00Z`.
pub fn now() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Civil-from-days (Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// Seconds since the epoch for a stamp written by [`now`], accepting both
/// `HH:MM:SS` and the `HH-MM-SS` form used in history file names. `None` if
/// it isn't one of ours.
pub fn stamp_secs(stamp: &str) -> Option<i64> {
    let b = stamp.as_bytes();
    if b.len() < 20 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' {
        return None;
    }
    let num = |from: usize, to: usize| stamp.get(from..to)?.parse::<i64>().ok();
    let (y, m, d) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let (hh, mm, ss) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || hh > 23 || mm > 59 || ss > 60 {
        return None;
    }
    // Days-from-civil (Howard Hinnant), the inverse of `now`.
    let y = y - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + hh * 3600 + mm * 60 + ss)
}

/// Can `v` be written as a plain YAML scalar that every YAML reader keeps as
/// the same string? Otherwise it's written JSON-quoted (valid YAML too).
fn plain_ok(v: &str) -> bool {
    !v.is_empty()
        && v.chars().all(|c| c.is_alphanumeric() || " _-./:()".contains(c))
        && v.chars().next().is_some_and(|c| c.is_alphanumeric() || c == '_')
        && !v.ends_with(' ')
        && !v.ends_with(':')
        && !v.contains(": ")
        && v.chars().any(|c| c.is_alphabetic())
        && !matches!(
            v.to_ascii_lowercase().as_str(),
            "true" | "false" | "yes" | "no" | "on" | "off" | "null" | "y" | "n"
        )
}

fn encode(v: &str) -> String {
    if plain_ok(v) {
        v.to_string()
    } else {
        serde_json::to_string(v).expect("string encodes")
    }
}

fn decode(v: &str) -> String {
    let v = v.trim();
    if v.starts_with('"') {
        serde_json::from_str(v).unwrap_or_else(|_| v.trim_matches('"').to_string())
    } else if v.len() >= 2 && v.starts_with('\'') && v.ends_with('\'') {
        v[1..v.len() - 1].replace("''", "'")
    } else {
        v.to_string()
    }
}

/// Single-line, trimmed — titles and other header values can't span lines.
pub fn clean_line(s: &str) -> String {
    s.split(['\n', '\r']).map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ")
}

/// `@ref(id)` / `@doc(id)` lines in a body, in order: (kind, target id).
/// A reference must be alone on its line (surrounding spaces allowed).
pub fn references(body: &str) -> Vec<(&'static str, String)> {
    body.lines()
        .filter_map(|l| {
            let l = l.trim();
            let (kind, rest) = if let Some(r) = l.strip_prefix("@ref(") {
                ("ref", r)
            } else if let Some(r) = l.strip_prefix("@doc(") {
                ("doc", r)
            } else {
                return None;
            };
            let id = rest.strip_suffix(')')?;
            (!id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'))
                .then(|| (kind, id.to_string()))
        })
        .collect()
}

/// Longest title kept, in characters. Longer text belongs in the body.
pub const MAX_TITLE: usize = 300;

/// A title: one trimmed line, at most `MAX_TITLE` characters.
pub fn clean_title(s: &str) -> String {
    let line = clean_line(s);
    match line.char_indices().nth(MAX_TITLE) {
        Some((i, _)) => line[..i].trim_end().to_string(),
        None => line,
    }
}

impl Topic {
    pub fn parse(text: &str) -> Result<Topic, String> {
        let text = text.replace("\r\n", "\n");
        let rest = text.strip_prefix("---\n").ok_or("missing front matter")?;
        let (header, body) = match rest.find("\n---\n") {
            Some(i) => (&rest[..i], &rest[i + 5..]),
            None if rest.ends_with("\n---") => (&rest[..rest.len() - 4], ""),
            None if rest.starts_with("---\n") => ("", &rest[4..]),
            None => return Err("unterminated front matter".into()),
        };
        let mut t = Topic { body: body.to_string(), ..Default::default() };
        for line in header.lines() {
            let line = line.trim_end();
            if line.is_empty() || line.trim_start().starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once(':') else { continue };
            let (k, v) = (k.trim(), decode(v));
            match k {
                "id" => t.id = v,
                "parent" => t.parent = Some(v).filter(|p| !p.is_empty() && p != "null"),
                "pos" => t.pos = v,
                "title" => t.title = v,
                "kind" => t.kind = v,
                "created" => t.created = Some(v),
                "modified" => t.modified = Some(v),
                _ => t.extra.push((k.to_string(), v)),
            }
        }
        if t.id.is_empty() {
            return Err("missing id".into());
        }
        if t.kind.is_empty() {
            t.kind = "topic".into();
        }
        Ok(t)
    }

    pub fn serialize(&self) -> String {
        let mut out = String::from("---\n");
        let mut field = |k: &str, v: &str| {
            out.push_str(k);
            out.push_str(": ");
            out.push_str(&encode(&clean_line(v)));
            out.push('\n');
        };
        field("id", &self.id);
        if let Some(p) = &self.parent {
            field("parent", p);
        }
        field("pos", &self.pos);
        field("title", &self.title);
        field("kind", &self.kind);
        if let Some(c) = &self.created {
            field("created", c);
        }
        if let Some(m) = &self.modified {
            field("modified", m);
        }
        for (k, v) in &self.extra {
            field(k, v);
        }
        out.push_str("---\n");
        out.push_str(&self.body);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Topic {
        Topic {
            id: new_id(),
            parent: Some("t_parent".into()),
            pos: "a1V".into(),
            title: "Shell companies: \"Acme\" #2, Bob's".into(),
            kind: "topic".into(),
            created: Some(now()),
            modified: Some(now()),
            extra: vec![("ai".into(), "exclude".into())],
            body: "Body with **bold**.\n\n---\n\nA rule above, not front matter.\n".into(),
        }
    }

    #[test]
    fn round_trip() {
        let t = sample();
        let s = t.serialize();
        assert_eq!(Topic::parse(&s).unwrap(), t);
    }

    #[test]
    fn plain_values_stay_plain() {
        let s = sample().serialize();
        assert!(s.contains("\npos: a1V\n"));
        assert!(s.contains("\nkind: topic\n"));
        assert!(s.contains("\ntitle: \"Shell companies:"));
        assert!(s.contains(&format!("\ncreated: {}\n", sample().created.unwrap())));
    }

    #[test]
    fn titles_needing_quotes() {
        for title in ["2024", "yes", "- dash", "trailing: ", "#hash", "", "Ünïcode ok"] {
            let t = Topic { id: "x".into(), title: title.into(), ..Default::default() };
            let back = Topic::parse(&t.serialize()).unwrap();
            assert_eq!(back.title, title.trim(), "{title}");
        }
    }

    #[test]
    fn empty_body_and_crlf() {
        let t = Topic::parse("---\r\nid: documents\r\ntitle: Documents\r\n---\r\n").unwrap();
        assert_eq!((t.id.as_str(), t.title.as_str(), t.body.as_str()), ("documents", "Documents", ""));
        assert_eq!(t.kind, "topic");
        assert!(Topic::parse("no header").is_err());
        assert!(Topic::parse("---\ntitle: x\n---\n").is_err());
    }

    #[test]
    fn finds_references() {
        let body = "Text @ref(t_inline) not alone\n@ref(t_a)\n  @doc(d_1)  \n@ref()\n@ref(t b)\n@ref(t_c)";
        assert_eq!(
            references(body),
            [("ref", "t_a".to_string()), ("doc", "d_1".to_string()), ("ref", "t_c".to_string())]
        );
    }

    #[test]
    fn titles_are_capped() {
        let long = "word ".repeat(1000);
        let t = clean_title(&long);
        assert!(t.chars().count() <= MAX_TITLE);
        assert!(t.starts_with("word word"));
        assert_eq!(clean_title("  a\nb  "), "a b");
        let accents = "é".repeat(MAX_TITLE + 5);
        assert_eq!(clean_title(&accents).chars().count(), MAX_TITLE);
    }

    #[test]
    fn now_format() {
        let n = now();
        assert_eq!(n.len(), 20, "{n}");
        assert!(n.ends_with('Z') && n.as_bytes()[10] == b'T');
    }
}
