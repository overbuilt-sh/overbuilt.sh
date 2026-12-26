//! End to end over HTTP: identity and tasks run side by side, each with its own
//! database, the way they run in production. People sign up with identity; the
//! session cookie (host-only, so shared across ports on 127.0.0.1) then works
//! on tasks.

use std::time::Duration;

use identity::Identity;
use kit::mail::sent_to;
use kit_test::TestApp;
use reqwest::{Client, Method, RequestBuilder, Response};
use serde_json::{Value, json};
use tasks::Tasks;

struct World {
    identity: TestApp,
    tasks: TestApp,
}

impl World {
    async fn new() -> Self {
        Self::with(&[]).await
    }

    /// With extra settings for the tasks service.
    async fn with(settings: &[(&str, String)]) -> Self {
        let identity = TestApp::spawn::<Identity>().await;
        let identity_url = identity.base_url.clone();
        let tasks = TestApp::spawn_with::<Tasks>(|config| {
            let config = config
                .with_setting("IDENTITY_URL", identity_url)
                .with_setting("REMINDER_INTERVAL_MS", "100");
            settings
                .iter()
                .fold(config, |config, (name, value)| config.with_setting(name, value.clone()))
        })
        .await;
        Self { identity, tasks }
    }

    /// Signs up someone new, with a verified address, in their own browser.
    async fn person(&self, name: &str) -> Person {
        let email = format!("{}-{}@example.com", name.to_lowercase(), uuid());
        let client = TestApp::client();
        let body = json!({ "email": email, "password": "correct horse battery", "display_name": name });
        let response = client
            .post(self.identity.url("/identity/v1/accounts"))
            .json(&body)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 201);
        let mail = sent_to(&email).into_iter().find(|mail| mail.subject.contains("Confirm")).unwrap();
        let token = mail
            .text
            .split("token=")
            .nth(1)
            .unwrap()
            .split_whitespace()
            .next()
            .unwrap()
            .to_owned();
        let verified = client
            .post(self.identity.url("/identity/v1/email-verification"))
            .json(&json!({ "token": token }))
            .send()
            .await
            .unwrap();
        assert_eq!(verified.status(), 200);
        let me: Value = client
            .get(self.identity.url("/identity/v1/me"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        Person {
            client,
            email,
            id: me["id"].as_str().unwrap().to_owned(),
            tasks_url: self.tasks.base_url.clone(),
            identity_url: self.identity.base_url.clone(),
        }
    }
}

fn uuid() -> String {
    format!(
        "{:x}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    )
}

struct Person {
    client: Client,
    email: String,
    id: String,
    tasks_url: String,
    identity_url: String,
}

impl Person {
    fn request(&self, method: Method, path: &str) -> RequestBuilder {
        self.client.request(method, format!("{}/tasks/v1{path}", self.tasks_url))
    }

    async fn call(&self, method: Method, path: &str, body: Option<Value>) -> Response {
        let request = self.request(method, path);
        match body {
            Some(body) => request.json(&body),
            None => request,
        }
        .send()
        .await
        .unwrap()
    }

    /// The JSON body of a call that must succeed.
    async fn ok(&self, method: Method, path: &str, body: Option<Value>) -> Value {
        let response = self.call(method.clone(), path, body).await;
        let status = response.status();
        let text = response.text().await.unwrap();
        assert!(status.is_success(), "{method} {path}: {status} {text}");
        serde_json::from_str(&text).unwrap()
    }

    async fn get(&self, path: &str) -> Value {
        self.ok(Method::GET, path, None).await
    }

    async fn post(&self, path: &str, body: Value) -> Value {
        self.ok(Method::POST, path, Some(body)).await
    }

    async fn patch(&self, path: &str, body: Value) -> Value {
        self.ok(Method::PATCH, path, Some(body)).await
    }

    async fn status(&self, method: Method, path: &str, body: Option<Value>) -> u16 {
        self.call(method, path, body).await.status().as_u16()
    }

    async fn project(&self, name: &str) -> String {
        self.post("/projects", json!({ "name": name })).await["id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    async fn task(&self, body: Value) -> Value {
        self.post("/tasks", body).await
    }

    /// An API token with these policies.
    async fn token(&self, policies: Value) -> String {
        let response = self
            .client
            .post(format!("{}/identity/v1/tokens", self.identity_url))
            .json(&json!({ "name": "test", "policies": policies }))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 200);
        response.json::<Value>().await.unwrap()["secret"].as_str().unwrap().to_owned()
    }
}

/// An array field; the API leaves empty ones out.
fn array<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value[key].as_array().map_or(&[], Vec::as_slice)
}

fn ids(list: &Value, key: &str) -> Vec<String> {
    array(list, key)
        .iter()
        .map(|item| item["id"].as_str().unwrap().to_owned())
        .collect()
}

fn titles(list: &Value) -> Vec<String> {
    array(list, "tasks")
        .iter()
        .map(|task| task["title"].as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn needs_a_signed_in_person() {
    let world = World::new().await;
    let response = TestApp::client().get(world.tasks.url("/tasks/v1/projects")).send().await.unwrap();
    assert_eq!(response.status(), 401);
}

#[tokio::test]
async fn everyone_has_an_inbox_where_tasks_go_by_default() {
    let world = World::new().await;
    let ada = world.person("Ada").await;
    let projects = ada.get("/projects").await;
    assert_eq!(array(&projects, "projects").len(), 1);
    let inbox = &projects["projects"][0];
    assert_eq!(
        (inbox["is_inbox"].as_bool(), inbox["name"].as_str(), inbox["role"].as_str()),
        (Some(true), Some("Inbox"), Some("owner"))
    );

    let task = ada.task(json!({ "title": "Buy milk", "tags": [], "links": [] })).await;
    assert_eq!(task["project_id"], inbox["id"]);
    assert_eq!(task["created_by"]["display_name"], "Ada");
    assert_eq!(titles(&ada.get("/tasks").await), ["Buy milk"]);

    // The inbox can't be renamed, shared or deleted.
    let inbox_id = inbox["id"].as_str().unwrap();
    assert_eq!(
        ada.status(Method::PATCH, &format!("/projects/{inbox_id}"), Some(json!({ "name": "Mine" })))
            .await,
        400
    );
    assert_eq!(ada.status(Method::DELETE, &format!("/projects/{inbox_id}"), None).await, 400);
    assert_eq!(
        ada.status(
            Method::POST,
            &format!("/projects/{inbox_id}/invitations"),
            Some(json!({ "email": "x@example.com" }))
        )
        .await,
        400
    );
}

#[tokio::test]
async fn tasks_carry_details_and_close() {
    let world = World::new().await;
    let ada = world.person("Ada").await;
    let launch = ada.project("Launch").await;
    let task = ada
        .task(json!({
            "project_id": launch, "title": "Write the post", "notes": "**Draft** first", "priority": "high",
            "due_date": "2027-03-01", "tags": ["Writing", "#launch"], "links": [{ "url": "https://overbuilt.sh", "title": "Site" }],
        }))
        .await;
    let id = task["id"].as_str().unwrap();
    assert_eq!(task["tags"], json!(["writing", "launch"]));
    assert_eq!(
        (task["priority"].as_str(), task["due_date"].as_str()),
        (Some("high"), Some("2027-03-01"))
    );
    assert_eq!(task["links"][0]["title"], "Site");

    // Subtasks count toward their parent.
    let sub = ada
        .task(json!({ "parent_id": id, "title": "Outline", "tags": [], "links": [] }))
        .await;
    assert_eq!(sub["project_id"], launch.as_str());
    ada.patch(&format!("/tasks/{}", sub["id"].as_str().unwrap()), json!({ "status": "done" }))
        .await;
    let detail = ada.get(&format!("/tasks/{id}")).await;
    assert_eq!(
        (detail["task"]["subtask_count"].as_i64(), detail["task"]["subtasks_done"].as_i64()),
        (Some(1), Some(1))
    );
    assert_eq!(detail["project"]["name"], "Launch");
    // No subtasks of subtasks.
    let nested = json!({ "parent_id": sub["id"], "title": "Too deep", "tags": [], "links": [] });
    assert_eq!(ada.status(Method::POST, "/tasks", Some(nested)).await, 400);

    // Clearing the due date, replacing tags, completing.
    let updated = ada
        .patch(&format!("/tasks/{id}"), json!({ "due_date": null, "status": "done" }))
        .await;
    assert!(updated["due_date"].is_null() && updated["completed_at"].is_string());
    assert_eq!(updated["completed_by"]["id"], updated["created_by"]["id"]);
    let tagged = ada
        .ok(Method::PUT, &format!("/tasks/{id}/tags"), Some(json!({ "tags": ["shipped"] })))
        .await;
    assert_eq!(tagged["tags"], json!(["shipped"]));

    // Done tasks leave the default list, but not "all".
    assert!(titles(&ada.get(&format!("/tasks?project_id={launch}")).await).is_empty());
    assert_eq!(
        titles(&ada.get(&format!("/tasks?project_id={launch}&status=all")).await),
        ["Write the post"]
    );
    let reopened = ada.patch(&format!("/tasks/{id}"), json!({ "status": "in_progress" })).await;
    assert!(reopened["completed_at"].is_null() && reopened["completed_by"].is_null());

    // Search, tags, and the activity log.
    assert_eq!(titles(&ada.get("/tasks?q=post").await), ["Write the post"]);
    assert_eq!(titles(&ada.get("/tasks?tag=shipped").await), ["Write the post"]);
    assert!(titles(&ada.get("/tasks?q=nothing-like-it").await).is_empty());
    assert_eq!(ada.get("/tags").await["tags"][0]["name"], "shipped");
    let activity = ada.get(&format!("/tasks/{id}/activity")).await;
    let summaries: Vec<&str> = array(&activity, "activity")
        .iter()
        .map(|entry| entry["summary"].as_str().unwrap())
        .collect();
    assert!(summaries.contains(&"completed “Write the post”"), "{summaries:?}");
    assert!(summaries.contains(&"reopened “Write the post” as In progress"), "{summaries:?}");

    // Bad values are refused.
    for body in [
        json!({ "status": "doing" }),
        json!({ "priority": "meh" }),
        json!({ "due_date": "tomorrow" }),
        json!({ "title": "  " }),
    ] {
        assert_eq!(
            ada.status(Method::PATCH, &format!("/tasks/{id}"), Some(body.clone())).await,
            400,
            "{body}"
        );
    }
    assert_eq!(ada.status(Method::DELETE, &format!("/tasks/{id}"), None).await, 200);
    assert_eq!(ada.status(Method::GET, &format!("/tasks/{id}"), None).await, 404);
}

#[tokio::test]
async fn projects_are_shared_by_invitation() {
    let world = World::new().await;
    let (ada, bob, eve) = (world.person("Ada").await, world.person("Bob").await, world.person("Eve").await);
    let launch = ada.project("Launch").await;
    let task = ada
        .task(json!({ "project_id": launch, "title": "Ship it", "tags": [], "links": [] }))
        .await;
    let task_id = task["id"].as_str().unwrap();

    // Strangers can't see it, or tell it exists.
    assert_eq!(eve.status(Method::GET, &format!("/projects/{launch}"), None).await, 404);
    assert_eq!(eve.status(Method::GET, &format!("/tasks/{task_id}"), None).await, 404);
    // Only members can be assigned.
    assert_eq!(
        ada.status(Method::PATCH, &format!("/tasks/{task_id}"), Some(json!({ "assignee_id": bob.id })))
            .await,
        400
    );

    let invitation = ada
        .post(
            &format!("/projects/{launch}/invitations"),
            json!({ "email": bob.email.to_uppercase() }),
        )
        .await;
    assert_eq!(invitation["email"], bob.email.as_str());
    assert!(
        sent_to(&bob.email)
            .iter()
            .any(|mail| mail.subject.contains("invited you to “Launch”"))
    );
    assert_eq!(
        ada.status(
            Method::POST,
            &format!("/projects/{launch}/invitations"),
            Some(json!({ "email": bob.email }))
        )
        .await,
        400
    );

    // It can be emailed again, though not right away.
    let resend = |invitation: &Value| format!("/projects/{launch}/invitations/{}/resend", invitation["id"].as_str().unwrap());
    assert_eq!(invitation["email_failed"], false);
    assert_eq!(ada.status(Method::POST, &resend(&invitation), None).await, 400);
    assert_eq!(eve.status(Method::POST, &resend(&invitation), None).await, 404);

    // An email that doesn't go out is reported, the invitation stands, and trying again needn't wait.
    let lost = ada
        .post(
            &format!("/projects/{launch}/invitations"),
            json!({ "email": "sam@nowhere.invalid" }),
        )
        .await;
    assert_eq!(lost["email_failed"], true);
    let detail = ada.get(&format!("/projects/{launch}")).await;
    let pending: Vec<_> = array(&detail, "invitations")
        .iter()
        .map(|invitation| invitation["email_failed"].as_bool().unwrap())
        .collect();
    assert_eq!(pending, [false, true]);
    assert_eq!(ada.post(&resend(&lost), json!({})).await["email_failed"], true);

    // Only Bob can accept it.
    let invitation_id = invitation["id"].as_str().unwrap();
    assert_eq!(
        eve.status(Method::POST, &format!("/invitations/{invitation_id}/accept"), None)
            .await,
        404
    );
    assert_eq!(ids(&bob.get("/invitations").await, "invitations"), [invitation_id]);
    let joined = bob.post(&format!("/invitations/{invitation_id}/accept"), json!({})).await;
    assert_eq!(
        (joined["role"].as_str(), joined["member_count"].as_i64()),
        (Some("member"), Some(2))
    );
    assert_eq!(titles(&bob.get(&format!("/tasks?project_id={launch}")).await), ["Ship it"]);

    // Assigning notifies Bob, and shows up in his attention list.
    ada.patch(&format!("/tasks/{task_id}"), json!({ "assignee_id": bob.id })).await;
    let notifications = bob.get("/notifications").await;
    assert_eq!(notifications["unread"], 1);
    assert_eq!(notifications["notifications"][0]["title"], "Ada assigned you “Ship it”");
    let attention = bob.get("/attention").await;
    assert_eq!(attention["items"][0]["reasons"], json!(["assigned"]));

    // Members edit; only the owner deletes or removes people.
    bob.patch(&format!("/tasks/{task_id}"), json!({ "status": "in_progress" })).await;
    assert_eq!(bob.status(Method::DELETE, &format!("/projects/{launch}"), None).await, 403);
    assert_eq!(
        bob.status(Method::PATCH, &format!("/projects/{launch}"), Some(json!({ "name": "Mine now" })))
            .await,
        403
    );
    let detail = ada.get(&format!("/projects/{launch}")).await;
    assert_eq!(array(&detail, "members").len(), 2);

    // Leaving unassigns Bob's tasks there.
    assert_eq!(
        bob.status(Method::DELETE, &format!("/projects/{launch}/members/{}", bob.id), None)
            .await,
        200
    );
    assert_eq!(bob.status(Method::GET, &format!("/projects/{launch}"), None).await, 404);
    assert!(ada.get(&format!("/tasks/{task_id}")).await["task"]["assignee"].is_null());
    // The owner can't leave.
    assert_eq!(
        ada.status(Method::DELETE, &format!("/projects/{launch}/members/{}", ada.id), None)
            .await,
        400
    );
}

#[tokio::test]
async fn workspaces_group_projects_and_share_them() {
    let world = World::new().await;
    let (ada, bob, eve) = (world.person("Ada").await, world.person("Bob").await, world.person("Eve").await);
    let acme = ada.post("/workspaces", json!({ "name": " Acme " })).await;
    assert_eq!((acme["name"].as_str(), acme["role"].as_str()), (Some("Acme"), Some("owner")));
    let acme = acme["id"].as_str().unwrap().to_owned();

    // Projects go in at creation or later; the inbox can't.
    let site = ada.post("/projects", json!({ "name": "Site", "workspace_id": acme })).await;
    assert_eq!(site["workspace_id"], acme.as_str());
    let site = site["id"].as_str().unwrap().to_owned();
    let docs = ada.project("Docs").await;
    let moved = ada.patch(&format!("/projects/{docs}"), json!({ "workspace_id": acme })).await;
    assert_eq!(moved["workspace_id"], acme.as_str());
    let inbox = ada.get("/projects").await["projects"][0]["id"].as_str().unwrap().to_owned();
    assert_eq!(
        ada.status(Method::PATCH, &format!("/projects/{inbox}"), Some(json!({ "workspace_id": acme })))
            .await,
        400
    );
    // Not into someone else's workspace.
    let elsewhere = eve.post("/workspaces", json!({ "name": "Eve's" })).await;
    let elsewhere = elsewhere["id"].as_str().unwrap();
    assert_eq!(
        ada.status(
            Method::PATCH,
            &format!("/projects/{docs}"),
            Some(json!({ "workspace_id": elsewhere }))
        )
        .await,
        404
    );

    // Sharing the workspace shares every project in it.
    let task = ada
        .task(json!({ "project_id": site, "title": "Hero copy", "tags": [], "links": [] }))
        .await;
    let task_id = task["id"].as_str().unwrap();
    let invitation = ada
        .post(&format!("/workspaces/{acme}/invitations"), json!({ "email": bob.email }))
        .await;
    assert!(
        sent_to(&bob.email)
            .iter()
            .any(|mail| mail.subject.contains("invited you to “Acme”"))
    );
    let invitation_id = invitation["id"].as_str().unwrap();
    assert_eq!(ids(&bob.get("/workspace-invitations").await, "invitations"), [invitation_id]);
    assert_eq!(
        eve.status(Method::POST, &format!("/workspace-invitations/{invitation_id}/accept"), None)
            .await,
        404
    );
    let joined = bob.post(&format!("/workspace-invitations/{invitation_id}/accept"), json!({})).await;
    assert_eq!(
        (joined["role"].as_str(), joined["member_count"].as_i64()),
        (Some("member"), Some(2))
    );
    let bobs: Vec<Value> = array(&bob.get("/projects").await, "projects").to_vec();
    let in_acme: Vec<&str> = bobs
        .iter()
        .filter(|project| project["workspace_id"] == acme.as_str())
        .map(|project| project["name"].as_str().unwrap())
        .collect();
    assert_eq!(in_acme, ["Docs", "Site"]);
    assert_eq!(titles(&bob.get(&format!("/tasks?project_id={site}")).await), ["Hero copy"]);
    // Bob can be assigned there, and add projects of his own to the workspace.
    ada.patch(&format!("/tasks/{task_id}"), json!({ "assignee_id": bob.id })).await;
    let members = ada.get(&format!("/projects/{site}")).await;
    let bob_member = array(&members, "members")
        .iter()
        .find(|member| member["person"]["id"] == bob.id.as_str())
        .unwrap()
        .clone();
    assert_eq!(bob_member["via_workspace"], true);
    bob.post("/projects", json!({ "name": "Bob's", "workspace_id": acme })).await;
    // Members work in the projects; settings stay with owners.
    assert_eq!(
        bob.status(Method::PATCH, &format!("/workspaces/{acme}"), Some(json!({ "name": "Mine" })))
            .await,
        403
    );

    // A project shared on its own shows at the top level for whoever it was shared with.
    let invite = ada
        .post(&format!("/projects/{docs}/invitations"), json!({ "email": eve.email }))
        .await;
    eve.post(&format!("/invitations/{}/accept", invite["id"].as_str().unwrap()), json!({}))
        .await;
    let eves = eve.get("/projects").await;
    let docs_for_eve = array(&eves, "projects")
        .iter()
        .find(|project| project["id"] == docs.as_str())
        .unwrap();
    assert!(docs_for_eve["workspace_id"].is_null());
    assert_eq!(eve.status(Method::GET, &format!("/workspaces/{acme}"), None).await, 404);

    // Leaving the workspace takes away its projects, and unassigns Bob there.
    assert_eq!(
        bob.status(Method::DELETE, &format!("/workspaces/{acme}/members/{}", bob.id), None)
            .await,
        200
    );
    assert_eq!(bob.status(Method::GET, &format!("/projects/{site}"), None).await, 404);
    assert!(ada.get(&format!("/tasks/{task_id}")).await["task"]["assignee"].is_null());

    // Deleting the workspace keeps its projects, back at the top level.
    assert_eq!(ada.status(Method::DELETE, &format!("/workspaces/{acme}"), None).await, 200);
    let after = ada.get(&format!("/projects/{site}")).await;
    assert!(after["project"]["workspace_id"].is_null());
    assert!(array(&ada.get("/workspaces").await, "workspaces").is_empty());
}

#[tokio::test]
async fn comments_notify_the_people_involved() {
    let world = World::new().await;
    let (ada, bob) = (world.person("Ada").await, world.person("Bob").await);
    let launch = ada.project("Launch").await;
    let invitation = ada
        .post(&format!("/projects/{launch}/invitations"), json!({ "email": bob.email }))
        .await;
    bob.post(&format!("/invitations/{}/accept", invitation["id"].as_str().unwrap()), json!({}))
        .await;
    let task = ada
        .task(json!({ "project_id": launch, "title": "Pick a name", "tags": [], "links": [] }))
        .await;
    let task_id = task["id"].as_str().unwrap();

    let comment = bob
        .post(&format!("/tasks/{task_id}/comments"), json!({ "body": "How about *Overbuilt*?" }))
        .await;
    assert_eq!(comment["author"]["display_name"], "Bob");
    let notifications = ada.get("/notifications").await;
    assert_eq!(notifications["notifications"][0]["title"], "Bob commented on “Pick a name”");
    assert_eq!(notifications["notifications"][0]["body"], "How about *Overbuilt*?");
    // The commenter isn't notified of their own comment.
    assert_eq!(bob.get("/notifications").await["unread"], 0);
    assert!(array(&ada.get("/attention").await["items"][0], "reasons").contains(&json!("commented")));

    // Reading clears it.
    ada.post("/notifications/read", json!({ "ids": [] })).await;
    assert_eq!(ada.get("/notifications").await["unread"], 0);

    // Only the author edits or deletes a comment.
    let comment_id = comment["id"].as_str().unwrap();
    assert_eq!(
        ada.status(Method::PATCH, &format!("/comments/{comment_id}"), Some(json!({ "body": "no" })))
            .await,
        403
    );
    let edited = bob
        .patch(&format!("/comments/{comment_id}"), json!({ "body": "How about Overbuilt?" }))
        .await;
    assert!(edited["edited_at"].is_string());
    assert_eq!(array(&ada.get(&format!("/tasks/{task_id}/comments")).await, "comments").len(), 1);
    assert_eq!(ada.get(&format!("/tasks/{task_id}")).await["task"]["comment_count"], 1);
    assert_eq!(bob.status(Method::DELETE, &format!("/comments/{comment_id}"), None).await, 200);
}

#[tokio::test]
async fn attention_ranks_what_is_pressing_and_hides_snoozed_tasks() {
    let world = World::new().await;
    let ada = world.person("Ada").await;
    let today = "2027-03-10";
    for (title, due, priority) in [
        ("Overdue", Some("2027-03-09"), "none"),
        ("Due today", Some(today), "none"),
        ("Due soon", Some("2027-03-12"), "none"),
        ("Someday", Some("2027-06-01"), "none"),
        ("Urgent", None, "urgent"),
    ] {
        ada.task(json!({ "title": title, "due_date": due, "priority": priority, "tags": [], "links": [] }))
            .await;
    }
    let snoozed = ada
        .task(json!({ "title": "Snoozed", "due_date": "2027-03-01", "tags": [], "links": [] }))
        .await;
    ada.patch(
        &format!("/tasks/{}", snoozed["id"].as_str().unwrap()),
        json!({ "snoozed_until": "2099-01-01T00:00:00Z" }),
    )
    .await;

    let attention = ada.get(&format!("/attention?today={today}")).await;
    let items: Vec<(&str, &str)> = attention["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| (item["task"]["title"].as_str().unwrap(), item["reasons"][0].as_str().unwrap()))
        .collect();
    assert_eq!(
        items,
        [
            ("Overdue", "overdue"),
            ("Due today", "due_today"),
            ("Urgent", "urgent"),
            ("Due soon", "due_soon")
        ]
    );
}

#[tokio::test]
async fn reminders_notify_and_email_when_due() {
    let world = World::new().await;
    let ada = world.person("Ada").await;
    let task = ada
        .task(json!({ "title": "Call the bank", "reminder_at": "2020-01-01T09:00:00Z", "tags": [], "links": [] }))
        .await;

    let mut reminded = false;
    for _ in 0..50 {
        let notifications = ada.get("/notifications").await;
        if array(&notifications, "notifications").iter().any(|n| n["kind"] == "reminder") {
            reminded = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(reminded, "the reminder never went out");
    assert!(sent_to(&ada.email).iter().any(|mail| mail.subject == "Reminder: “Call the bank”"));
    let attention = ada.get("/attention").await;
    assert!(array(&attention["items"][0], "reasons").contains(&json!("reminder")));

    // A new time sends it again later, not now.
    ada.patch(
        &format!("/tasks/{}", task["id"].as_str().unwrap()),
        json!({ "reminder_at": "2099-01-01T09:00:00Z" }),
    )
    .await;
    let attention = ada.get("/attention").await;
    assert!(array(&attention, "items").is_empty());
}

#[tokio::test]
async fn api_tokens_are_held_to_their_policies() {
    let world = World::new().await;
    let ada = world.person("Ada").await;
    let (launch, private) = (ada.project("Launch").await, ada.project("Private").await);
    ada.task(json!({ "project_id": launch, "title": "Public plan", "tags": [], "links": [] }))
        .await;
    let secret_task = ada
        .task(json!({ "project_id": private, "title": "Secret plan", "tags": [], "links": [] }))
        .await;

    let token = ada
        .token(json!([{ "permissions": ["tasks.projects.read", "tasks.tasks.read"], "resources": [format!("tasks.project:{launch}")] }]))
        .await;
    let as_token = |method: Method, path: &str| {
        TestApp::client()
            .request(method, format!("{}/tasks/v1{path}", world.tasks.base_url))
            .bearer_auth(&token)
    };

    let projects: Value = as_token(Method::GET, "/projects").send().await.unwrap().json().await.unwrap();
    assert_eq!(ids(&projects, "projects"), std::slice::from_ref(&launch));
    let tasks: Value = as_token(Method::GET, "/tasks").send().await.unwrap().json().await.unwrap();
    assert_eq!(titles(&tasks), ["Public plan"]);
    let secret = format!("/tasks/{}", secret_task["id"].as_str().unwrap());
    assert_eq!(as_token(Method::GET, &secret).send().await.unwrap().status(), 403);

    // Read-only: no edits, no new projects.
    let create = as_token(Method::POST, "/tasks").json(&json!({ "project_id": launch, "title": "Nope", "tags": [], "links": [] }));
    assert_eq!(create.send().await.unwrap().status(), 403);
    assert_eq!(
        as_token(Method::POST, "/projects")
            .json(&json!({ "name": "Nope" }))
            .send()
            .await
            .unwrap()
            .status(),
        403
    );
}

async fn mcp(world: &World, token: Option<&str>, message: Value) -> Response {
    let request = TestApp::client().post(world.tasks.url("/tasks/v1/mcp")).json(&message);
    match token {
        Some(token) => request.bearer_auth(token),
        None => request,
    }
    .send()
    .await
    .unwrap()
}

#[tokio::test]
async fn mcp_clients_are_sent_to_sign_in() {
    let world = World::new().await;
    let response = mcp(
        &world,
        None,
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }),
    )
    .await;
    assert_eq!(response.status(), 401);
    let challenge = response.headers()["www-authenticate"].to_str().unwrap().to_owned();
    assert!(
        challenge.contains("resource_metadata=") && challenge.contains("/.well-known/oauth-protected-resource/tasks/v1/mcp"),
        "{challenge}"
    );

    let metadata: Value = TestApp::client()
        .get(world.tasks.url("/.well-known/oauth-protected-resource/tasks/v1/mcp"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(metadata["resource"].as_str().unwrap().ends_with("/tasks/v1/mcp"));
    assert_eq!(array(&metadata, "authorization_servers").len(), 1);
}

#[tokio::test]
async fn mcp_tools_work_as_the_token_allows() {
    let world = World::new().await;
    let ada = world.person("Ada").await;
    let token = ada
        .token(json!([{ "permissions": ["tasks.projects.read", "tasks.tasks.read", "tasks.tasks.edit", "tasks.comments.read", "tasks.comments.edit"], "resources": ["*"] }]))
        .await;
    let call = |id: i64, method: &str, params: Value| json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });

    let init: Value = mcp(
        &world,
        Some(&token),
        call(
            1,
            "initialize",
            json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "test", "version": "1" } }),
        ),
    )
    .await
    .json()
    .await
    .unwrap();
    assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(init["result"]["serverInfo"]["name"], "overbuilt-tasks");
    let initialized = mcp(
        &world,
        Some(&token),
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
    )
    .await;
    assert_eq!(initialized.status(), 202);

    let tools: Value = mcp(&world, Some(&token), call(2, "tools/list", json!({})))
        .await
        .json()
        .await
        .unwrap();
    let names: Vec<&str> = array(&tools["result"], "tools")
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    for expected in [
        "what_needs_attention",
        "list_projects",
        "list_tasks",
        "get_task",
        "create_task",
        "update_task",
        "complete_task",
        "add_comment",
    ] {
        assert!(names.contains(&expected), "{expected} missing from {names:?}");
    }

    let created: Value = mcp(
        &world,
        Some(&token),
        call(
            3,
            "tools/call",
            json!({ "name": "create_task", "arguments": { "title": "From the agent", "priority": "urgent" } }),
        ),
    )
    .await
    .json()
    .await
    .unwrap();
    assert_eq!(created["result"]["isError"], false);
    let task_id = created["result"]["structuredContent"]["id"].as_str().unwrap().to_owned();
    // It's a real task, the user's own.
    assert_eq!(titles(&ada.get("/tasks").await), ["From the agent"]);

    let commented: Value = mcp(
        &world,
        Some(&token),
        call(
            4,
            "tools/call",
            json!({ "name": "add_comment", "arguments": { "task_id": task_id, "body": "On it." } }),
        ),
    )
    .await
    .json()
    .await
    .unwrap();
    assert_eq!(commented["result"]["structuredContent"]["author"]["display_name"], "Ada");

    let done: Value = mcp(
        &world,
        Some(&token),
        call(
            5,
            "tools/call",
            json!({ "name": "complete_task", "arguments": { "task_id": task_id } }),
        ),
    )
    .await
    .json()
    .await
    .unwrap();
    assert_eq!(done["result"]["structuredContent"]["status"], "done");

    // What the token can't do comes back as a tool error the model can read.
    let denied: Value = mcp(
        &world,
        Some(&token),
        call(
            6,
            "tools/call",
            json!({ "name": "create_project", "arguments": { "name": "Nope" } }),
        ),
    )
    .await
    .json()
    .await
    .unwrap();
    assert_eq!(denied["result"]["isError"], true);
    let unknown: Value = mcp(
        &world,
        Some(&token),
        call(7, "tools/call", json!({ "name": "fly", "arguments": {} })),
    )
    .await
    .json()
    .await
    .unwrap();
    assert_eq!(unknown["error"]["code"], -32602);
    let bad: Value = mcp(
        &world,
        Some(&token),
        call(8, "tools/call", json!({ "name": "get_task", "arguments": { "nope": 1 } })),
    )
    .await
    .json()
    .await
    .unwrap();
    assert_eq!(bad["error"]["code"], -32602);
}

#[tokio::test]
async fn files_are_private_to_people_who_can_see_the_task() {
    let world = World::new().await;
    let (ada, bob, eve) = (world.person("Ada").await, world.person("Bob").await, world.person("Eve").await);
    let project = ada.project("Launch").await;
    let task = ada
        .task(json!({ "project_id": project, "title": "Mockups", "tags": [], "links": [] }))
        .await;
    let task_id = task["id"].as_str().unwrap().to_owned();
    let png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\x08\x06\0\0\0\x1f\x15\xc4\x89".to_vec();
    let send = |request: RequestBuilder, body: Vec<u8>| async move { request.body(body).send().await.unwrap() };
    let upload_path = format!("/uploads?task_id={task_id}");

    // Ada adds an image to her task.
    let response = send(ada.request(Method::POST, &upload_path), png.clone()).await;
    assert_eq!(response.status(), 201);
    let uploaded: Value = response.json().await.unwrap();
    assert_eq!(uploaded["content_type"], "image/png");
    let url = uploaded["url"].as_str().unwrap();
    let path = &url[url.find("/tasks/v1").unwrap() + "/tasks/v1".len()..];
    assert!(path.starts_with("/uploads/"), "{url}");

    // She sees it; so does Bob once he's in the project. Eve and strangers don't.
    let seen = ada.call(Method::GET, path, None).await;
    assert_eq!(seen.status(), 200);
    assert_eq!(seen.headers()["content-type"], "image/png");
    assert!(seen.headers()["cache-control"].to_str().unwrap().starts_with("private"));
    assert_eq!(seen.bytes().await.unwrap().to_vec(), png);
    assert_eq!(bob.status(Method::GET, path, None).await, 404);
    let invitation = ada
        .post(&format!("/projects/{project}/invitations"), json!({ "email": bob.email }))
        .await;
    bob.post(&format!("/invitations/{}/accept", invitation["id"].as_str().unwrap()), json!({}))
        .await;
    assert_eq!(bob.status(Method::GET, path, None).await, 200);
    assert_eq!(eve.status(Method::GET, path, None).await, 404);
    assert_eq!(
        TestApp::client()
            .get(world.tasks.url(&format!("/tasks/v1{path}")))
            .send()
            .await
            .unwrap()
            .status(),
        401
    );

    // Eve can't add files to Ada's task. Any file can be added, but only images
    // show inline: the rest download, sandboxed. Read-only tokens can't upload.
    assert_eq!(send(eve.request(Method::POST, &upload_path), png.clone()).await.status(), 404);
    let html = ada
        .request(Method::POST, &format!("{upload_path}&name=page.html"))
        .header("content-type", "text/html");
    let html: Value = send(html, b"<script>alert(1)</script>".to_vec()).await.json().await.unwrap();
    assert_eq!(html["image"], false);
    assert_eq!(html["name"], "page.html");
    let html_url = html["url"].as_str().unwrap();
    let html_path = &html_url[html_url.find("/tasks/v1").unwrap() + "/tasks/v1".len()..];
    let got = ada.call(Method::GET, html_path, None).await;
    assert_eq!(got.headers()["content-type"], "application/octet-stream");
    assert!(
        got.headers()["content-disposition"]
            .to_str()
            .unwrap()
            .starts_with("attachment; filename=\"page.html\"")
    );
    assert!(got.headers()["content-security-policy"].to_str().unwrap().contains("sandbox"));
    assert_eq!(send(ada.request(Method::POST, &upload_path), Vec::new()).await.status(), 400);
    let reader = ada
        .token(json!([{ "permissions": ["tasks.projects.read", "tasks.tasks.read"], "resources": ["*"] }]))
        .await;
    let read_only = TestApp::client()
        .post(world.tasks.url(&format!("/tasks/v1{upload_path}")))
        .bearer_auth(&reader);
    assert_eq!(send(read_only, png.clone()).await.status(), 403);
    // …though a read-only token may see it.
    let as_reader = TestApp::client()
        .get(world.tasks.url(&format!("/tasks/v1{path}")))
        .bearer_auth(&reader);
    assert_eq!(as_reader.send().await.unwrap().status(), 200);

    // Agents add images too, and get Markdown to use.
    let writer = ada
        .token(json!([{ "permissions": ["tasks.tasks.read", "tasks.tasks.edit"], "resources": ["*"] }]))
        .await;
    let encoded = format!("data:image/png;base64,{}", base64_encode(&png));
    let result = mcp_tool(
        &world,
        &writer,
        "upload_file",
        json!({ "task_id": task_id, "name": "A [dot].png", "data_base64": encoded }),
    )
    .await;
    let markdown = result["markdown"].as_str().unwrap();
    assert!(
        markdown.starts_with("![A dot.png](") && markdown.contains("/tasks/v1/uploads/"),
        "{markdown}"
    );
    let pdf = mcp_tool(
        &world,
        &writer,
        "upload_file",
        json!({ "task_id": task_id, "name": "plan.pdf", "data_base64": format!("data:application/pdf;base64,{}", base64_encode(b"%PDF-1.7")) }),
    )
    .await;
    assert_eq!(pdf["content_type"], "application/pdf");
    assert!(pdf["markdown"].as_str().unwrap().starts_with("[plan.pdf]("));
}

#[tokio::test]
async fn unused_files_are_deleted() {
    // A short grace period and frequent sweeps, in a store of its own.
    let dir = std::env::temp_dir().join(format!("overbuilt-uploads-{}", uuid()));
    let world = World::with(&[
        ("UPLOADS_DIR", dir.display().to_string()),
        ("UPLOAD_KEEP_UNUSED_MS", "1500".into()),
        ("UPLOAD_SWEEP_INTERVAL_MS", "100".into()),
    ])
    .await;
    let ada = world.person("Ada").await;
    let project = ada.project("Launch").await;
    let new_task = |title: &str| ada.task(json!({ "project_id": project, "title": title, "tags": [], "links": [] }));
    let (kept, doomed) = (new_task("Mockups").await, new_task("Scrapped").await);
    let (kept, doomed) = (kept["id"].as_str().unwrap().to_owned(), doomed["id"].as_str().unwrap().to_owned());
    let upload = |task: String, name: &'static str| {
        let request = ada.request(Method::POST, &format!("/uploads?task_id={task}&name={name}"));
        async move {
            let uploaded: Value = request.body(name.as_bytes().to_vec()).send().await.unwrap().json().await.unwrap();
            let url = uploaded["url"].as_str().unwrap();
            let path = url[url.find("/tasks/v1").unwrap() + "/tasks/v1".len()..].to_owned();
            (uploaded["markdown"].as_str().unwrap().to_owned(), path)
        }
    };
    let (in_notes, in_notes_path) = upload(kept.clone(), "notes.txt").await;
    let (in_comment, in_comment_path) = upload(kept.clone(), "comment.txt").await;
    let (_, never_used_path) = upload(kept.clone(), "draft.txt").await;
    let (undone, undone_path) = upload(kept.clone(), "undone.txt").await;
    let (on_deleted, _) = upload(doomed.clone(), "deleted.txt").await;
    let files = || std::fs::read_dir(dir.join("uploads")).map_or(0, Iterator::count);
    assert_eq!(files(), 5);

