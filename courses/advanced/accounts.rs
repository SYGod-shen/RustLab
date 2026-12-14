//! 两个演示身份分别拥有独立的 SQLite 数据库。调用者可自行声明身份，仅适用于本地教学。
use crate::tasks::*;
use axum::{extract::{Query, Request}, response::IntoResponse};
use tower::ServiceExt;

#[derive(serde::Deserialize)]
struct Filter {
    done: Option<bool>,
    q: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
}

async fn search(State(db): State<SqlitePool>, Query(filter): Query<Filter>)
    -> Result<Json<Vec<Task>>, Fault>
{
    let limit = filter.limit.unwrap_or(20);
    let offset = filter.offset.unwrap_or(0);
    if !(1..=100).contains(&limit) || offset < 0 {
        return Err((StatusCode::BAD_REQUEST, "invalid pagination"));
    }
    let rows: Vec<(i64, String, bool)> = sqlx::query_as(
        "SELECT id, title, done FROM tasks
         WHERE (? IS NULL OR done=?) AND instr(title, ?) > 0
         ORDER BY id LIMIT ? OFFSET ?",
    )
    .bind(filter.done)
    .bind(filter.done)
    .bind(filter.q.unwrap_or_default())
    .bind(limit)
    .bind(offset)
    .fetch_all(&db).await.map_err(db_error)?;
    Ok(Json(rows.into_iter().map(Task::from).collect()))
}

async fn stats(State(db): State<SqlitePool>) -> Result<Json<serde_json::Value>, Fault> {
    let (total, done): (i64, i64) = sqlx::query_as(
        "SELECT COUNT(*), COALESCE(SUM(done), 0) FROM tasks"
    ).fetch_one(&db).await.map_err(db_error)?;
    Ok(Json(serde_json::json!({"total":total, "done":done, "open":total-done})))
}

fn scoped(db: SqlitePool) -> Router {
    Router::new()
        .route("/tasks", get(search).post(create))
        .route("/tasks/{id}", get(find).put(replace).delete(remove))
        .route("/stats", get(stats))
        .with_state(db)
}

pub async fn databases(directory: Option<&str>) -> sqlx::Result<[SqlitePool; 2]> {
    let url = |name: &str| match directory {
        Some(dir) => format!("sqlite://{dir}/{name}.db"),
        None => String::from("sqlite::memory:"),
    };
    Ok([open(&url("alice")).await?, open(&url("bob")).await?])
}

pub fn app(dbs: [SqlitePool; 2], choose: fn(Option<&str>) -> Option<usize>) -> Router {
    let users = dbs.clone().map(scoped);
    Router::new()
        .route("/health", get(move || {
            let [a, b] = dbs.clone();
            async move {
                health(State(a)).await?;
                health(State(b)).await
            }
        }))
        .fallback(move |request: Request| {
            let name = request.headers().get("x-demo-user").and_then(|h| h.to_str().ok());
            let route = choose(name).and_then(|id| users.get(id)).cloned();
            async move {
                match route {
                    Some(router) => router.oneshot(request).await.unwrap(),
                    None => (StatusCode::UNAUTHORIZED, "unknown demo user").into_response(),
                }
            }
        })
}
