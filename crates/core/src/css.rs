//! Finds mistakes in stylesheets. Blitz skips over them without a word, as browsers do.

use std::cell::RefCell;

use style::{
    context::QuirksMode,
    error_reporting::{ContextualParseError, ParseErrorReporter},
    media_queries::MediaList,
    servo_arc::Arc,
    shared_lock::SharedRwLock,
    stylesheets::{AllowImportRules, Origin, Stylesheet, UrlExtraData},
};

/// These are read without complaint, but nothing draws them.
const NO_EFFECT: [&str; 7] =
    ["backdrop-filter", "filter", "mask", "mask-image", "mix-blend-mode", "outline-offset", "text-overflow"];

#[derive(Debug)]
pub struct Problem {
    /// Counted from 1.
    pub line: u32,
    pub message: String,
}

pub fn problems(css: &str) -> Vec<Problem> {
    let reporter = Reporter::default();
    let lock = SharedRwLock::new();
    Stylesheet::from_str(
        css,
        UrlExtraData::from(url::Url::parse("about:blank").expect("a valid URL")),
        Origin::Author,
        Arc::new(lock.wrap(MediaList::empty())),
        lock.clone(),
        None,
        Some(&reporter),
        QuirksMode::NoQuirks,
        AllowImportRules::Yes,
    );
    let mut found = reporter.0.into_inner();
    found.extend(without_effect(css));
    found.sort_by_key(|p| p.line);
    found
}

#[derive(Default)]
struct Reporter(RefCell<Vec<Problem>>);

impl ParseErrorReporter for Reporter {
    fn report_error(&self, _url: &UrlExtraData, location: cssparser::SourceLocation, error: ContextualParseError) {
        use ContextualParseError::{InvalidRule, UnsupportedPropertyDeclaration, UnsupportedRule};
        let message = match error {
            // The first are for other browsers, the second are found later.
            UnsupportedPropertyDeclaration(text, ..) if text.starts_with('-') || NO_EFFECT.contains(&property(text)) => return,
            UnsupportedPropertyDeclaration(text, ..) => format!("unknown property or value: {}", short(text)),
            // Nothing is loaded here, which the parser takes for a mistake.
            InvalidRule(text, _) if text.trim_start().starts_with("@import") => return,
            InvalidRule(text, _) | UnsupportedRule(text, _) => format!("cannot understand this rule: {}", short(text)),
            other => other.to_string(),
        };
        self.0.borrow_mut().push(Problem { line: location.line + 1, message });
    }
}

fn property(declaration: &str) -> &str {
    declaration.split(':').next().unwrap_or_default().trim()
}

fn short(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect()
}

fn without_effect(css: &str) -> Vec<Problem> {
    let mut found = vec![];
    for (i, line) in without_comments(css).lines().enumerate() {
        for part in line.split(['{', ';']) {
            let name = property(part);
            if part.contains(':') && NO_EFFECT.contains(&name) {
                found.push(Problem { line: i as u32 + 1, message: format!("{name} is not supported and has no effect") });
            }
        }
    }
    found
}

/// Keeps line breaks, so that lines can still be counted.
fn without_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        let end = rest[start + 2..].find("*/").map_or(rest.len(), |n| start + 2 + n + 2);
        out.push_str(&rest[..start]);
        out.extend(rest[start..end].chars().filter(|c| *c == '\n'));
        rest = &rest[end..];
    }
    out + rest
}