    ada.patch(&format!("/tasks/{kept}"), json!({ "notes": format!("{in_notes}\n{undone}") }))
        .await;
    ada.post(&format!("/tasks/{kept}/comments"), json!({ "body": in_comment })).await;
    ada.patch(&format!("/tasks/{doomed}"), json!({ "notes": on_deleted })).await;
    assert_eq!(ada.status(Method::DELETE, &format!("/tasks/{doomed}"), None).await, 200);
    // Removed, then put back (an undo) well within the grace period.
    tokio::time::sleep(Duration::from_millis(300)).await;
    ada.patch(&format!("/tasks/{kept}"), json!({ "notes": in_notes })).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    ada.patch(&format!("/tasks/{kept}"), json!({ "notes": format!("{in_notes}\n{undone}") }))
        .await;

    tokio::time::sleep(Duration::from_millis(2500)).await;
    for path in [&in_notes_path, &in_comment_path, &undone_path] {
        assert_eq!(ada.status(Method::GET, path, None).await, 200, "{path}");
    }
    assert_eq!(ada.status(Method::GET, &never_used_path, None).await, 404);
    assert_eq!(files(), 3);
    let _ = std::fs::remove_dir_all(dir);
}

fn base64_encode(data: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    data.chunks(3)
        .flat_map(|chunk| {
            let bits = chunk
                .iter()
                .enumerate()
                .fold(0u32, |bits, (i, byte)| bits | u32::from(*byte) << (16 - 8 * i));
            (0..4).map(move |i| {
                if i <= chunk.len() {
                    ALPHABET[(bits >> (18 - 6 * i) & 63) as usize] as char
                } else {
                    '='
                }
            })
        })
        .collect()
}

