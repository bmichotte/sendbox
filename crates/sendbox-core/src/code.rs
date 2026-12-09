//! Finding the Code in an Email: the one-time code it carries for the
//! person or the agent to type where the app asks for it.
//!
//! From the most to the least reliable: the `OTP-Token` header, a
//! domain-bound last line, then a heuristic on the subject and the body.
//! A missed Code is better than a wrong one, so the heuristic only takes a
//! code-shaped word next to a word such as "code", and never a number that
//! is part of a URL, an address, a date, a time, a price or a phone number.

use std::ops::Range;
use std::sync::LazyLock;

use mail_parser::{HeaderForm, Message, MessageParser};
use regex::Regex;

use crate::view::{html_body, text_body};

/// The Code in the Email with this raw source, if it has one.
pub(crate) fn find(raw_source: &[u8]) -> Option<String> {
    let parsed = MessageParser::default().parse(raw_source)?;
    if let Some(code) = otp_token(&parsed) {
        return Some(code);
    }
    let body = body_text(&parsed);
    let body = body.as_deref();
    body.and_then(domain_bound)
        .or_else(|| parsed.subject().and_then(nearest_code))
        .or_else(|| body.and_then(nearest_code))
}

/// The value of the `OTP-Token` header (draft-goto-otp-token), as in
/// `OTP-Token: "123456"; origin="https://acme.test"`.
fn otp_token(parsed: &Message<'_>) -> Option<String> {
    let header = parsed.headers().get("OTP-Token")?;
    let parsed = header.parse_as(HeaderForm::Raw);
    let value = parsed.value().as_text()?.trim();
    let code = match value.strip_prefix('"') {
        Some(quoted) => quoted.split('"').next()?,
        None => value.split(';').next()?.trim(),
    };
    (!code.is_empty()).then(|| code.to_owned())
}

/// A domain-bound last line (Apple, WICG): `@acme.test #123456`, optionally
/// followed by ` %embedded.test`.
static DOMAIN_BOUND: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^@[^\s@#]+ #(\S+)(?: %\S+)?$").expect("valid regex"));

/// The code of the body's domain-bound last line, if it ends with one.
fn domain_bound(body: &str) -> Option<String> {
    let last_line = body.trim_end().lines().next_back()?.trim();
    let line = DOMAIN_BOUND.captures(last_line)?;
    Some(line[1].to_owned())
}

/// The body as text: the text parts, or else the HTML part as text.
fn body_text(parsed: &Message<'_>) -> Option<String> {
    text_body(parsed).or_else(|| html_body(parsed).map(|html| html_to_text(&html)))
}

/// An HTML tag that starts or ends a block, such as `<div>` or `</td>`.
static BLOCK_TAG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)</?(?:p|div|br|tr|td|th|table|thead|tbody|h[1-6]|li|ul|ol|blockquote|center|section|article|header|footer|hr)\b",
    )
    .expect("valid regex")
});

/// `html` as text, each block on its own line: `mail-parser` alone only
/// breaks lines at `<br>` and `</p>`, and verification Emails lay out their
/// Code in tables and `<div>`s.
fn html_to_text(html: &str) -> String {
    let broken = BLOCK_TAG.replace_all(html, "<br>$0");
    mail_parser::decoders::html::html_to_text(&broken)
}

/// A word that puts a Code next to it, in English or French, ignoring case.
/// The French "code de vérification", "code de confirmation" and "code à
/// usage unique" all hold "code".
static KEYWORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\b(?:(?:pass)?codes?|one[- ]time|otp|verification|vérification|pin|usage unique)\b",
    )
    .expect("valid regex")
});

/// What makes "code" mean something else when it comes just before it:
/// "zip code", "promo code".
static OTHER_CODE_BEFORE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\b(?:zip|postal|post|promo|promotional|discount|coupon|voucher|gift|area|country|source|qr|bar)[ -]?$",
    )
    .expect("valid regex")
});

/// What makes "code" mean something else when it comes just after it:
/// "code postal", "code promo".
static OTHER_CODE_AFTER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^[ -]?(?:postal|promo|promotionnel|de réduction|source|barres?)\b")
        .expect("valid regex")
});

