//! Finding the Code in an Email: the one-time code it carries for the
//! person or the agent to type where the app asks for it.
//!
//! From the most to the least reliable: the `OTP-Token` header, a
//! domain-bound last line, then a heuristic on the subject and the body.
//! A missed Code is better than a wrong one, so the heuristic only takes a
//! code-shaped word next to a word such as "code", and leaves out numbers
//! that look like part of a URL, an address, a date, a time, a price, a
//! phone number or a reference such as an order number.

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

/// A line selling something: a "code" on it is a promo code.
static PROMOTION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\d ?% off\b|\bat checkout\b|\b(?:discount|coupon|promo|réduction|remise|soldes)",
    )
    .expect("valid regex")
});

/// URLs and Email addresses: no Code is ever part of one, so they are
/// removed before looking.
static URLS_AND_ADDRESSES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:https?://|www\.)[^\s<>]+|[\w.+-]+@[\w-]+(?:\.[\w-]+)+")
        .expect("valid regex")
});

/// The currency codes a price may come with, as in "EUR 12" or "12 USD".
const CURRENCY_CODES: &str = "usd|eur|gbp|chf|jpy|cad|aud|nzd|cny|hkd|sgd|inr|brl|mxn|zar|\
    sek|nok|dkk|isk|pln|czk|huf|ron|rub|krw|thb|ils|aed|sar";

/// Text just before a number that makes it something else than a Code:
/// - a price: "$", "EUR ";
/// - a reference or a phone number: "Order #", "Invoice no. ", "Call us at ",
///   "(02) ";
/// - a date: "12 May ", "May 12, ", "© ".
static NOT_A_CODE_BEFORE: LazyLock<Regex> = LazyLock::new(|| {
    let price = format!(r"(?:\p{{Sc}}|\b(?:{CURRENCY_CODES})) ?");
    let reference = concat!(
        r"\b(?:",
        r"(?:order|invoice|ticket|ref|reference|tracking|account|customer|member|booking|",
        r"reservation|réservation|transaction|commande|facture|client|case)",
        r"(?: (?:number|no\.?|nr\.?|n°|id))?",
        r"|id|no\.|nr\.?|n°|numéro|numero|référence",
        r"|call(?: us)?(?: at| on)?|phone(?: number)?|tel\.?|tél\.?|telephone|téléphone|mobile|fax",
        r"|appelez(?:-nous)?(?: le| au)?",
        r")(?: (?:is|was|est))? ?[:#.(]{0,2} ?",
    );
    let area_code = r"\(\+?\d{1,4}\) ?";
    let date = concat!(
        r"\b(?:jan|feb|mar|apr|may|jun|jul|aug|sep|sept|oct|nov|dec|january|february|march|april|june|",
        r"july|august|september|october|november|december|janvier|février|fevrier|mars|avril|mai|juin|",
        r"juillet|août|aout|septembre|octobre|novembre|décembre|decembre)\.?(?: \d{1,2}(?:st|nd|rd|th|er)?,?)? ?",
        r"|(?:©|\(c\)) ?",
    );
    Regex::new(&format!(r"(?i)(?:{price}|{reference}|{area_code}|{date})$")).expect("valid regex")
});

/// Text just after a number that makes it something else than a Code: a
/// price ("€", " USD", " kr") or a percentage, a time (" UTC", " pm"), or
/// a street ("1234 Market St").
static NOT_A_CODE_AFTER: LazyLock<Regex> = LazyLock::new(|| {
    let price = format!(r"\p{{Sc}}|%|(?:{CURRENCY_CODES}|dollars?|euros?|kr|yen|francs?)\b");
    let time = r"(?:utc|gmt|cet|cest|est|edt|pst|pdt|am|pm)\b|[ap]\.m\.";
    let street = concat!(
        r" (?-i:(?:\p{Lu}[\p{L}'’-]* ){0,3})",
        r"(?:st|street|ave|avenue|rd|road|blvd|boulevard|dr|drive|ln|lane|way|ct|court|pl|place|",
        r"sq|square|hwy|highway|pkwy|parkway)\b",
    );
    Regex::new(&format!(r"(?i)^(?: ?(?:{price}|{time})|{street})")).expect("valid regex")
});

/// Text just before a 5-digit number that makes it a US ZIP code: "CA ".
static US_STATE_BEFORE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b[A-Z]{2},? $").expect("valid regex"));

/// A keyword just before a number, as in "Your PIN is 1987": it says that a
/// number shaped like a year or a date is a Code all the same.
static INTRODUCED_BY_KEYWORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:(?:pass)?codes?|pin|otp)(?: (?:is|est|was))? ?[:=]? ?$")
        .expect("valid regex")
});

