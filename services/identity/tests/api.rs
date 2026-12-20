//! End to end: the real router, middleware and a database of its own, over HTTP.
//! Each `reqwest::Client` keeps its own cookies, like a browser. Email goes to the
//! local console mailer, which these tests read the codes and links from.

use identity::Identity;
use kit::mail::sent_to;
use kit_test::TestApp;
use reqwest::{Client, Response};
use serde_json::{Value, json};

const PASSWORD: &str = "correct horse battery";

/// A fresh address, so parallel tests never read each other's mail.
fn email() -> String {
    format!("user-{}@example.com", uuid::Uuid::now_v7().simple())
}

async fn send(app: &TestApp, client: &Client, method: reqwest::Method, path: &str, body: Option<Value>) -> Response {
    let request = client.request(method, app.url(path));
    let request = match body {
        Some(body) => request.json(&body),
        None => request,
    };
    request.send().await.expect("request")
}

async fn post(app: &TestApp, client: &Client, path: &str, body: Value) -> Response {
    send(app, client, reqwest::Method::POST, path, Some(body)).await
}

async fn get(app: &TestApp, client: &Client, path: &str) -> Response {
    send(app, client, reqwest::Method::GET, path, None).await
}

async fn delete(app: &TestApp, client: &Client, path: &str) -> Response {
    send(app, client, reqwest::Method::DELETE, path, None).await
}

async fn json(response: Response) -> Value {
    response.json().await.expect("a JSON body")
}

/// Signs up a new account in a new browser.
async fn signed_up(app: &TestApp) -> (Client, String) {
    let (browser, email) = (TestApp::client(), email());
    let response = post(
        app,
        &browser,
        "/identity/v1/accounts",
        json!({ "email": email, "password": PASSWORD, "display_name": "Ada" }),
    )
    .await;
    assert_eq!(response.status(), 201);
    (browser, email)
}

/// The `token=` from the latest email to `address` with `subject_part` in its subject.
fn link_token(address: &str, subject_part: &str) -> String {
    let mail = sent_to(address)
        .into_iter()
        .rev()
        .find(|mail| mail.subject.contains(subject_part))
        .expect("the email");
    let start = mail.text.find("token=").expect("a link") + "token=".len();
    mail.text[start..].split_whitespace().next().unwrap().to_owned()
}

fn sign_in_code(address: &str) -> String {
    let mail = sent_to(address)
        .into_iter()
        .rev()
        .find(|mail| mail.subject.contains("sign-in code"))
        .expect("the email");
    mail.subject.rsplit(' ').next().unwrap().to_owned()
}

#[tokio::test]
async fn signs_up_and_is_signed_in() {
    let app = TestApp::spawn::<Identity>().await;
    let (browser, email) = signed_up(&app).await;

    let response = get(&app, &browser, "/identity/v1/me").await;
    assert_eq!(response.status(), 200);
    let me = json(response).await;
    assert_eq!(me["email"], email);
    assert_eq!(me["display_name"], "Ada");
    assert_eq!(me["email_verified"], false);
    assert_eq!(me["has_password"], true);

    // Another browser has no session.
    assert_eq!(get(&app, &TestApp::client(), "/identity/v1/me").await.status(), 401);
}

#[tokio::test]
async fn sets_a_hardened_cookie() {
    let app = TestApp::spawn::<Identity>().await;
    let response = post(
        &app,
        &TestApp::client(),
        "/identity/v1/accounts",
        json!({ "email": email(), "password": PASSWORD, "display_name": "Ada" }),
    )
    .await;
    let cookie = response.headers()["set-cookie"].to_str().unwrap().to_owned();
    assert!(cookie.starts_with("ob_session=obs_"), "{cookie}");
    for attribute in ["HttpOnly", "SameSite=Lax", "Path=/", "Max-Age=2592000"] {
        assert!(cookie.contains(attribute), "{cookie} lacks {attribute}");
    }
}

#[tokio::test]
async fn one_account_per_email_in_any_case() {
    let app = TestApp::spawn::<Identity>().await;
    let (_, email) = signed_up(&app).await;
    let again = json!({ "email": email.to_uppercase(), "password": PASSWORD, "display_name": "Bob" });
    assert_eq!(post(&app, &TestApp::client(), "/identity/v1/accounts", again).await.status(), 409);
}

