//! Sendbox finds the Code (a one-time code) in each Email it Captures, so
//! that the person or an agent can type it without reading the Email.

mod common;

use common::{SmtpClient, TestCore, next_event};
use sendbox_core::CoreEvent;
use serde_json::{Value, json};

/// Captures `raw_source` into a fresh core and returns the Code the Inbox
/// reports for it.
async fn code_of(raw_source: &str) -> Option<String> {
    codes_of(&[raw_source.to_owned()]).await.remove(0)
}

#[tokio::test]
async fn the_otp_token_header_gives_the_code() {
    let code = code_of(
        "From: app@acme.test\r\n\
         Subject: Welcome\r\n\
         OTP-Token: \"482913\"; origin=\"https://acme.test\"\r\n\
         \r\n\
         Hi\r\n",
    )
    .await;

    assert_eq!(code.as_deref(), Some("482913"));
}

#[tokio::test]
async fn the_capture_event_carries_the_code() {
    let core = TestCore::start().await;
    let mut events = core.subscribe();
    let mut smtp = SmtpClient::after_ehlo(core.smtp_port()).await;

    smtp.capture(
        "app@acme.test",
        &["alice@example.com"],
        "Subject: Welcome\r\nOTP-Token: \"482913\"\r\n\r\nHi\r\n",
    )
    .await;

    match next_event(&mut events).await {
        CoreEvent::EmailCaptured(email) => assert_eq!(email.code.as_deref(), Some("482913")),
        other => panic!("expected an Email Captured event, got {other:?}"),
    }
}

#[tokio::test]
async fn a_domain_bound_last_line_gives_the_code() {
    let code = code_of(
        "Subject: Welcome\r\n\
         \r\n\
         Thanks for signing up.\r\n\
         \r\n\
         @acme.test #K7M2PQ\r\n",
    )
    .await;

    assert_eq!(code.as_deref(), Some("K7M2PQ"));
}

/// A plain-text Email with this subject and body (`\n` line breaks).
fn text_email(subject: &str, body: &str) -> String {
    let body = body.replace('\n', "\r\n");
    format!(
        "From: Acme <no-reply@acme.test>\r\n\
         Subject: {subject}\r\n\
         Content-Type: text/plain; charset=utf-8\r\n\
         \r\n\
         {body}\r\n"
    )
}

/// An HTML-only Email with this subject and HTML body.
fn html_email(subject: &str, html: &str) -> String {
    format!(
        "From: Acme <no-reply@acme.test>\r\n\
         Subject: {subject}\r\n\
         Content-Type: text/html; charset=utf-8\r\n\
         \r\n\
         {html}\r\n"
    )
}

/// Captures each of `raw_sources` into a fresh core and returns the Code
/// the Inbox reports for each, in the same order.
async fn codes_of(raw_sources: &[String]) -> Vec<Option<String>> {
    let core = TestCore::start().await;
    let mut smtp = SmtpClient::after_ehlo(core.smtp_port()).await;
    for raw_source in raw_sources {
        smtp.capture("app@acme.test", &["alice@example.com"], raw_source)
            .await;
    }
    let mut emails = core.inbox().await;
    emails.reverse();
    emails.into_iter().map(|email| email.code).collect()
}