/// Calls an MCP tool as the token's owner, expecting it to succeed.
async fn mcp_tool(world: &World, token: &str, name: &str, arguments: Value) -> Value {
    let message = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": arguments } });
    let answer: Value = mcp(world, Some(token), message).await.json().await.unwrap();
    assert_eq!(answer["result"]["isError"], false, "{name}: {answer}");
    answer["result"]["structuredContent"].clone()
}

#[tokio::test]
async fn mcp_does_what_the_app_does_with_projects_comments_and_notifications() {
    let world = World::new().await;
    let (ada, bob) = (world.person("Ada").await, world.person("Bob").await);
    let everything = json!([{ "permissions": [
        "tasks.projects.read", "tasks.projects.edit", "tasks.tasks.read", "tasks.tasks.edit", "tasks.comments.read", "tasks.comments.edit"
    ], "resources": ["*"] }]);
    let (ada_token, bob_token) = (ada.token(everything.clone()).await, bob.token(everything).await);
    let (a, b) = (
        |name, arguments| mcp_tool(&world, &ada_token, name, arguments),
        |name, arguments| mcp_tool(&world, &bob_token, name, arguments),
    );

    // Projects: create, edit, invite; Bob sees and accepts the invitation.
    let project = a("create_project", json!({ "name": "Launch" })).await;
    let project_id = project["id"].as_str().unwrap().to_owned();
    let updated = a(
        "update_project",
        json!({ "project_id": project_id, "name": "Big launch", "color": "teal" }),
    )
    .await;
    assert_eq!(
        (updated["name"].as_str(), updated["color"].as_str()),
        (Some("Big launch"), Some("teal"))
    );
    let detail = a("invite_to_project", json!({ "project_id": project_id, "email": bob.email })).await;
    assert_eq!(array(&detail, "invitations").len(), 1);
    let invitations = b("list_invitations", json!({})).await;
    let invitation_id = array(&invitations, "projects")[0]["id"].as_str().unwrap().to_owned();
    assert!(array(&invitations, "workspaces").is_empty());
    let joined = b("accept_invitation", json!({ "invitation_id": invitation_id, "kind": "project" })).await;
    assert_eq!(joined["project"]["id"], project_id);

    // Members carry the ids that assignee_id takes; assigning notifies Bob.
    let detail = a("get_project", json!({ "project_id": project_id })).await;
    let bob_id = array(&detail, "members")
        .iter()
        .find(|member| member["person"]["display_name"] == "Bob")
        .unwrap()["person"]["id"]
        .clone();
    let task = a(
        "create_task",
        json!({ "project_id": project_id, "title": "Write copy", "assignee_id": bob_id }),
    )
    .await;
    let task_id = task["id"].as_str().unwrap().to_owned();
    let notifications = b("list_notifications", json!({})).await;
    assert_eq!(notifications["unread"], 1, "{notifications}");
    let notification_id = array(&notifications, "notifications")[0]["id"].clone();
    b("mark_notifications_read", json!({ "notification_ids": [notification_id] })).await;
    assert_eq!(b("list_notifications", json!({})).await["unread"], 0);

    // Comments: add, edit, delete; activity records what happened.
    let comment = a("add_comment", json!({ "task_id": task_id, "body": "First draft" })).await;
    let comment_id = comment["id"].as_str().unwrap().to_owned();
    let edited = a("edit_comment", json!({ "comment_id": comment_id, "body": "**Final** draft" })).await;
    assert_eq!(edited["body"], "**Final** draft");
    a("delete_comment", json!({ "comment_id": comment_id })).await;
    let task_detail = a("get_task", json!({ "task_id": task_id })).await;
    assert!(array(&task_detail, "comments").is_empty());
    let activity = a("get_activity", json!({ "task_id": task_id })).await;
    assert!(!array(&activity, "activity").is_empty());
    let activity = a("get_activity", json!({ "project_id": project_id })).await;
    assert!(!array(&activity, "activity").is_empty());

    // Removing Bob; archiving the project.
    a("remove_project_member", json!({ "project_id": project_id, "user_id": bob_id })).await;
    assert_eq!(
        array(&a("get_project", json!({ "project_id": project_id })).await, "members").len(),
        1
    );
    let archived = a("update_project", json!({ "project_id": project_id, "archived": true })).await;
    assert_eq!(archived["archived"], true, "{archived}");
}

