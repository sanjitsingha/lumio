//! Turns a snippet's text into what is put in: placeholders filled, other
//! snippets put inside it, arguments listed. It asks the system for nothing
//! itself: the time, the clipboard, other snippets and typed values come from
//! a [`Context`], so a test can give its own.

use serde::Serialize;
use time::PlainDateTime;

use super::{calc, date, parse, Placeholder, Segment};

/// How deep snippets may be put inside one another.
pub const MAX_DEPTH: usize = 5;
/// How many values one snippet may ask for.
pub const MAX_ARGUMENTS: usize = 3;

/// What a snippet is filled in from.
pub trait Context {
    /// Now, as the clock on the wall says.
    fn now(&self) -> PlainDateTime;
    /// The clipboard's text: `0` is what is on it now, `1` the copy before that.
    fn clipboard(&self, offset: usize) -> Option<String>;
    /// The text of the snippet called `name`.
    fn snippet(&self, name: &str) -> Option<String>;
    /// The value given for an argument ([`Field::key`]); none while it has not
    /// been asked for, as in a preview, which shows its default or `[name]`.
    fn argument(&self, key: &str) -> Option<String>;
    fn uuid(&self) -> String;
}

/// A value a snippet asks for before it is put in.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Field {
    /// The name of a named argument; `#2` for the second without one.
    pub key: String,
    pub label: String,
    pub default: Option<String>,
    /// A dropdown's choices; none for a text field.
    pub options: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rendered {
    pub text: String,
    /// How many characters come after `{cursor}`, a line break counting as one.
    pub cursor_from_end: Option<usize>,
    /// The values to ask for, in the order they first appear.
    pub fields: Vec<Field>,
    /// Placeholders Lummo does not know, put in as they were written.
    pub unknown: Vec<String>,
}

/// Fills in `text`, the text of the snippet called `own_name` (none for text
/// that is no snippet yet).
pub fn render(text: &str, own_name: Option<&str>, ctx: &dyn Context) -> Result<Rendered, String> {
    let mut walk = Walk::new(ctx, own_name, Vec::new());
    let mut piece = walk.text(text, 0)?;
    if walk.stale {
        // an argument's default or choices came after it was first put in: once more, knowing them
        let known = std::mem::take(&mut walk.fields);
        walk = Walk::new(ctx, own_name, known);
        piece = walk.text(text, 0)?;
    }
    let cursor_from_end = piece.cursor.map(|(_, at)| characters(&piece.text[at..]));
    Ok(Rendered { text: piece.text, cursor_from_end, fields: walk.fields, unknown: walk.unknown })
}

/// What an argument is when no value is given for it: its default, or a dropdown's first choice.
fn fallback(field: &Field) -> Option<String> {
    field.default.clone().or_else(|| field.options.first().cloned())
}

/// Characters as a caret moves over them: `\r\n` is one.
fn characters(text: &str) -> usize {
    text.chars().count() - text.matches("\r\n").count()
}

/// Text put together so far, and where its cursor is: (how deep the snippet
/// it came from is, byte offset).
#[derive(Default)]
struct Piece {
    text: String,
    cursor: Option<(usize, usize)>,
}

impl Piece {
    /// The outermost cursor wins; between two as deep, the first.
    fn place_cursor(&mut self, depth: usize, at: usize) {
        if self.cursor.is_none_or(|(d, _)| depth < d) {
            self.cursor = Some((depth, at));
        }
    }
}

struct Walk<'c> {
    ctx: &'c dyn Context,
    fields: Vec<Field>,
    /// Arguments without a name so far: each is a value of its own.
    unnamed: usize,
    /// The snippets being filled in, the outermost first.
    stack: Vec<String>,
    unknown: Vec<String>,
    /// The arguments as a first walk through found them, all mentions of each taken together.
    known: Vec<Field>,
    /// An argument was put in before a later mention gave it a default or choices.
    stale: bool,
}

impl<'c> Walk<'c> {
    fn new(ctx: &'c dyn Context, own_name: Option<&str>, known: Vec<Field>) -> Self {
        let stack = own_name.map(str::to_string).into_iter().collect();
        Walk { ctx, fields: Vec::new(), unnamed: 0, stack, unknown: Vec::new(), known, stale: false }
    }
}

