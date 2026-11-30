//! The Wikipedia page a question is about: its picture is shown beside the
//! answer, and its first lines are given to the AI, so that facts are right.
//! Only a page that clearly is the topic counts; anything else shows nothing.

use std::sync::LazyLock;
use std::time::Duration;

use base64::Engine;
use serde::Serialize;
use serde_json::Value;

const TIMEOUT: Duration = Duration::from_secs(8);
const THUMBNAIL_WIDTH: &str = "320";
const MAX_IMAGE_BYTES: usize = 600 * 1024;
const MAX_FACTS_CHARS: usize = 1500;
const MAX_TOPIC_WORDS: usize = 6;
/// A topic typed alone ("photosynthesis", "eiffel tower").
const MAX_BARE_WORDS: usize = 4;

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Page {
    pub title: String,
    pub url: String,
    pub facts: String,
    image: Option<String>,
}

/// What Spotlight shows of a page. The picture is a `data:` link, as the page itself may not go online.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Source {
    pub title: String,
    pub url: String,
    pub image: Option<String>,
}

/// Before the topic, the longest first.
const BEFORE: &[&str] = &[
    "what is the meaning of", "what's the meaning of", "whats the meaning of", "what is the definition of", "what is meant by",
    "what do you mean by", "can you explain", "give me information about", "tell me about", "information about", "what does",
    "definition of", "meaning of", "who invented", "who discovered", "what are", "what is", "what was", "what's", "whats", "who is",
    "who was", "who are", "who's", "where is", "where was", "when was", "when is", "explain", "define", "describe", "about",
];
/// After it, also in the Hindi people type in Latin letters.
const AFTER: &[&str] = &[
    "kya hota hai", "ka matlab kya hai", "kise kehte hain", "kaun hai", "kaun tha", "kahan hai", "ka matlab", "kya hai", "stand for", "mean",
    "born", "located", "invented", "discovered", "क्या होता है", "क्या है", "कौन है", "কি",
];
/// A search that starts like this is a task or asks for a reason: no page is its topic.
const NO_TOPIC: &[&str] = &[
    "how", "why", "which", "compare", "write", "translate", "summarize", "summarise", "list", "give", "suggest", "can", "could", "should",
    "would", "will", "do", "does", "did", "is", "are", "was", "were", "i", "my", "best", "top", "difference", "solve", "calculate", "open",
    "make", "create", "fix", "help", "latest", "today", "current", "when", "where",
];
/// What a page cannot know.
const LIVE: &[&str] = &["price", "score", "weather", "news", "today", "tomorrow", "yesterday", "tonight", "now", "latest", "live", "rate", "stock"];
const SMALL_WORDS: &[&str] = &["of", "the", "in", "and", "for", "on", "at", "to", "a", "an", "de", "la"];

/// What a question is about, if it is about one thing.
pub(super) fn topic_of(question: &str) -> Option<String> {
    let mut text = question.trim().trim_end_matches(['?', '.', '!', ' ']).split_whitespace().collect::<Vec<_>>().join(" ");
    let lower = text.to_lowercase();
    // the same letters in both, or the cuts below would not fit
    if lower.len() != text.len() {
        text = lower.clone();
    }
    let mut asked = false;
    if let Some(before) = BEFORE.iter().find(|b| lower.strip_prefix(**b).is_some_and(|rest| rest.starts_with(' '))) {
        text = text[before.len()..].trim().to_string();
        asked = true;
    }
    let lower = text.to_lowercase();
    if let Some(after) = AFTER.iter().find(|a| lower.strip_suffix(**a).is_some_and(|rest| rest.ends_with(' '))) {
        if text.is_char_boundary(text.len().saturating_sub(after.len())) {
            text.truncate(text.len() - after.len());
            asked = true;
        }
    }
    let mut words: Vec<&str> = text.split_whitespace().collect();
    if words.len() > 1 && ["the", "a", "an"].contains(&words[0].to_lowercase().as_str()) {
        words.remove(0);
    }
    let first = words.first()?.to_lowercase();
    let most = if asked { MAX_TOPIC_WORDS } else { MAX_BARE_WORDS };
    let live = words.iter().any(|w| LIVE.contains(&w.to_lowercase().as_str()));
    let topic = words.join(" ");
    let usable = words.len() <= most
        && !live
        && !NO_TOPIC.contains(&first.as_str())
        && (2..=80).contains(&topic.chars().count())
        && topic.chars().any(char::is_alphabetic)
        // they mean something else in a page's title, or ask for several
        && !topic.contains(['|', '#', '<', '>', '[', ']', '{', '}', '/', ':', '=', '+']);
    usable.then_some(topic)
}

