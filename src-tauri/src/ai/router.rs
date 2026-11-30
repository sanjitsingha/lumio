//! Who is asked first. What kind of question it is decides which provider
//! suits it; how fast each has been, and whether it just failed, decide the
//! rest. What is learned lasts while Lummo runs.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use super::{AiProvider, Failure};
use crate::storage::settings::AiConnection;

/// A slow provider is raced by one more, not by all: each has a free allowance to spare.
pub(super) const MAX_AT_ONCE: usize = 2;
const LIMIT_REST: Duration = Duration::from_secs(60);
const LONGEST_REST: Duration = Duration::from_secs(3600);
const BUSY_REST: Duration = Duration::from_secs(30);
/// How fast it was says little about now after this long.
const SPEED_FOR: Duration = Duration::from_secs(600);
const BAD_KEY_REST: Duration = Duration::from_secs(600);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Task {
    /// A fact or a meaning: the fastest good answer.
    Quick,
    /// Reasoning, code, maths, comparing, writing: the strongest models.
    Hard,
    /// Translating, or asked in another language.
    Language,
    /// About what is new or changes: searched on the web.
    Fresh,
}

/// How long the first one asked may take to start writing.
pub(super) fn patience(task: Task) -> Duration {
    match task {
        Task::Hard => Duration::from_secs(8),
        Task::Fresh => Duration::from_secs(20),
        _ => Duration::from_secs(4),
    }
}

const HARD_WORDS: &[&str] = &[
    "compare", "comparison", "difference", "differences", "versus", "vs", "why", "explain", "analyze", "analyse", "prove", "derive",
    "solve", "calculate", "equation", "integral", "probability", "algorithm", "code", "function", "program", "script", "regex", "sql",
    "python", "javascript", "java", "rust", "debug", "error", "bug", "write", "essay", "email", "letter", "plan", "strategy", "design",
    "pros", "cons", "advantages", "disadvantages", "step", "steps", "summarize", "summarise", "recommend", "best",
];
const TASK_WORDS: &[&str] = &["translate", "write", "code", "function", "program", "script", "essay", "email", "letter", "meaning", "define", "solve"];
const LANGUAGE_WORDS: &[&str] = &["translate", "translation", "hindi", "bengali", "assamese", "spanish", "french", "german", "japanese", "kya", "kaise", "kyun", "kaun", "matlab"];
const FRESH_WORDS: &[&str] = &[
    "today", "tonight", "yesterday", "tomorrow", "now", "current", "currently", "latest", "recent", "recently", "news", "price", "prices",
    "score", "scores", "weather", "temperature", "forecast", "live", "won", "winner", "winning", "champion", "released", "release", "stock",
    "stocks", "share", "bitcoin", "gold", "petrol", "election", "results", "match", "schedule", "upcoming", "trending", "pm", "cm",
    "president", "minister", "ceo", "governor", "captain", "richest", "aaj", "abhi", "kal",
];
/// Longer questions need more thought, whatever their words.
const MANY_WORDS: usize = 22;

pub(super) fn task_of(question: &str) -> Task {
    let lower = question.to_lowercase();
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
    let year = time::OffsetDateTime::now_utc().year();
    let this_year = words.iter().any(|w| w.parse::<i32>().is_ok_and(|n| (year..=year + 1).contains(&n)));
    // code and writing are about the words, not the news
    if (has(FRESH_WORDS) || this_year) && !has(TASK_WORDS) {
        return Task::Fresh;
    }
    if has(LANGUAGE_WORDS) || question.chars().any(|c| c.is_alphabetic() && c as u32 > 0x24F) {
        return Task::Language;
    }
    if words.len() >= MANY_WORDS || has(HARD_WORDS) {
        return Task::Hard;
    }
    Task::Quick
}

/// How well a provider suits a task: 0 is best.
fn rank(provider: AiProvider, task: Task) -> u8 {
    use AiProvider::{Cohere, Gemini, Groq, OpenRouter};
    let best_first = match task {
        Task::Quick => [Groq, Gemini, Cohere, OpenRouter],
        Task::Fresh => [Groq, Gemini, Cohere, OpenRouter],
        Task::Hard => [Gemini, Groq, OpenRouter, Cohere],
        Task::Language => [Gemini, Cohere, Groq, OpenRouter],
    };
    best_first.iter().position(|p| *p == provider).map_or(u8::MAX, |i| i as u8)
}

