use crate::markdown::Token;
use crate::{Error, Result};
use std::sync::LazyLock;
use syntect::easy::ScopeRegionIterator;
use syntect::parsing::{ParseState, Scope, ScopeStack, SyntaxSet};
use syntect::util::LinesWithEndings;

static SYNTAXES: LazyLock<SyntaxSet> = LazyLock::new(two_face::syntax::extra_newlines);

static CLASSES: LazyLock<Vec<(Scope, &'static str)>> = LazyLock::new(|| {
    [
        ("comment", "hl-comment"),
        ("string", "hl-string"),
        ("constant", "hl-constant"),
        ("keyword.operator", ""),
        ("keyword", "hl-keyword"),
        ("storage", "hl-keyword"),
        ("entity.name", "hl-name"),
        ("support", "hl-name"),
    ]
    .map(|(scope, class)| (Scope::new(scope).expect("valid scope"), class))
    .to_vec()
});

pub fn highlight(language: Option<&str>, code: &str) -> Result<Vec<Token>> {
    let syntax = match language {
        None | Some("text") => SYNTAXES.find_syntax_plain_text(),
        Some(language) => SYNTAXES
            .find_syntax_by_token(language)
            .ok_or_else(|| Error::UnknownLanguage(language.to_string()))?,
    };

    let mut state = ParseState::new(syntax);
    let mut stack = ScopeStack::new();
    let mut tokens: Vec<Token> = Vec::new();
    for line in LinesWithEndings::from(code) {
        let ops = state
            .parse_line(line, &SYNTAXES)
            .map_err(syntect::Error::from)?;
        for (text, op) in ScopeRegionIterator::new(&ops, line) {
            stack.apply(op).map_err(syntect::Error::from)?;
            if text.is_empty() {
                continue;
            }
            let class = class(&stack);
            match tokens.last_mut() {
                Some(last) if last.class == class || text.trim().is_empty() => {
                    last.text.push_str(text);
                }
                _ => tokens.push(Token {
                    class,
                    text: text.to_string(),
                }),
            }
        }
    }
    Ok(tokens)
}

fn class(stack: &ScopeStack) -> Option<&'static str> {
    let (_, class) = stack.scopes.iter().rev().find_map(|scope| {
        CLASSES
            .iter()
            .find(|(prefix, _)| prefix.is_prefix_of(*scope))
    })?;
    (!class.is_empty()).then_some(*class)
}
