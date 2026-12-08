//! Helpers for AI rich messages: HTML-to-text, code highlighting tokenizer,
//! text rendering of tables/submessages and `extract_rich_text` for received
//! `richResponseMessage` payloads.

use crate::proto::ai_rich_response_code_metadata::AiRichResponseCodeBlock;
use crate::proto::{AiRichResponseMessage, AiRichResponseSubMessage, Message};
use base64::Engine;
use serde_json::Value;

pub const AI_RICH_SUB_GRID_IMAGE: i32 = 1;
pub const AI_RICH_SUB_TEXT: i32 = 2;
pub const AI_RICH_SUB_INLINE_IMAGE: i32 = 3;
pub const AI_RICH_SUB_TABLE: i32 = 4;
pub const AI_RICH_SUB_CODE: i32 = 5;
pub const AI_RICH_SUB_DYNAMIC: i32 = 6;
pub const AI_RICH_SUB_MAP: i32 = 7;
pub const AI_RICH_SUB_LATEX: i32 = 8;
pub const AI_RICH_SUB_CONTENT_ITEMS: i32 = 9;

pub const HL_DEFAULT: i32 = 0;
pub const HL_KEYWORD: i32 = 1;
pub const HL_METHOD: i32 = 2;
pub const HL_STRING: i32 = 3;
pub const HL_NUMBER: i32 = 4;
pub const HL_COMMENT: i32 = 5;

// ---------------------------------------------------------------------------
// HTML -> plain text
// ---------------------------------------------------------------------------

fn decode_entity(name: &str) -> Option<String> {
    let s = match name {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" => "'",
        "nbsp" => " ",
        "copy" => "\u{a9}",
        "hellip" => "\u{2026}",
        "mdash" => "\u{2014}",
        "ndash" => "\u{2013}",
        "bull" => "\u{2022}",
        _ => {
            let num = name.strip_prefix('#')?;
            let code = if let Some(hex) = num.strip_prefix('x').or_else(|| num.strip_prefix('X')) {
                u32::from_str_radix(hex, 16).ok()?
            } else {
                num.parse::<u32>().ok()?
            };
            return char::from_u32(code).map(|c| c.to_string());
        }
    };
    Some(s.to_string())
}