impl Walk<'_> {
    fn text(&mut self, text: &str, depth: usize) -> Result<Piece, String> {
        let mut out = Piece::default();
        let mut cursors = 0;
        for segment in parse(text) {
            match segment {
                Segment::Literal(literal) => out.text.push_str(&literal),
                Segment::Placeholder(p) if p.name == "cursor" => {
                    p.only(&[])?;
                    if !p.modifiers.is_empty() {
                        return Err("{cursor} takes no modifiers.".into());
                    }
                    cursors += 1;
                    if cursors > 1 {
                        return Err("A snippet can have only one {cursor}.".into());
                    }
                    let at = out.text.len();
                    out.place_cursor(depth, at);
                }
                Segment::Placeholder(p) if p.name == "snippet" => self.snippet(&p, depth, &mut out)?,
                Segment::Placeholder(p) => match self.value(&p)? {
                    Some(value) => out.text.push_str(&modify(value, &p.modifiers)?),
                    None => {
                        if !self.unknown.contains(&p.name) {
                            self.unknown.push(p.name.clone());
                        }
                        out.text.push_str(&p.source);
                    }
                },
            }
        }
        Ok(out)
    }

    /// `{snippet name="…"}`: another snippet, filled in here.
    fn snippet(&mut self, p: &Placeholder, depth: usize, out: &mut Piece) -> Result<(), String> {
        p.only(&["name"])?;
        let name = p.attr("name").ok_or("{snippet} needs the name of a snippet: {snippet name=\"…\"}.")?;
        if self.stack.iter().any(|n| n == name) {
            return Err(format!("“{name}” would be put inside itself, through {{snippet}}."));
        }
        if depth + 1 > MAX_DEPTH {
            return Err(format!("Snippets can be put inside one another at most {MAX_DEPTH} deep."));
        }
        let text = self.ctx.snippet(name).ok_or_else(|| format!("There is no snippet called “{name}”."))?;
        self.stack.push(name.to_string());
        let inner = self.text(&text, depth + 1);
        self.stack.pop();
        let inner = inner?;
        if p.modifiers.is_empty() {
            if let Some((d, at)) = inner.cursor {
                let at = out.text.len() + at;
                out.place_cursor(d, at);
            }
            out.text.push_str(&inner.text);
        } else {
            // changed text has no place for a cursor
            out.text.push_str(&modify(inner.text, &p.modifiers)?);
        }
        Ok(())
    }

    /// What a placeholder stands for; none for one Lummo does not know.
    fn value(&mut self, p: &Placeholder) -> Result<Option<String>, String> {
        let value = match p.name.as_str() {
            "clipboard" => {
                p.only(&["offset"])?;
                let offset = match p.attr("offset") {
                    None => 0,
                    Some(n) => n.parse().map_err(|_| format!("The clipboard's offset is a count of copies back: “{n}” is not one."))?,
                };
                self.ctx.clipboard(offset).unwrap_or_default()
            }
            "date" => date::render(date::Kind::Date, self.ctx.now(), p)?,
            "time" => date::render(date::Kind::Time, self.ctx.now(), p)?,
            "datetime" => date::render(date::Kind::DateTime, self.ctx.now(), p)?,
            "day" => date::render(date::Kind::Day, self.ctx.now(), p)?,
            "uuid" => {
                p.only(&[])?;
                self.ctx.uuid()
            }
            "calculator" => {
                p.only(&["expression"])?;
                let expression = p.attr("expression").ok_or("{calculator} needs a sum: {calculator expression=\"1500*0.18\"}.")?;
                calc::number_text(calc::evaluate(expression)?)
            }
            "argument" => self.argument(p)?,
            _ => return Ok(None),
        };
        Ok(Some(value))
    }

    /// `{argument}`: a value asked for. One with a name is asked once wherever it is.
    fn argument(&mut self, p: &Placeholder) -> Result<String, String> {
        p.only(&["name", "default", "options"])?;
        let (key, label) = match p.attr("name").map(str::trim) {
            Some("") => return Err("An argument's name cannot be empty.".into()),
            Some(name) => (name.to_string(), name.to_string()),
            None => {
                self.unnamed += 1;
                (format!("#{}", self.unnamed), format!("Argument {}", self.unnamed))
            }
        };
        let default = p.attr("default").map(str::to_string);
        let options: Vec<String> =
            p.attr("options").map(|o| o.split(',').map(str::trim).filter(|o| !o.is_empty()).map(str::to_string).collect()).unwrap_or_default();
        match self.fields.iter_mut().find(|f| f.key == key) {
            Some(field) => {
                // a later mention may add what the first left out
                let before = fallback(field);
                field.default = field.default.take().or(default);
                if field.options.is_empty() {
                    field.options = options;
                }
                self.stale |= fallback(field) != before;
            }
            None => {
                if self.fields.len() == MAX_ARGUMENTS {
                    return Err(format!("A snippet can ask for at most {MAX_ARGUMENTS} values."));
                }
                self.fields.push(Field { key: key.clone(), label: label.clone(), default, options });
            }
        }
        // with no value given, the same wherever it is
        let field = self.known.iter().find(|f| f.key == key).or_else(|| self.fields.iter().find(|f| f.key == key));
        Ok(self.ctx.argument(&key).or_else(|| field.and_then(fallback)).unwrap_or_else(|| format!("[{label}]")))
    }
}

