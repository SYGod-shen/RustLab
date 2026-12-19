#Requires -Version 7.0
[CmdletBinding()]
param([string]$OutputDirectory = 'dist')

$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath (Join-Path $PSScriptRoot '..')
try {
    mise exec -- cargo build -p rustlab-app --locked --release --target-dir target
    if ($LASTEXITCODE -ne 0) { throw '发布构建失败' }
    $bundle = Join-Path $OutputDirectory 'RustLab'
    [void](New-Item -Path $bundle -ItemType Directory -Force)
    Copy-Item -LiteralPath 'target\release\rustlab-app.exe' -Destination (Join-Path $bundle 'RustLab.exe') -Force
    Copy-Item -LiteralPath 'scripts\install.ps1','README.md' -Destination $bundle -Force
    # Keep unrelated files in an existing output directory out of the archive.
    $path = Join-Path $OutputDirectory 'RustLab-windows-x64.zip'
    $stream = [IO.File]::Create($ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($path))
    try {
        $archive = [IO.Compression.ZipArchive]::new($stream, [IO.Compression.ZipArchiveMode]::Create)
        try {
            foreach ($name in 'RustLab.exe','install.ps1','README.md') {
                $source = (Resolve-Path -LiteralPath (Join-Path $bundle $name)).Path
                [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $source, "RustLab/$name")
            }
        } finally {
            $archive.Dispose()
        }
    } finally {
        $stream.Dispose()
    }
    $hash = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash
    "$hash  RustLab-windows-x64.zip" | Set-Content -Encoding ascii -LiteralPath "$path.sha256"
    Write-Output "RustLab-windows-x64.zip SHA-256 $hash"
} finally {
    Pop-Location
}