/// Decodes the basic HTML entities (`&amp; &lt; &gt; &quot; &#39; &#x27; &nbsp;`...).
pub fn decode_html_entities(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(pos) = rest.find('&') {
        out.push_str(&rest[..pos]);
        let after = &rest[pos + 1..];
        match after.find(';') {
            Some(end) if end <= 10 && end > 0 => {
                if let Some(dec) = decode_entity(&after[..end]) {
                    out.push_str(&dec);
                    rest = &after[end + 1..];
                    continue;
                }
                out.push('&');
                rest = after;
            }
            _ => {
                out.push('&');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

fn ensure_break(out: &mut String, n: usize) {
    if out.is_empty() {
        return;
    }
    while out.ends_with(' ') {
        out.pop();
    }
    let trailing = out.chars().rev().take_while(|c| *c == '\n').count();
    for _ in trailing..n {
        out.push('\n');
    }
}

/// Converts an HTML fragment into readable plain text: strips tags, decodes
/// entities and keeps line breaks for `<br>`, `<p>`, `<li>`, headings, etc.
pub fn html_to_plain_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut chars = html.char_indices().peekable();
    let mut skip_until: Option<&'static str> = None;
    let mut text_buf = String::new();

    macro_rules! flush_text {
        () => {
            if !text_buf.is_empty() {
                let decoded = decode_html_entities(&text_buf);
                for c in decoded.chars() {
                    if c.is_whitespace() && c != '\u{a0}' {
                        if !out.is_empty() && !out.ends_with(' ') && !out.ends_with('\n') {
                            out.push(' ');
                        }
                    } else {
                        out.push(if c == '\u{a0}' { ' ' } else { c });
                    }
                }
                text_buf.clear();
            }
        };
    }

    while let Some((i, c)) = chars.next() {
        if c != '<' {
            if skip_until.is_none() {
                text_buf.push(c);
            }
            continue;
        }
        // comment
        if html[i..].starts_with("<!--") {
            let end = html[i..].find("-->").map(|e| i + e + 3).unwrap_or(html.len());
            while chars.peek().is_some_and(|(j, _)| *j < end) {
                chars.next();
            }
            continue;
        }
        let Some(rel_end) = html[i..].find('>') else {
            if skip_until.is_none() {
                text_buf.push(c);
            }
            continue;
        };
        let end = i + rel_end;
        let tag_src = &html[i + 1..end];
        while chars.peek().is_some_and(|(j, _)| *j <= end) {
            chars.next();
        }
        let closing = tag_src.starts_with('/');
        let name: String = tag_src
            .trim_start_matches('/')
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect::<String>()
            .to_ascii_lowercase();
        if name.is_empty() {
            if skip_until.is_none() {
                text_buf.push('<');
                text_buf.push_str(tag_src);
                text_buf.push('>');
            }
            continue;
        }
        if let Some(stop) = skip_until {
            if closing && name == stop {
                skip_until = None;
            }
            continue;
        }
        flush_text!();
        match name.as_str() {
            "script" | "style" | "head" if !closing => {
                skip_until = Some(match name.as_str() {
                    "script" => "script",
                    "style" => "style",
                    _ => "head",
                });
            }
            "br" | "tr" | "div" | "section" | "article" | "header" | "footer" | "pre"
            | "blockquote" | "hr" => ensure_break(&mut out, 1),
            "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "ul" | "ol" | "table" => {
                ensure_break(&mut out, 2)
            }
            "li" => {
                ensure_break(&mut out, 1);
                if !closing {
                    out.push_str("\u{2022} ");
                }
            }
            "td" | "th" if !closing && !out.is_empty() && !out.ends_with('\n') => {
                out.push_str(" | ");
            }
            _ => {}
        }
    }
    flush_text!();
    let lines: Vec<&str> = out.lines().map(|l| l.trim()).collect();
    let mut result = String::with_capacity(out.len());
    let mut blank = 0;
    for l in lines {
        if l.is_empty() {
            blank += 1;
            if blank > 1 || result.is_empty() {
                continue;
            }
        } else {
            blank = 0;
        }
        if !result.is_empty() {
            result.push('\n');
        }
        result.push_str(l);
    }
    result.trim().to_string()
}

// ---------------------------------------------------------------------------
// Code tokenizer
// ---------------------------------------------------------------------------

const KEYWORDS: &[&str] = &[
    "fn", "let", "mut", "pub", "use", "mod", "struct", "enum", "impl", "trait", "match", "if",
    "else", "elif", "for", "while", "loop", "in", "return", "break", "continue", "const",
    "static", "async", "await", "move", "self", "Self", "super", "crate", "where", "type", "as",
    "function", "var", "class", "extends", "new", "this", "import", "export", "from", "default",
    "def", "lambda", "pass", "with", "try", "except", "catch", "finally", "throw", "raise",
    "yield", "package", "interface", "public", "private", "protected", "void", "int", "bool",
    "true", "false", "null", "None", "True", "False", "nil", "undefined", "and", "or", "not",
    "is", "del", "global", "switch", "case", "do", "final", "abstract", "namespace", "using",
    "func", "go", "defer", "select", "chan", "range", "SELECT", "FROM", "WHERE", "INSERT",
    "UPDATE", "DELETE", "JOIN", "ON", "GROUP", "BY", "ORDER", "LIMIT", "CREATE", "TABLE",
];

fn line_comment_prefix(language: &str) -> &'static [&'static str] {
    match language.to_ascii_lowercase().as_str() {
        "python" | "py" | "bash" | "sh" | "shell" | "zsh" | "ruby" | "rb" | "yaml" | "yml"
        | "toml" | "perl" | "r" | "makefile" | "dockerfile" => &["#"],
        "sql" | "lua" | "haskell" => &["--"],
        _ => &["//", "#"],
    }
}

/// Splits `code` into `(highlight_type, text)` tokens. Concatenating all the
/// token texts always reproduces `code` exactly. Consecutive tokens of the same
/// type are merged.
pub fn tokenize_code(language: &str, code: &str) -> Vec<(i32, String)> {
    let chars: Vec<char> = code.chars().collect();
    let prefixes = line_comment_prefix(language);
    let mut tokens: Vec<(i32, String)> = Vec::new();
    let mut push = |t: i32, s: String| {
        if s.is_empty() {
            return;
        }
        if let Some(last) = tokens.last_mut() {
            if last.0 == t {
                last.1.push_str(&s);
                return;
            }
        }
        tokens.push((t, s));
    };
    let starts = |i: usize, p: &str| -> bool {
        let pc: Vec<char> = p.chars().collect();
        chars.len() >= i + pc.len() && chars[i..i + pc.len()] == pc[..]
    };
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if starts(i, "/*") && !matches!(language.to_ascii_lowercase().as_str(), "python" | "py") {
            let mut j = i + 2;
            while j < chars.len() && !starts(j, "*/") {
                j += 1;
            }
            j = (j + 2).min(chars.len());
            push(HL_COMMENT, chars[i..j].iter().collect());
            i = j;
        } else if prefixes.iter().any(|p| starts(i, p)) {
            let mut j = i;
            while j < chars.len() && chars[j] != '\n' {
                j += 1;
            }
            push(HL_COMMENT, chars[i..j].iter().collect());
            i = j;
        } else if c == '"' || c == '\'' || c == '`' {
            let mut j = i + 1;
            while j < chars.len() && chars[j] != c {
                if chars[j] == '\\' {
                    j += 1;
                }
                if c != '`' && j < chars.len() && chars[j] == '\n' {
                    break;
                }
                j += 1;
            }
            j = (j + 1).min(chars.len());
            push(HL_STRING, chars[i..j].iter().collect());
            i = j;
        } else if c.is_ascii_digit() {
            let mut j = i;
            while j < chars.len()
                && (chars[j].is_ascii_alphanumeric() || chars[j] == '.' || chars[j] == '_')
            {
                j += 1;
            }
            push(HL_NUMBER, chars[i..j].iter().collect());
            i = j;
        } else if c.is_alphabetic() || c == '_' {
            let mut j = i;
            while j < chars.len() && (chars[j].is_alphanumeric() || chars[j] == '_') {
                j += 1;
            }
            let word: String = chars[i..j].iter().collect();
            let t = if KEYWORDS.contains(&word.as_str()) {
                HL_KEYWORD
            } else if chars.get(j) == Some(&'(') || (chars.get(j) == Some(&'!') && chars.get(j + 1) == Some(&'(')) {
                HL_METHOD
            } else {
                HL_DEFAULT
            };
            push(t, word);
            i = j;
        } else {
            push(HL_DEFAULT, c.to_string());
            i += 1;
        }
    }
    tokens
}

