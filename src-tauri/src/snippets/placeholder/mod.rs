//! Placeholders in a snippet's text: `{date format="dd MMM yyyy" | uppercase}`.
//!
//! The text is read into literal text and placeholders. What does not read as
//! a placeholder stays literal, so braces in ordinary text (JSON, a smiley)
//! come out as they were typed; `{{` is a literal `{`.
//!
//! A placeholder is a name, then attributes (`key=value` or `key="a value"`),
//! then modifiers (`| trim | uppercase`), applied left to right.

mod calc;
mod date;
mod render;

pub use render::{render, Context, Rendered};
/// A fixed morning for tests that put in dates.
#[cfg(test)]
pub(crate) use render::tests::morning;

#[derive(Debug, Clone, PartialEq)]
pub enum Segment {
    Literal(String),
    Placeholder(Placeholder),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Placeholder {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub modifiers: Vec<String>,
    /// As it was written: a placeholder Lummo does not know is put in like this.
    pub source: String,
}

impl Placeholder {
    pub fn attr(&self, key: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    /// Fails when it has an attribute it does not take, a misspelt one say.
    pub fn only(&self, allowed: &[&str]) -> Result<(), String> {
        match self.attrs.iter().find(|(key, _)| !allowed.contains(&key.as_str())) {
            Some((key, _)) => Err(format!("{{{}}} has no “{key}”.", self.name)),
            None => Ok(()),
        }
    }
}

/// Reads a snippet's text into literal text and placeholders.
pub fn parse(text: &str) -> Vec<Segment> {
    let mut segments = Vec::new();
    let mut literal = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('{') {
        literal.push_str(&rest[..at]);
        let from = &rest[at..];
        if let Some(after) = from.strip_prefix("{{") {
            literal.push('{');
            rest = after;
            continue;
        }
        match placeholder(from) {
            Some((found, used)) => {
                if !literal.is_empty() {
                    segments.push(Segment::Literal(std::mem::take(&mut literal)));
                }
                segments.push(Segment::Placeholder(found));
                rest = &from[used..];
            }
            None => {
                literal.push('{');
                rest = &from[1..];
            }
        }
    }
    literal.push_str(rest);
    if !literal.is_empty() {
        segments.push(Segment::Literal(literal));
    }
    segments
}

/// The placeholder `from` starts with (at its `{`), and how many bytes it takes.
fn placeholder(from: &str) -> Option<(Placeholder, usize)> {
    let mut r = Reader { text: from, at: 1 };
    r.skip_spaces();
    let name = r.word()?;
    if !name.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return None;
    }
    let mut attrs = Vec::new();
    let mut modifiers = Vec::new();
    loop {
        let before = r.at;
        r.skip_spaces();
        match r.peek()? {
            '}' => {
                r.bump();
                break;
            }
            '|' => {
                r.bump();
                r.skip_spaces();
                modifiers.push(r.word()?.to_string());
            }
            // attributes come before the modifiers, each after a space
            _ if !modifiers.is_empty() || r.at == before => return None,
            _ => {
                let key = r.word()?;
                if r.bump()? != '=' {
                    return None;
                }
                let value = if r.peek()? == '"' {
                    r.bump();
                    r.quoted()?
                } else {
                    r.bare()?
                };
                attrs.push((key.to_string(), value));
            }
        }
    }
    let placeholder = Placeholder { name: name.to_string(), attrs, modifiers, source: from[..r.at].to_string() };
    Some((placeholder, r.at))
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
}

impl<'a> Reader<'a> {
    fn peek(&self) -> Option<char> {
        self.text[self.at..].chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.at += c.len_utf8();
        Some(c)
    }

    fn skip_spaces(&mut self) {
        while self.peek().is_some_and(|c| c == ' ' || c == '\t') {
            self.bump();
        }
    }