#[tokio::test]
async fn rejects_bad_sign_ups() {
    let app = TestApp::spawn::<Identity>().await;
    let browser = TestApp::client();
    for body in [
        json!({ "email": "nope", "password": PASSWORD, "display_name": "Ada" }),
        json!({ "email": email(), "password": "short", "display_name": "Ada" }),
        json!({ "email": email(), "password": PASSWORD, "display_name": "" }),
        json!({ "email": email(), "password": PASSWORD, "display_name": "   " }),
    ] {
        let response = post(&app, &browser, "/identity/v1/accounts", body.clone()).await;
        assert_eq!(response.status(), 400, "{body}");
        assert!(json(response).await["message"].is_string());
    }
}

#[tokio::test]
async fn verifies_the_email_from_the_link() {
    let app = TestApp::spawn::<Identity>().await;
    let (browser, email) = signed_up(&app).await;
    let token = link_token(&email, "Confirm your email");

    // The link works from any device, once.
    let response = post(
        &app,
        &TestApp::client(),
        "/identity/v1/email-verification",
        json!({ "token": token }),
    )
    .await;
    assert_eq!(response.status(), 200);
    assert_eq!(json(response).await["email_verified"], true);
    assert_eq!(
        post(&app, &browser, "/identity/v1/email-verification", json!({ "token": token }))
            .await
            .status(),
        422
    );
    assert_eq!(json(get(&app, &browser, "/identity/v1/me").await).await["email_verified"], true);
}

#[tokio::test]
async fn signs_in_with_a_password() {
    let app = TestApp::spawn::<Identity>().await;
    let (_, email) = signed_up(&app).await;
    let laptop = TestApp::client();

    let wrong = post(
        &app,
        &laptop,
        "/identity/v1/sessions/password",
        json!({ "email": email, "password": "wrong password" }),
    )
    .await;
    assert_eq!(wrong.status(), 401);
    let unknown = post(
        &app,
        &laptop,
        "/identity/v1/sessions/password",
        json!({ "email": "nobody@example.com", "password": PASSWORD }),
    )
    .await;
    assert_eq!(unknown.status(), 401);
    assert_eq!(json(wrong).await["message"], json(unknown).await["message"]);

    let response = post(
        &app,
        &laptop,
        "/identity/v1/sessions/password",
        json!({ "email": email.to_uppercase(), "password": PASSWORD }),
    )
    .await;
    assert_eq!(response.status(), 200);
    assert_eq!(json(get(&app, &laptop, "/identity/v1/me").await).await["email"], email);
}

#[tokio::test]
async fn signs_in_with_an_emailed_code_creating_the_account() {
    let app = TestApp::spawn::<Identity>().await;
    let (browser, email) = (TestApp::client(), email());

    let response = post(&app, &browser, "/identity/v1/sessions/email-code", json!({ "email": email })).await;
    assert_eq!(response.status(), 200);
    let code = sign_in_code(&email);
    let wrong = if code == "000000" { "111111" } else { "000000" };

    assert_eq!(
        post(
            &app,
            &browser,
            "/identity/v1/sessions/email-code/verify",
            json!({ "email": email, "code": wrong })
        )
        .await
        .status(),
        422
    );
    let response = post(
        &app,
        &browser,
        "/identity/v1/sessions/email-code/verify",
        json!({ "email": email, "code": code }),
    )
    .await;
    assert_eq!(response.status(), 200);
    let me = json(response).await;
    assert_eq!(me["email_verified"], true);
    assert_eq!(me["has_password"], false);
    assert_eq!(me["display_name"], email.split('@').next().unwrap());

    // Used once.
    assert_eq!(
        post(
            &app,
            &TestApp::client(),
            "/identity/v1/sessions/email-code/verify",
            json!({ "email": email, "code": code })
        )
        .await
        .status(),
        422
    );
}