/// How many ranks a connection loses on hard questions when only a small model answered its test.
const LIGHT_MODEL: u8 = 2;

fn is_light(model: &str) -> bool {
    ["lite", "-20b", "-26b", "r7b"].iter().any(|word| model.contains(word))
}

fn rank_of(connection: &AiConnection, task: Task) -> u8 {
    let light = task == Task::Hard && is_light(&connection.strong_model);
    rank(connection.provider, task).saturating_add(if light { LIGHT_MODEL } else { 0 })
}

#[derive(Debug, Clone, Copy, Default)]
struct Health {
    /// Seconds until it starts writing, and when that was last measured.
    start: Option<(f64, Instant)>,
    /// Not asked before this unless nobody else is left.
    rests_until: Option<Instant>,
}

static HEALTH: LazyLock<Mutex<HashMap<AiProvider, Health>>> = LazyLock::new(Mutex::default);

fn update(provider: AiProvider, change: impl FnOnce(&mut Health)) {
    change(HEALTH.lock().unwrap_or_else(|e| e.into_inner()).entry(provider).or_default());
}

/// It started writing after this long, or had not (`wrote` is false).
pub(super) fn started(provider: AiProvider, after: Duration, wrote: bool) {
    update(provider, |h| {
        let after = after.as_secs_f64();
        h.start = Some((h.start.map_or(after, |(before, _)| before * 0.6 + after * 0.4), Instant::now()));
        if wrote {
            h.rests_until = None;
        }
    });
}

pub(super) fn failed(provider: AiProvider, failure: &Failure) {
    let rest = match failure {
        Failure::Limit(wait) => wait.unwrap_or(LIMIT_REST).clamp(Duration::from_secs(1), LONGEST_REST),
        Failure::Key => BAD_KEY_REST,
        Failure::Model(_) => BUSY_REST,
        // the internet is gone, not the provider
        Failure::Offline(_) => return,
    };
    update(provider, |h| h.rests_until = Some(Instant::now() + rest));
}

/// Until when Groq is not asked to search: it refused, or its allowance for searching is used up.
static NO_SEARCH_UNTIL: Mutex<Option<Instant>> = Mutex::new(None);
const SEARCH_REFUSED_REST: Duration = Duration::from_secs(1800);

pub(super) fn search_failed(failure: &Failure) {
    let rest = match failure {
        Failure::Limit(wait) => wait.unwrap_or(LIMIT_REST).clamp(Duration::from_secs(1), LONGEST_REST),
        _ => SEARCH_REFUSED_REST,
    };
    *NO_SEARCH_UNTIL.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now() + rest);
}

/// Whether the web can be searched now: by Groq, the only one that may do it for free.
pub(super) fn can_search(connections: &[AiConnection]) -> bool {
    let now = Instant::now();
    let past = |until: Option<Instant>| until.is_none_or(|until| until <= now);
    let groq_rests = HEALTH.lock().unwrap_or_else(|e| e.into_inner()).get(&AiProvider::Groq).and_then(|h| h.rests_until);
    connections.iter().any(|c| c.provider == AiProvider::Groq && search_model(c).is_some())
        && past(groq_rests)
        && past(*NO_SEARCH_UNTIL.lock().unwrap_or_else(|e| e.into_inner()))
}

/// The model of a connection that can search.
pub(super) fn search_model(connection: &AiConnection) -> Option<&str> {
    let models = [connection.model.as_str(), connection.strong_model.as_str()];
    models.into_iter().find(|m| m.starts_with("openai/gpt-oss"))
}

