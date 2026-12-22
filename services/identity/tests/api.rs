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

// OAuth: an app (here, a pretend MCP client on a loopback port) gets the user's
// consent and tokens limited to what they allowed.

const REDIRECT: &str = "http://127.0.0.1:33418/callback";

fn pkce() -> (String, String) {
    use base64::Engine as _;
    use sha2::Digest as _;
    let verifier = format!("verifier-{}-{}", uuid::Uuid::now_v7().simple(), uuid::Uuid::now_v7().simple());
    let challenge = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(sha2::Sha256::digest(verifier.as_bytes()));
    (verifier, challenge)
}

/// A client that doesn't follow redirects, to read where they point.
fn no_redirects() -> Client {
    Client::builder().redirect(reqwest::redirect::Policy::none()).build().unwrap()
}

/// The value of `key` in a URL's query.
fn query_param(url: &str, key: &str) -> Option<String> {
    let query = url.split_once('?')?.1;
    query.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=')?;
        (k == key).then(|| v.replace("%20", " ").replace("%3A", ":").replace("%2F", "/"))
    })
}

async fn register_client(app: &TestApp) -> String {
    let response = post(
        app,
        &TestApp::client(),
        "/identity/v1/oauth/register",
        json!({ "client_name": "Pretend MCP", "redirect_uris": [REDIRECT], "token_endpoint_auth_method": "none" }),
    )
    .await;
    assert_eq!(response.status(), 201);
    json(response).await["client_id"].as_str().unwrap().to_owned()
}

/// Runs authorize, and returns the consent request's id from the redirect.
async fn start_authorization(app: &TestApp, client_id: &str, challenge: &str) -> String {
    let url = format!(
        "/identity/v1/oauth/authorize?response_type=code&client_id={client_id}&redirect_uri={REDIRECT}&code_challenge={challenge}\
         &code_challenge_method=S256&state=st4te&scope=tasks.tasks.read%20tasks.tasks.edit%20nonsense.scope"
    );
    let response = no_redirects().get(app.url(&url)).send().await.unwrap();
    assert_eq!(response.status(), 303, "{}", response.text().await.unwrap());
    let location = response.headers()["location"].to_str().unwrap().to_owned();
    assert!(
        location.starts_with("http://localhost:5173/oauth/consent?request=obq_"),
        "{location}"
    );
    query_param(&location, "request").unwrap()
}

async fn exchange(app: &TestApp, form: &[(&str, &str)]) -> Response {
    TestApp::client()
        .post(app.url("/identity/v1/oauth/token"))
        .form(form)
        .send()
        .await
        .unwrap()
}

async fn introspect(app: &TestApp, token: &str) -> Value {
    json(post(app, &TestApp::client(), "/identity/v1/introspect", json!({ "token": token })).await).await
}

#[tokio::test]
async fn publishes_oauth_metadata() {
    let app = TestApp::spawn::<Identity>().await;
    let metadata = json(get(&app, &TestApp::client(), "/.well-known/oauth-authorization-server").await).await;
    let issuer = metadata["issuer"].as_str().unwrap();
    assert!(issuer.starts_with("http://localhost:"));
    assert_eq!(metadata["token_endpoint"], format!("{issuer}/identity/v1/oauth/token"));
    assert_eq!(metadata["code_challenge_methods_supported"], json!(["S256"]));
    assert!(
        metadata["scopes_supported"]
            .as_array()
            .unwrap()
            .contains(&json!("tasks.tasks.edit"))
    );
}

