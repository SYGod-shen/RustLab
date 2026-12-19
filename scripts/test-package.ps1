#Requires -Version 7.0
[CmdletBinding()]
param(
    [string]$PackagePath = 'dist/RustLab-windows-x64.zip',
    [string]$UpgradeFromZip,
    [switch]$CheckInstallation
)

$ErrorActionPreference = 'Stop'
$originalHome = $env:RUSTLAB_HOME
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

    $hash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash
    if ((Get-Content -LiteralPath "$zip.sha256" -Raw).Trim() -ne "$hash  RustLab-windows-x64.zip") {
        throw 'Invalid ZIP checksum.'
    }
    $built = (Get-FileHash -LiteralPath $files['RustLab/RustLab.exe']).Hash
    if ((Get-Item -LiteralPath $files['RustLab/RustLab.exe']).VersionInfo.ProductVersion -ne '0.5.0') {
        throw 'Expected Windows build 0.5.0.'
    }

    $setup = Join-Path (Split-Path -LiteralPath $zip) 'RustLab-0.5.0-Setup-x64.exe'
    if ($CheckInstallation -or (Test-Path -LiteralPath $setup)) {
        $setupHash = (Get-FileHash -LiteralPath $setup -Algorithm SHA256).Hash
        if ((Get-Content -LiteralPath "$setup.sha256" -Raw).Trim() -ne "$setupHash  RustLab-0.5.0-Setup-x64.exe") {
            throw 'Invalid Setup checksum.'
        }
        Write-Output "Verified RustLab-0.5.0-Setup-x64.exe SHA-256 $setupHash"
    }

    function Invoke-UpgradeFixture([string]$Mode, [string]$Root) {
        mise exec -- cargo run --locked -p rustlab-storage --example upgrade_check -- $Mode $Root
        if ($LASTEXITCODE -ne 0) { throw "Learner profile check failed ($Mode)." }
    }

    # A screenshot closes the real client after rendering the review page.
    # Always give the child an explicit, synthetic profile, even on the runner.
    function Test-ProfileClient([string]$Client, [string]$Root, [string]$Picture) {
        if (!(Test-Path -LiteralPath (Join-Path $Root '.rustlab-upgrade-fixture'))) { throw 'Missing test profile.' }
        $homeBefore = $env:RUSTLAB_HOME
        $shotBefore = $env:RUSTLAB_SCREENSHOT
        $screenBefore = $env:RUSTLAB_SCREEN
        try {
            $env:RUSTLAB_HOME = $Root
            $env:RUSTLAB_SCREENSHOT = $Picture
            $env:RUSTLAB_SCREEN = 'review'
            $app = Start-Process -FilePath $Client -PassThru -WindowStyle Hidden
            if (!$app.WaitForExit(60000) -or $app.ExitCode -ne 0 -or !(Test-Path -LiteralPath $Picture)) {
                throw "Failed to render test profile with $Client"
            }
        } finally {
            $env:RUSTLAB_HOME = $homeBefore
            $env:RUSTLAB_SCREENSHOT = $shotBefore
            $env:RUSTLAB_SCREEN = $screenBefore
        }
    }

    if ($UpgradeFromZip) {
        $previous = (Resolve-Path -LiteralPath $UpgradeFromZip).Path
        $expectedPrevious = (Get-Content -LiteralPath 'docs/v0.4.0.md' |
            Where-Object { $_ -match '^[0-9A-Fa-f]{64}  RustLab-windows-x64\.zip$' }).Split(' ')[0]
        if ((Get-FileHash -LiteralPath $previous).Hash -ne $expectedPrevious) {
            throw 'Unexpected v0.4.0 ZIP hash.'
        }
        $scratch = Join-Path $PWD "target/upgrade-$([guid]::NewGuid())"
        $root = Join-Path $scratch '模拟学习档案'
        Expand-Archive -LiteralPath $previous -DestinationPath (Join-Path $scratch 'v04')
        Expand-Archive -LiteralPath $zip -DestinationPath (Join-Path $scratch 'v05')
        $oldClient = Join-Path $scratch 'v04/RustLab/RustLab.exe'
        $newClient = Join-Path $scratch 'v05/RustLab/RustLab.exe'
        Invoke-UpgradeFixture seed04 $root
        Test-ProfileClient $oldClient $root (Join-Path $scratch 'v04.png')
        Invoke-UpgradeFixture check $root
        Test-ProfileClient $newClient $root (Join-Path $scratch 'v05.png')
        Invoke-UpgradeFixture check $root
        Invoke-UpgradeFixture draft $root
        Test-ProfileClient $newClient $root (Join-Path $scratch 'draft.png')
        Invoke-UpgradeFixture checkdraft $root
        Write-Output "Verified v0.4.0 to v0.5.0 portable data compatibility in $scratch"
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
        $release = "https://github.com/$env:GITHUB_REPOSITORY/releases/download"
        $shell = New-Object -ComObject WScript.Shell
        $reg = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\RustLab_is1'
        $desktop = Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) 'RustLab.lnk'
        if ((Test-Path $reg) -or (Test-Path $desktop)) { throw 'Unexpected pre-existing registration or shortcut.' }
        function Invoke-Silent([string]$File, [string]$Extra = '', [switch]$ExpectFailure) {
            $proc = Start-Process -FilePath $File -WindowStyle Hidden -ArgumentList "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP- $Extra" -PassThru -Wait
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
            if ($version -ne '0.5.0') { throw "Unexpected installed version '$version'." }
            Assert-LinkTarget $link $Path
            $entry = Get-ItemProperty $reg
            if ($entry.DisplayVersion -ne '0.5.0' -or $entry.DisplayName -notlike 'RustLab*' -or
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
        Invoke-WebRequest -Uri "$release/v0.3.3/RustLab-windows-x64.zip" -OutFile $previous
        if ((Get-FileHash -LiteralPath $previous).Hash -ne '6cd159ba7d74cb961b25c44f1daf01df7a82ab5e7f991d2732fa92c6e25659e2') {
            throw 'Unexpected v0.3.3 package hash.'
        }
        $oldDir = Join-Path $scratch 'previous'
        Expand-Archive -LiteralPath $previous -DestinationPath $oldDir
        & (Join-Path $oldDir 'RustLab/install.ps1')
        if ((Get-FileHash -LiteralPath $exe).Hash -ne (Get-FileHash -LiteralPath (Join-Path $oldDir 'RustLab/RustLab.exe')).Hash) {
            throw 'Previous version installation failed.'
        }
        $customData = Join-Path $scratch '自定义数据'
        Invoke-UpgradeFixture seed $profileDir
        Invoke-UpgradeFixture seed $customData
        $env:RUSTLAB_HOME = $customData
        Invoke-Silent $setup
        Assert-Installed $exe
        Invoke-UpgradeFixture check $profileDir
        Invoke-UpgradeFixture check $customData
        Uninstall-Setup $exe
        Invoke-UpgradeFixture check $profileDir
        Invoke-UpgradeFixture check $customData
        Write-Output 'Verified v0.3.3 upgrade and retained progress, note, bookmark, source and snapshot.'

        # Exercise the official Inno upgrade with both a surviving default
        # profile and a fresh v0.4 custom profile. Use production storage
        # checks on the runner so installer testing needs no OpenGL context.
        # The separate -UpgradeFromZip path also launches both real clients.
        $setup04 = Join-Path $scratch 'RustLab-0.4.0-Setup-x64.exe'
        Invoke-WebRequest -Uri "$release/v0.4.0/RustLab-0.4.0-Setup-x64.exe" -OutFile $setup04
        if ((Get-FileHash -LiteralPath $setup04).Hash -ne 'AA7D8D4DCB77DF8909C4F8A0FDEFCA4D01A5111DB400075AD25D23961159B841') {
            throw 'Unexpected v0.4.0 installer hash.'
        }
        $custom04 = Join-Path $scratch 'v04 新学习档案'
        $env:RUSTLAB_HOME = $custom04
        Invoke-UpgradeFixture seed04 $custom04
        Invoke-Silent $setup04
        if ((Get-Item -LiteralPath $exe).VersionInfo.ProductVersion -ne '0.4.0' -or
            (Get-ItemProperty $reg).DisplayVersion -ne '0.4.0') { throw 'v0.4.0 setup failed.' }
        Assert-LinkTarget $link $exe
        foreach ($root in $profileDir, $custom04) {
            Invoke-UpgradeFixture check $root
        }
        Invoke-Silent $setup
        Assert-Installed $exe
        foreach ($root in $profileDir, $custom04) {
            Invoke-UpgradeFixture check $root
            Invoke-UpgradeFixture draft $root
            Invoke-UpgradeFixture checkdraft $root
        }
        Uninstall-Setup $exe
        Invoke-UpgradeFixture checkdraft $profileDir
        Invoke-UpgradeFixture checkdraft $custom04
        Write-Output 'Verified v0.4.0 in-place upgrade, settings, earlier records and v0.5.0 drafts after uninstall.'
    }

    Write-Output "SHA-256 $hash"
    if ($env:GITHUB_STEP_SUMMARY) {
        "Windows x64 ZIP · SHA-256: $hash" >> $env:GITHUB_STEP_SUMMARY
    }
} finally {
    $env:RUSTLAB_HOME = $originalHome
    Pop-Location
}