/// Its key was tested or changed: what was learned no longer counts.
pub(super) fn forget(provider: AiProvider) {
    if provider == AiProvider::Groq {
        *NO_SEARCH_UNTIL.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
    HEALTH.lock().unwrap_or_else(|e| e.into_inner()).remove(&provider);
}

/// The connections in the order to ask them.
pub(super) fn order(connections: &[AiConnection], task: Task) -> Vec<AiConnection> {
    let health = HEALTH.lock().unwrap_or_else(|e| e.into_inner()).clone();
    sorted(connections, task, &health, Instant::now())
}

fn sorted(connections: &[AiConnection], task: Task, health: &HashMap<AiProvider, Health>, now: Instant) -> Vec<AiConnection> {
    // what one rank is worth in seconds: a quick question is about speed, a hard one about the answer
    let worth = if task == Task::Quick { 0.7 } else { 3.0 };
    let key = |c: &AiConnection| {
        let h = health.get(&c.provider).copied().unwrap_or_default();
        let rests = h.rests_until.map_or(Duration::ZERO, |until| until.saturating_duration_since(now));
        // one not measured lately counts as fast, so that it gets its turn and is measured
        let start = h.start.filter(|(_, at)| now.saturating_duration_since(*at) < SPEED_FOR).map_or(0.0, |(seconds, _)| seconds);
        (rests, f64::from(rank_of(c, task)) * worth + start)
    };
    let mut list = connections.to_vec();
    list.sort_by(|a, b| {
        let (a, b) = (key(a), key(b));
        a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
    });
    list
}

#[cfg(test)]
mod tests {
    use super::AiProvider::{Cohere, Gemini, Groq, OpenRouter};
    use super::*;

    fn all() -> Vec<AiConnection> {
        [OpenRouter, Cohere, Gemini, Groq].map(|provider| AiConnection { provider, model: "m".into(), strong_model: "s".into() }).to_vec()
    }

    fn who(task: Task, health: &HashMap<AiProvider, Health>, now: Instant) -> Vec<AiProvider> {
        sorted(&all(), task, health, now).into_iter().map(|c| c.provider).collect()
    }

    #[test]
    fn knows_hard_questions_and_other_languages() {
        for q in ["what is photosynthesis", "who wrote hamlet", "capital of japan", "meaning of serendipity", "meaning of current"] {
            assert_eq!(task_of(q), Task::Quick, "{q}");
        }
        for q in ["compare react and vue", "write an email to my boss", "why is the sky blue", "python function to sort a list", "solve x^2 = 4"] {
            assert_eq!(task_of(q), Task::Hard, "{q}");
        }
        for q in ["translate good morning to hindi", "photosynthesis kya hai", "प्रकाश संश्लेषण क्या है"] {
            assert_eq!(task_of(q), Task::Language, "{q}");
        }
        for q in ["bitcoin price", "who is the pm of india", "weather in guwahati", "who won the match yesterday", "latest news"] {
            assert_eq!(task_of(q), Task::Fresh, "{q}");
        }
        assert_eq!(task_of(&format!("phones {}", time::OffsetDateTime::now_utc().year())), Task::Fresh);
        assert_eq!(task_of(&"word ".repeat(30)), Task::Hard);
    }

    #[test]
    fn the_question_decides_who_is_asked_first() {
        let (health, now) = (HashMap::new(), Instant::now());
        assert_eq!(who(Task::Quick, &health, now), [Groq, Gemini, Cohere, OpenRouter]);
        assert_eq!(who(Task::Hard, &health, now), [Gemini, Groq, OpenRouter, Cohere]);
        assert_eq!(who(Task::Language, &health, now)[0], Gemini);
    }

    #[test]
    fn a_slow_or_resting_provider_is_asked_later() {
        let now = Instant::now();
        let slow = HashMap::from([(Groq, Health { start: Some((6.0, now)), rests_until: None })]);
        assert_eq!(who(Task::Quick, &slow, now)[0], Gemini);
        assert_eq!(who(Task::Quick, &slow, now + SPEED_FOR)[0], Groq);
        // a fast spare does not keep the one that suits better from its turn
        let fast_spare = HashMap::from([(Gemini, Health { start: Some((0.1, now)), rests_until: None })]);
        assert_eq!(who(Task::Quick, &fast_spare, now)[0], Groq);
        let resting = HashMap::from([
            (Groq, Health { start: Some((0.3, now)), rests_until: Some(now + Duration::from_secs(60)) }),
            (Gemini, Health { start: Some((0.3, now)), rests_until: Some(now + Duration::from_secs(5)) }),
        ]);
        assert_eq!(who(Task::Quick, &resting, now), [Cohere, OpenRouter, Gemini, Groq]);
        // and is itself again once it has rested
        assert_eq!(who(Task::Quick, &resting, now + Duration::from_secs(61))[0], Groq);
    }

    #[test]
    fn a_hard_question_goes_to_a_strong_model() {
        let mut list = all();
        for c in &mut list {
            c.strong_model = if c.provider == Gemini { "gemini-3.5-flash-lite".into() } else { "openai/gpt-oss-120b".into() };
        }
        let now = Instant::now();
        assert_eq!(sorted(&list, Task::Hard, &HashMap::new(), now)[0].provider, Groq);
        assert_eq!(sorted(&list, Task::Language, &HashMap::new(), now)[0].provider, Gemini);
    }
}
