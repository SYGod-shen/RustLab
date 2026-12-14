use super::*;
use axum::{body::{Body, to_bytes}, http::Request};
use serde_json::{Value, json};
use tower::ServiceExt;

async fn send(app: &Router, user: &str, method: &str, uri: &str, body: Value) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method).uri(uri)
        .header("x-demo-user", user)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string())).unwrap();
    let reply = app.clone().oneshot(request).await.unwrap();
    let code = reply.status();
    let bytes = to_bytes(reply.into_body(), 65_536).await.unwrap();
    (code, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

#[tokio::test]
async fn separate_users_and_search() {
    let app = accounts::app(accounts::databases(None).await.unwrap(), select_user);
    assert_eq!(client::send(app.clone(), "GET", "/tasks", "").await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(send(&app, "unknown", "GET", "/stats", json!(null)).await.0, StatusCode::UNAUTHORIZED);
    for title in ["Rust A", "Go", "Rust B"] {
        assert_eq!(send(&app, "alice", "POST", "/tasks", json!({"title":title})).await.0, StatusCode::CREATED);
    }
    let changed = json!({"title":"Rust A", "done":true});
    for method in ["GET", "PUT", "DELETE"] {
        assert_eq!(send(&app, "bob", method, "/tasks/1", changed.clone()).await.0, StatusCode::NOT_FOUND);
    }
    assert_eq!(send(&app, "bob", "GET", "/tasks", Value::Null).await.1, json!([]));
    assert_eq!(send(&app, "bob", "POST", "/tasks", json!({"title":"Bob"})).await.1["id"], 1);
    assert_eq!(send(&app, "alice", "PUT", "/tasks/1", changed).await.0, StatusCode::OK);
    assert_eq!(send(&app, "bob", "GET", "/tasks/1", Value::Null).await.1["title"], "Bob");
    let (_, page) = send(&app, "alice", "GET", "/tasks?q=Rust&limit=1&offset=1", Value::Null).await;
    assert_eq!(page, json!([{"title":"Rust B","done":false,"id":3}]));
    assert_eq!(send(&app, "alice", "GET", "/tasks?done=true", Value::Null).await.1.as_array().unwrap().len(), 1);
    assert_eq!(send(&app, "alice", "GET", "/tasks?limit=0", Value::Null).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(send(&app, "alice", "GET", "/stats", Value::Null).await.1, json!({"total":3,"done":1,"open":2}));
    assert_eq!(send(&app, "bob", "GET", "/stats", Value::Null).await.1, json!({"total":1,"done":0,"open":1}));
}