/// Same as [`tokenize_code`] but returns proto code blocks.
pub fn highlight_code_blocks(language: &str, code: &str) -> Vec<AiRichResponseCodeBlock> {
    tokenize_code(language, code)
        .into_iter()
        .map(|(t, s)| AiRichResponseCodeBlock {
            highlight_type: Some(t),
            code_content: Some(s),
        })
        .collect()
}

pub fn highlight_type_name(t: i32) -> &'static str {
    match t {
        HL_KEYWORD => "KEYWORD",
        HL_METHOD => "METHOD",
        HL_STRING => "STR",
        HL_NUMBER => "NUMBER",
        HL_COMMENT => "COMMENT",
        _ => "DEFAULT",
    }
}

// ---------------------------------------------------------------------------
// Text rendering
// ---------------------------------------------------------------------------

/// Renders rows as an aligned markdown-style table. When `first_is_header`
/// is true a separator is inserted after the first row.
pub fn render_table_text(rows: &[Vec<String>], first_is_header: bool) -> String {
    let cols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    if cols == 0 {
        return String::new();
    }
    let mut widths = vec![3usize; cols];
    for r in rows {
        for (i, cell) in r.iter().enumerate() {
            widths[i] = widths[i].max(cell.chars().count());
        }
    }
    let fmt_row = |r: &Vec<String>| -> String {
        let cells: Vec<String> = (0..cols)
            .map(|i| {
                let cell = r.get(i).map(String::as_str).unwrap_or("");
                let pad = widths[i] - cell.chars().count();
                format!("{}{}", cell, " ".repeat(pad))
            })
            .collect();
        format!("| {} |", cells.join(" | "))
    };
    let mut lines = Vec::with_capacity(rows.len() + 1);
    for (idx, r) in rows.iter().enumerate() {
        lines.push(fmt_row(r));
        if idx == 0 && first_is_header {
            let sep: Vec<String> = widths.iter().map(|w| "-".repeat(*w)).collect();
            lines.push(format!("| {} |", sep.join(" | ")));
        }
    }
    lines.join("\n")
}

