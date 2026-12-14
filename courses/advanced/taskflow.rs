//! TaskFlow 模型、数据访问与 HTTP 处理器。每一节增加一个可单独测试的函数。
#![allow(dead_code, unused_imports)]
pub use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::get,
};
pub use sqlx::{SqlitePool, sqlite::{SqliteConnectOptions, SqlitePoolOptions}};

#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub struct Task {
    pub id: i64,
    pub title: String,
    pub done: bool,
}

impl From<(i64, String, bool)> for Task {
    fn from((id, title, done): (i64, String, bool)) -> Self {
        Self { id, title, done }
    }
}

#[derive(serde::Deserialize)]
pub struct NewTask {
    pub title: String,
}

#[derive(serde::Deserialize)]
pub struct Edit {
    pub title: String,
    pub done: bool,
}

pub type Fault = (StatusCode, &'static str);
pub const MISSING: Fault = (StatusCode::NOT_FOUND, "task not found");
pub fn db_error(error: sqlx::Error) -> Fault {
    eprintln!("数据库操作失败 {error}");
    (StatusCode::INTERNAL_SERVER_ERROR, "database error")
}

// EXERCISE
pub fn clean_title(raw: &str) -> Result<String, Fault> {
    let title = raw.trim();
    if !(1..=80).contains(&title.chars().count()) {
        return Err((StatusCode::BAD_REQUEST, "invalid title"));
    }
    Ok(title.to_owned())
}

// EXERCISE
pub async fn open(url: &str) -> sqlx::Result<SqlitePool> {
    let config = url.parse::<SqliteConnectOptions>()?.create_if_missing(true);
    let db = SqlitePoolOptions::new().max_connections(1).connect_with(config).await?;
    sqlx::query(include_str!("../migrations/001_tasks.sql")).execute(&db).await?;
    Ok(db)
}

// EXERCISE
pub async fn create(
    State(db): State<SqlitePool>,
    Json(new): Json<NewTask>,
) -> Result<(StatusCode, Json<Task>), Fault> {
    let title = clean_title(&new.title)?;
    let row: (i64, String, bool) = sqlx::query_as(
        "INSERT INTO tasks(title) VALUES (?) RETURNING id, title, done",
    )
    .bind(title)
    .fetch_one(&db)
    .await
    .map_err(db_error)?;
    Ok((StatusCode::CREATED, Json(row.into())))
}

// EXERCISE
pub async fn list(State(db): State<SqlitePool>) -> Result<Json<Vec<Task>>, Fault> {
    let rows: Vec<(i64, String, bool)> =
        sqlx::query_as("SELECT id, title, done FROM tasks ORDER BY id")
            .fetch_all(&db)
            .await
            .map_err(db_error)?;
    Ok(Json(rows.into_iter().map(Task::from).collect()))
}

// EXERCISE
pub async fn find(
    State(db): State<SqlitePool>,
    Path(id): Path<i64>,
) -> Result<Json<Task>, Fault> {
    let row: (i64, String, bool) = sqlx::query_as(
        "SELECT id, title, done FROM tasks WHERE id=?",
    )
    .bind(id)
    .fetch_optional(&db)
    .await
    .map_err(db_error)?
    .ok_or(MISSING)?;
    Ok(Json(row.into()))
}

// EXERCISE
pub async fn replace(
    State(db): State<SqlitePool>,
    Path(id): Path<i64>,
    Json(edit): Json<Edit>,
) -> Result<Json<Task>, Fault> {
    let title = clean_title(&edit.title)?;
    let row: (i64, String, bool) = sqlx::query_as(
        "UPDATE tasks SET title=?, done=? WHERE id=? RETURNING id, title, done",
    )
    .bind(title)
    .bind(edit.done)
    .bind(id)
    .fetch_optional(&db)
    .await
    .map_err(db_error)?
    .ok_or(MISSING)?;
    Ok(Json(row.into()))
}

// EXERCISE
pub async fn remove(
    State(db): State<SqlitePool>,
    Path(id): Path<i64>,
) -> Result<StatusCode, Fault> {
    let result = sqlx::query("DELETE FROM tasks WHERE id=?")
        .bind(id)
        .execute(&db)
        .await
        .map_err(db_error)?;
    if result.rows_affected() == 0 {
        return Err(MISSING);
    }
    Ok(StatusCode::NO_CONTENT)
}

// EXERCISE
pub async fn health(State(db): State<SqlitePool>) -> Result<&'static str, Fault> {
    sqlx::query("SELECT 1 FROM tasks LIMIT 1")
        .fetch_optional(&db)
        .await
        .map_err(|_| (StatusCode::SERVICE_UNAVAILABLE, "not ready"))?;
    Ok("ok")
}

// EXERCISE
pub fn router(db: SqlitePool) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/tasks", get(list).post(create))
        .route("/tasks/{id}", get(find).put(replace).delete(remove))
        .with_state(db)
}

// EXERCISE
pub fn endpoint(value: Option<&str>) -> Result<std::net::SocketAddr, std::net::AddrParseError> {
    value.unwrap_or("127.0.0.1:3030").parse()
}

fn select_user(name: Option<&str>) -> Option<usize> {
    match name {
        Some("alice") => Some(0),
        Some("bob") => Some(1),
        _ => None,
    }
}
