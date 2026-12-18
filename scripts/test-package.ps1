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
        $built = (Get-FileHash -LiteralPath $files['RustLab/RustLab.exe']).Hash
        $shell = New-Object -ComObject WScript.Shell
        $setup = (Resolve-Path -LiteralPath 'dist/RustLab-0.4.0-Setup-x64.exe').Path
        $checksum = (Get-Content -LiteralPath "$setup.sha256" -Raw).Split(' ')[0]
        if ((Get-FileHash -LiteralPath $setup).Hash -ne $checksum) { throw 'Invalid Setup checksum.' }
        $reg = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\RustLab_is1'
        $desktop = Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) 'RustLab.lnk'
        if ((Test-Path $reg) -or (Test-Path $desktop)) { throw 'Unexpected pre-existing registration or shortcut.' }
        function Invoke-Silent([string]$File, [string]$Extra = '', [switch]$ExpectFailure) {
            $proc = Start-Process -FilePath $File -ArgumentList "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP- $Extra" -PassThru -Wait
            Write-Output "Exit $($proc.ExitCode) from $File $Extra"
            if (($proc.ExitCode -eq 0) -eq $ExpectFailure.IsPresent) {
                throw "Unexpected exit code $($proc.ExitCode) from $File"
            }
        }
        function Assert-LinkTarget([string]$Shortcut, [string]$Expected) {
            # Use the Unicode Shell namespace for paths outside the runner's ANSI code page.
            $folder = (New-Object -ComObject Shell.Application).NameSpace((Split-Path $Shortcut))
            $target = $folder.ParseName((Split-Path $Shortcut -Leaf)).GetLink.Path
            if ($target -ne $Expected) { throw "Shortcut $Shortcut targets '$target', expected '$Expected'." }
        }
        function Assert-Installed([string]$Path) {
            $version = (Get-Item -LiteralPath $Path).VersionInfo.ProductVersion
            $hash = (Get-FileHash -LiteralPath $Path).Hash
            Write-Output "Checking $Path version=$version SHA-256=$hash"
            if ($hash -ne $built) { throw "Expected build hash $built" }
            if ($version -ne '0.4.0') { throw "Unexpected installed version '$version'." }
            Assert-LinkTarget $link $Path
            $entry = Get-ItemProperty $reg
            if ($entry.DisplayVersion -ne '0.4.0' -or $entry.DisplayName -notlike 'RustLab*' -or
                $entry.InstallLocation.TrimEnd('\') -ne (Split-Path $Path) -or
                !(Test-Path -LiteralPath $entry.UninstallString.Trim('"'))) { throw 'Invalid per-user uninstall registration.' }
        }
        function Uninstall-Setup([string]$Path) {
            Invoke-Silent (Get-ItemProperty $reg).UninstallString.Trim('"')
            if ((Test-Path $reg) -or (Test-Path $Path) -or (Test-Path $link) -or (Test-Path $desktop)) {
                throw 'Uninstall did not remove program entries.'
            }
        }
        if (Test-Path (Split-Path $exe)) { throw 'Expected a clean installation directory.' }
        & "$PSScriptRoot/test-wizard.ps1" -Setup $setup
        Assert-Installed $exe
        if (Test-Path $desktop) { throw 'Desktop shortcut should be opt-in.' }
        Uninstall-Setup $exe
        Write-Output 'Verified interactive per-user setup, shortcut, registration and uninstall.'

        $custom = Join-Path $scratch '自选目录 RustLab'
        $customExe = Join-Path $custom 'RustLab.exe'
        $customArgs = "/DIR=`"$custom`" /TASKS=desktopicon"
        Invoke-Silent $setup $customArgs
        Assert-Installed $customExe
        Assert-LinkTarget $desktop $customExe
        $document = Join-Path $custom '文档.txt'
        Set-Content -LiteralPath $document -Value 'keep'
        $locked = [IO.File]::OpenRead($customExe)
        try {
            Invoke-Silent $setup $customArgs -ExpectFailure
            Invoke-Silent (Get-ItemProperty $reg).UninstallString.Trim('"') -ExpectFailure
        } finally { $locked.Dispose() }
        Assert-Installed $customExe
        Invoke-Silent $setup $customArgs
        Assert-Installed $customExe
        Uninstall-Setup $customExe
        if ((Get-Content -LiteralPath $document) -ne 'keep') { throw 'User file lost.' }
        Set-Content -LiteralPath $customExe -Value 'unrelated'
        Invoke-Silent $setup $customArgs -ExpectFailure
        if ((Get-Content -LiteralPath $customExe) -ne 'unrelated') { throw 'Overwrote unrelated file.' }
        Write-Output 'Verified custom directory, desktop shortcut, locked file and conflict handling.'

        & $installer
        if ((Get-FileHash -LiteralPath $exe).Hash -ne $built) {
            throw 'Installed binary differs from the release build.'
        }
        if (!(Test-Path -LiteralPath $link) -or $shell.CreateShortcut($link).TargetPath -ne $exe) {
            throw 'The Start menu shortcut does not point to the installed binary.'
        }
        & $installer -Uninstall
        if ((Test-Path -LiteralPath $exe) -or (Test-Path -LiteralPath $link)) {
            throw 'Uninstall left the binary or shortcut behind.'
        }
        Write-Output 'Verified per-user installation and uninstall.'

        # Exercise an in-place upgrade separately from the clean-install check.
        $profileDir = Join-Path $env:LOCALAPPDATA 'RustLab'
        if (Test-Path -LiteralPath $profileDir) { throw 'Expected an unused learner profile.' }
        $previous = Join-Path $scratch 'previous.zip'
        Invoke-WebRequest -Uri 'https://github.com/SYGod-shen/RustLab/releases/download/v0.3.3/RustLab-windows-x64.zip' -OutFile $previous
        if ((Get-FileHash -LiteralPath $previous).Hash -ne '6cd159ba7d74cb961b25c44f1daf01df7a82ab5e7f991d2732fa92c6e25659e2') {
            throw 'Unexpected v0.3.3 package hash.'
        }
        $oldDir = Join-Path $scratch 'previous'
        Expand-Archive -LiteralPath $previous -DestinationPath $oldDir
        & (Join-Path $oldDir 'RustLab/install.ps1')
        if ((Get-FileHash -LiteralPath $exe).Hash -ne (Get-FileHash -LiteralPath (Join-Path $oldDir 'RustLab/RustLab.exe')).Hash) {
            throw 'Previous version installation failed.'
        }
        function Invoke-UpgradeFixture([string]$Mode) {
            $root = if ($Mode.EndsWith('-custom')) { $env:RUSTLAB_HOME } else { $profileDir }
            mise exec -- cargo run --locked -p rustlab-storage --example upgrade_check -- ($Mode.Split('-')[0]) $root
            if ($LASTEXITCODE -ne 0) { throw "Learner profile check failed ($Mode)." }
        }
        Invoke-UpgradeFixture seed
        $env:RUSTLAB_HOME = Join-Path $scratch '自定义数据'
        Invoke-UpgradeFixture seed-custom
        Invoke-Silent $setup
        Assert-Installed $exe
        Invoke-UpgradeFixture check
        Invoke-UpgradeFixture check-custom
        Uninstall-Setup $exe
        Invoke-UpgradeFixture check
        Invoke-UpgradeFixture check-custom
        Write-Output 'Verified v0.3.3 upgrade and retained progress, note, bookmark, source and snapshot.'
    }

    $hash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash
    Write-Output "SHA-256 $hash"
    if ($env:GITHUB_STEP_SUMMARY) {
        "Windows x64 ZIP · SHA-256: $hash" >> $env:GITHUB_STEP_SUMMARY
    }
} finally {
    Pop-Location
}