#[tokio::test]
async fn signs_in_with_the_emailed_link() {
    let app = TestApp::spawn::<Identity>().await;
    let (_, email) = signed_up(&app).await;
    post(
        &app,
        &TestApp::client(),
        "/identity/v1/sessions/email-code",
        json!({ "email": email }),
    )
    .await;
    let token = link_token(&email, "sign-in code");

    let phone = TestApp::client();
    assert_eq!(
        post(&app, &phone, "/identity/v1/sessions/email-code/verify", json!({ "token": token }))
            .await
            .status(),
        200
    );
    let me = json(get(&app, &phone, "/identity/v1/me").await).await;
    assert_eq!(
        (me["email"].as_str(), me["has_password"].as_bool()),
        (Some(email.as_str()), Some(true))
    );
}

#[tokio::test]
async fn sign_in_codes_stop_working_after_five_wrong_guesses() {
    let app = TestApp::spawn::<Identity>().await;
    let (browser, email) = (TestApp::client(), email());
    post(&app, &browser, "/identity/v1/sessions/email-code", json!({ "email": email })).await;
    let code = sign_in_code(&email);
    let wrong = if code == "000000" { "111111" } else { "000000" };
    for _ in 0..5 {
        post(
            &app,
            &browser,
            "/identity/v1/sessions/email-code/verify",
            json!({ "email": email, "code": wrong }),
        )
        .await;
    }
    assert_eq!(
        post(
            &app,
            &browser,
            "/identity/v1/sessions/email-code/verify",
            json!({ "email": email, "code": code })
        )
        .await
        .status(),
        422
    );
}

#[tokio::test]
async fn throttles_repeat_emails() {
    let app = TestApp::spawn::<Identity>().await;
    let (browser, email) = (TestApp::client(), email());
    for _ in 0..3 {
        assert_eq!(
            post(&app, &browser, "/identity/v1/sessions/email-code", json!({ "email": email }))
                .await
                .status(),
            200
        );
    }
    assert_eq!(sent_to(&email).len(), 1);
}

#[tokio::test]
async fn resets_a_password_and_signs_out_everywhere() {
    let app = TestApp::spawn::<Identity>().await;
    let (browser, email) = signed_up(&app).await;

    // Unknown addresses get the same answer, and no email.
    assert_eq!(
        post(
            &app,
            &browser,
            "/identity/v1/password-reset",
            json!({ "email": "nobody@example.com" })
        )
        .await
        .status(),
        200
    );
    assert!(sent_to("nobody@example.com").is_empty());

    assert_eq!(
        post(&app, &browser, "/identity/v1/password-reset", json!({ "email": email }))
            .await
            .status(),
        200
    );
    let token = link_token(&email, "Reset your");
    let new_password = "a brand new password";
    let reset = json!({ "token": token, "password": new_password });
    assert_eq!(
        post(&app, &TestApp::client(), "/identity/v1/password-reset/confirm", reset.clone())
            .await
            .status(),
        200
    );
    assert_eq!(
        post(&app, &TestApp::client(), "/identity/v1/password-reset/confirm", reset)
            .await
            .status(),
        422
    );

    assert_eq!(get(&app, &browser, "/identity/v1/me").await.status(), 401);
    let old = post(
        &app,
        &browser,
        "/identity/v1/sessions/password",
        json!({ "email": email, "password": PASSWORD }),
    )
    .await;
    assert_eq!(old.status(), 401);
    let new = post(
        &app,
        &browser,
        "/identity/v1/sessions/password",
        json!({ "email": email, "password": new_password }),
    )
    .await;
    assert_eq!(new.status(), 200);
}

#[tokio::test]
async fn updates_the_display_name() {
    let app = TestApp::spawn::<Identity>().await;
    let (browser, _) = signed_up(&app).await;
    let response = send(
        &app,
        &browser,
        reqwest::Method::PATCH,
        "/identity/v1/me",
        Some(json!({ "display_name": "  Ada L. " })),
    )
    .await;
    assert_eq!(response.status(), 200);
    assert_eq!(json(response).await["display_name"], "Ada L.");
}