#[tokio::test]
async fn an_app_connects_with_consent_and_gets_scoped_tokens() {
    let app = TestApp::spawn::<Identity>().await;
    let (browser, _) = signed_up(&app).await;
    let client_id = register_client(&app).await;
    let (verifier, challenge) = pkce();
    let request_id = start_authorization(&app, &client_id, &challenge).await;

    // The consent page shows who's asking and for what; unknown scopes are dropped.
    let pending = json(get(&app, &browser, &format!("/identity/v1/oauth/requests/{request_id}")).await).await;
    assert_eq!(pending["client"]["name"], "Pretend MCP");
    assert_eq!(pending["redirect_host"], "127.0.0.1:33418");
    assert_eq!(pending["requested_permissions"], json!(["tasks.tasks.read", "tasks.tasks.edit"]));
    // Only the signed-in user can see it.
    assert_eq!(
        get(&app, &TestApp::client(), &format!("/identity/v1/oauth/requests/{request_id}"))
            .await
            .status(),
        401
    );

    // The user allows less than was asked: reading one project.
    let approved = post(
        &app,
        &browser,
        &format!("/identity/v1/oauth/requests/{request_id}/approve"),
        json!({ "policies": [{ "permissions": ["tasks.tasks.read"], "resources": ["tasks.project:abc"] }] }),
    )
    .await;
    assert_eq!(approved.status(), 200);
    let redirect_to = json(approved).await["redirect_to"].as_str().unwrap().to_owned();
    assert!(redirect_to.starts_with(REDIRECT));
    assert_eq!(query_param(&redirect_to, "state").as_deref(), Some("st4te"));
    let code = query_param(&redirect_to, "code").unwrap();
    // It can't be answered twice.
    assert_eq!(
        post(&app, &browser, &format!("/identity/v1/oauth/requests/{request_id}/deny"), json!({}))
            .await
            .status(),
        404
    );

    // The wrong verifier gets nothing; the right one gets tokens.
    let (wrong_verifier, _) = pkce();
    let wrong = exchange(
        &app,
        &[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("client_id", &client_id),
            ("code_verifier", &wrong_verifier),
        ],
    )
    .await;
    assert_eq!(wrong.status(), 400);
    assert_eq!(json(wrong).await["error"], "invalid_grant");
    let form = [
        ("grant_type", "authorization_code"),
        ("code", code.as_str()),
        ("client_id", client_id.as_str()),
        ("code_verifier", verifier.as_str()),
        ("redirect_uri", REDIRECT),
    ];
    let issued = exchange(&app, &form).await;
    assert_eq!(issued.status(), 200);
    assert_eq!(issued.headers()["cache-control"], "no-store");
    let tokens = json(issued).await;
    assert_eq!(
        (tokens["token_type"].as_str(), tokens["scope"].as_str()),
        (Some("Bearer"), Some("tasks.tasks.read"))
    );
    let access = tokens["access_token"].as_str().unwrap().to_owned();
    let refresh = tokens["refresh_token"].as_str().unwrap().to_owned();
    assert!(access.starts_with("obt_") && refresh.starts_with("obr_"));
    // The access token carries exactly what the user allowed.
    let seen = introspect(&app, &access).await;
    assert_eq!(seen["active"], true);
    assert_eq!(
        seen["principal"]["policies"],
        json!([{ "permissions": ["tasks.tasks.read"], "resources": ["tasks.project:abc"] }])
    );
    // It isn't listed among the user's own API tokens.
    assert!(
        json(get(&app, &browser, "/identity/v1/tokens").await).await["tokens"]
            .as_array()
            .is_none_or(Vec::is_empty)
    );

    // Refresh tokens rotate.
    let refreshed = exchange(
        &app,
        &[
            ("grant_type", "refresh_token"),
            ("refresh_token", &refresh),
            ("client_id", &client_id),
        ],
    )
    .await;
    assert_eq!(refreshed.status(), 200);
    let next = json(refreshed).await;
    let next_access = next["access_token"].as_str().unwrap().to_owned();
    assert_eq!(introspect(&app, &next_access).await["active"], true);

    // The app is listed, and disconnecting it ends every token it holds.
    let connections = json(get(&app, &browser, "/identity/v1/connections").await).await;
    assert_eq!(connections["connections"][0]["client"]["name"], "Pretend MCP");
    let connection = connections["connections"][0]["id"].as_str().unwrap().to_owned();
    assert_eq!(
        delete(&app, &browser, &format!("/identity/v1/connections/{connection}"))
            .await
            .status(),
        200
    );
    assert_eq!(introspect(&app, &next_access).await["active"], false);
    let after = exchange(
        &app,
        &[
            ("grant_type", "refresh_token"),
            ("refresh_token", next["refresh_token"].as_str().unwrap()),
            ("client_id", &client_id),
        ],
    )
    .await;
    assert_eq!(after.status(), 400);
}