/// What no Code is ever part of, removed before looking: URLs and Email
/// addresses.
static NOT_TEXT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:https?://|www\.)[^\s<>]+|[\w.+-]+@[\w-]+(?:\.[\w-]+)+")
        .expect("valid regex")
});

/// Text just before a number that makes it something else than a Code: a
/// price ("$", "EUR "), a label ("Order ", "Invoice #"), or a month ("12
/// May ", "May 12, ").
static NOT_A_CODE_BEFORE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)(?:",
        r"(?:\p{Sc}|\b(?:usd|eur|gbp|chf|jpy|cad|aud|cny|inr|sek|nok|dkk|pln)) ?",
        r"|\b(?:order|invoice|ticket|ref|reference|tracking|account|customer|member|number|no|nr|n°|id|",
        r"commande|facture|numéro|numero|référence|client|booking|reservation|réservation|transaction)",
        r" ?[:#.]? ?",
        r"|\b(?:jan|feb|mar|apr|may|jun|jul|aug|sep|sept|oct|nov|dec|january|february|march|april|june|",
        r"july|august|september|october|november|december|janvier|février|fevrier|mars|avril|mai|juin|",
        r"juillet|août|aout|septembre|octobre|novembre|décembre|decembre)\.?(?: \d{1,2}(?:st|nd|rd|th|er)?,?)? ?",
        r")$",
    ))
    .expect("valid regex")
});

/// Text just after a number that makes it a price ("€", " USD") or a
/// percentage.
static NOT_A_CODE_AFTER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^ ?(?:\p{Sc}|%|(?:usd|eur|gbp|chf|jpy|cad|aud|cny|inr|sek|nok|dkk|pln|dollars?|euros?)\b)",
    )
    .expect("valid regex")
});

/// The Code in `text` (a subject, or a body as text): the code-shaped word
/// closest to a keyword, on the keyword's line or on the next non-empty one.
fn nearest_code(text: &str) -> Option<String> {
    let text = NOT_TEXT.replace_all(text, " ");
    let lines: Vec<String> = text.lines().map(single_spaced).collect();
    // (lines apart, characters apart) from the nearest keyword, and the code.
    let mut nearest: Option<((usize, usize), String)> = None;
    let mut consider = |distance, code: String| {
        if nearest.as_ref().is_none_or(|(best, _)| distance < *best) {
            nearest = Some((distance, code));
        }
    };
    for (index, line) in lines.iter().enumerate() {
        let keywords = keywords(line);
        if keywords.is_empty() {
            continue;
        }
        for candidate in candidates(line) {
            let apart = keywords
                .iter()
                .map(|keyword| apart(keyword, &candidate.span))
                .min()
                .unwrap_or(usize::MAX);
            consider((0, apart), candidate.code);
        }
        if let Some(next) = lines[index + 1..].iter().find(|line| !line.is_empty()) {
            for candidate in candidates(next) {
                consider((1, candidate.span.start), candidate.code);
            }
        }
    }
    nearest.map(|(_, code)| code)
}