/// Checks that each Email in `table` gets its expected Code, listing every
/// one that does not.
async fn assert_codes(table: &[(String, Option<&str>)]) {
    let raw_sources: Vec<String> = table.iter().map(|(raw, _)| raw.clone()).collect();
    let found = codes_of(&raw_sources).await;
    let wrong: Vec<String> = table
        .iter()
        .zip(&found)
        .filter(|((_, expected), found)| found.as_deref() != *expected)
        .map(|((raw, expected), found)| {
            format!("expected {expected:?}, found {found:?} in:\n{raw}")
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n---\n"));
}

#[tokio::test]
async fn the_heuristic_finds_the_code_in_typical_verification_emails() {
    assert_codes(&[
        (
            text_email("Verify your Email", "Your verification code is 482913."),
            Some("482913"),
        ),
        (
            text_email("Acme", "482913 is your Acme verification code."),
            Some("482913"),
        ),
        (
            text_email("Your Acme code: 731904", "Hi Alice,\nWelcome back."),
            Some("731904"),
        ),
        (
            text_email(
                "Sign in to Acme",
                "Hi Alice,\n\nUse the code below to sign in:\n\n    592 017\n\nIt expires in 10 minutes.",
            ),
            Some("592017"),
        ),
        (
            text_email("Sign in", "Your one-time passcode: 123-456"),
            Some("123456"),
        ),
        (
            text_email("Sign in", "Here is your login code: ABC-123"),
            Some("ABC123"),
        ),
        (text_email("Sign in", "Your OTP is K7M2PQ"), Some("K7M2PQ")),
        (
            text_email("Launch", "Here is your GitHub launch code: 12345678"),
            Some("12345678"),
        ),
        (text_email("Your PIN", "Your PIN: 4821"), Some("4821")),
        (
            text_email("Bienvenue", "Votre code de vérification est : 482913"),
            Some("482913"),
        ),
        (
            text_email(
                "Confirmez votre adresse",
                "Bonjour,\n\nVoici votre code de confirmation :\n\nAB12-CD34\n\nÀ bientôt",
            ),
            Some("AB12CD34"),
        ),
        (
            text_email("Connexion", "Votre code à usage unique : 735 194"),
            Some("735194"),
        ),
        (
            html_email(
                "Verify your Email",
                "<table><tr><td>Your verification code</td></tr>\
                 <tr><td style=\"font-size:32px\"><strong>604 318</strong></td></tr></table>",
            ),
            Some("604318"),
        ),
        (
            html_email("Connexion", "<p>Votre code&nbsp;: 552190</p>"),
            Some("552190"),
        ),
        (
            text_email(
                "Verify your Email",
                "Hi Alice,\n\n\
                 Your Acme verification code is 482913.\n\n\
                 This code expires in 10 minutes. If you didn't ask for it, visit \
                 https://acme.test/security/12345678 or call +1 555 123 4567.\n\n\
                 © 2026 Acme Inc., 1234 Market St, San Francisco, CA 94103",
            ),
            Some("482913"),
        ),
        (
            text_email("Votre code de vérification : 739104", "Bonjour,\nÀ bientôt."),
            Some("739104"),
        ),
        (text_email("Your PIN", "Your PIN number: 4821"), Some("4821")),
        (text_email("YOUR PIN", "PIN CODE 4821"), Some("4821")),
        (text_email("Your PIN", "Your PIN is 1987."), Some("1987")),
        (
            text_email("Sign in", "Your code: ABCD 1234"),
            Some("ABCD1234"),
        ),
        (
            text_email("Connexion", "Votre code : AB12 CD34"),
            Some("AB12CD34"),
        ),
        (
            text_email("Your 2026 verification code", "Code: 482913"),
            Some("482913"),
        ),
    ])
    .await;
}

#[tokio::test]
async fn the_heuristic_finds_no_code_in_numbers_that_are_something_else() {
    let no_code = |subject: &str, body: &str| (text_email(subject, body), None);
    assert_codes(&[
        // Order numbers.
        no_code(
            "Your order is confirmed",
            "Order 12345678: verification of your payment is complete.",
        ),
        no_code(
            "Order #A1B2C3D4",
            "Thanks for your order #A1B2C3D4. Your pickup PIN is in the app.",
        ),
        no_code(
            "Commande confirmée",
            "Numéro de commande : 20261209. Le code de suivi arrive bientôt.",
        ),
        no_code(
            "Thanks for your order",
            "Order 12345678 placed. Use promo code SPRING26 for 20% off next time.",
        ),
        // Prices.
        no_code(
            "Receipt",
            "Your verification is done. Total: $1234 charged.",
        ),
        no_code(
            "Reçu",
            "Montant : 1250 € — code de confirmation envoyé séparément.",
        ),
        no_code("Invoice", "Your code was charged EUR 4999."),
        // Dates and times.
        no_code("Reminder", "Your verification code expires on 2026-12-09."),
        no_code("Reminder", "Code sent on 09/12/2026 at 14:30."),
        no_code("Reminder", "Your code is valid until 12 December 2026."),
        no_code("Rappel", "Votre code est valable jusqu'au 9 décembre 2026."),
        no_code("Reminder", "Code requested at 2026-12-09T14:30:00Z."),
        // Phone numbers.
        no_code(
            "Security",
            "Didn't ask for a verification code? Call +1 555 123 4567.",
        ),
        no_code(
            "Sécurité",
            "Appelez le 06 12 34 56 78 si vous n'avez pas demandé de code.",
        ),
        no_code("Security", "Questions about your PIN? Call (555) 123-4567."),
        no_code("Security", "Call 555-123-4567 about your code."),
        // Numbers in URLs and Email addresses.
        no_code(
            "Verify your Email",
            "Confirm your verification here: https://acme.test/verify/12345678?code=482913",
        ),
        no_code("Sign in", "Your code is in the app: www.acme.test/c/739201"),
        no_code("Help", "Write to support-4821@acme.test about your code."),
        // Codes that are not one-time codes, and numbers with no keyword.
        no_code("New office", "Our new office: 1 Main St, zip code 94103."),
        no_code("Shipped", "Your order 12345678 shipped on 2026-12-09."),
        no_code(
            "Your order is confirmed",
            "Your order (12345678) is confirmed. Payment verification complete.",
        ),
        no_code("Receipt", "Payment verification: your order is 12345678."),
        no_code("Receipt", "Order #: 12345678 — verification done."),
        no_code("Receipt", "Your verification: NZD 4999 charged."),
        no_code("Receipt", "Your verification: 4999 BRL charged."),
        no_code("Kvitto", "Your verification: 4999 kr charged."),
        no_code(
            "Welcome",
            "Your verification link expires in 24 hours.\n\n© 2026 Acme Inc.",
        ),
        no_code("Security", "Your code was requested at 1430 UTC."),
        no_code("Security", "Verification code sent 20261209."),
        no_code("Security", "Lost your PIN? Call 555 1234."),
        no_code(
            "Security",
            "Questions about your code? Call us at 6123 4567.",
        ),
        no_code("Security", "Code questions: (02) 1234 5678"),
        no_code("Sale", "Get 20% off with code SAVE20"),
        no_code("Sale", "Use code SPRING26 at checkout"),
        no_code(
            "Welcome",
            "Thanks for your verification.\n\nAcme Inc., 1234 Market St, San Francisco, CA 94103",
        ),
    ])
    .await;
}

#[tokio::test]
async fn the_otp_token_header_wins_then_the_last_line_then_the_subject_then_the_body() {
    let with_header = "From: no-reply@acme.test\r\n\
        Subject: Your code is 111111\r\n\
        OTP-Token: \"222222\"; origin=\"http://localhost:3000\"\r\n\
        \r\n\
        Your verification code is 333333.\r\n\
        \r\n\
        @localhost #444444\r\n";
    let with_last_line = "From: no-reply@acme.test\r\n\
        Subject: Your code is 111111\r\n\
        \r\n\
        Your verification code is 333333.\r\n\
        \r\n\
        @localhost #444444\r\n";

    assert_codes(&[
        (with_header.to_owned(), Some("222222")),
        (with_last_line.to_owned(), Some("444444")),
        (
            text_email("Your code is 111111", "Your verification code is 333333."),
            Some("111111"),
        ),
    ])
    .await;
}

#[tokio::test]
async fn the_emails_of_an_inbox_from_before_codes_get_their_code_when_it_opens() {
    let data_dir = tempfile::TempDir::new().unwrap();
    // The Inbox as the version before Codes left it: three migrations run.
    let db = rusqlite::Connection::open(data_dir.path().join("inbox.sqlite3")).unwrap();
    db.execute_batch(
        "CREATE TABLE emails (
            id                  INTEGER PRIMARY KEY AUTOINCREMENT,
            received_at_ns      INTEGER NOT NULL,
            envelope_sender     TEXT NOT NULL,
            envelope_recipients TEXT NOT NULL,
            subject             TEXT,
            size                INTEGER NOT NULL,
            raw_source          BLOB NOT NULL,
            from_address        TEXT,
            to_addresses        TEXT NOT NULL DEFAULT '',
            read                INTEGER NOT NULL DEFAULT 0,
            cc_addresses        TEXT NOT NULL DEFAULT ''
        );
        INSERT INTO emails (received_at_ns, envelope_sender, envelope_recipients, subject, size, raw_source)
        VALUES (1, 'app@acme.test', 'alice@example.com', 'Sign in', 0,
                CAST('Subject: Sign in' || char(13, 10, 13, 10) || 'Your code is 482913' || char(13, 10) AS BLOB)),
               (2, 'app@acme.test', 'alice@example.com', 'Hello', 0,
                CAST('Subject: Hello' || char(13, 10, 13, 10) || 'Hi' || char(13, 10) AS BLOB));
        PRAGMA user_version = 3;",
    )
    .unwrap();
    drop(db);

    let core = TestCore::start_with(0, data_dir).await;

    let codes: Vec<_> = core
        .inbox()
        .await
        .into_iter()
        .map(|email| (email.subject, email.code))
        .collect();
    assert_eq!(
        codes,
        [
            (Some("Hello".to_owned()), None),
            (Some("Sign in".to_owned()), Some("482913".to_owned())),
        ]
    );
}

#[tokio::test]
async fn agents_get_the_code_of_each_email_or_null() {
    let core = TestCore::start().await;
    let mut smtp = SmtpClient::after_ehlo(core.smtp_port()).await;
    smtp.capture(
        "app@acme.test",
        &["alice@example.com"],
        "Subject: Your code is 482913\r\n\r\nHi\r\n",
    )
    .await;
    smtp.capture(
        "app@acme.test",
        &["alice@example.com"],
        "Subject: Hello\r\n\r\nHi\r\n",
    )
    .await;
    let agent = core.agent().await;

    let listed = agent.list_emails(json!({})).await;
    let waited = agent
        .call_ok("wait_for_email", json!({ "subject": "Your code" }))
        .await;
    let read = agent
        .call_ok("get_email", json!({ "id": listed[0]["id"] }))
        .await;

    let codes: Vec<_> = listed.iter().map(|email| email.get("code")).collect();
    assert_eq!(codes, [Some(&Value::Null), Some(&json!("482913"))]);
    assert_eq!(waited["email"]["code"], "482913");
    assert_eq!(read.get("code"), Some(&Value::Null), "{read}");
}

#[tokio::test]
async fn the_tools_tell_agents_about_the_code() {
    let core = TestCore::start().await;

    let tools = core.agent().await.tools().await;

    for name in ["list_emails", "get_email", "wait_for_email"] {
        let tool = tools
            .iter()
            .find(|tool| tool.name == name)
            .unwrap_or_else(|| panic!("no {name} tool"));
        let description = tool.description.as_deref().unwrap_or_default();
        assert!(description.contains("code"), "{name}: {description}");
        let schema = serde_json::to_value(&tool.output_schema).unwrap();
        let code =
            property(&schema, "code").unwrap_or_else(|| panic!("{name} returns no code: {schema}"));
        assert!(
            code["description"]
                .as_str()
                .is_some_and(|text| text.contains("Code")),
            "{name}: {code}"
        );
    }
}

/// The schema of the first property named `name` anywhere in `schema`.
fn property<'a>(schema: &'a Value, name: &str) -> Option<&'a Value> {
    match schema {
        Value::Object(object) => object
            .get("properties")
            .and_then(|properties| properties.get(name))
            .or_else(|| object.values().find_map(|value| property(value, name))),
        Value::Array(values) => values.iter().find_map(|value| property(value, name)),
        _ => None,
    }
}