#[tokio::test]
async fn lists_and_revokes_sessions() {
    let app = TestApp::spawn::<Identity>().await;
    let (laptop, email) = signed_up(&app).await;
    let phone = TestApp::client();
    post(
        &app,
        &phone,
        "/identity/v1/sessions/password",
        json!({ "email": email, "password": PASSWORD }),
    )
    .await;

    let sessions = json(get(&app, &laptop, "/identity/v1/sessions").await).await["sessions"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(sessions.len(), 2);
    assert_eq!(sessions.iter().filter(|session| session["current"] == true).count(), 1);
    let phone_session = sessions.iter().find(|session| session["current"] == false).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();

    assert_eq!(
        delete(&app, &laptop, &format!("/identity/v1/sessions/{phone_session}"))
            .await
            .status(),
        200
    );
    assert_eq!(get(&app, &phone, "/identity/v1/me").await.status(), 401);
    assert_eq!(
        delete(&app, &laptop, &format!("/identity/v1/sessions/{phone_session}"))
            .await
            .status(),
        404
    );
    assert_eq!(delete(&app, &laptop, "/identity/v1/sessions/not-a-uuid").await.status(), 404);

    // Someone else can't revoke the laptop's session.
    let (stranger, _) = signed_up(&app).await;
    let laptop_session = sessions.iter().find(|session| session["current"] == true).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        delete(&app, &stranger, &format!("/identity/v1/sessions/{laptop_session}"))
            .await
            .status(),
        404
    );
}

#[tokio::test]
async fn signs_out() {
    let app = TestApp::spawn::<Identity>().await;
    let (browser, _) = signed_up(&app).await;
    let response = delete(&app, &browser, "/identity/v1/sessions/current").await;
    assert_eq!(response.status(), 200);
    assert!(response.headers()["set-cookie"].to_str().unwrap().contains("Max-Age=0"));
    assert_eq!(get(&app, &browser, "/identity/v1/me").await.status(), 401);
    // Signing out with no session is fine too.
    assert_eq!(
        delete(&app, &TestApp::client(), "/identity/v1/sessions/current").await.status(),
        200
    );
}

