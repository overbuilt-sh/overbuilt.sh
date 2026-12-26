//! Plans end to end, with a stand-in for Whop that remembers what it's told.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use chrono::{Duration, Utc};
use hmac::{Hmac, KeyInit as _, Mac as _};
use identity::Identity;
use kit_test::TestApp;
use reqwest::{Client, Method};
use serde_json::{Value, json};

const SECRET: &str = "ws_test";
const PLATFORM_KEY: &str = "between services";

#[derive(Default)]
struct Whop {
    checkouts: Mutex<Vec<Value>>,
    memberships: Mutex<HashMap<String, Value>>,
}

impl Whop {
    async fn start() -> (Arc<Self>, String) {
        let whop = Arc::new(Self::default());
        let router = Router::new()
            .route(
                "/checkout_configurations",
                post(async |State(whop): State<Arc<Whop>>, Json(body): Json<Value>| {
                    whop.checkouts.lock().unwrap().push(body);
                    Json(json!({ "id": "ch_1", "purchase_url": "https://whop.test/checkout/ch_1" }))
                }),
            )
            .route(
                "/memberships/{id}",
                get(async |State(whop): State<Arc<Whop>>, Path(id): Path<String>| {
                    whop.memberships
                        .lock()
                        .unwrap()
                        .get(&id)
                        .cloned()
                        .map(Json)
                        .ok_or(StatusCode::NOT_FOUND)
                })
                .patch(
                    async |State(whop): State<Arc<Whop>>, Path(id): Path<String>, Json(body): Json<Value>| {
                        whop.change(&id, "cancel_at_period_end", body["cancel_at_period_end"].clone());
                        Json(json!({}))
                    },
                ),
            )
            .with_state(whop.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, router).await });
        (whop, url)
    }

    /// The buyer pays for the last checkout.
    fn pay(&self, membership: &str) {
        let checkout = self.checkouts.lock().unwrap().last().unwrap().clone();
        let price = checkout["variant"]["renewal_price"].as_f64().unwrap();
        let now = Utc::now();
        self.memberships.lock().unwrap().insert(
            membership.into(),
            json!({
                "id": membership, "status": "active", "product_id": checkout["variant"]["product_id"], "metadata": checkout["metadata"],
                "renewal_price": { "amount": format!("{price:.2}"), "currency": "usd" }, "current_period_end": now + Duration::days(30),
                "cancel_at_period_end": false, "manage_url": "https://whop.test/manage", "created_at": now, "updated_at": now,
            }),
        );
    }

    fn change(&self, membership: &str, field: &str, value: Value) {
        let mut memberships = self.memberships.lock().unwrap();
        let membership = memberships.get_mut(membership).unwrap();
        membership[field] = value;
        membership["updated_at"] = json!(Utc::now());
    }
}

struct World {
    app: TestApp,
    whop: Arc<Whop>,
}

struct Person {
    client: Client,
    email: String,
    id: String,
}

impl World {
    async fn new() -> Self {
        let (whop, url) = Whop::start().await;
        let app = TestApp::spawn_with::<Identity>(|config| {
            [
                ("WHOP_API_KEY", "key"),
                ("WHOP_API_URL", &url),
                ("WHOP_ACCOUNT_ID", "biz_1"),
                ("WHOP_PRODUCT_ID", "prod_1"),
                ("WHOP_WEBHOOK_SECRET", SECRET),
                ("PLATFORM_KEY", PLATFORM_KEY),
            ]
            .into_iter()
            .fold(config, |config, (name, value)| config.with_setting(name, value))
        })
        .await;
        Self { app, whop }
    }

    /// With Pro for sale.
    async fn selling() -> Self {
        let world = Self::new().await;
        sqlx::raw_sql("UPDATE plans SET published = true; UPDATE plan_prices SET published = true;")
            .execute(&world.app.db.pool)
            .await
            .unwrap();
        world
    }

    async fn person(&self) -> Person {
        let (client, email) = (TestApp::client(), format!("user-{}@example.com", uuid::Uuid::now_v7().simple()));
        let body = json!({ "email": email, "password": "correct horse battery", "display_name": "Ada" });
        let (status, me) = self.call(&client, Method::POST, "/accounts", Some(body)).await;
        assert_eq!(status, 201);
        let id = me["id"].as_str().unwrap().to_owned();
        Person { client, email, id }
    }

    async fn admin(&self) -> Person {
        let person = self.person().await;
        sqlx::query("INSERT INTO billing_admins (user_id) VALUES ($1::uuid)")
            .bind(&person.id)
            .execute(&self.app.db.pool)
            .await
            .unwrap();
        person
    }

    async fn call(&self, client: &Client, method: Method, path: &str, body: Option<Value>) -> (u16, Value) {
        let mut request = client.request(method, self.app.url(&format!("/identity/v1{path}")));
        if let Some(body) = body {
            request = request.json(&body);
        }
        let response = request.send().await.unwrap();
        (response.status().as_u16(), response.json().await.unwrap_or_default())
    }

