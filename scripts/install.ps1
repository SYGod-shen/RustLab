#Requires -Version 7.0
[CmdletBinding()]
param([switch]$Uninstall)
$ErrorActionPreference = 'Stop'
if (Test-Path -LiteralPath "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\RustLab_is1") {
    throw "已通过安装向导安装 RustLab。请使用向导升级或通过 Windows 设置卸载。"
}
$target = Join-Path $env:LOCALAPPDATA 'Programs\RustLab'
$exe = Join-Path $target 'RustLab.exe'
$link = Join-Path ([Environment]::GetFolderPath('Programs')) 'RustLab.lnk'
if ($Uninstall) {
    if (Test-Path -LiteralPath $link) { Remove-Item -LiteralPath $link }
    if (Test-Path -LiteralPath $exe) { Remove-Item -LiteralPath $exe }
    Write-Output '已移除客户端，学习进度和源码保留在 %LOCALAPPDATA%\RustLab。'
    return
}
$source = Join-Path $PSScriptRoot 'RustLab.exe'
if (!(Test-Path -LiteralPath $source)) { throw '请在解压后的发布包中执行本脚本。' }
[void](New-Item -Path $target -ItemType Directory -Force)
Copy-Item -LiteralPath $source -Destination $exe -Force
$shell = New-Object -ComObject WScript.Shell
$shortcut = $shell.CreateShortcut($link)
$shortcut.TargetPath = $exe
$shortcut.WorkingDirectory = $target
$shortcut.Save()
Write-Output "RustLab 已安装。请从开始菜单启动，或直接运行 $exe。"
