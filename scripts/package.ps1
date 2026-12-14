#Requires -Version 7.0
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath (Join-Path $PSScriptRoot '..')
try {
    mise exec -- cargo build -p rustlab-app --locked --release
    if ($LASTEXITCODE -ne 0) { throw '发布构建失败' }
    $bundle = 'dist\RustLab'
    [void](New-Item -Path $bundle -ItemType Directory -Force)
    Copy-Item -LiteralPath 'target\release\rustlab-app.exe' -Destination (Join-Path $bundle 'RustLab.exe') -Force
    Copy-Item -LiteralPath 'scripts\install.ps1','README.md' -Destination $bundle -Force
    Compress-Archive -LiteralPath $bundle -DestinationPath 'dist\RustLab-windows-x64.zip' -Force
    Get-FileHash -LiteralPath 'dist\RustLab-windows-x64.zip'
} finally {
    Pop-Location
}