    async fn plan(&self, person: &Person) -> Value {
        self.call(&person.client, Method::GET, "/plan", None).await.1
    }

    /// Tells the service about a membership, signed with `secret`.
    async fn tell(&self, kind: &str, data: Value, secret: &str) -> u16 {
        let body = json!({ "id": "msg_1", "type": kind, "data": data }).to_string();
        let at = Utc::now().timestamp().to_string();
        let mut mac = Hmac::<sha2::Sha256>::new_from_slice(secret.as_bytes()).unwrap();
        mac.update(format!("msg_1.{at}.{body}").as_bytes());
        TestApp::client()
            .post(self.app.url("/identity/v1/billing/whop"))
            .header("webhook-id", "msg_1")
            .header("webhook-timestamp", at)
            .header("webhook-signature", format!("v1,{}", STANDARD.encode(mac.finalize().into_bytes())))
            .body(body)
            .send()
            .await
            .unwrap()
            .status()
            .as_u16()
    }

    async fn buy(&self, person: &Person) -> u16 {
        self.call(
            &person.client,
            Method::POST,
            "/plan/checkout",
            Some(json!({ "price_id": "pro_monthly" })),
        )
        .await
        .0
    }
}

#[tokio::test]
async fn nothing_shows_until_its_published() {
    let world = World::new().await;
    let ada = world.person().await;
    let (status, plans) = world.call(&TestApp::client(), Method::GET, "/plans", None).await;
    assert_eq!((status, plans), (200, json!({})));
    assert_eq!(world.buy(&ada).await, 404);
    let plan = world.plan(&ada).await;
    assert_eq!((&plan["plan_id"], &plan["admin"]), (&json!("free"), &json!(false)));
}

#[tokio::test]
async fn paying_gives_pro_until_it_ends() {
    let world = World::selling().await;
    let ada = world.person().await;
    assert_eq!(world.buy(&ada).await, 200);
    let checkout = world.whop.checkouts.lock().unwrap()[0].clone();
    assert_eq!(checkout["variant"]["renewal_price"], 5.0);
    assert_eq!(checkout["metadata"]["user_id"], json!(ada.id));
    // Starting a checkout gives nothing, and neither does news Whop didn't sign.
    world.whop.pay("mem_1");
    assert_eq!(world.tell("membership.activated", json!({ "id": "mem_1" }), "ws_wrong").await, 401);
    assert_eq!(world.plan(&ada).await["plan_id"], "free");

    // The same news twice is fine, and so is news about a membership that isn't there.
    for _ in 0..2 {
        assert_eq!(world.tell("membership.activated", json!({ "id": "mem_1" }), SECRET).await, 200);
    }
    assert_eq!(world.tell("membership.updated", json!({ "id": "mem_sample" }), SECRET).await, 200);
    let plan = world.plan(&ada).await;
    assert_eq!(
        (&plan["plan_id"], &plan["subscription"]["amount_cents"]),
        (&json!("pro"), &json!(500))
    );
    assert_eq!(world.buy(&ada).await, 409);

    // Cancelling keeps what's paid for, and can be taken back.
    let (status, plan) = world
        .call(&ada.client, Method::POST, "/plan/renewal", Some(json!({ "renew": false })))
        .await;
    assert_eq!(
        (status, &plan["plan_id"], &plan["subscription"]["cancel_at_period_end"]),
        (200, &json!("pro"), &json!(true))
    );
    let (_, plan) = world
        .call(&ada.client, Method::POST, "/plan/renewal", Some(json!({ "renew": true })))
        .await;
    assert_eq!(plan["subscription"]["cancel_at_period_end"], false);

    // A failed renewal is still being retried; then it ends.
    world.whop.change("mem_1", "status", json!("past_due"));
    world
        .tell("payment.failed", json!({ "id": "pay_1", "membership_id": "mem_1" }), SECRET)
        .await;
    assert_eq!(world.plan(&ada).await["plan_id"], "pro");
    world.whop.change("mem_1", "status", json!("expired"));
    world.tell("membership.updated", json!({ "id": "mem_1" }), SECRET).await;
    assert_eq!(world.plan(&ada).await["plan_id"], "free");
}