/// The titles a page about it may have: as typed, "Eiffel Tower", "PM of India".
fn titles(topic: &str) -> Vec<String> {
    let capital = |w: &str| {
        let mut letters = w.chars();
        letters.next().map(|c| c.to_uppercase().collect::<String>() + letters.as_str()).unwrap_or_default()
    };
    let small = |i: usize, w: &str| i > 0 && SMALL_WORDS.contains(&w.to_lowercase().as_str());
    let words: Vec<&str> = topic.split(' ').collect();
    let cased = |short_in_capitals: bool| {
        let word = |(i, w): (usize, &&str)| {
            if small(i, w) {
                w.to_lowercase()
            } else if short_in_capitals && w.chars().count() <= 3 {
                w.to_uppercase()
            } else {
                capital(w)
            }
        };
        words.iter().enumerate().map(word).collect::<Vec<_>>().join(" ")
    };
    let mut all = vec![topic.to_string(), cased(false), cased(true)];
    let mut seen = std::collections::HashSet::new();
    all.retain(|t| seen.insert(t.clone()));
    all
}

/// Wikipedia in the language the topic is written in.
fn site(topic: &str) -> &'static str {
    match topic.chars().find(|c| c.is_alphabetic()).map_or(0, |c| c as u32) {
        0x0900..=0x097F => "https://hi.wikipedia.org",
        0x0980..=0x09FF => "https://bn.wikipedia.org",
        _ => "https://en.wikipedia.org",
    }
}

fn words(text: &str) -> Vec<String> {
    // "Mercury (planet)" is called Mercury
    let name = text.split(" (").next().unwrap_or(text);
    name.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty() && !SMALL_WORDS.contains(w)).map(str::to_string).collect()
}

/// Whether a page found by searching clearly is the topic: the same words, in any order.
fn is_topic(title: &str, topic: &str) -> bool {
    let (mut a, mut b) = (words(title), words(topic));
    a.sort();
    b.sort();
    !a.is_empty() && a == b
}

fn page(value: &Value) -> Option<Page> {
    let missing = value["missing"].as_bool().unwrap_or(false) || value["invalid"].as_bool().unwrap_or(false);
    let many = value["pageprops"].get("disambiguation").is_some();
    let facts: String = value["extract"].as_str().unwrap_or("").trim().chars().take(MAX_FACTS_CHARS).collect();
    let url = value["canonicalurl"].as_str().filter(|u| is_wikipedia(u))?;
    if missing || many || facts.is_empty() {
        return None;
    }
    let image = value["thumbnail"]["source"].as_str().filter(|u| is_wikimedia(u)).map(str::to_string);
    Some(Page { title: value["title"].as_str()?.to_string(), url: url.to_string(), facts, image })
}

fn host_is(url: &str, domain: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    host.strip_suffix(domain).is_some_and(|sub| sub.ends_with('.') && sub.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-'))
}

/// Whether a link from an answer may be opened.
pub fn is_wikipedia(url: &str) -> bool {
    host_is(url, "wikipedia.org")
}

fn is_wikimedia(url: &str) -> bool {
    host_is(url, "wikimedia.org")
}

/// Kept, so that the next question finds its connection open.
static CLIENT: LazyLock<Option<reqwest::Client>> = LazyLock::new(|| {
    reqwest::Client::builder()
        .timeout(TIMEOUT)
        // Wikimedia asks every program to say what it is
        .user_agent(concat!("Lummo/", env!("CARGO_PKG_VERSION"), " (https://lummo.space)"))
        .build()
        .ok()
});

fn client() -> Option<&'static reqwest::Client> {
    CLIENT.as_ref()
}

async fn query(client: &reqwest::Client, site: &str, which: &[(&str, &str)]) -> Option<Vec<Value>> {
    let common = [
        ("action", "query"), ("format", "json"), ("formatversion", "2"), ("redirects", "1"),
        ("prop", "pageimages|extracts|pageprops|info"), ("inprop", "url"), ("piprop", "thumbnail"), ("pithumbsize", THUMBNAIL_WIDTH),
        ("exintro", "1"), ("explaintext", "1"), ("exsentences", "6"), ("exlimit", "5"), ("ppprop", "disambiguation"),
    ];
    let all: Vec<(&str, &str)> = common.iter().chain(which).copied().collect();
    let response = client.get(format!("{site}/w/api.php")).query(&all).send().await.ok()?;
    let value: Value = response.error_for_status().ok()?.json().await.ok()?;
    value["query"]["pages"].as_array().cloned()
}