fn render_code_text(language: &str, blocks: &[String]) -> String {
    format!("```{}\n{}\n```", language, blocks.concat().trim_end_matches('\n'))
}

/// Renders one submessage as readable text (None when it has nothing to show).
pub fn render_submessage_text(sub: &AiRichResponseSubMessage) -> Option<String> {
    let kind = sub.message_type.unwrap_or(0);
    let text = match kind {
        AI_RICH_SUB_TEXT => sub.message_text.clone().unwrap_or_default(),
        AI_RICH_SUB_CODE => {
            let meta = sub.code_metadata.as_ref()?;
            let blocks: Vec<String> = meta
                .code_blocks
                .iter()
                .map(|b| b.code_content.clone().unwrap_or_default())
                .collect();
            render_code_text(meta.code_language.as_deref().unwrap_or(""), &blocks)
        }
        AI_RICH_SUB_TABLE => {
            let meta = sub.table_metadata.as_ref()?;
            let rows: Vec<Vec<String>> = meta.rows.iter().map(|r| r.items.clone()).collect();
            let first_heading = meta.rows.first().and_then(|r| r.is_heading).unwrap_or(false);
            let table = render_table_text(&rows, first_heading);
            match meta.title.as_deref() {
                Some(t) if !t.is_empty() => format!("{}\n{}", t, table),
                _ => table,
            }
        }
        AI_RICH_SUB_INLINE_IMAGE => {
            let meta = sub.image_metadata.as_ref()?;
            let url = meta
                .image_url
                .as_ref()
                .and_then(|u| u.image_high_res_url.clone().or_else(|| u.image_preview_url.clone()))
                .unwrap_or_default();
            let alt = meta.image_text.clone().unwrap_or_default();
            format!("[image] {} {}", alt, url).trim().to_string()
        }
        AI_RICH_SUB_GRID_IMAGE => {
            let meta = sub.grid_image_metadata.as_ref()?;
            let urls: Vec<String> = meta
                .image_urls
                .iter()
                .filter_map(|u| u.image_high_res_url.clone().or_else(|| u.image_preview_url.clone()))
                .map(|u| format!("[image] {}", u))
                .collect();
            urls.join("\n")
        }
        AI_RICH_SUB_LATEX => {
            let meta = sub.latex_metadata.as_ref()?;
            let mut s = meta.text.clone().unwrap_or_default();
            if s.is_empty() {
                s = meta
                    .expressions
                    .iter()
                    .filter_map(|e| e.latex_expression.clone())
                    .collect::<Vec<_>>()
                    .join("\n");
            }
            s
        }
        AI_RICH_SUB_MAP => {
            let meta = sub.map_metadata.as_ref()?;
            let mut lines = vec![format!(
                "[map] {:.5}, {:.5}",
                meta.center_latitude.unwrap_or(0.0),
                meta.center_longitude.unwrap_or(0.0)
            )];
            for a in &meta.annotations {
                let mut l = format!(
                    "{}. {}",
                    a.annotation_number.unwrap_or(0),
                    a.title.clone().unwrap_or_default()
                );
                if let Some(b) = a.body.as_deref().filter(|b| !b.is_empty()) {
                    l.push_str(&format!(" - {}", b));
                }
                l.push_str(&format!(
                    " ({:.5}, {:.5})",
                    a.latitude.unwrap_or(0.0),
                    a.longitude.unwrap_or(0.0)
                ));
                lines.push(l);
            }
            lines.join("\n")
        }
        AI_RICH_SUB_CONTENT_ITEMS => {
            use crate::proto::ai_rich_response_content_items_metadata::ai_rich_response_content_item_metadata::AIRichResponseContentItem;
            let meta = sub.content_items_metadata.as_ref()?;
            let mut lines = Vec::new();
            for item in &meta.items_metadata {
                if let Some(AIRichResponseContentItem::ReelItem(r)) =
                    item.a_i_rich_response_content_item.as_ref()
                {
                    lines.push(
                        format!(
                            "[reel] {} {}",
                            r.title.clone().unwrap_or_default(),
                            r.video_url.clone().unwrap_or_default()
                        )
                        .trim()
                        .to_string(),
                    );
                }
            }
            lines.join("\n")
        }
        AI_RICH_SUB_DYNAMIC => {
            let meta = sub.dynamic_metadata.as_ref()?;
            format!("[image] {}", meta.url.clone().unwrap_or_default())
                .trim()
                .to_string()
        }
        _ => sub.message_text.clone().unwrap_or_default(),
    };
    (!text.trim().is_empty()).then_some(text)
}