/// A real-world sign-in Email, addresses and URLs replaced: HTML only, in
/// French, quoted-printable, with an `OTP-Token` header first and the Code
/// in the body too, next to "5 minutes".
fn french_sign_in_email(with_otp_token: bool) -> String {
    let otp_token = if with_otp_token {
        "OTP-Token: \"766501\"; origin=\"http://localhost:3000\"\r\n"
    } else {
        ""
    };
    [
        otp_token,
        "From: Acme <no-reply@example.com>\r\n\
         To: alice@example.com\r\n\
         Subject: [Acme] Votre code de =?UTF-8?Q?v=C3=A9rification?=\r\n\
         MIME-Version: 1.0\r\n\
         Content-Type: text/html; charset=utf-8\r\n\
         Content-Transfer-Encoding: quoted-printable\r\n\
         \r\n\
         <!DOCTYPE html><html><head><meta charset=3D\"utf-8\"><style>.code{font-size:32p=\r\n\
         x}</style></head><body><table role=3D\"presentation\" width=3D\"100%\"><tr><td>=\r\n\
         <img src=3D\"https://example.com/logo.png\" alt=3D\"Acme\" width=3D\"120\"></td></=\r\n\
         tr><tr><td><p>Bonjour,</p><p>Utilisez le code suivant pour vous connecter =\r\n\
         =C3=A0 votre compte&nbsp;:</p><p class=3D\"code\"><strong>766501</strong></p>=\r\n\
         <p>Ce code expire dans 5&nbsp;minutes. Si vous n'avez pas demand=C3=A9 ce c=\r\n\
         ode, ignorez cet e-mail.</p></td></tr></table></body></html>\r\n",
    ]
    .concat()
}

#[tokio::test]
async fn a_real_world_html_only_french_email_gives_its_code_from_the_header_or_the_body() {
    assert_codes(&[
        (french_sign_in_email(true), Some("766501")),
        (french_sign_in_email(false), Some("766501")),
    ])
    .await;
}
