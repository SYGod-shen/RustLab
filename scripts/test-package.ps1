#Requires -Version 7.0
[CmdletBinding()]
param(
    [string]$PackagePath = 'dist/RustLab-windows-x64.zip',
    [switch]$CheckInstallation
)

$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath (Join-Path $PSScriptRoot '..')
try {
    $zip = (Resolve-Path -LiteralPath $PackagePath).Path
    $files = @{
        'RustLab/RustLab.exe' = 'target/release/rustlab-app.exe'
        'RustLab/install.ps1' = 'scripts/install.ps1'
        'RustLab/README.md' = 'README.md'
    }
    $archive = [IO.Compression.ZipFile]::OpenRead($zip)
    try {
        if ($archive.Entries.Count -ne $files.Count -or
            (Compare-Object -CaseSensitive @($files.Keys) @($archive.Entries.FullName))) {
            throw 'Unexpected ZIP entries. Expected only RustLab.exe, install.ps1 and README.md under RustLab/.'
        }
        foreach ($entry in $archive.Entries) {
            $stream = $entry.Open()
            try {
                $actual = (Get-FileHash -InputStream $stream -Algorithm SHA256).Hash
            } finally {
                $stream.Dispose()
            }
            $expected = (Get-FileHash -LiteralPath $files[$entry.FullName] -Algorithm SHA256).Hash
            if ($actual -ne $expected) { throw "Content mismatch for $($entry.FullName)" }
            Write-Output "Verified $($entry.FullName)"
        }
    } finally {
        $archive.Dispose()
    }

    # Installation changes the current user's Start menu. Run this part only
    # on a disposable GitHub-hosted runner with no existing RustLab install.
    if ($CheckInstallation) {
        if (!$IsWindows -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or !$env:RUNNER_TEMP) {
            throw '-CheckInstallation requires a GitHub-hosted Windows runner.'
        }
        $exe = Join-Path $env:LOCALAPPDATA 'Programs\RustLab\RustLab.exe'
        $link = Join-Path ([Environment]::GetFolderPath('Programs')) 'RustLab.lnk'
        if ((Test-Path -LiteralPath $exe) -or (Test-Path -LiteralPath $link)) {
            throw 'RustLab is already installed. Nothing was changed.'
        }
        $scratch = Join-Path $env:RUNNER_TEMP "rustlab-$([guid]::NewGuid())"
        Expand-Archive -LiteralPath $zip -DestinationPath $scratch
        $installer = Join-Path $scratch 'RustLab/install.ps1'
        & $installer
        $built = (Get-FileHash -LiteralPath $files['RustLab/RustLab.exe']).Hash
        if ((Get-FileHash -LiteralPath $exe).Hash -ne $built) {
            throw 'Installed binary differs from the release build.'
        }
        $shell = New-Object -ComObject WScript.Shell
        if (!(Test-Path -LiteralPath $link) -or $shell.CreateShortcut($link).TargetPath -ne $exe) {
            throw 'The Start menu shortcut does not point to the installed binary.'
        }
        & $installer -Uninstall
        if ((Test-Path -LiteralPath $exe) -or (Test-Path -LiteralPath $link)) {
            throw 'Uninstall left the binary or shortcut behind.'
        }
        Write-Output 'Verified per-user installation and uninstall.'
    }

    $hash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash
    Write-Output "SHA-256 $hash"
    if ($env:GITHUB_STEP_SUMMARY) {
        "Windows x64 ZIP · SHA-256: $hash" >> $env:GITHUB_STEP_SUMMARY
    }
} finally {
    Pop-Location
}
