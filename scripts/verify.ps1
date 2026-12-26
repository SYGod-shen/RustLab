#Requires -Version 7.0
[CmdletBinding()]
param([switch]$Courses, [switch]$Analyzer)
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath (Join-Path $PSScriptRoot '..')
try {
    function Invoke-RustLabCargo {
        & mise exec -- cargo @args
        if ($LASTEXITCODE -ne 0) { throw "Cargo 校验失败 ($LASTEXITCODE) $args" }
    }
    Invoke-RustLabCargo fmt --all '--' --check
    # These two test harnesses are included as Rust source strings.
    mise exec -- rustfmt --edition 2024 --check crates/rustlab-app/src/case_lab/observe.rs crates/rustlab-app/src/sequence/regression/observe.rs
    if ($LASTEXITCODE -ne 0) { throw '个人测试的观测代码格式校验失败' }
    Invoke-RustLabCargo clippy --workspace --all-targets --all-features --locked '--' -D warnings
    Invoke-RustLabCargo test --workspace --locked
    Invoke-RustLabCargo test --locked -p rustlab-runner --test workflow '--' --ignored --test-threads=1
    Invoke-RustLabCargo test --locked -p rustlab-app '--' --ignored --test-threads=1
    if ($Analyzer) { Invoke-RustLabCargo test --locked -p rustlab-editor live_analyzer '--' --ignored --test-threads=1 }
    if ($Courses) { Invoke-RustLabCargo run --locked -p rustlab-course --example audit }
} finally {
    Pop-Location
}
