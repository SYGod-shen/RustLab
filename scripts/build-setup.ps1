#Requires -Version 7.0
[CmdletBinding()]
param(
    [string]$OutputDirectory = 'dist',
    [string]$ToolDirectory
)
$ErrorActionPreference = 'Stop'

function Get-CheckedFile($Url, $Path, $Hash) {
    if ($ToolDirectory) {
        $source = Join-Path $ToolDirectory ([IO.Path]::GetFileName($Url))
        Copy-Item -LiteralPath $source -Destination $Path
    } else {
        Invoke-WebRequest -Uri $Url -OutFile $Path -MaximumRetryCount 2
    }
    if ((Get-FileHash -LiteralPath $Path).Hash -ne $Hash) { throw "SHA-256 mismatch for $Url" }
}

$dist = (Resolve-Path -LiteralPath $OutputDirectory).Path
$app = Join-Path $dist 'RustLab/RustLab.exe'
$version = (Get-Item -LiteralPath $app).VersionInfo.ProductVersion
if ($version -ne '0.7.0') { throw "Expected the 0.7.0 Windows build, found $version" }
$appHash = (Get-FileHash -LiteralPath $app).Hash
$work = [IO.Directory]::CreateTempSubdirectory('rustlab-inno-').FullName
$compiler = Join-Path $work 'inno.exe'
$language = Join-Path $work 'ChineseSimplified.isl'
$tools = Join-Path $work 'compiler'
try {
    Get-CheckedFile 'https://github.com/jrsoftware/issrc/releases/download/is-6_7_4/innosetup-6.7.4.exe' $compiler 'a549929319f9120716677c685535ca4671e4b937b5fdc87e2585f32d8eb30e8c'
    Get-CheckedFile 'https://raw.githubusercontent.com/jrsoftware/issrc/is-6_7_4/Files/Languages/Unofficial/ChineseSimplified.isl' $language '7d544b9bb1d142cfa11f2e5d3cc8abe2e55f8e066c5124e3772675aa236e1278'
    $result = Start-Process -FilePath $compiler -WindowStyle Hidden -ArgumentList "/PORTABLE=1 /CURRENTUSER /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /DIR=`"$tools`"" -Wait -PassThru
    if ($result.ExitCode) { throw "Compiler extraction failed ($($result.ExitCode))" }
    & (Join-Path $tools 'ISCC.exe') "/O$dist" "/DAppVersion=$version" "/DAppFile=$app" "/DAppHash=$appHash" "/DLanguageFile=$language" "$PSScriptRoot/RustLab.iss"
    if ($LASTEXITCODE) { throw "ISCC failed ($LASTEXITCODE)" }
    $name = "RustLab-$version-Setup-x64.exe"
    $setup = Join-Path $dist $name
    $hash = (Get-FileHash -LiteralPath $setup).Hash
    "$hash  $name" | Set-Content -Encoding ascii -LiteralPath "$setup.sha256"
    Write-Output "$name SHA-256 $hash"
    if ($env:GITHUB_STEP_SUMMARY) { "$name SHA-256 $hash" >> $env:GITHUB_STEP_SUMMARY }
} finally {
    $temp = [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetFullPath([IO.Path]::GetTempPath()))
    $created = Get-Item -LiteralPath $work
    if ($created.Parent.FullName -ne $temp -or $created.Name -notlike 'rustlab-inno-*' -or
        ($created.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Unexpected compiler scratch path: $work"
    }
    Remove-Item -LiteralPath $created.FullName -Recurse -Force
}