#[tokio::test]
async fn mcp_manages_workspaces_and_their_members() {
    let world = World::new().await;
    let (ada, bob) = (world.person("Ada").await, world.person("Bob").await);
    let token = ada
        .token(json!([{ "permissions": ["tasks.projects.read", "tasks.projects.edit", "tasks.tasks.read", "tasks.tasks.edit"], "resources": ["*"] }]))
        .await;
    let tool = |name: &str, arguments: Value| {
        let message = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": arguments } });
        let world = &world;
        let token = token.clone();
        async move {
            let answer: Value = mcp(world, Some(&token), message).await.json().await.unwrap();
            assert_eq!(answer["result"]["isError"], false, "{answer}");
            answer["result"]["structuredContent"].clone()
        }
    };

    let workspace = tool("create_workspace", json!({ "name": "Studio" })).await;
    let workspace_id = workspace["id"].as_str().unwrap().to_owned();
    let renamed = tool("rename_workspace", json!({ "workspace_id": workspace_id, "name": "The Studio" })).await;
    assert_eq!(renamed["name"], "The Studio");

    // An invitation is emailed and shows as pending.
    let detail = tool("invite_to_workspace", json!({ "workspace_id": workspace_id, "email": bob.email })).await;
    let pending = array(&detail, "invitations");
    assert_eq!(pending.len(), 1);
    assert!(
        sent_to(&bob.email)
            .iter()
            .any(|mail| mail.subject.contains("invited you to “The Studio”"))
    );

    // Resending works through a tool too, but not twice in a minute.
    let lost = tool(
        "invite_to_workspace",
        json!({ "workspace_id": workspace_id, "email": "sam@nowhere.invalid" }),
    )
    .await;
    let lost = array(&lost, "invitations")[1].clone();
    assert_eq!(lost["email_failed"], true);
    let lost = json!({ "workspace_id": workspace_id, "invitation_id": lost["id"] });
    let detail = tool("resend_workspace_invitation", lost.clone()).await;
    assert_eq!(array(&detail, "invitations")[1]["email_failed"], true);
    tool("cancel_workspace_invitation", lost).await;

    // Cancelling withdraws it; inviting again and accepting makes Bob a member.
    tool(
        "cancel_workspace_invitation",
        json!({ "workspace_id": workspace_id, "invitation_id": pending[0]["id"] }),
    )
    .await;
    let detail = tool("get_workspace", json!({ "workspace_id": workspace_id })).await;
    assert!(array(&detail, "invitations").is_empty());
    let detail = tool("invite_to_workspace", json!({ "workspace_id": workspace_id, "email": bob.email })).await;
    let invitation_id = array(&detail, "invitations")[0]["id"].as_str().unwrap().to_owned();
    bob.post(&format!("/workspace-invitations/{invitation_id}/accept"), json!({})).await;
    let detail = tool("get_workspace", json!({ "workspace_id": workspace_id })).await;
    let members: Vec<&str> = array(&detail, "members")
        .iter()
        .map(|member| member["person"]["display_name"].as_str().unwrap())
        .collect();
    assert_eq!(members.len(), 2);
    assert!(members.contains(&"Bob"), "{members:?}");

    // Removing him takes him out again.
    let bob_id = array(&detail, "members")
        .iter()
        .find(|member| member["person"]["display_name"] == "Bob")
        .unwrap()["person"]["id"]
        .clone();
    tool(
        "remove_workspace_member",
        json!({ "workspace_id": workspace_id, "user_id": bob_id }),
    )
    .await;
    let detail = tool("get_workspace", json!({ "workspace_id": workspace_id })).await;
    assert_eq!(array(&detail, "members").len(), 1);

    // Deleting the workspace keeps its projects, at the top level; deleting a project removes it.
    let project = tool("create_project", json!({ "name": "Brand", "workspace_id": workspace_id })).await;
    let project_id = project["id"].as_str().unwrap().to_owned();
    tool("delete_workspace", json!({ "workspace_id": workspace_id })).await;
    assert!(array(&tool("list_workspaces", json!({})).await, "workspaces").is_empty());
    let projects = tool("list_projects", json!({})).await;
    let brand = array(&projects, "projects")
        .iter()
        .find(|p| p["id"] == project_id)
        .cloned()
        .unwrap();
    assert!(brand["workspace_id"].is_null(), "{brand}");
    tool("delete_project", json!({ "project_id": project_id })).await;
    let projects = tool("list_projects", json!({})).await;
    assert!(!array(&projects, "projects").iter().any(|p| p["id"] == project_id));
}

