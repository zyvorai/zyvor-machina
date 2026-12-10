// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

use axum::Json;
use serde::{Deserialize, Serialize};

use crate::api::ApiError;

#[derive(Debug, Deserialize)]
pub struct ValidateCloudInitBody {
    pub user_data: String,
}

#[derive(Debug, Serialize)]
pub struct ValidateCloudInitResponse {
    pub valid: bool,
    pub issues: Vec<String>,
    pub preview_hostname: Option<String>,
}

/// Key name of a `key: value` line (list marker and indentation removed),
/// or None for comments, blank lines and non-mapping lines.
fn line_key(line: &str) -> Option<&str> {
    let mut l = line.trim_start();
    if l.starts_with('#') {
        return None;
    }
    while let Some(rest) = l.strip_prefix("- ") {
        l = rest.trim_start();
    }
    let (key, _) = l.split_once(':')?;
    let key = key.trim().trim_matches(|c| c == '"' || c == '\'');
    (!key.is_empty() && !key.contains(char::is_whitespace)).then_some(key)
}

fn has_plaintext_password(text: &str) -> bool {
    text.lines().any(|l| {
        matches!(
            line_key(l),
            Some("passwd" | "password" | "plain_text_passwd" | "chpasswd")
        )
    })
}

/// Dependency-free structural check (no YAML parser is available to the
/// controller): unbalanced flow brackets and unterminated quotes. Quoted
/// strings, comments and block scalars (`|` / `>`) are skipped.
fn structure_error(text: &str) -> Option<String> {
    let mut stack: Vec<char> = Vec::new();
    let mut block_indent: Option<usize> = None;
    for (n, line) in text.lines().enumerate() {
        let indent = line.len() - line.trim_start().len();
        if let Some(bi) = block_indent {
            if line.trim().is_empty() || indent > bi {
                continue;
            }
            block_indent = None;
        }
        let mut quote: Option<char> = None;
        let mut prev = ' ';
        let mut last_sig = ' ';
        let mut chars = line.chars().peekable();
        while let Some(c) = chars.next() {
            if let Some(q) = quote {
                if q == '"' && c == '\\' {
                    chars.next();
                } else if c == q {
                    if q == '\'' && chars.peek() == Some(&'\'') {
                        chars.next();
                    } else {
                        quote = None;
                    }
                }
                prev = c;
                continue;
            }
            match c {
                '#' if prev.is_whitespace() => break,
                '"' | '\'' if prev.is_whitespace() || matches!(prev, '[' | '{' | ',' | ':') => {
                    quote = Some(c)
                }
                '[' | '{' => stack.push(c),
                ']' | '}' => {
                    let want = if c == ']' { '[' } else { '{' };
                    if stack.pop() != Some(want) {
                        return Some(format!("Invalid YAML: unexpected '{c}' on line {}", n + 1));
                    }
                }
                _ => {}
            }
            if !c.is_whitespace() {
                last_sig = c;
            }
            prev = c;
        }
        if quote.is_some() && stack.is_empty() {
            return Some(format!(
                "Invalid YAML: unterminated quote on line {}",
                n + 1
            ));
        }
        if stack.is_empty() && (last_sig == '|' || last_sig == '>') {
            block_indent = Some(indent);
        }
    }
    stack
        .last()
        .map(|c| format!("Invalid YAML: unclosed '{c}'"))
}

pub async fn validate_cloud_init(
    Json(body): Json<ValidateCloudInitBody>,
) -> Result<Json<ValidateCloudInitResponse>, ApiError> {
    Ok(Json(validate_text(&body.user_data)))
}

fn validate_text(user_data: &str) -> ValidateCloudInitResponse {
    let text = user_data.trim();
    let mut issues = Vec::new();
    let mut valid = true;
    if text.is_empty() {
        issues.push("user_data is empty".to_string());
        valid = false;
    }
    if text.lines().next().map(str::trim_end) != Some("#cloud-config") {
        issues.push("Missing #cloud-config header (first line)".into());
        valid = false;
    }
    if let Some(e) = structure_error(text) {
        issues.push(e);
        valid = false;
    }
    // Warning only: the result stays valid.
    if has_plaintext_password(text) {
        issues.push(
            "Warning: avoid plain-text passwords in user_data — use ssh_authorized_keys".into(),
        );
    }
    let preview_hostname = text
        .lines()
        .find(|l| l.starts_with("hostname:"))
        .and_then(|l| l.split_once(':'))
        .map(|(_, v)| {
            v.trim()
                .trim_matches(|c| c == '"' || c == '\'')
                .trim()
                .to_string()
        })
        .filter(|s| !s.is_empty());
    ValidateCloudInitResponse {
        valid,
        issues,
        preview_hostname,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lock_passwd_is_not_a_password() {
        let r = validate_text("#cloud-config\nusers:\n - name: a\n   lock_passwd: true");
        assert!(r.valid);
        assert!(r.issues.is_empty(), "{:?}", r.issues);
    }

    #[test]
    fn chpasswd_comment_ignored_but_key_warns_and_stays_valid() {
        let r = validate_text("#cloud-config\n# chpasswd later\nhostname: x");
        assert!(r.issues.is_empty());
        let r = validate_text("#cloud-config\nchpasswd:\n  list: |\n    a:b");
        assert!(r.valid);
        assert_eq!(r.issues.len(), 1);
        let r = validate_text("#cloud-config\nusers:\n - name: a\n   passwd: abc");
        assert!(r.valid && r.issues.len() == 1);
    }

    #[test]
    fn broken_yaml_is_invalid() {
        let r = validate_text("#cloud-config\nfoo: [");
        assert!(!r.valid);
        assert!(r.issues[0].contains("Invalid YAML"));
        assert!(!validate_text("#cloud-config\nfoo: {a: 1").valid);
        assert!(!validate_text("#cloud-config\nfoo: \"abc").valid);
    }

    #[test]
    fn block_scalars_and_quotes_do_not_confuse_check() {
        let r = validate_text(
            "#cloud-config\nruncmd:\n  - echo \"[\"\nwrite_files:\n  - content: |\n      if [ -f x ]; then {\n    path: /a\nlist: [a, 'b]', \"c\"]  # [",
        );
        assert!(r.valid, "{:?}", r.issues);
    }

    #[test]
    fn header_must_be_first_line() {
        assert!(!validate_text("hostname: a\n#cloud-config").valid);
        assert!(validate_text("#cloud-config\nhostname: a").valid);
    }

    #[test]
    fn hostname_quotes_stripped() {
        let r = validate_text("#cloud-config\nhostname: \"my-vm\"");
        assert_eq!(r.preview_hostname.as_deref(), Some("my-vm"));
        let r = validate_text("#cloud-config\nhostname: 'my-vm'");
        assert_eq!(r.preview_hostname.as_deref(), Some("my-vm"));
    }
}
