async fn shutdown() {
    let ctrl_c = async { tokio::signal::ctrl_c().await.expect("无法监听 Ctrl+C") };
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        let mut term = signal(SignalKind::terminate()).expect("无法监听 SIGTERM");
        tokio::select! {
            _ = ctrl_c => {},
            _ = term.recv() => {},
        }
    }
    #[cfg(not(unix))]
    ctrl_c.await;
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let addr = endpoint(std::env::var("TASKFLOW_ADDR").ok().as_deref())?;
    if !std::env::args().any(|arg| arg == "--serve") {
        let app = accounts::app(accounts::databases(None).await?, select_user);
        let (status, text) = client::send(app, "GET", "/health", "").await;
        assert_eq!(status, StatusCode::OK);
        println!("自检通过 {text}。添加运行参数 --serve 启动 http://{addr}");
        return Ok(());
    }

    let dir = std::env::var("TASKFLOW_DATA_DIR").unwrap_or_else(|_| ".".into());
    std::fs::create_dir_all(&dir)?;
    let dbs = accounts::databases(Some(&dir)).await?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    println!("TaskFlow 正在监听 http://{}", listener.local_addr()?);
    axum::serve(listener, accounts::app(dbs.clone(), select_user))
        .with_graceful_shutdown(shutdown())
        .await?;
    for db in dbs { db.close().await; }
    Ok(())
}