#[tokio::test]
async fn a_reused_refresh_token_revokes_the_connection() {
    let app = TestApp::spawn::<Identity>().await;
    let (browser, _) = signed_up(&app).await;
    let client_id = register_client(&app).await;
    let (verifier, challenge) = pkce();
    let request_id = start_authorization(&app, &client_id, &challenge).await;
    let approved = post(
        &app,
        &browser,
        &format!("/identity/v1/oauth/requests/{request_id}/approve"),
        json!({ "policies": [{ "permissions": ["tasks.tasks.read"], "resources": ["*"] }] }),
    )
    .await;
    let code = query_param(json(approved).await["redirect_to"].as_str().unwrap(), "code").unwrap();
    let tokens = json(
        exchange(
            &app,
            &[
                ("grant_type", "authorization_code"),
                ("code", &code),
                ("client_id", &client_id),
                ("code_verifier", &verifier),
            ],
        )
        .await,
    )
    .await;
    let refresh = tokens["refresh_token"].as_str().unwrap();

    let first = json(
        exchange(
            &app,
            &[
                ("grant_type", "refresh_token"),
                ("refresh_token", refresh),
                ("client_id", &client_id),
            ],
        )
        .await,
    )
    .await;
    // Someone replays the old one: everything is revoked, including the thief's fresh token.
    let replay = exchange(
        &app,
        &[
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh),
            ("client_id", &client_id),
        ],
    )
    .await;
    assert_eq!(replay.status(), 400);
    assert_eq!(introspect(&app, first["access_token"].as_str().unwrap()).await["active"], false);
    assert!(
        json(get(&app, &browser, "/identity/v1/connections").await).await["connections"]
            .as_array()
            .is_none_or(Vec::is_empty)
    );
}

#[tokio::test]
async fn a_reused_code_revokes_what_it_started() {
    let app = TestApp::spawn::<Identity>().await;
    let (browser, _) = signed_up(&app).await;
    let client_id = register_client(&app).await;
    let (verifier, challenge) = pkce();
    let request_id = start_authorization(&app, &client_id, &challenge).await;
    let approved = post(
        &app,
        &browser,
        &format!("/identity/v1/oauth/requests/{request_id}/approve"),
        json!({ "policies": [{ "permissions": ["tasks.tasks.read"], "resources": ["*"] }] }),
    )
    .await;
    let code = query_param(json(approved).await["redirect_to"].as_str().unwrap(), "code").unwrap();
    let form = [
        ("grant_type", "authorization_code"),
        ("code", code.as_str()),
        ("client_id", client_id.as_str()),
        ("code_verifier", verifier.as_str()),
    ];
    let tokens = json(exchange(&app, &form).await).await;
    assert_eq!(exchange(&app, &form).await.status(), 400);
    assert_eq!(introspect(&app, tokens["access_token"].as_str().unwrap()).await["active"], false);
}