/// The page about a topic.
pub(super) async fn find(topic: &str) -> Option<Page> {
    let (client, site) = (client()?, site(topic));
    let direct = titles(topic).join("|");
    // a title, or a name Wikipedia itself sends there
    if let Some(found) = query(client, site, &[("titles", &direct)]).await?.iter().find_map(page) {
        return Some(found);
    }
    let search = [("generator", "search"), ("gsrsearch", topic), ("gsrlimit", "1")];
    query(client, site, &search).await?.iter().find_map(page).filter(|p| is_topic(&p.title, topic))
}

/// The page with its picture, for Spotlight.
pub(super) async fn source(page: &Page) -> Source {
    let image = match &page.image {
        Some(url) => picture(url).await,
        None => None,
    };
    Source { title: page.title.clone(), url: page.url.clone(), image }
}

async fn picture(url: &str) -> Option<String> {
    let response = client()?.get(url).send().await.ok()?.error_for_status().ok()?;
    let kind = response.headers().get(reqwest::header::CONTENT_TYPE)?.to_str().ok()?.split(';').next()?.trim().to_string();
    if !["image/jpeg", "image/png", "image/webp", "image/gif"].contains(&kind.as_str()) {
        return None;
    }
    if response.content_length().is_some_and(|n| n > MAX_IMAGE_BYTES as u64) {
        return None;
    }
    let bytes = response.bytes().await.ok()?;
    (bytes.len() <= MAX_IMAGE_BYTES).then(|| format!("data:{kind};base64,{}", base64::engine::general_purpose::STANDARD.encode(&bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_what_a_question_is_about() {
        for (question, topic) in [
            ("what is the meaning of photosynthesis", "photosynthesis"), ("What is photosynthesis?", "photosynthesis"),
            ("who is Virat Kohli", "Virat Kohli"), ("who is the pm of india", "pm of india"), ("photosynthesis kya hai", "photosynthesis"),
            ("eiffel tower", "eiffel tower"), ("tell me about the battle of plassey", "battle of plassey"),
            ("what does serendipity mean", "serendipity"), ("when was mahatma gandhi born", "mahatma gandhi"), ("प्रकाश संश्लेषण क्या है", "प्रकाश संश्लेषण"),
        ] {
            assert_eq!(topic_of(question).as_deref(), Some(topic), "{question}");
        }
    }

    #[test]
    fn tasks_and_live_things_are_about_no_page() {
        for question in [
            "how to write a cover letter", "write an email to my boss", "why is the sky blue", "compare react and vue", "bitcoin price",
            "what is the weather in guwahati", "best laptops 2026", "translate good morning to hindi", "is it raining", "", "??",
            "what is 5 + 5", "what is a|b", "a long sentence with many words that is no topic",
        ] {
            assert_eq!(topic_of(question), None, "{question}");
        }
    }

    #[test]
    fn tries_the_titles_a_page_may_have() {
        assert_eq!(titles("pm of india"), ["pm of india", "Pm of India", "PM of India"]);
        assert_eq!(titles("Photosynthesis"), ["Photosynthesis"]);
    }

    #[test]
    fn only_a_clear_match_counts() {
        assert!(is_topic("Battle of Plassey", "plassey battle"));
        assert!(is_topic("Mercury (planet)", "mercury"));
        assert!(!is_topic("Prime Minister of India", "pm of india"));
        assert!(!is_topic("Eight or Nine Wise Words about Letter-Writing", "cover letter"));
        let disambiguation = serde_json::json!({ "title": "Mercury", "extract": "Mercury may refer to", "canonicalurl": "https://en.wikipedia.org/wiki/Mercury", "pageprops": { "disambiguation": "" } });
        assert_eq!(page(&disambiguation), None);
    }

    #[test]
    fn opens_and_loads_from_wikimedia_only() {
        assert!(is_wikipedia("https://en.wikipedia.org/wiki/Light"));
        assert!(is_wikimedia("https://upload.wikimedia.org/a.png") && is_wikimedia("https://thumb.wikimedia.org/a.png?x=1"));
        for bad in ["http://en.wikipedia.org/", "https://wikipedia.org.evil.com/", "https://evil.com/en.wikipedia.org", "https://evilwikipedia.org/", "https://a@b.wikipedia.org/"] {
            assert!(!is_wikipedia(bad), "{bad}");
        }
    }

    #[test]
    #[ignore]
    fn wikipedia_answers() {
        tauri::async_runtime::block_on(async {
            let found = find("photosynthesis").await.unwrap();
            assert_eq!(found.title, "Photosynthesis");
            assert!(source(&found).await.image.unwrap().starts_with("data:image/"));
            assert_eq!(find("pm of india").await.unwrap().title, "Prime Minister of India");
            assert_eq!(find("mercury").await, None);
            assert_eq!(find("zzqx unknown thing").await, None);
            assert!(find("प्रकाश संश्लेषण").await.unwrap().url.starts_with("https://hi."));
        });
    }
}