/// Calls an MCP tool that must be refused, and returns why.
async fn mcp_refused(world: &World, token: &str, name: &str, arguments: Value) -> String {
    let message = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": arguments } });
    let answer: Value = mcp(world, Some(token), message).await.json().await.unwrap();
    assert_eq!(answer["result"]["isError"], true, "{name}: {answer}");
    answer["result"]["structuredContent"]["error"].as_str().unwrap().to_owned()
}

const WORK_ON_TASKS: [&str; 4] = ["tasks.tasks.read", "tasks.tasks.edit", "tasks.comments.read", "tasks.comments.edit"];

#[tokio::test]
async fn one_app_at_a_time_works_on_a_claimed_task() {
    let world = World::new().await;
    let ada = world.person("Ada").await;
    // Two windows of the same app are one credential; only the claim id tells them apart.
    let token = ada.token(json!([{ "permissions": WORK_ON_TASKS, "resources": ["*"] }])).await;
    let task = ada.task(json!({ "title": "Fix the build", "tags": [], "links": [] })).await;
    let id = task["id"].as_str().unwrap();
    assert!(task.get("claim").is_none_or(Value::is_null));

    let claimed = mcp_tool(&world, &token, "claim_task", json!({ "task_id": id })).await;
    let claim = claimed["claim_id"].as_str().unwrap();
    assert_eq!(claimed["task"]["status"], "in_progress");
    assert_eq!(claimed["task"]["claim"]["app"], "test");
    assert_eq!(claimed["task"]["claim"]["person"]["display_name"], "Ada");

    // Without the claim: no second claim, no changes. The refusal says who has it.
    let refused = mcp_refused(&world, &token, "claim_task", json!({ "task_id": id })).await;
    assert!(refused.contains("test (for Ada) has claimed this task until"), "{refused}");
    for (tool, arguments) in [
        ("update_task", json!({ "task_id": id, "title": "Mine now" })),
        ("update_task", json!({ "task_id": id, "tags": ["mine"] })),
        ("complete_task", json!({ "task_id": id })),
        ("delete_task", json!({ "task_id": id })),
        (
            "complete_task",
            json!({ "task_id": id, "claim_id": "01a29581-5f46-73fd-a55a-a58ee86bd8e6" }),
        ),
    ] {
        let refused = mcp_refused(&world, &token, tool, arguments).await;
        assert!(refused.contains("has claimed this task"), "{tool}: {refused}");
    }
    let over_http = TestApp::client()
        .patch(world.tasks.url(&format!("/tasks/v1/tasks/{id}")))
        .bearer_auth(&token)
        .json(&json!({ "title": "Mine now" }));
    assert_eq!(over_http.send().await.unwrap().status(), 409);

    // Reading and commenting stay open, and never show the claim's id.
    mcp_tool(&world, &token, "add_comment", json!({ "task_id": id, "body": "Need a hand?" })).await;
    let seen = mcp_tool(&world, &token, "get_task", json!({ "task_id": id })).await;
    assert_eq!(seen["task"]["title"], "Fix the build");
    assert!(!seen.to_string().contains(claim));

    // With it, everything works, in one call too, and completing ends the claim.
    let done = mcp_tool(
        &world,
        &token,
        "update_task",
        json!({ "task_id": id, "claim_id": claim, "tags": ["ci"], "links": [{ "url": "https://overbuilt.sh" }], "status": "done" }),
    )
    .await;
    assert_eq!((done["status"].as_str(), &done["tags"]), (Some("done"), &json!(["ci"])));
    assert!(done.get("claim").is_none_or(Value::is_null));
    let refused = mcp_refused(
        &world,
        &token,
        "update_task",
        json!({ "task_id": id, "claim_id": claim, "title": "More" }),
    )
    .await;
    assert!(refused.contains("the claim has ended: the task is done"), "{refused}");
    let refused = mcp_refused(&world, &token, "claim_task", json!({ "task_id": id })).await;
    assert!(refused.contains("already done"), "{refused}");
}