/// `line` with each run of white space as one space, and no space at either
/// end.
fn single_spaced(line: &str) -> String {
    line.split(|c: char| c.is_whitespace())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Where the keywords are in `line`.
fn keywords(line: &str) -> Vec<Range<usize>> {
    KEYWORD
        .find_iter(line)
        .filter(|keyword| {
            let is_code = keyword.as_str().to_lowercase().starts_with("code");
            !(is_code
                && (OTHER_CODE_BEFORE.is_match(&line[..keyword.start()])
                    || OTHER_CODE_AFTER.is_match(&line[keyword.end()..])))
        })
        .map(|keyword| keyword.range())
        .collect()
}

/// How many bytes apart two spans of a line are: 0 if they touch.
fn apart(a: &Range<usize>, b: &Range<usize>) -> usize {
    if a.end <= b.start {
        b.start - a.end
    } else {
        a.start.saturating_sub(b.end)
    }
}

/// A code-shaped word of a line, or two joined by one space or dash.
struct Candidate {
    span: Range<usize>,
    /// The code, without the space or dash.
    code: String,
}

/// The code-shaped words of `line` that nothing marks as something else.
fn candidates(line: &str) -> Vec<Candidate> {
    let words = words(line);
    // How many digit groups, one space apart, each word is in: three or
    // more is a phone number ("06 12 34 56 78").
    let mut groups = vec![1; words.len()];
    let mut start = 0;
    for end in 1..=words.len() {
        let joined = end < words.len()
            && &line[words[end - 1].end..words[end].start] == " "
            && is_digits(&line[words[end - 1].clone()])
            && is_digits(&line[words[end].clone()]);
        if !joined {
            groups[start..end].fill(end - start);
            start = end;
        }
    }
    let mut candidates = Vec::new();
    let mut index = 0;
    while index < words.len() {
        let word = &words[index];
        if let Some(next) = words.get(index + 1)
            && groups[index] < 3
            && let Some(code) = split_code(
                &line[word.clone()],
                &line[word.end..next.start],
                &line[next.clone()],
            )
            && !marked_otherwise(line, word.start..next.end)
        {
            candidates.push(Candidate {
                span: word.start..next.end,
                code,
            });
            index += 2;
            continue;
        }
        let text = &line[word.clone()];
        if groups[index] < 3 && is_code(text) && !marked_otherwise(line, word.clone()) {
            candidates.push(Candidate {
                span: word.clone(),
                code: text.to_owned(),
            });
        }
        index += 1;
    }
    candidates
}

/// Where the words (runs of letters and digits) of `line` are.
fn words(line: &str) -> Vec<Range<usize>> {
    let mut words = Vec::new();
    let mut start = None;
    for (at, c) in line.char_indices() {
        match (c.is_alphanumeric(), start) {
            (true, None) => start = Some(at),
            (false, Some(from)) => {
                words.push(from..at);
                start = None;
            }
            _ => {}
        }
    }
    if let Some(from) = start {
        words.push(from..line.len());
    }
    words
}

fn is_digits(word: &str) -> bool {
    word.chars().all(|c| c.is_ascii_digit())
}

/// Whether `word` looks like a Code: 4 to 8 digits, or uppercase letters
/// and digits with at least one digit.
fn is_code(word: &str) -> bool {
    (4..=8).contains(&word.len())
        && word
            .chars()
            .all(|c| c.is_ascii_digit() || c.is_ascii_uppercase())
        && word.chars().any(|c| c.is_ascii_digit())
}

/// The Code that `first`, `separator`, `second` spell, if they are one
/// Code split in two halves: `123 456`, `123-456`, `ABC-123`.
fn split_code(first: &str, separator: &str, second: &str) -> Option<String> {
    let halves = first.len() == second.len() && (2..=4).contains(&first.len());
    let separated = match separator {
        "-" => true,
        // Words are split by spaces: only digits are joined across one.
        " " => is_digits(first) && is_digits(second),
        _ => false,
    };
    let code = format!("{first}{second}");
    (halves && separated && is_code(&code)).then_some(code)
}

/// Whether what is around `span` of `line` makes it part of something else
/// than a Code: a date, a time, a decimal number, a price, a phone number,
/// a reference such as an order number.
fn marked_otherwise(line: &str, span: Range<usize>) -> bool {
    let before = &line[..span.start];
    let after = &line[span.end..];
    let mut back = before.chars().rev();
    let (b1, b2) = (back.next(), back.next());
    let mut ahead = after.chars();
    let (a1, a2) = (ahead.next(), ahead.next());
    // "#123456", "+32470…", "©2026", a number in a path or a query.
    let prefixed = b1.is_some_and(|c| "#+@/\\=&_©№".contains(c));
    // "12/05/2026", "10:30", "1,234", "555-123-4567": a number joined to
    // another by punctuation.
    let joined_before =
        b1.is_some_and(|c| ".,:/-".contains(c)) && b2.is_some_and(|c| c.is_ascii_digit());
    let joined_after =
        a1.is_some_and(|c| ".,:/-".contains(c)) && a2.is_some_and(char::is_alphanumeric);
    let suffixed = a1.is_some_and(|c| "@/=&_".contains(c));
    prefixed
        || joined_before
        || joined_after
        || suffixed
        || NOT_A_CODE_BEFORE.is_match(before)
        || NOT_A_CODE_AFTER.is_match(after)
}
