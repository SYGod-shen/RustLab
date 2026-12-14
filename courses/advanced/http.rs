// 独立集成测试。载入与主程序相同的路由与 HTTP 客户端。
#[path = "../src/client.rs"]
mod client;
#[path = "../src/tasks.rs"]
mod tasks;

use axum::http::StatusCode;
use client::send;
use serde_json::{Value, json};
use tasks::{open, router};

#[tokio::test]
async fn task_lifecycle() {
    let app = router(open("sqlite::memory:").await.unwrap());
    let (code, raw) = send(app.clone(), "POST", "/tasks", "{\"title\":\" 发布 \"}").await;
    assert_eq!(code, StatusCode::CREATED);
    let task: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(task, json!({"id":1, "title":"发布", "done":false}));

    let (_, raw) = send(app.clone(), "GET", "/tasks", "").await;
    assert_eq!(serde_json::from_str::<Value>(&raw).unwrap(), json!([task]));
    let update = json!({"title":"已发布", "done":true});
    let (code, _) = send(app.clone(), "PUT", "/tasks/1", &update.to_string()).await;
    assert_eq!(code, StatusCode::OK);
    let (code, raw) = send(app.clone(), "GET", "/tasks/1", "").await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(
        serde_json::from_str::<Value>(&raw).unwrap(),
        json!({"id":1, "title":"已发布", "done":true})
    );
    let (code, raw) = send(app.clone(), "DELETE", "/tasks/1", "").await;
    assert_eq!(code, StatusCode::NO_CONTENT);
    assert!(raw.is_empty());
    assert_eq!(send(app, "GET", "/tasks/1", "").await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn invalid_title_does_not_change_storage() {
    let app = router(open("sqlite::memory:").await.unwrap());
    let (code, _) = send(app.clone(), "POST", "/tasks", "{\"title\":\" \"}").await;
    assert_eq!(code, StatusCode::BAD_REQUEST);
    assert_eq!(send(app, "GET", "/tasks", "").await.1, "[]");
}