#[tokio::test]
async fn only_one_of_many_claims_wins() {
    let world = World::new().await;
    let ada = world.person("Ada").await;
    let token = ada.token(json!([{ "permissions": WORK_ON_TASKS, "resources": ["*"] }])).await;
    let task = ada.task(json!({ "title": "Popular", "tags": [], "links": [] })).await;
    let url = world.tasks.url(&format!("/tasks/v1/tasks/{}/claim", task["id"].as_str().unwrap()));
    let attempts = (0..20).map(|_| {
        let request = TestApp::client().post(&url).bearer_auth(&token).json(&json!({}));
        tokio::spawn(async move { request.send().await.unwrap().status().as_u16() })
    });
    let mut statuses = Vec::new();
    for attempt in attempts.collect::<Vec<_>>() {
        statuses.push(attempt.await.unwrap());
    }
    statuses.sort_unstable();
    assert_eq!(statuses[0], 200);
    assert!(statuses[1..].iter().all(|status| *status == 409), "{statuses:?}");
}

#[tokio::test]
async fn claims_are_renewed_released_and_overridden() {
    let world = World::new().await;
    let ada = world.person("Ada").await;
    let token = ada.token(json!([{ "permissions": WORK_ON_TASKS, "resources": ["*"] }])).await;
    let task = ada.task(json!({ "title": "Long build", "tags": [], "links": [] })).await;
    let id = task["id"].as_str().unwrap();
    let path = format!("/tasks/{id}/claim");
    let minutes_left = |value: &Value| {
        let at = chrono::DateTime::parse_from_rfc3339(value.as_str().unwrap()).unwrap();
        (at.timestamp() - chrono::Utc::now().timestamp() + 30) / 60
    };

    // Up to six hours, and using the claim never shortens it.
    let too_long = json!({ "task_id": id, "minutes": 361 });
    assert!(mcp_refused(&world, &token, "claim_task", too_long).await.contains("6 hours"));
    let claimed = mcp_tool(&world, &token, "claim_task", json!({ "task_id": id })).await;
    let claim = claimed["claim_id"].as_str().unwrap().to_owned();
    assert_eq!(minutes_left(&claimed["expires_at"]), 15);
    let extended = mcp_tool(
        &world,
        &token,
        "claim_task",
        json!({ "task_id": id, "claim_id": claim, "minutes": 360 }),
    )
    .await;
    assert_eq!(
        (extended["claim_id"].as_str(), minutes_left(&extended["expires_at"])),
        (Some(claim.as_str()), 360)
    );
    mcp_tool(
        &world,
        &token,
        "add_comment",
        json!({ "task_id": id, "claim_id": claim, "body": "Building" }),
    )
    .await;
    assert_eq!(
        minutes_left(&ada.get(&format!("/tasks/{id}")).await["task"]["claim"]["expires_at"]),
        360
    );

    // Released, it's to do again, and the next one can have it.
    let released = mcp_tool(&world, &token, "release_task", json!({ "task_id": id, "claim_id": claim })).await;
    assert_eq!(released["status"], "todo");
    assert!(released.get("claim").is_none_or(Value::is_null));
    let claimed = mcp_tool(&world, &token, "claim_task", json!({ "task_id": id })).await;
    let claim = claimed["claim_id"].as_str().unwrap().to_owned();

    // People aren't held to claims, don't make them, and can end them.
    let renamed = ada.patch(&format!("/tasks/{id}"), json!({ "title": "Longer build" })).await;
    assert_eq!(renamed["claim"]["app"], "test");
    assert_eq!(ada.status(Method::POST, &path, Some(json!({}))).await, 400);
    let taken = ada.ok(Method::DELETE, &path, None).await;
    assert_eq!(taken["status"], "todo");
    let refused = mcp_refused(&world, &token, "complete_task", json!({ "task_id": id, "claim_id": claim })).await;
    assert!(refused.contains("this claim has ended"), "{refused}");
    let activity = ada.get(&format!("/tasks/{id}/activity")).await;
    let summaries: Vec<&str> = array(&activity, "activity")
        .iter()
        .map(|entry| entry["summary"].as_str().unwrap())
        .collect();
    assert!(summaries.contains(&"started “Long build” with test"), "{summaries:?}");
    assert!(summaries.contains(&"took “Longer build” back from test"), "{summaries:?}");

    // A read-only token can't claim.
    let reader = ada
        .token(json!([{ "permissions": ["tasks.tasks.read"], "resources": ["*"] }]))
        .await;
    mcp_refused(&world, &reader, "claim_task", json!({ "task_id": id })).await;
}

