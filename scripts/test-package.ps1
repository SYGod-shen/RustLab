#Requires -Version 7.0
[CmdletBinding()]
param(
    [string]$PackagePath = 'dist/RustLab-windows-x64.zip',
    [string]$UpgradeFromZip,
    # When rechecking a downloaded CI ZIP, use the installed EXE hash from
    # the matching job. On the runner the local release build is mandatory.
    [ValidatePattern('^[A-Fa-f0-9]{64}$')]
    [string]$ExpectedClientHash,
    [switch]$CheckInstallation
)

$ErrorActionPreference = 'Stop'
$originalHome = $env:RUSTLAB_HOME
$targetVersion = '0.7.0'
$zip033 = '6cd159ba7d74cb961b25c44f1daf01df7a82ab5e7f991d2732fa92c6e25659e2'
$exe033 = '14b8e88e491882648f1195575cbb438df700dbbfea617a86ddd1f191b9188689'
$exe060 = 'D9C9F7C9F92552EAB822301EEF5EE5ADD1B8DA7B3A314F77ED2CFDFE8976C6C3'
Push-Location -LiteralPath (Join-Path $PSScriptRoot '..')
try {
    $zip = (Resolve-Path -LiteralPath $PackagePath).Path
    $files = @{
        'RustLab/RustLab.exe' = 'target/release/rustlab-app.exe'
        'RustLab/install.ps1' = 'scripts/install.ps1'
        'RustLab/README.md' = 'README.md'
    }
    if ($ExpectedClientHash) {
        if ($CheckInstallation -or !$UpgradeFromZip) {
            throw 'An external client hash is only allowed for portable upgrade verification.'
        }
        $built = $ExpectedClientHash
    } else {
        $built = (Get-FileHash -LiteralPath $files['RustLab/RustLab.exe']).Hash
        $info = (Get-Item -LiteralPath $files['RustLab/RustLab.exe']).VersionInfo
        if ($info.ProductVersion -ne $targetVersion -or $info.FileVersion -ne $targetVersion -or $info.FileDescription -ne 'RustLab') {
            throw "Expected the regular Windows build $targetVersion."
        }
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
            $expected = if ($entry.FullName -eq 'RustLab/RustLab.exe') {
                $built
            } else {
                (Get-FileHash -LiteralPath $files[$entry.FullName] -Algorithm SHA256).Hash
            }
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
    Write-Output "Verified regular Windows client SHA-256 $built"

    $setupName = "RustLab-$targetVersion-Setup-x64.exe"
    $setup = Join-Path (Split-Path -LiteralPath $zip) $setupName
    if ($CheckInstallation -or (Test-Path -LiteralPath $setup)) {
        $setupHash = (Get-FileHash -LiteralPath $setup -Algorithm SHA256).Hash
        if ((Get-Content -LiteralPath "$setup.sha256" -Raw).Trim() -ne "$setupHash  $setupName") {
            throw 'Invalid Setup checksum.'
        }
        Write-Output "Verified $setupName SHA-256 $setupHash"
    }

    function Invoke-UpgradeFixture([string]$Mode, [string]$Root) {
        mise exec -- cargo run --locked -p rustlab-storage --example upgrade_check -- $Mode $Root
        if ($LASTEXITCODE -ne 0) { throw "Learner profile check failed ($Mode)." }
    }

    # All samples belong to marked, isolated profiles. v0.6 already had its
    # 04-10 scene. Only the two independent test libraries are new to v0.7.
    $lessonFiles = @{
        'TaskFlow/04-10/src/main.rs' = 'fn main() { /* 04-10 保留删除后的顺序 */ }'
        'TaskFlow/05-10/src/main.rs' = 'fn main() { let path = std::path::Path::new("taskflow.json"); /* 只读 */ }'
        'TaskFlow/05-10/taskflow.json' = '[{"title":"旧任务","done":true}]'
        'TaskFlow/07-08/src/main.rs' = 'fn matches(title: &str, key: &str) -> bool { title.contains(key) } fn main() {}'
    }
    $savedScene = @{
        'self-tests/04-10.json' = Get-Content -LiteralPath "$PSScriptRoot/fixtures/04-10-scene.json" -Raw
    }
    $personalTests = @{
        'self-tests/07-08.json' = Get-Content -LiteralPath "$PSScriptRoot/fixtures/07-08-cases.json" -Raw
        'regression-tests/04-10.json' = Get-Content -LiteralPath "$PSScriptRoot/fixtures/04-10-regression.json" -Raw
    }
    $allFiles = $lessonFiles + $savedScene + $personalTests
    function Assert-ProfileFiles([string]$Root, [hashtable]$Samples, [switch]$Initialize) {
        if (!(Test-Path -LiteralPath (Join-Path $Root '.rustlab-upgrade-fixture') -PathType Leaf)) {
            throw 'Missing test profile.'
        }
        foreach ($sample in $Samples.GetEnumerator()) {
            $path = Join-Path $Root $sample.Key
            $bytes = [Text.Encoding]::UTF8.GetBytes($sample.Value)
            if ($Initialize) {
                [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($path))
                $output = [IO.File]::Open($path, [IO.FileMode]::CreateNew)
                try { $output.Write($bytes, 0, $bytes.Length) } finally { $output.Dispose() }
            }
            if (![Collections.StructuralComparisons]::StructuralEqualityComparer.Equals($bytes, [IO.File]::ReadAllBytes($path))) {
                throw "Changed learner file: $path"
            }
        }
    }

    function Test-RestoredLibraries([string]$Root) {
        Assert-ProfileFiles $Root $allFiles
        $before = $env:RUSTLAB_UPGRADE_FIXTURE
        try {
            # Render the real egui panels from a copy of the retained files,
            # without needing an OpenGL driver on the hosted runner.
            $env:RUSTLAB_UPGRADE_FIXTURE = $Root
            $output = mise exec -- cargo test --locked -p rustlab-app interaction_tests::release::reopen_upgraded_libraries -- --exact
            $code = $LASTEXITCODE
            $output
            if ($code -ne 0 -or !($output -match 'test result: ok\. 1 passed;')) {
                throw "The restored client did not reopen both personal libraries in $Root."
            }
        } finally {
            $env:RUSTLAB_UPGRADE_FIXTURE = $before
        }
    }

    # A screenshot closes the real client after rendering the selected page.
    # Always give the child an explicit, synthetic profile, even on the runner.
    function Test-ProfileClient([string]$Client, [string]$Root, [string]$Picture, [string]$Screen = 'review') {
        if (!(Test-Path -LiteralPath (Join-Path $Root '.rustlab-upgrade-fixture'))) { throw 'Missing test profile.' }
        $homeBefore = $env:RUSTLAB_HOME
        $shotBefore = $env:RUSTLAB_SCREENSHOT
        $screenBefore = $env:RUSTLAB_SCREEN
        try {
            $env:RUSTLAB_HOME = $Root
            $env:RUSTLAB_SCREENSHOT = $Picture
            $env:RUSTLAB_SCREEN = $Screen
            $app = Start-Process -FilePath $Client -PassThru -WindowStyle Hidden
            if (!$app.WaitForExit(60000) -or $app.ExitCode -ne 0 -or !(Test-Path -LiteralPath $Picture) -or
                (Get-Item -LiteralPath $Picture).Length -eq 0) {
                throw "Failed to render test profile with $Client"
            }
            Write-Output "Rendered $Screen with $Client -> $Picture"
        } finally {
            $env:RUSTLAB_HOME = $homeBefore
            $env:RUSTLAB_SCREENSHOT = $shotBefore
            $env:RUSTLAB_SCREEN = $screenBefore
        }
    }

    if ($UpgradeFromZip) {
        $previous = (Resolve-Path -LiteralPath $UpgradeFromZip).Path
        $previousHash = (Get-FileHash -LiteralPath $previous).Hash
        $versionFrom = if ($previousHash -eq $zip033) { '0.3.3' }
        foreach ($candidate in '0.6.0', '0.5.0', '0.4.0') {
            # Trust the published checksum in the repository, not a sidecar
            # supplied with the ZIP whose executable we are about to launch.
            if ((Get-Content -LiteralPath "docs/v$candidate.md") -contains "$previousHash  RustLab-windows-x64.zip") {
                $versionFrom = $candidate
                break
            }
        }
        if (!$versionFrom) { throw 'Expected an official v0.3.3, v0.4.0, v0.5.0 or v0.6.0 portable ZIP.' }
        Write-Output "Verified official v$versionFrom ZIP SHA-256 $previousHash"
        $scratch = Join-Path $PWD "target/upgrade-$([guid]::NewGuid())"
        $root = Join-Path $scratch '模拟学习档案'
        Expand-Archive -LiteralPath $previous -DestinationPath (Join-Path $scratch "v$versionFrom")
        Expand-Archive -LiteralPath $zip -DestinationPath (Join-Path $scratch "v$targetVersion")
        $oldClient = Join-Path $scratch "v$versionFrom/RustLab/RustLab.exe"
        $newClient = Join-Path $scratch "v$targetVersion/RustLab/RustLab.exe"
        # v0.3.3 predates PE version resources, so use its known EXE hash.
        if (($versionFrom -eq '0.3.3' -and (Get-FileHash -LiteralPath $oldClient).Hash -ne $exe033) -or
            ($versionFrom -ne '0.3.3' -and (Get-Item -LiteralPath $oldClient).VersionInfo.ProductVersion -ne $versionFrom) -or
            ($versionFrom -eq '0.6.0' -and (Get-FileHash -LiteralPath $oldClient).Hash -ne $exe060)) {
            throw "Expected portable client v$versionFrom."
        }
        $info = (Get-Item -LiteralPath $newClient).VersionInfo
        if ($info.ProductVersion -ne $targetVersion -or $info.FileVersion -ne $targetVersion -or
            $info.FileDescription -ne 'RustLab' -or (Get-FileHash -LiteralPath $newClient).Hash -ne $built) {
            throw 'Unexpected portable client version or hash.'
        }
        $seed = switch ($versionFrom) {
            '0.3.3' { 'seed' }
            '0.6.0' { 'seed06' }
            default { 'seed04' }
        }
        Invoke-UpgradeFixture $seed $root
        $mode = 'check'
        if ($versionFrom -in '0.5.0', '0.6.0') {
            Invoke-UpgradeFixture draft $root
            $mode = 'checkdraft'
        }
        $existing = if ($versionFrom -eq '0.6.0') { $lessonFiles + $savedScene } else { $lessonFiles }
        Assert-ProfileFiles $root $existing -Initialize
        Test-ProfileClient $oldClient $root (Join-Path $scratch "v$versionFrom.png")
        Invoke-UpgradeFixture $mode $root
        Assert-ProfileFiles $root $existing
        if ($versionFrom -eq '0.6.0') {
            $oldScene = Join-Path $scratch '原版场景'
            Copy-Item -LiteralPath $root -Destination $oldScene -Recurse
            Test-ProfileClient $oldClient $oldScene (Join-Path $scratch 'old-sequence.png') 'sequence'
            Assert-ProfileFiles $oldScene $existing
        }
        Test-ProfileClient $newClient $root (Join-Path $scratch "v$targetVersion.png")
        Invoke-UpgradeFixture $mode $root
        Assert-ProfileFiles $root $existing
        if ($mode -eq 'check') { Invoke-UpgradeFixture draft $root }
        if ($versionFrom -ne '0.6.0') { Assert-ProfileFiles $root $savedScene -Initialize }
        Assert-ProfileFiles $root $personalTests -Initialize
        Test-ProfileClient $newClient $root (Join-Path $scratch 'draft.png')
        Invoke-UpgradeFixture checkdraft $root
        Assert-ProfileFiles $root $allFiles
        # Entering 04-10 changes the recent list. Render a second copy so
        # the original fixture remains available for further checks.
        $sceneRoot = Join-Path $scratch '场景重开'
        Copy-Item -LiteralPath $root -Destination $sceneRoot -Recurse
        foreach ($screen in 'sequence','regression','files','case','batch') {
            Test-ProfileClient $newClient $sceneRoot (Join-Path $scratch "$screen.png") $screen
            Assert-ProfileFiles $sceneRoot $allFiles
        }
        foreach ($lesson in '04-10','05-10','07-08') {
            if (!(Test-Path -LiteralPath (Join-Path $sceneRoot "TaskFlow/$lesson/Cargo.toml"))) {
                throw "The upgraded client did not open $lesson."
            }
        }
        if ((Get-ChildItem -LiteralPath $sceneRoot -Directory | Where-Object {
            $_.Name -match '^(sequence-|personal-|regression-cache|acceptance$|trial-data$)'
        }) -or (Test-Path -LiteralPath (Join-Path (Split-Path $newClient) 'trial-data'))) {
            throw 'Opening a library must not start tests or use a trial profile.'
        }
        Invoke-UpgradeFixture checkreopen $sceneRoot
        Write-Output "Verified v$versionFrom to v$targetVersion portable upgrade, 04-10 scene and regression, 05-10 data, 07-08 tests, drafts, passes and snapshots in $scratch"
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
            if ($version -ne $targetVersion) { throw "Unexpected installed version '$version'." }
            Assert-LinkTarget $link $Path
            $entry = Get-ItemProperty $reg
            if ($entry.DisplayVersion -ne $targetVersion -or $entry.DisplayName -notlike 'RustLab*' -or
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
        Invoke-WebRequest -Uri "$release/v0.3.3/RustLab-windows-x64.zip" -OutFile $previous -MaximumRetryCount 2
        if ((Get-FileHash -LiteralPath $previous).Hash -ne $zip033) {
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
        Invoke-WebRequest -Uri "$release/v0.4.0/RustLab-0.4.0-Setup-x64.exe" -OutFile $setup04 -MaximumRetryCount 2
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

        # The official v0.5.0 installer must upgrade in place with an
        # existing practice draft, lesson sources and a real taskflow.json.
        $setup05 = Join-Path $scratch 'RustLab-0.5.0-Setup-x64.exe'
        Invoke-WebRequest -Uri "$release/v0.5.0/RustLab-0.5.0-Setup-x64.exe" -OutFile $setup05 -MaximumRetryCount 2
        if ((Get-FileHash -LiteralPath $setup05).Hash -ne '648FD25129EEDECB86A89BDF2257A906087DCE79D09785A48C89513D6AA1A0A1') {
            throw 'Unexpected v0.5.0 installer hash.'
        }
        $custom05 = Join-Path $scratch 'v05 自定义学习档案'
        $env:RUSTLAB_HOME = $custom05
        Invoke-UpgradeFixture seed04 $custom05
        Invoke-UpgradeFixture draft $custom05
        Invoke-Silent $setup05
        if ((Get-Item -LiteralPath $exe).VersionInfo.ProductVersion -ne '0.5.0' -or
            (Get-ItemProperty $reg).DisplayVersion -ne '0.5.0') { throw 'v0.5.0 setup failed.' }
        Assert-LinkTarget $link $exe
        foreach ($root in $profileDir, $custom05) {
            Invoke-UpgradeFixture checkdraft $root
            Assert-ProfileFiles $root $lessonFiles -Initialize
        }
        Invoke-Silent $setup
        Assert-Installed $exe
        foreach ($root in $profileDir, $custom05) {
            Invoke-UpgradeFixture checkdraft $root
            Assert-ProfileFiles $root $lessonFiles
            Assert-ProfileFiles $root $savedScene -Initialize
        }
        Uninstall-Setup $exe
        foreach ($root in $profileDir, $custom05) {
            Invoke-UpgradeFixture checkdraft $root
            Assert-ProfileFiles $root ($lessonFiles + $savedScene)
        }
        Write-Output 'Verified v0.5.0 upgrade and uninstall with default and custom profiles, old progress, settings, practice drafts, 04-10 scenarios and 05-10 data.'

        # Keep the surviving default profile and a separate v0.6 profile
        # with a previously passed 07-08 now in review after two failures.
        $setup06 = Join-Path $scratch 'RustLab-0.6.0-Setup-x64.exe'
        Invoke-WebRequest -Uri "$release/v0.6.0/RustLab-0.6.0-Setup-x64.exe" -OutFile $setup06 -MaximumRetryCount 2
        if ((Get-FileHash -LiteralPath $setup06).Hash -ne '169BC06730D4894F07EA794A8A9F7FD63245DB0149BC5FFCD6E9062CDFE49D03') {
            throw 'Unexpected v0.6.0 installer hash.'
        }
        $custom06 = Join-Path $scratch 'v06 自定义学习档案'
        $env:RUSTLAB_HOME = $custom06
        Invoke-UpgradeFixture seed06 $custom06
        Invoke-UpgradeFixture draft $custom06
        Assert-ProfileFiles $custom06 ($lessonFiles + $savedScene) -Initialize
        Invoke-Silent $setup06
        if ((Get-Item -LiteralPath $exe).VersionInfo.ProductVersion -ne '0.6.0' -or
            (Get-ItemProperty $reg).DisplayVersion -ne '0.6.0' -or
            (Get-FileHash -LiteralPath $exe).Hash -ne $exe060) { throw 'v0.6.0 setup failed.' }
        Assert-LinkTarget $link $exe
        foreach ($root in $profileDir, $custom06) {
            Invoke-UpgradeFixture checkdraft $root
            Assert-ProfileFiles $root ($lessonFiles + $savedScene)
        }
        Write-Output "Verified official v0.6.0 installed EXE SHA-256 $exe060 with existing 04-10 scenes."
        Invoke-Silent $setup
        Assert-Installed $exe
        foreach ($root in $profileDir, $custom06) {
            Invoke-UpgradeFixture checkdraft $root
            Assert-ProfileFiles $root ($lessonFiles + $savedScene)
            Assert-ProfileFiles $root $personalTests -Initialize
            Test-RestoredLibraries $root
        }
        Write-Output 'Verified v0.6.0 in-place upgrade, default and custom profiles and both personal test panels.'
        Uninstall-Setup $exe
        foreach ($root in $profileDir, $custom06) {
            Invoke-UpgradeFixture checkdraft $root
            Assert-ProfileFiles $root $allFiles
        }
        Invoke-Silent $setup
        Assert-Installed $exe
        foreach ($root in $profileDir, $custom06) {
            Test-RestoredLibraries $root
            Invoke-UpgradeFixture checkdraft $root
        }
        Uninstall-Setup $exe
        foreach ($root in $profileDir, $custom06) {
            Invoke-UpgradeFixture checkdraft $root
            Assert-ProfileFiles $root $allFiles
        }
        Write-Output 'Verified reinstall, reopen and second uninstall retained old snapshots, review counts, drafts, 04-10 scene and regression, 05-10 file and 07-08 tests.'
    }

    Write-Output "SHA-256 $hash"
    if ($env:GITHUB_STEP_SUMMARY) {
        "Windows x64 ZIP · SHA-256: $hash" >> $env:GITHUB_STEP_SUMMARY
    }
} finally {
    $env:RUSTLAB_HOME = $originalHome
    Pop-Location
}