#[tokio::test]
async fn lists_the_permission_catalog() {
    let app = TestApp::spawn::<Identity>().await;
    let catalog = json(get(&app, &TestApp::client(), "/identity/v1/permissions").await).await;
    let ids: Vec<&str> = catalog["permissions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|permission| permission["id"].as_str().unwrap())
        .collect();
    assert!(ids.contains(&"tasks.tasks.edit") && ids.contains(&"identity.profile.read"));
}

#[tokio::test]
async fn api_tokens_are_scoped_and_revocable() {
    let app = TestApp::spawn::<Identity>().await;
    let (browser, email) = signed_up(&app).await;

    let request = json!({
        "name": "CI",
        "policies": [{ "permissions": ["tasks.tasks.read"], "resources": ["tasks.project:abc"] }],
        "expires_at": "2099-01-01T00:00:00Z",
    });
    let response = post(&app, &browser, "/identity/v1/tokens", request).await;
    assert_eq!(response.status(), 200);
    let created = json(response).await;
    let secret = created["secret"].as_str().unwrap().to_owned();
    let id = created["token"]["id"].as_str().unwrap().to_owned();
    assert!(secret.starts_with("obt_") && secret.starts_with(created["token"]["prefix"].as_str().unwrap()));

    // The secret is never shown again.
    let listed = json(get(&app, &browser, "/identity/v1/tokens").await).await;
    assert_eq!(listed["tokens"].as_array().unwrap().len(), 1);
    assert!(!listed.to_string().contains(&secret));

    // Other services learn who the token acts for and what it may do.
    let introspection = json(post(&app, &TestApp::client(), "/identity/v1/introspect", json!({ "token": secret })).await).await;
    assert_eq!(introspection["active"], true);
    let principal = &introspection["principal"];
    assert_eq!(
        (principal["email"].as_str(), principal["kind"].as_str()),
        (Some(email.as_str()), Some("api_token"))
    );
    assert_eq!(principal["full_access"], false);
    assert_eq!(principal["policies"][0]["resources"][0], "tasks.project:abc");

    // A token can't read the profile without the permission, nor manage tokens.
    let bearer = |request: reqwest::RequestBuilder| request.bearer_auth(&secret);
    let client = TestApp::client();
    assert_eq!(bearer(client.get(app.url("/identity/v1/me"))).send().await.unwrap().status(), 403);
    assert_eq!(
        bearer(client.get(app.url("/identity/v1/tokens"))).send().await.unwrap().status(),
        403
    );

    assert_eq!(delete(&app, &browser, &format!("/identity/v1/tokens/{id}")).await.status(), 200);
    let introspection = json(post(&app, &client, "/identity/v1/introspect", json!({ "token": secret })).await).await;
    assert_eq!(introspection["active"], false);
    assert!(introspection.get("principal").is_none_or(Value::is_null));
}

#[tokio::test]
async fn a_token_with_the_permission_reads_the_profile() {
    let app = TestApp::spawn::<Identity>().await;
    let (browser, email) = signed_up(&app).await;
    let request = json!({ "name": "profile", "policies": [{ "permissions": ["identity.profile.read"], "resources": ["*"] }] });
    let secret = json(post(&app, &browser, "/identity/v1/tokens", request).await).await["secret"]
        .as_str()
        .unwrap()
        .to_owned();
    let response = TestApp::client()
        .get(app.url("/identity/v1/me"))
        .bearer_auth(&secret)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(json(response).await["email"], email);
}

#[tokio::test]
async fn rejects_bad_token_policies() {
    let app = TestApp::spawn::<Identity>().await;
    let (browser, _) = signed_up(&app).await;
    for policies in [
        json!([{ "permissions": ["tasks.tasks.fly"], "resources": ["*"] }]),
        json!([{ "permissions": ["tasks.tasks.read"], "resources": ["*", "tasks.project:a"] }]),
        json!([{ "permissions": ["tasks.tasks.read"], "resources": ["everything"] }]),
        json!([]),
    ] {
        let response = post(&app, &browser, "/identity/v1/tokens", json!({ "name": "x", "policies": policies })).await;
        assert_eq!(response.status(), 400, "{policies}");
    }
    let past = json!({ "name": "x", "policies": [{ "permissions": ["tasks.tasks.read"], "resources": ["*"] }], "expires_at": "2001-01-01T00:00:00Z" });
    assert_eq!(post(&app, &browser, "/identity/v1/tokens", past).await.status(), 400);
}

#[tokio::test]
async fn introspects_sessions_and_rejects_junk() {
    let app = TestApp::spawn::<Identity>().await;
    let response = post(
        &app,
        &TestApp::client(),
        "/identity/v1/accounts",
        json!({ "email": email(), "password": PASSWORD, "display_name": "Ada" }),
    )
    .await;
    let cookie = response.headers()["set-cookie"].to_str().unwrap().to_owned();
    let session = cookie.split(';').next().unwrap().trim_start_matches("ob_session=").to_owned();

    let introspection = json(post(&app, &TestApp::client(), "/identity/v1/introspect", json!({ "token": session })).await).await;
    assert_eq!(introspection["active"], true);
    assert_eq!(introspection["principal"]["kind"], "session");
    assert_eq!(introspection["principal"]["full_access"], true);

    for junk in ["obs_nope", "obt_nope", "hello"] {
        let introspection = json(post(&app, &TestApp::client(), "/identity/v1/introspect", json!({ "token": junk })).await).await;
        assert_eq!(introspection["active"], false, "{junk}");
    }
}

#[tokio::test]
async fn is_healthy_and_ready() {
    let app = TestApp::spawn::<Identity>().await;
    assert_eq!(app.get("/healthz").await.status(), 200);
    assert_eq!(app.get("/readyz").await.status(), 200);
}

#[tokio::test]
async fn cookie_routes_only_take_json() {
    let app = TestApp::spawn::<Identity>().await;
    let body = json!({ "email": email(), "password": PASSWORD, "display_name": "Ada" }).to_string();
    // What a cross-site form post can send.
    let response = TestApp::client()
        .post(app.url("/identity/v1/accounts"))
        .header("content-type", "text/plain")
        .body(body)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 415);
}
