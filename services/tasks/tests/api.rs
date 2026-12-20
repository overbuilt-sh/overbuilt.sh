//! End to end: the real router, middleware and a database of its own, over HTTP.

use kit_test::TestApp;
use serde_json::Value;
use tasks::Tasks;

#[tokio::test]
async fn greets_by_name() {
    let app = TestApp::spawn::<Tasks>().await;
    let response = app.get("/tasks/v1/example/greeting?name=Ada").await;
    assert_eq!(response.status(), 200);
    let body: Value = response.json().await.unwrap();
    assert_eq!(body["message"], "Hello, Ada!");
}

#[tokio::test]
async fn rejects_a_missing_name() {
    let app = TestApp::spawn::<Tasks>().await;
    let response = app.get("/tasks/v1/example/greeting").await;
    assert_eq!(response.status(), 400);
}

#[tokio::test]
async fn is_healthy_and_ready() {
    let app = TestApp::spawn::<Tasks>().await;
    assert_eq!(app.get("/healthz").await.status(), 200);
    assert_eq!(app.get("/readyz").await.status(), 200);
}