#[tokio::test]
async fn a_claim_that_ran_out_is_free_to_take() {
    let world = World::new().await;
    let ada = world.person("Ada").await;
    let token = ada.token(json!([{ "permissions": WORK_ON_TASKS, "resources": ["*"] }])).await;
    let expire = async |id: &str| {
        sqlx::query("UPDATE tasks SET claim_expires_at = now() - interval '1 second' WHERE id = $1::uuid")
            .bind(id)
            .execute(&world.tasks.db.pool)
            .await
            .unwrap();
    };
    let parent = ada.task(json!({ "title": "Release", "tags": [], "links": [] })).await;
    let parent = parent["id"].as_str().unwrap();
    let task = ada
        .task(json!({ "parent_id": parent, "title": "Changelog", "tags": [], "links": [] }))
        .await;
    let id = task["id"].as_str().unwrap();
    let first = mcp_tool(&world, &token, "claim_task", json!({ "task_id": id })).await["claim_id"].clone();

    // Deleting the parent would take the claimed subtask with it.
    let refused = mcp_refused(&world, &token, "delete_task", json!({ "task_id": parent })).await;
    assert!(refused.contains("one of its subtasks"), "{refused}");

    // Run out but not taken: gone from view, and its holder can pick up again.
    expire(id).await;
    let seen = ada.get(&format!("/tasks/{id}")).await;
    assert!(seen["task"].get("claim").is_none_or(Value::is_null));
    mcp_tool(
        &world,
        &token,
        "update_task",
        json!({ "task_id": id, "claim_id": first, "priority": "high" }),
    )
    .await;
    mcp_refused(&world, &token, "claim_task", json!({ "task_id": id })).await;

    // Run out and taken: the first holder is told, and can't change it.
    expire(id).await;
    let second = mcp_tool(&world, &token, "claim_task", json!({ "task_id": id })).await["claim_id"].clone();
    let refused = mcp_refused(&world, &token, "complete_task", json!({ "task_id": id, "claim_id": first })).await;
    assert!(refused.starts_with("your claim has ended, and test (for Ada)"), "{refused}");
    // Claiming is still what started it, so releasing puts it back.
    let released = mcp_tool(&world, &token, "release_task", json!({ "task_id": id, "claim_id": second })).await;
    assert_eq!(released["status"], "todo");
}

#[tokio::test]
async fn a_claim_can_last_until_the_task_is_done() {
    let world = World::new().await;
    let ada = world.person("Ada").await;
    let token = ada.token(json!([{ "permissions": WORK_ON_TASKS, "resources": ["*"] }])).await;
    let parent = ada.task(json!({ "title": "Rewrite", "tags": [], "links": [] })).await;
    let parent = parent["id"].as_str().unwrap();
    let task = ada
        .task(json!({ "parent_id": parent, "title": "Port it", "tags": [], "links": [] }))
        .await;
    let id = task["id"].as_str().unwrap();
    let open_ended = |value: &Value| value.get("expires_at").is_none_or(Value::is_null);

    let both = json!({ "task_id": id, "minutes": 5, "until_done": true });
    assert!(mcp_refused(&world, &token, "claim_task", both).await.contains("not both"));
    let claimed = mcp_tool(&world, &token, "claim_task", json!({ "task_id": id, "until_done": true })).await;
    let claim = claimed["claim_id"].as_str().unwrap();
    assert!(open_ended(&claimed) && open_ended(&claimed["task"]["claim"]));
    assert_eq!(claimed["task"]["claim"]["app"], "test");

    // Nobody else gets in, however it's tried.
    for (tool, arguments) in [
        ("claim_task", json!({ "task_id": id })),
        ("update_task", json!({ "task_id": id, "title": "Mine" })),
        ("complete_task", json!({ "task_id": id })),
    ] {
        let refused = mcp_refused(&world, &token, tool, arguments).await;
        assert!(refused.contains("until it's done, with no time limit"), "{tool}: {refused}");
    }
    let refused = mcp_refused(&world, &token, "delete_task", json!({ "task_id": parent })).await;
    assert!(refused.contains("one of its subtasks"), "{refused}");

    // Using it doesn't give it an end; asking for one does, and back again.
    let used = mcp_tool(
        &world,
        &token,
        "update_task",
        json!({ "task_id": id, "claim_id": claim, "priority": "high" }),
    )
    .await;
    assert!(used["claim"].is_object() && open_ended(&used["claim"]));
    mcp_tool(
        &world,
        &token,
        "add_comment",
        json!({ "task_id": id, "claim_id": claim, "body": "Halfway" }),
    )
    .await;
    let limited = mcp_tool(
        &world,
        &token,
        "claim_task",
        json!({ "task_id": id, "claim_id": claim, "minutes": 30 }),
    )
    .await;
    assert!(!open_ended(&limited));
    let again = mcp_tool(
        &world,
        &token,
        "claim_task",
        json!({ "task_id": id, "claim_id": claim, "until_done": true }),
    )
    .await;
    assert!(open_ended(&again));

    // A person can still take it back.
    ada.ok(Method::DELETE, &format!("/tasks/{id}/claim"), None).await;
    let claimed = mcp_tool(&world, &token, "claim_task", json!({ "task_id": id, "until_done": true })).await;
    let done = mcp_tool(
        &world,
        &token,
        "complete_task",
        json!({ "task_id": id, "claim_id": claimed["claim_id"] }),
    )
    .await;
    assert!(done.get("claim").is_none_or(Value::is_null));
}