    /// A name: letters, digits, `_` and `-`.
    fn word(&mut self) -> Option<&'a str> {
        let start = self.at;
        while self.peek().is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            self.bump();
        }
        (self.at > start).then(|| &self.text[start..self.at])
    }

    /// A value in quotes, after the opening one: `\"` is a quote and `\\` a backslash.
    fn quoted(&mut self) -> Option<String> {
        let mut value = String::new();
        loop {
            match self.bump()? {
                '"' => return Some(value),
                '\\' if matches!(self.peek(), Some('"' | '\\')) => value.push(self.bump()?),
                c => value.push(c),
            }
        }
    }

    /// A value without quotes: up to a space, `|` or `}`.
    fn bare(&mut self) -> Option<String> {
        let start = self.at;
        while self.peek().is_some_and(|c| !c.is_whitespace() && c != '|' && c != '}' && c != '"') {
            self.bump();
        }
        (self.at > start).then(|| self.text[start..self.at].to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn literal(s: &str) -> Segment {
        Segment::Literal(s.into())
    }

    fn one(text: &str) -> Placeholder {
        match parse(text).as_slice() {
            [Segment::Placeholder(p)] => p.clone(),
            other => panic!("{text}: {other:?}"),
        }
    }

    #[test]
    fn reads_literals_and_placeholders() {
        assert_eq!(parse(""), []);
        assert_eq!(parse("Hello, world"), [literal("Hello, world")]);
        let parts = parse("Dear {argument name=patient}, see you {day offset=+1d}.");
        assert_eq!(parts.len(), 5);
        assert_eq!(parts[0], literal("Dear "));
        assert_eq!(parts[4], literal("."));
        let Segment::Placeholder(p) = &parts[1] else { panic!() };
        assert_eq!((p.name.as_str(), p.attr("name")), ("argument", Some("patient")));
        assert_eq!(p.source, "{argument name=patient}");
    }

    #[test]
    fn two_braces_are_one() {
        assert_eq!(parse("{{date}}"), [literal("{date}}")]);
        assert_eq!(parse("a {{ b"), [literal("a { b")]);
    }

    #[test]
    fn reads_attributes_with_and_without_quotes() {
        let p = one(r#"{date format="dd MMM yyyy" offset=+1d locale="en-IN"}"#);
        assert_eq!(p.attrs, [("format".into(), "dd MMM yyyy".into()), ("offset".into(), "+1d".into()), ("locale".into(), "en-IN".into())]);
        let p = one(r#"{argument default="say \"hi\" \\ bye" options="A, B"}"#);
        assert_eq!(p.attr("default"), Some(r#"say "hi" \ bye"#));
        assert_eq!(p.attr("options"), Some("A, B"));
        // a quoted value may hold braces, bars and other languages
        assert_eq!(one(r#"{argument default="{x} | ঘর"}"#).attr("default"), Some("{x} | ঘর"));
        assert_eq!(one("{ date }").name, "date");
    }

    #[test]
    fn reads_modifiers_in_order() {
        let p = one("{clipboard | trim | uppercase}");
        assert_eq!(p.modifiers, ["trim", "uppercase"]);
        let p = one(r#"{date format="d"|uppercase}"#);
        assert_eq!((p.attr("format"), p.modifiers.as_slice()), (Some("d"), ["uppercase".to_string()].as_slice()));
    }

    #[test]
    fn what_is_not_a_placeholder_stays_text() {
        for text in [
            r#"{"a": 1}"#,
            "{ }",
            "{}",
            "{1st}",
            "{date",
            r#"{date format="dd}"#,
            "{date format}",
            "{date format=}",
            "{date|}",
            "{date | trim offset=+1d}",
            r#"{date format="a"offset=+1d}"#,
            "smile :-{",
        ] {
            assert_eq!(parse(text), [literal(text)], "{text}");
        }
        assert_eq!(parse("{x {date}"), [literal("{x "), Segment::Placeholder(one("{date}"))]);
    }
}