#[tokio::test]
async fn bad_oauth_requests_are_refused() {
    let app = TestApp::spawn::<Identity>().await;
    let (browser, _) = signed_up(&app).await;

    // Registration: only safe redirect URIs, only public clients.
    let anonymous = TestApp::client();
    let insecure = post(
        &app,
        &anonymous,
        "/identity/v1/oauth/register",
        json!({ "redirect_uris": ["http://evil.example/cb"] }),
    )
    .await;
    assert_eq!(insecure.status(), 400);
    assert_eq!(json(insecure).await["error"], "invalid_redirect_uri");
    let confidential = json!({ "redirect_uris": [REDIRECT], "token_endpoint_auth_method": "client_secret_basic" });
    assert_eq!(
        post(&app, &anonymous, "/identity/v1/oauth/register", confidential).await.status(),
        400
    );

    let client_id = register_client(&app).await;
    let (_, challenge) = pkce();
    // An unregistered redirect URI is never followed.
    let stray = format!(
        "/identity/v1/oauth/authorize?response_type=code&client_id={client_id}&redirect_uri=https://evil.example/cb&code_challenge={challenge}&code_challenge_method=S256"
    );
    assert_eq!(no_redirects().get(app.url(&stray)).send().await.unwrap().status(), 400);
    let unknown = format!(
        "/identity/v1/oauth/authorize?response_type=code&client_id={}&code_challenge={challenge}&code_challenge_method=S256",
        uuid::Uuid::now_v7()
    );
    assert_eq!(no_redirects().get(app.url(&unknown)).send().await.unwrap().status(), 400);
    // Without PKCE the app is told so, at its own redirect URI.
    let no_pkce = format!("/identity/v1/oauth/authorize?response_type=code&client_id={client_id}&redirect_uri={REDIRECT}&state=s");
    let response = no_redirects().get(app.url(&no_pkce)).send().await.unwrap();
    let location = response.headers()["location"].to_str().unwrap().to_owned();
    assert!(
        location.starts_with(REDIRECT) && location.contains("error=invalid_request") && location.contains("state=s"),
        "{location}"
    );

    // Denying sends the app access_denied.
    let request_id = start_authorization(&app, &client_id, &challenge).await;
    let denied = json(post(&app, &browser, &format!("/identity/v1/oauth/requests/{request_id}/deny"), json!({})).await).await;
    assert_eq!(
        query_param(denied["redirect_to"].as_str().unwrap(), "error").as_deref(),
        Some("access_denied")
    );

    // Policies are checked like an API token's.
    let request_id = start_authorization(&app, &client_id, &challenge).await;
    let bad = json!({ "policies": [{ "permissions": ["tasks.tasks.fly"], "resources": ["*"] }] });
    assert_eq!(
        post(&app, &browser, &format!("/identity/v1/oauth/requests/{request_id}/approve"), bad)
            .await
            .status(),
        400
    );

    // An API token can't approve on the user's behalf.
    let token = json(
        post(
            &app,
            &browser,
            "/identity/v1/tokens",
            json!({ "name": "t", "policies": [{ "permissions": ["tasks.tasks.read"], "resources": ["*"] }] }),
        )
        .await,
    )
    .await;
    let with_token = TestApp::client()
        .post(app.url(&format!("/identity/v1/oauth/requests/{request_id}/approve")))
        .bearer_auth(token["secret"].as_str().unwrap())
        .json(&json!({ "policies": [{ "permissions": ["tasks.tasks.read"], "resources": ["*"] }] }))
        .send()
        .await
        .unwrap();
    assert_eq!(with_token.status(), 403);

    // Unknown grant types and clients.
    assert_eq!(
        json(exchange(&app, &[("grant_type", "password"), ("client_id", &client_id)]).await).await["error"],
        "unsupported_grant_type"
    );
    let stranger = exchange(
        &app,
        &[
            ("grant_type", "refresh_token"),
            ("refresh_token", "obr_x"),
            ("client_id", "not-a-client"),
        ],
    )
    .await;
    assert_eq!(stranger.status(), 401);
}

#[tokio::test]
async fn reconnecting_an_app_replaces_its_connection() {
    let app = TestApp::spawn::<Identity>().await;
    let (browser, _) = signed_up(&app).await;
    // The same app registers again each time it connects, as MCP clients do.
    for _ in 0..2 {
        let client_id = register_client(&app).await;
        let (_, challenge) = pkce();
        let request_id = start_authorization(&app, &client_id, &challenge).await;
        let approved = post(
            &app,
            &browser,
            &format!("/identity/v1/oauth/requests/{request_id}/approve"),
            json!({ "policies": [{ "permissions": ["tasks.tasks.read"], "resources": ["*"] }] }),
        )
        .await;
        assert_eq!(approved.status(), 200);
    }
    let connections = json(get(&app, &browser, "/identity/v1/connections").await).await;
    assert_eq!(connections["connections"].as_array().unwrap().len(), 1);
}

async fn waitlist(app: &TestApp) -> Vec<String> {
    sqlx::query_scalar("SELECT email FROM waitlist ORDER BY email")
        .fetch_all(&app.db.pool)
        .await
        .expect("the waitlist")
}

#[tokio::test]
async fn joins_the_waitlist_signed_out() {
    let app = TestApp::spawn::<Identity>().await;
    let response = post(
        &app,
        &TestApp::client(),
        "/identity/v1/waitlist",
        json!({ "email": "Ada@Example.COM" }),
    )
    .await;
    assert_eq!(response.status(), 200);
    assert_eq!(json(response).await, json!({ "accepted": true }));
    assert_eq!(waitlist(&app).await, ["ada@example.com"]);
}