#[tokio::test]
async fn is_healthy_and_ready() {
    let world = World::new().await;
    assert_eq!(world.tasks.get("/healthz").await.status(), 200);
    assert_eq!(world.tasks.get("/readyz").await.status(), 200);
}

#[tokio::test]
async fn first_steps_tick_when_they_really_happen() {
    let world = World::new().await;
    let ada = world.person("Ada").await;
    let bob = world.person("Bob").await;
    let steps = ada.get("/first-steps").await;
    for step in ["app", "connected_at", "added_at", "claimed_at"] {
        assert!(steps[step].is_null(), "{steps}");
    }
    assert_eq!((&steps["joined"], &steps["closed"]), (&json!(false), &json!(false)));

    // What Ada does herself doesn't count.
    ada.task(json!({ "title": "By hand", "tags": [], "links": [] })).await;
    assert!(ada.get("/first-steps").await["added_at"].is_null());

    // An app's first request connects it, then each step follows.
    let token = ada.token(json!([{ "permissions": WORK_ON_TASKS, "resources": ["*"] }])).await;
    let list = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {} });
    assert_eq!(mcp(&world, Some(&token), list).await.status(), 200);
    let steps = ada.get("/first-steps").await;
    assert_eq!(steps["app"], "test");
    assert!(steps["connected_at"].is_string() && steps["added_at"].is_null(), "{steps}");
    let task = mcp_tool(&world, &token, "create_task", json!({ "title": "By the app" })).await;
    let steps = ada.get("/first-steps").await;
    assert!(steps["added_at"].is_string() && steps["claimed_at"].is_null(), "{steps}");
    mcp_tool(&world, &token, "claim_task", json!({ "task_id": task["id"] })).await;
    assert_eq!(ada.get("/first-steps").await["claimed_task_id"], task["id"]);

    // Closing is for good, and only for whoever did it.
    ada.post("/first-steps/close", json!({})).await;
    assert_eq!(ada.get("/first-steps").await["closed"], true);
    assert_eq!(bob.get("/first-steps").await["closed"], false);

    // Bob is only here for Ada's project, until he has one of his own.
    let project = ada.post("/projects", json!({ "name": "Launch" })).await;
    let path = format!("/projects/{}/invitations", project["id"].as_str().unwrap());
    let invitation = ada.post(&path, json!({ "email": bob.email })).await;
    let accept = format!("/invitations/{}/accept", invitation["id"].as_str().unwrap());
    bob.post(&accept, json!({})).await;
    assert_eq!(bob.get("/first-steps").await["joined"], true);
    bob.post("/projects", json!({ "name": "Bob's own" })).await;
    assert_eq!(bob.get("/first-steps").await["joined"], false);
}

#[tokio::test]
async fn a_blocked_task_waits_for_the_others() {
    let world = World::new().await;
    let ada = world.person("Ada").await;
    let token = ada.token(json!([{ "permissions": WORK_ON_TASKS, "resources": ["*"] }])).await;
    let project = ada.post("/projects", json!({ "name": "Launch" })).await;
    let other = ada.post("/projects", json!({ "name": "Other" })).await;
    let (project, other) = (project["id"].as_str().unwrap(), other["id"].as_str().unwrap());
    let new = async |title: &str, project: &str, blocked_by: Value| {
        mcp_tool(
            &world,
            &token,
            "create_task",
            json!({ "title": title, "project_id": project, "blocked_by": blocked_by }),
        )
        .await["id"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let design = new("Design", project, json!([])).await;
    let build = new("Build", project, json!([design])).await;
    let ship = new("Ship", project, json!([build, build])).await;
    let elsewhere = new("Elsewhere", other, json!([])).await;
    let set = async |id: &str, blockers: Value| {
        ada.status(
            Method::PUT,
            &format!("/tasks/{id}/blocked-by"),
            Some(json!({ "task_ids": blockers })),
        )
        .await
    };

    // No circles, however long, no blocking itself, and nothing from other projects or its own subtasks.
    assert_eq!(set(&design, json!([ship])).await, 400);
    assert_eq!(set(&design, json!([design])).await, 400);
    assert_eq!(set(&design, json!([elsewhere])).await, 400);
    let sub = ada
        .post("/tasks", json!({ "title": "Sketch", "parent_id": design, "tags": [], "links": [] }))
        .await;
    assert_eq!(set(&design, json!([sub["id"]])).await, 400);
    assert_eq!(set(sub["id"].as_str().unwrap(), json!([design])).await, 400);
    let detail = ada.get(&format!("/tasks/{build}")).await;
    assert_eq!(titles(&json!({ "tasks": detail["blocked_by"] })), ["Design"]);
    assert_eq!(titles(&json!({ "tasks": detail["blocks"] })), ["Ship"]);
    assert_eq!(detail["task"]["open_blockers"], json!([design]));

    // An app is told what comes first. Finishing that frees the next one, and only that.
    let refused = mcp_refused(&world, &token, "claim_task", json!({ "task_id": build })).await;
    assert!(refused.contains("“Design”") && refused.contains(&design), "{refused}");
    mcp_tool(&world, &token, "complete_task", json!({ "task_id": design })).await;
    mcp_refused(&world, &token, "claim_task", json!({ "task_id": ship })).await;
    let claimed = mcp_tool(&world, &token, "claim_task", json!({ "task_id": build })).await;
    // A claim covers this too.
    let refused = mcp_refused(&world, &token, "update_task", json!({ "task_id": build, "blocked_by": [] })).await;
    assert!(refused.contains("has claimed this task"), "{refused}");
    let release = json!({ "task_id": build, "claim_id": claimed["claim_id"] });
    mcp_tool(&world, &token, "release_task", release).await;

    // Reopening blocks it again; taking the blocker out, or cancelling it, doesn't.
    ada.patch(&format!("/tasks/{design}"), json!({ "status": "todo" })).await;
    mcp_refused(&world, &token, "claim_task", json!({ "task_id": build })).await;
    let freed = mcp_tool(&world, &token, "update_task", json!({ "task_id": build, "blocked_by": [] })).await;
    assert!(array(&freed, "open_blockers").is_empty());
    ada.patch(&format!("/tasks/{build}"), json!({ "status": "cancelled" })).await;
    assert!(array(&ada.get(&format!("/tasks/{ship}")).await["task"], "open_blockers").is_empty());

    // A task that moves away leaves its dependencies behind.
    ada.patch(&format!("/tasks/{ship}"), json!({ "project_id": other })).await;
    assert!(array(&ada.get(&format!("/tasks/{ship}")).await, "blocked_by").is_empty());
}

#[tokio::test]
async fn blocking_each_other_at_once_makes_no_circle() {
    let world = World::new().await;
    let ada = world.person("Ada").await;
    for _ in 0..5 {
        let a = ada.task(json!({ "title": "A", "tags": [], "links": [] })).await;
        let b = ada.task(json!({ "title": "B", "tags": [], "links": [] })).await;
        let set = async |task: &Value, blocker: &Value| {
            let path = format!("/tasks/{}/blocked-by", task["id"].as_str().unwrap());
            ada.status(Method::PUT, &path, Some(json!({ "task_ids": [blocker["id"]] }))).await
        };
        let (one, two) = tokio::join!(set(&a, &b), set(&b, &a));
        let mut statuses = [one, two];
        statuses.sort_unstable();
        assert_eq!(statuses, [200, 400]);
    }
}
