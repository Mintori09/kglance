use std::sync::{Mutex, OnceLock};

use iced::Color;
use lru::LruCache;
use syntect::easy::HighlightLines;
use syntect::parsing::SyntaxSet;
use syntect::util::LinesWithEndings;

use crate::features::text::syntax::{global_syntax_set, global_theme_set};

use crate::ui::theme::AppTheme;
use crate::ui::theme::color::primitive::syntect_to_iced_color;
use rustc_hash::FxHasher;
use std::hash::Hasher;

type HighlightCacheKey = (Option<String>, u64, AppTheme);
type HighlightSpanRanges = Vec<Vec<(Color, usize, usize)>>;

fn highlight_cache() -> &'static Mutex<LruCache<HighlightCacheKey, HighlightSpanRanges>> {
    static CACHE: OnceLock<Mutex<LruCache<HighlightCacheKey, HighlightSpanRanges>>> =
        OnceLock::new();
    CACHE.get_or_init(|| {
        Mutex::new(LruCache::new(
            std::num::NonZeroUsize::new(256).expect("256 is non-zero"),
        ))
    })
}

pub(crate) fn highlight_code<'a>(
    lang: &Option<String>,
    code: &'a str,
    app_theme: AppTheme,
) -> Vec<Vec<(Color, &'a str)>> {
    let code_hash = {
        let mut hasher = FxHasher::default();
        hasher.write(code.as_bytes());
        hasher.finish()
    };
    let cache_key = (lang.clone(), code_hash, app_theme);

    if let Ok(mut cache) = highlight_cache().lock()
        && let Some(ranges) = cache.get(&cache_key)
    {
        return ranges
            .iter()
            .map(|line_ranges| {
                line_ranges
                    .iter()
                    .map(|(color, start, end)| (*color, &code[*start..*end]))
                    .collect()
            })
            .collect();
    }

    let ss = global_syntax_set();
    let ts = global_theme_set();

    let syntax = find_syntax(ss, lang.as_deref(), code);

    let theme_name = app_theme.syntect_theme();

    let syntect_theme = ts
        .themes
        .get(theme_name)
        .or_else(|| ts.themes.values().next())
        .expect("ThemeSet is empty");

    let mut highlighter = HighlightLines::new(syntax, syntect_theme);
    let mut result = Vec::new();
    let mut cached_ranges: HighlightSpanRanges = Vec::new();
    let mut line_offset = 0;

    for line in LinesWithEndings::from(code) {
        let line_len = line.len();
        let ranges = highlighter
            .highlight_line(line, ss)
            .unwrap_or_else(|_| vec![]);

        if ranges.is_empty() {
            let fg = app_theme.resolve_code_fg(syntect_theme);
            let t = line.strip_suffix('\n').unwrap_or(line);
            let start = line_offset;
            let end = start + t.len();

            result.push(vec![(fg, t)]);
            cached_ranges.push(vec![(fg, start, end)]);
            line_offset += line_len;
            continue;
        }

        let mut line_spans = Vec::new();
        let mut line_cached_ranges = Vec::new();
        let mut col_offset = 0;
        for (style, text) in ranges {
            let span_len = text.len();
            let t = text.strip_suffix('\n').unwrap_or(text);
            let color = syntect_to_iced_color(style.foreground);
            let start = line_offset + col_offset;
            let end = start + t.len();
            col_offset += span_len;

            line_spans.push((color, t));
            line_cached_ranges.push((color, start, end));
        }
        result.push(line_spans);
        cached_ranges.push(line_cached_ranges);
        line_offset += line_len;
    }

    if let Ok(mut cache) = highlight_cache().lock() {
        cache.put(cache_key, cached_ranges);
    }

    result
}

pub(crate) fn find_syntax<'a>(
    ss: &'a SyntaxSet,
    lang: Option<&str>,
    code: &str,
) -> &'a syntect::parsing::SyntaxReference {
    if let Some(l) = lang {
        let token = l.trim();
        if !token.is_empty() {
            if let Some(syntax) = ss
                .find_syntax_by_token(token)
                .or_else(|| ss.find_syntax_by_extension(token))
                .or_else(|| ss.find_syntax_by_name(token))
            {
                return syntax;
            }
            let fallback_alias = match token.to_lowercase().as_str() {
                "ts" | "typescript" | "tsx" | "mts" | "cts" => Some("ts"),
                "js" | "javascript" | "mjs" | "cjs" | "jsx" => Some("js"),
                "rs" | "rust" => Some("rs"),
                "py" | "python" | "python3" | "pyw" => Some("py"),
                "sh" | "bash" | "zsh" | "fish" | "shell" => Some("sh"),
                "yml" | "yaml" => Some("yaml"),
                _ => None,
            };
            if let Some(alias) = fallback_alias
                && let Some(syntax) = ss
                    .find_syntax_by_extension(alias)
                    .or_else(|| ss.find_syntax_by_token(alias))
            {
                return syntax;
            }
        }
    }

    if let Some(detected) = detect_code_language(code) {
        if let Some(syntax) = ss
            .find_syntax_by_extension(detected)
            .or_else(|| ss.find_syntax_by_token(detected))
            .or_else(|| ss.find_syntax_by_name(detected))
        {
            return syntax;
        }
        if matches!(detected, "ts" | "typescript" | "tsx" | "mts" | "cts")
            && let Some(syntax) = ss.find_syntax_by_extension("ts")
        {
            return syntax;
        }
    }

    if let Some(first_line) = code.lines().next()
        && let Some(syntax) = ss.find_syntax_by_first_line(first_line)
    {
        return syntax;
    }

    ss.find_syntax_plain_text()
}

pub(crate) use kglance_feature_common::code_lang::detect_code_language;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_typescript_code() {
        let code = r#"
// Secure user authentication with result types
class AuthenticationService {
  async authenticateUser(credentials: LoginCredentials): Promise<Result<AuthenticatedUser, AuthenticationError>> {
    try {
      const validationResult = this.validateCredentials(credentials);
      if (!validationResult.success) {
        return failure(new ValidationError('Invalid credentials format', 'credentials', credentials.username));
      }
    } catch (error) {
      return failure(new SystemError('Authentication system error', { originalError: error }));
    }
  }
}
"#;
        assert_eq!(detect_code_language(code), Some("ts"));
    }

    #[test]
    fn test_highlight_code_with_user_snippet() {
        let code = r#"
// Secure user authentication with result types
class AuthenticationService {
  async authenticateUser(credentials: LoginCredentials): Promise<Result<AuthenticatedUser, AuthenticationError>> {
    try {
      const validationResult = this.validateCredentials(credentials);
    } catch (error) {
      return failure(error);
    }
  }
}
"#;
        let highlighted = highlight_code(&None, code, AppTheme::Dark);
        assert!(!highlighted.is_empty());
        // Verify that different tokens have distinct colors
        let mut distinct_colors = std::collections::HashSet::new();
        for line in &highlighted {
            for (color, _) in line {
                distinct_colors.insert(format!("{color:?}"));
            }
        }
        assert!(
            distinct_colors.len() > 1,
            "Syntax highlighting should produce multiple distinct colors"
        );
    }
}