#[tokio::test]
async fn prices_and_discounts_change_for_new_people_only() {
    let world = World::selling().await;
    let (boss, ada, bob) = (world.admin().await, world.person().await, world.person().await);
    world.buy(&ada).await;
    world.whop.pay("mem_ada");
    world.tell("membership.activated", json!({ "id": "mem_ada" }), SECRET).await;

    let admin = async |method: Method, path: &str, body: Value| world.call(&boss.client, method, path, Some(body)).await;
    let sale = json!({ "price_id": "pro_monthly", "percent_off": 40, "label": "Launch week" });
    assert_eq!(admin(Method::POST, "/admin/discounts", sale).await.0, 200);
    let (_, plans) = world.call(&TestApp::client(), Method::GET, "/plans", None).await;
    let price = &plans["plans"][1]["prices"][0];
    assert_eq!((&price["amount_cents"], &price["current_amount_cents"]), (&json!(500), &json!(300)));
    assert_eq!(price["discount"]["label"], "Launch week");
    world.buy(&bob).await;
    assert_eq!(world.whop.checkouts.lock().unwrap()[1]["variant"]["renewal_price"], 3.0);

    // A new price takes over; the old one can't be bought, but keeps working.
    let next = json!({ "id": "pro_monthly_2", "plan_id": "pro", "amount_cents": 800, "interval": "month", "published": true });
    assert_eq!(admin(Method::POST, "/admin/prices", next.clone()).await.0, 200);
    assert_eq!(admin(Method::POST, "/admin/prices", next).await.0, 409);
    assert_eq!(
        admin(Method::PATCH, "/admin/prices/pro_monthly", json!({ "published": false }))
            .await
            .0,
        200
    );
    assert_eq!(world.buy(&bob).await, 404);
    let plan = world.plan(&ada).await;
    assert_eq!(
        (&plan["plan_id"], &plan["subscription"]["amount_cents"]),
        (&json!("pro"), &json!(500))
    );

    // More plans are just more rows.
    let team = json!({ "name": "Team", "tagline": "For teams.", "highlights": ["Everything in Pro"], "entitlements": ["webhooks"], "position": 20, "published": true });
    assert_eq!(admin(Method::PUT, "/admin/plans/team", team).await.0, 200);
    let (_, plans) = world.call(&TestApp::client(), Method::GET, "/plans", None).await;
    assert_eq!(plans["plans"][2]["name"], "Team");
}

#[tokio::test]
async fn pro_can_be_given_for_life() {
    let world = World::selling().await;
    let (boss, ada) = (world.admin().await, world.person().await);
    world.buy(&ada).await;
    world.whop.pay("mem_1");
    world.tell("membership.activated", json!({ "id": "mem_1" }), SECRET).await;

    let gift = json!({ "email": ada.email.to_uppercase(), "plan_id": "pro", "note": "Early friend" });
    // Only admins give, and only in person.
    assert_eq!(
        world.call(&ada.client, Method::POST, "/admin/grants", Some(gift.clone())).await.0,
        403
    );
    assert_eq!(world.call(&TestApp::client(), Method::GET, "/admin/grants", None).await.0, 401);
    assert_eq!(world.call(&boss.client, Method::POST, "/admin/grants", Some(gift)).await.0, 200);

    // They stop paying, and still have it once the subscription is over.
    let plan = world.plan(&ada).await;
    assert_eq!(
        (&plan["granted"], &plan["subscription"]["cancel_at_period_end"]),
        (&json!(true), &json!(true))
    );
    world.whop.change("mem_1", "status", json!("canceled"));
    world.tell("membership.updated", json!({ "id": "mem_1" }), SECRET).await;
    let plan = world.plan(&ada).await;
    assert_eq!((&plan["plan_id"], &plan["granted_until"]), (&json!("pro"), &Value::Null));
    assert_eq!(world.buy(&ada).await, 409);

    let (_, grants) = world.call(&boss.client, Method::GET, "/admin/grants", None).await;
    assert_eq!(grants["grants"][0]["email"], ada.email);
    let path = format!("/admin/grants/{}", grants["grants"][0]["id"].as_str().unwrap());
    assert_eq!(world.call(&boss.client, Method::DELETE, &path, None).await.0, 200);
    assert_eq!(world.plan(&ada).await["plan_id"], "free");
}

#[tokio::test]
async fn services_ask_with_their_key() {
    let world = World::new().await;
    let (boss, ada) = (world.admin().await, world.person().await);
    let until = Utc::now() + Duration::days(7);
    let gift = json!({ "email": ada.email, "plan_id": "pro", "note": "", "expires_at": until });
    assert_eq!(world.call(&boss.client, Method::POST, "/admin/grants", Some(gift)).await.0, 200);
    let ask = async |key: &str| {
        TestApp::client()
            .post(world.app.url("/identity/v1/entitlements"))
            .header("x-overbuilt-platform-key", key)
            .json(&json!({ "user_ids": [ada.id, boss.id] }))
            .send()
            .await
            .unwrap()
    };
    assert_eq!(ask("guess").await.status(), 403);
    let answer: Value = ask(PLATFORM_KEY).await.json().await.unwrap();
    assert_eq!(
        answer["entitlements"][&ada.id],
        json!(["agent_analytics", "automations", "webhooks"])
    );
    assert_eq!(answer["entitlements"][&boss.id], json!([]));
}