#[tokio::test]
async fn keeps_an_address_once_and_answers_the_same() {
    let app = TestApp::spawn::<Identity>().await;
    for email in ["ada@example.com", "ADA@example.com", "ada@example.com"] {
        let response = post(&app, &TestApp::client(), "/identity/v1/waitlist", json!({ "email": email })).await;
        assert_eq!(response.status(), 200, "{email}");
        assert_eq!(json(response).await, json!({ "accepted": true }));
    }
    assert_eq!(waitlist(&app).await, ["ada@example.com"]);
}

#[tokio::test]
async fn rejects_what_isnt_an_address() {
    let app = TestApp::spawn::<Identity>().await;
    for body in [json!({ "email": "not-an-email" }), json!({ "email": "" }), json!({})] {
        let response = post(&app, &TestApp::client(), "/identity/v1/waitlist", body.clone()).await;
        assert!(response.status().is_client_error(), "{body}: {}", response.status());
    }
    assert!(waitlist(&app).await.is_empty());
}

/// MCP clients validate this reply and give up on a null, so unset fields are left out.
#[tokio::test]
async fn registration_leaves_out_what_the_app_didnt_send() {
    let app = TestApp::spawn::<Identity>().await;
    let register = |body: Value| {
        let app = &app;
        async move { json(post(app, &TestApp::client(), "/identity/v1/oauth/register", body).await).await }
    };
    for body in [
        json!({ "client_name": "Pretend MCP", "redirect_uris": [REDIRECT] }),
        json!({ "redirect_uris": [REDIRECT] }),
    ] {
        let reply = register(body).await;
        assert!(reply["client_id"].is_string(), "{reply}");
        let nulls: Vec<_> = reply.as_object().unwrap().iter().filter(|(_, value)| value.is_null()).collect();
        assert!(nulls.is_empty(), "{nulls:?}");
    }
    let reply = register(json!({ "redirect_uris": [REDIRECT], "client_uri": "https://example.com" })).await;
    assert_eq!(reply["client_uri"], "https://example.com");
}

/// printf 'the stats key' | shasum -a 256
const STATS_KEY_SHA256: &str = "6a8de05d1b81416cc34151f12a7f6515d0cc0bd19d7c23dba6c06555fbc6cb14";

async fn stats(app: &TestApp, key: Option<&str>) -> reqwest::Response {
    let request = TestApp::client().get(app.url("/identity/v1/stats"));
    match key {
        Some(key) => request.bearer_auth(key),
        None => request,
    }
    .send()
    .await
    .unwrap()
}

#[tokio::test]
async fn stats_count_people_for_the_key_only() {
    let app = TestApp::spawn_with::<Identity>(|config| config.with_setting("STATS_KEY_SHA256", STATS_KEY_SHA256)).await;
    let (browser, _) = signed_up(&app).await;
    signed_up(&app).await;
    post(
        &app,
        &TestApp::client(),
        "/identity/v1/waitlist",
        json!({ "email": "ada@example.com" }),
    )
    .await;

    assert_eq!(stats(&app, None).await.status(), 401);
    assert_eq!(stats(&app, Some("a guess")).await.status(), 401);
    // Being signed in isn't enough.
    assert_eq!(browser.get(app.url("/identity/v1/stats")).send().await.unwrap().status(), 401);

    let response = stats(&app, Some("the stats key")).await;
    assert_eq!(response.status(), 200);
    let totals = json(response).await;
    assert_eq!(totals["users"], 2);
    assert_eq!(totals["active_today"], 2);
    assert_eq!(totals["active_this_week"], 2);
    assert_eq!(totals["waitlist"], 1);
    for series in ["signups", "waitlist_joins"] {
        assert_eq!(totals[series].as_array().unwrap().len(), 30, "{series}");
    }
    assert_eq!(totals["signups"][29]["count"], 2, "today is last");
    assert_eq!(totals["signups"][28]["count"], 0);
}

#[tokio::test]
async fn stats_stay_shut_without_a_configured_key() {
    let app = TestApp::spawn::<Identity>().await;
    assert_eq!(stats(&app, Some("the stats key")).await.status(), 401);
}
