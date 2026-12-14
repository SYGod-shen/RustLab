# TaskFlow 毕业项目

用 Axum、Tokio 和 SQLx 实现的本地任务 API。完成 src/main.rs 的 endpoint 和 select_user 后运行验收。src/tasks.rs 包含前九节组合好的处理器，src/accounts.rs 根据演示身份选择数据库，migrations/001_tasks.sql 在启动时创建表。

**本机练习专用。** X-Demo-User 请求头只能填写 alice 或 bob，缺失或未知身份会得到 401。调用者可切换身份，不涉及密码、登录或真实身份认证。请使用虚构任务，避免向公网开放。

## 本地运行

在安装了 Rust 工具链的 PowerShell 7 中进入导出的项目根目录。

```powershell
mise exec -- cargo test
mise exec -- cargo run
mise exec -- cargo run -- --serve
```

第二条命令使用内存数据库进行自检。第三条命令启动服务，将数据分别写入当前目录的 alice.db 和 bob.db。每个库独立分配任务编号。Ctrl+C 可优雅退出。可选环境变量 TASKFLOW_ADDR 和 TASKFLOW_DATA_DIR 分别控制监听地址与存储目录。

在另一个 PowerShell 7 窗口运行以下代码，实际创建并查询一条任务。

```powershell
$base = "http://127.0.0.1:3030"
$alice = @{ "X-Demo-User" = "alice" }
$bob = @{ "X-Demo-User" = "bob" }
Invoke-RestMethod "$base/health"
$created = Invoke-RestMethod "$base/tasks" -Headers $alice -Method Post -ContentType "application/json; charset=utf-8" -Body '{"title":"学习 Rust"}'
Invoke-RestMethod "$base/tasks/$($created.id)" -Headers $alice
Invoke-RestMethod "$base/tasks?q=Rust&done=false&limit=10&offset=0" -Headers $alice
Invoke-RestMethod "$base/tasks" -Headers $bob
Invoke-RestMethod "$base/tasks/$($created.id)" -Headers $alice -Method Put -ContentType "application/json; charset=utf-8" -Body '{"title":"完成练习","done":true}'
Invoke-RestMethod "$base/stats" -Headers $alice
Invoke-RestMethod "$base/stats" -Headers $bob
Invoke-RestMethod "$base/tasks/$($created.id)" -Headers $alice -Method Delete
```

## 可选容器演练

使用已安装且正在运行的 Docker 与 Compose，从本目录运行以下命令。先关闭同端口的本地服务。

```powershell
docker compose up --build -d
docker compose logs taskflow
Invoke-RestMethod "http://127.0.0.1:3030/health"
```

重复创建任务的操作，运行 `docker compose restart`，等服务重新就绪后确认列表保留刚才的记录。运行 `docker compose down` 停止并移除容器，具名数据卷会保留。

## 验收

- POST /tasks 创建资源，标题去掉两端空白后需为 1 至 80 个 Unicode 标量值，无效标题返回 400。
- GET /tasks 按编号升序返回列表。GET /tasks/{id} 查询详情，PUT 替换标题和完成状态，DELETE 删除后返回 204。未找到记录返回 404。
- GET /tasks 支持 done 布尔筛选和 q 标题子串搜索，区分大小写。limit 默认 20 且范围为 1 至 100，offset 默认 0 且不可为负数。
- GET /stats 统计当前演示身份的全部任务，分别返回 total、done 与 open 数量。
- GET /health 无需身份，两个数据库均可查询时为 200，任一任务表不可用为 503。
- tests/http.rs 验证任务操作。src/access.rs 用两个演示身份验证隔离、搜索、分页与统计。测试无需预先启动服务。

容器端口只映射到本机回环地址。