/// The Code in `text` (a subject, or a body as text): the code-shaped word
/// closest to a keyword, on the keyword's line or on the next non-empty one.
fn nearest_code(text: &str) -> Option<String> {
    let text = URLS_AND_ADDRESSES.replace_all(text, " ");
    let lines: Vec<String> = text.lines().map(single_spaced).collect();
    // (lines apart, bytes apart) from the nearest keyword, and the code.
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
            let distance = keywords
                .iter()
                .map(|keyword| apart(keyword, &candidate.span))
                .min()
                .unwrap_or(usize::MAX);
            consider((0, distance), candidate.code);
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
    let promotion = PROMOTION.is_match(line);
    KEYWORD
        .find_iter(line)
        .filter(|keyword| {
            let is_the_word_code = keyword.as_str().to_lowercase().starts_with("code");
            !(is_the_word_code
                && (promotion
                    || OTHER_CODE_BEFORE.is_match(context_before(line, keyword.start()))
                    || OTHER_CODE_AFTER.is_match(context_after(line, keyword.end()))))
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
    // How many digit groups, one space apart, each word is in. Two groups
    // are one Code ("123 456") or none: a word of the pair alone is half of
    // something ("555 1234"). Three or more are a phone number ("06 12 34
    // 56 78").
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
        {
            let span = word.start..next.end;
            if !marked_otherwise(line, span.clone(), &code) {
                candidates.push(Candidate { span, code });
            }
            index += 2;
            continue;
        }
        let code = &line[word.clone()];
        if groups[index] < 2 && is_code(code) && !marked_otherwise(line, word.clone(), code) {
            candidates.push(Candidate {
                span: word.clone(),
                code: code.to_owned(),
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

/// Whether `word` is made of uppercase letters and digits only.
fn is_uppercase_or_digits(word: &str) -> bool {
    word.chars()
        .all(|c| c.is_ascii_digit() || c.is_ascii_uppercase())
}

/// Whether `word` looks like a Code: 4 to 8 digits, or uppercase letters
/// and digits with at least one digit.
fn is_code(word: &str) -> bool {
    (4..=8).contains(&word.len())
        && is_uppercase_or_digits(word)
        && word.chars().any(|c| c.is_ascii_digit())
}

/// Whether `word` is a keyword, as "CODE" is in "PIN CODE 4821".
fn is_keyword(word: &str) -> bool {
    KEYWORD
        .find(word)
        .is_some_and(|keyword| keyword.len() == word.len())
}

/// The Code that `first`, `separator`, `second` spell, if they are one
/// Code split in two halves of the same length by a space or a dash:
/// `123 456`, `123-456`, `ABC-123`, `AB12 CD34`.
fn split_code(first: &str, separator: &str, second: &str) -> Option<String> {
    let halves = first.len() == second.len()
        && (2..=4).contains(&first.len())
        && matches!(separator, " " | "-")
        && is_uppercase_or_digits(first)
        && is_uppercase_or_digits(second)
        && !is_keyword(first)
        && !is_keyword(second);
    let code = format!("{first}{second}");
    (halves && is_code(&code)).then_some(code)
}

/// Whether `code` is shaped like a year ("2026") or a date ("20261209").
fn looks_like_a_date(code: &str) -> bool {
    let in_a_century = is_digits(code) && (code.starts_with("19") || code.starts_with("20"));
    let month_and_day = || {
        let month: u32 = code[4..6].parse().unwrap_or(0);
        let day: u32 = code[6..8].parse().unwrap_or(0);
        (1..=12).contains(&month) && (1..=31).contains(&day)
    };
    in_a_century && (code.len() == 4 || (code.len() == 8 && month_and_day()))
}

/// Whether what is around `span` of `line`, which spells `code`, makes it
/// part of something else than a Code: a date, a time, a decimal number, a
/// price, a phone number, a reference such as an order number, an address.
fn marked_otherwise(line: &str, span: Range<usize>, code: &str) -> bool {
    let before = context_before(line, span.start);
    let after = context_after(line, span.end);
    let mut back = before.chars().rev();
    let (just_before, two_before) = (back.next(), back.next());
    let mut ahead = after.chars();
    let (just_after, two_after) = (ahead.next(), ahead.next());
    // "#123456", "+32470…", "©2026", a number in a path or a query.
    let prefixed = just_before.is_some_and(|c| "#+@/\\=&_©№".contains(c));
    // "12/05/2026", "10:30", "1,234", "555-123-4567": a number joined to
    // another by punctuation.
    let joined_before = just_before.is_some_and(|c| ".,:/-".contains(c))
        && two_before.is_some_and(|c| c.is_ascii_digit());
    let joined_after = just_after.is_some_and(|c| ".,:/-".contains(c))
        && two_after.is_some_and(char::is_alphanumeric);
    let suffixed = just_after.is_some_and(|c| "@/=&_".contains(c));
    // "Your 2026 invoice", but "Your PIN is 1987".
    let date = looks_like_a_date(code) && !INTRODUCED_BY_KEYWORD.is_match(before);
    let zip_code = code.len() == 5 && is_digits(code) && US_STATE_BEFORE.is_match(before);
    prefixed
        || joined_before
        || joined_after
        || suffixed
        || date
        || zip_code
        || NOT_A_CODE_BEFORE.is_match(before)
        || NOT_A_CODE_AFTER.is_match(after)
}

/// How much of a line around a word decides what the word is: enough for
/// "Numéro de commande : ", few enough that a long line takes no longer
/// per word.
const CONTEXT: usize = 32;

/// The end of `line[..end]`: its last [`CONTEXT`] characters.
fn context_before(line: &str, end: usize) -> &str {
    let before = &line[..end];
    match before.char_indices().rev().nth(CONTEXT - 1) {
        Some((start, _)) => &before[start..],
        None => before,
    }
}

/// The start of `line[start..]`: its first [`CONTEXT`] characters.
fn context_after(line: &str, start: usize) -> &str {
    let after = &line[start..];
    match after.char_indices().nth(CONTEXT) {
        Some((end, _)) => &after[..end],
        None => after,
    }
}