/// Applies modifiers, left to right.
fn modify(mut value: String, modifiers: &[String]) -> Result<String, String> {
    for modifier in modifiers {
        value = match modifier.as_str() {
            "uppercase" => value.to_uppercase(),
            "lowercase" => value.to_lowercase(),
            "trim" => value.trim().to_string(),
            "percent-encode" => percent_encode(&value),
            "json-stringify" => serde_json::to_string(&value).map_err(|e| e.to_string())?,
            "raw" => value,
            other => return Err(format!("There is no modifier called “{other}”.")),
        };
    }
    Ok(value)
}

/// For a link: everything but letters, digits and `-_.~` as `%XX` bytes of UTF-8.
fn percent_encode(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(byte as char),
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::HashMap;

    use time::{Date, Month};

    use super::*;

    /// Saturday, 5 December 2026, 9:05:07 in the morning.
    pub fn morning() -> PlainDateTime {
        Date::from_calendar_date(2026, Month::December, 5).unwrap().with_hms(9, 5, 7).unwrap()
    }

    #[derive(Default)]
    pub struct Fake {
        pub snippets: HashMap<String, String>,
        pub clipboard: Vec<String>,
        pub arguments: HashMap<String, String>,
    }

    impl Context for Fake {
        fn now(&self) -> PlainDateTime {
            morning()
        }
        fn clipboard(&self, offset: usize) -> Option<String> {
            self.clipboard.get(offset).cloned()
        }
        fn snippet(&self, name: &str) -> Option<String> {
            self.snippets.get(name).cloned()
        }
        fn argument(&self, key: &str) -> Option<String> {
            self.arguments.get(key).cloned()
        }
        fn uuid(&self) -> String {
            "9b2c3d4e-0000-4000-8000-000000000000".into()
        }
    }

    fn with_snippets(pairs: &[(&str, &str)]) -> Fake {
        Fake { snippets: pairs.iter().map(|(n, t)| (n.to_string(), t.to_string())).collect(), ..Fake::default() }
    }

    fn text(source: &str, ctx: &Fake) -> String {
        render(source, None, ctx).unwrap().text
    }

    fn error(source: &str, ctx: &Fake) -> String {
        render(source, Some("This"), ctx).unwrap_err()
    }

    #[test]
    fn fills_in_the_simple_placeholders() {
        let ctx = Fake { clipboard: vec!["  copied ".into(), "older".into()], ..Fake::default() };
        assert_eq!(text("A: {clipboard}|", &ctx), "A:   copied |");
        assert_eq!(text("{clipboard offset=1}", &ctx), "older");
        assert_eq!(text("[{clipboard offset=5}]", &ctx), "[]");
        assert_eq!(text("{uuid}", &ctx), "9b2c3d4e-0000-4000-8000-000000000000");
        assert_eq!(text("{date} {time} {day}", &ctx), "5 Dec 2026 9:05 AM Saturday");
        assert_eq!(text("{calculator expression=\"1500*0.18\"}", &ctx), "270");
        assert_eq!(text("{shrug} and {date|uppercase}", &ctx), "{shrug} and 5 DEC 2026");
        assert_eq!(render("{shrug} {shrug} {nope}", None, &ctx).unwrap().unknown, ["shrug", "nope"]);
        assert!(error("{clipboard offset=-1}", &ctx).contains("offset"));
        assert!(error("{date fromat=\"d\"}", &ctx).contains("“fromat”"));
        assert!(error("{uuid x=1}", &ctx).contains("{uuid} has no “x”"));
    }

    #[test]
    fn modifiers_apply_left_to_right() {
        let ctx = Fake { clipboard: vec!["  Héllo wörld \"x\" ".into()], ..Fake::default() };
        assert_eq!(text("{clipboard | trim | uppercase}", &ctx), "HÉLLO WÖRLD \"X\"");
        assert_eq!(text("{clipboard | lowercase | trim}", &ctx), "héllo wörld \"x\"");
        assert_eq!(text("{clipboard | trim | percent-encode}", &ctx), "H%C3%A9llo%20w%C3%B6rld%20%22x%22");
        assert_eq!(text("{clipboard | trim | json-stringify}", &ctx), "\"Héllo wörld \\\"x\\\"\"");
        assert_eq!(text("{clipboard | raw}", &ctx), "  Héllo wörld \"x\" ");
        assert!(error("{clipboard | shout}", &ctx).contains("“shout”"));
    }

    #[test]
    fn asks_once_for_an_argument_with_a_name() {
        let ctx = Fake::default();
        let r = render("Dear {argument name=\"patient\"}, {argument name=patient} is booked in {argument name=dept options=\"Urology, Neurosurgery ,, Medicine\"}.", None, &ctx).unwrap();
        // a dropdown not chosen from yet is at its first choice
        assert_eq!(r.text, "Dear [patient], [patient] is booked in Urology.");
        assert_eq!(r.fields.len(), 2);
        assert_eq!(r.fields[1].options, ["Urology", "Neurosurgery", "Medicine"]);
        // a default is the same wherever the argument is, whichever mention gave it
        assert_eq!(text("{argument name=x} and {argument name=x default=Hi}", &ctx), "Hi and Hi");

        let ctx = Fake { arguments: [("patient".to_string(), "Ravi".to_string())].into(), ..Fake::default() };
        assert_eq!(text("{argument name=patient} / {argument name=patient | uppercase}", &ctx), "Ravi / RAVI");
    }

    #[test]
    fn each_argument_without_a_name_is_its_own() {
        let ctx = Fake { arguments: [("#2".to_string(), "two".to_string())].into(), ..Fake::default() };
        let r = render("{argument} {argument} {argument default=\"three\"}", None, &ctx).unwrap();
        assert_eq!(r.text, "[Argument 1] two three");
        assert_eq!(r.fields.iter().map(|f| (f.key.as_str(), f.label.as_str())).collect::<Vec<_>>(), [("#1", "Argument 1"), ("#2", "Argument 2"), ("#3", "Argument 3")]);
        assert_eq!(r.fields[2].default.as_deref(), Some("three"));
    }

    #[test]
    fn asks_for_three_values_at_most() {
        let ctx = Fake::default();
        assert!(render("{argument name=a}{argument name=b}{argument name=c}{argument name=a}", None, &ctx).is_ok());
        assert!(error("{argument name=a}{argument name=b}{argument name=c}{argument name=d}", &ctx).contains("at most 3"));
        assert!(error("{argument}{argument}{argument}{argument}", &ctx).contains("at most 3"));
        assert!(error("{argument name=\" \"}", &ctx).contains("empty"));
    }

    #[test]
    fn puts_snippets_inside_one_another() {
        let ctx = with_snippets(&[("Sign", "Regards,\n{argument name=who}"), ("Reply", "Thanks!\n{snippet name=Sign}")]);
        let r = render("{snippet name=\"Reply\"} {snippet name=Sign | uppercase}", Some("Mail"), &ctx).unwrap();
        assert_eq!(r.text, "Thanks!\nRegards,\n[who] REGARDS,\n[WHO]");
        assert_eq!(r.fields.len(), 1);
        assert!(error("{snippet name=Missing}", &ctx).contains("no snippet called “Missing”"));
        assert!(error("{snippet}", &ctx).contains("needs the name"));
    }

    #[test]
    fn finds_snippets_put_inside_themselves() {
        let ctx = with_snippets(&[("A", "a{snippet name=B}"), ("B", "b{snippet name=A}"), ("Self", "{snippet name=Self}")]);
        assert!(render("{snippet name=A}", Some("X"), &ctx).unwrap_err().contains("“A” would be put inside itself"));
        assert!(render("{snippet name=Self}", None, &ctx).unwrap_err().contains("“Self”"));
        assert!(render("{snippet name=This}", Some("This"), &ctx).unwrap_err().contains("“This”"));
    }

    #[test]
    fn goes_five_deep_at_most() {
        let pairs: Vec<(String, String)> = (1..=6).map(|n| (format!("S{n}"), format!("{n}{{snippet name=S{}}}", n + 1))).collect();
        let mut ctx = Fake { snippets: pairs.into_iter().collect(), ..Fake::default() };
        ctx.snippets.insert("S6".into(), "6".into());
        // the outer text, then S2 … S6: five snippets deep
        assert_eq!(text("{snippet name=S2}", &ctx), "23456");
        assert!(error("{snippet name=S1}", &ctx).contains("at most 5 deep"));
    }

    #[test]
    fn says_where_the_cursor_goes() {
        let ctx = with_snippets(&[("Inner", "in{cursor}side"), ("Plain", "plain")]);
        let at = |source: &str| render(source, None, &ctx).unwrap().cursor_from_end;
        assert_eq!(at("no cursor"), None);
        assert_eq!(at("Hello {cursor}!"), Some(1));
        assert_eq!(at("{cursor}नमस्ते 🙏"), Some(8));
        assert_eq!(at("a{cursor}b\r\nc\nd"), Some(5));
        // the outermost cursor wins, and one inside another snippet counts when it is the only one
        assert_eq!(at("x{snippet name=Inner}y{cursor}z"), Some(1));
        assert_eq!(at("x{snippet name=Inner}yz"), Some(6));
        // a changed snippet has no place for its cursor
        assert_eq!(at("{snippet name=Inner | uppercase}"), None);
        assert!(error("{cursor} and {cursor}", &ctx).contains("only one"));
        assert!(error("{cursor | trim}", &ctx).contains("no modifiers"));
    }
}