pub fn render_submessages_text(subs: &[AiRichResponseSubMessage]) -> String {
    subs.iter()
        .filter_map(render_submessage_text)
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn collect_primitives(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(map) => {
            if let Some(Value::String(tn)) = map.get("__typename") {
                let s = |k: &str| map.get(k).and_then(Value::as_str).unwrap_or("");
                match tn.as_str() {
                    "GenAIMarkdownTextUXPrimitive" => {
                        out.push(s("text").to_string());
                        return;
                    }
                    "FOAHtmlPrimitiveDemoDONOTUSE" | "GenAIaeacdsnwHtmlPrimitive" => {
                        out.push(html_to_plain_text(s("payload")));
                        return;
                    }
                    "GenAICodeUXPrimitive" => {
                        let blocks: Vec<String> = map
                            .get("code_blocks")
                            .and_then(Value::as_array)
                            .map(|a| {
                                a.iter()
                                    .map(|b| {
                                        b.get("content").and_then(Value::as_str).unwrap_or("").to_string()
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        out.push(render_code_text(s("language"), &blocks));
                        return;
                    }
                    "GenATableUXPrimitive" => {
                        let mut rows = Vec::new();
                        let mut header = false;
                        if let Some(arr) = map.get("rows").and_then(Value::as_array) {
                            for (i, r) in arr.iter().enumerate() {
                                if i == 0 {
                                    header = r.get("is_header").and_then(Value::as_bool).unwrap_or(false);
                                }
                                let cells = r
                                    .get("cells")
                                    .and_then(Value::as_array)
                                    .map(|c| {
                                        c.iter()
                                            .map(|x| x.as_str().unwrap_or("").to_string())
                                            .collect::<Vec<_>>()
                                    })
                                    .unwrap_or_default();
                                rows.push(cells);
                            }
                        }
                        out.push(render_table_text(&rows, header));
                        return;
                    }
                    _ => {}
                }
            }
            for key in ["sections", "view_model", "primitive", "content", "tabs"] {
                if let Some(child) = map.get(key) {
                    collect_primitives(child, out);
                }
            }
        }
        Value::Array(a) => {
            for x in a {
                collect_primitives(x, out);
            }
        }
        _ => {}
    }
}

/// Renders the `unified_response.data` JSON (raw JSON or base64 JSON) as text.
pub fn render_unified_response_text(data: &[u8]) -> Option<String> {
    let parsed: Value = serde_json::from_slice(data).ok().or_else(|| {
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(std::str::from_utf8(data).ok()?.trim())
            .ok()?;
        serde_json::from_slice(&decoded).ok()
    })?;
    let mut parts = Vec::new();
    collect_primitives(&parsed, &mut parts);
    let text = parts
        .into_iter()
        .filter(|p| !p.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    (!text.is_empty()).then_some(text)
}

/// Renders an `AiRichResponseMessage`: submessages first, unified response as
/// fallback when the submessages hold nothing readable.
pub fn rich_response_to_text(rich: &AiRichResponseMessage) -> Option<String> {
    let from_subs = render_submessages_text(&rich.submessages);
    if !from_subs.is_empty() {
        return Some(from_subs);
    }
    rich.unified_response
        .as_ref()
        .and_then(|u| u.data.as_deref())
        .and_then(render_unified_response_text)
}

/// Extracts readable text from a received rich response message, whether it
/// arrives directly, inside `botForwardedMessage` or any other FutureProof
/// wrapper (ephemeral, view once, edited, ...).
pub fn extract_rich_text(msg: &Message) -> Option<String> {
    if let Some(rich) = msg.rich_response_message.as_deref() {
        return rich_response_to_text(rich);
    }
    let norm = crate::utils::normalize_message_content(msg);
    norm.rich_response_message
        .as_deref()
        .and_then(rich_response_to_text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_strip_keeps_structure() {
        let t = html_to_plain_text(
            "<style>p{}</style><h2>Hola &amp; adi&#243;s</h2><p>Linea<br>dos &lt;3</p><ul><li>a</li><li>b</li></ul><script>x()</script>",
        );
        assert_eq!(t, "Hola & adi\u{f3}s\n\nLinea\ndos <3\n\n\u{2022} a\n\u{2022} b");
    }

    #[test]
    fn html_table_cells() {
        let t = html_to_plain_text("<table><tr><th>A</th><th>B</th></tr><tr><td>1</td><td>2</td></tr></table>");
        assert_eq!(t, "A | B\n1 | 2");
    }

    #[test]
    fn tokenizer_roundtrip_and_types() {
        let code = "fn main() {\n    // hi\n    let x = 42; println!(\"a\");\n}";
        let toks = tokenize_code("rust", code);
        let joined: String = toks.iter().map(|t| t.1.as_str()).collect();
        assert_eq!(joined, code);
        assert!(toks.iter().any(|t| t.0 == HL_KEYWORD && t.1 == "fn"));
        assert!(toks.iter().any(|t| t.0 == HL_COMMENT && t.1 == "// hi"));
        assert!(toks.iter().any(|t| t.0 == HL_NUMBER && t.1 == "42"));
        assert!(toks.iter().any(|t| t.0 == HL_STRING && t.1 == "\"a\""));
        assert!(toks.iter().any(|t| t.0 == HL_METHOD && t.1 == "main"));
    }

    #[test]
    fn table_text_aligned() {
        let rows = vec![
            vec!["Modulo".to_string(), "ms".to_string()],
            vec!["Signal".to_string(), "0.4".to_string()],
        ];
        let t = render_table_text(&rows, true);
        assert_eq!(
            t,
            "| Modulo | ms  |\n| ------ | --- |\n| Signal | 0.4 |"
        );
    }
}
