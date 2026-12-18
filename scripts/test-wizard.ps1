#Requires -Version 7.0
# Exercise the real Chinese wizard without depending on desktop focus or mouse coordinates.
param([Parameter(Mandatory)][string]$Setup)
$ErrorActionPreference = 'Stop'
if (!$IsWindows -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') { throw 'Disposable Windows runner required.' }
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
public static class WizardControls {
    delegate bool Visit(IntPtr window, IntPtr arg);
    [DllImport("user32")] static extern bool EnumWindows(Visit callback, IntPtr arg);
    [DllImport("user32")] static extern bool EnumChildWindows(IntPtr parent, Visit callback, IntPtr arg);
    [DllImport("user32")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32")] static extern bool IsWindowEnabled(IntPtr window);
    [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr window, out int pid);
    [DllImport("user32", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr window, StringBuilder name, int length);
    [DllImport("user32", CharSet=CharSet.Unicode)] static extern IntPtr SendMessageTimeout(IntPtr window, uint msg, IntPtr size, StringBuilder text, uint flags, uint timeout, out IntPtr result);
    [DllImport("user32")] public static extern bool PostMessage(IntPtr window, uint msg, IntPtr wp, IntPtr lp);
    static string Class(IntPtr h) {
        var name = new StringBuilder(100);
        GetClassName(h,name,name.Capacity);
        return name.ToString();
    }
    public static Dictionary<string,IntPtr> Read(int parent) {
        var controls = new Dictionary<string,IntPtr>();
        EnumWindows((form,unused) => {
            if (Class(form) != "TWizardForm" || !IsWindowVisible(form)) return true;
            GetWindowThreadProcessId(form, out int pid);
            if (pid != parent) return true;
            EnumChildWindows(form,(h,arg) => {
                if (!IsWindowVisible(h) || !IsWindowEnabled(h)) return true;
                var text = new StringBuilder(512);
                SendMessageTimeout(h,13,(IntPtr)text.Capacity,text,2,500,out _);
                if (text.Length > 0) controls[text.ToString()] = h;
                return true;
            },IntPtr.Zero);
            return false;
        },IntPtr.Zero);
        return controls;
    }
}
'@
$loader = Start-Process -FilePath $Setup -ArgumentList '/SP- /NORESTART' -PassThru
$deadline = [DateTime]::UtcNow.AddSeconds(75)
$seen = @()
$expected = Join-Path $env:LOCALAPPDATA 'Programs\RustLab'
$wizard = $null
while ([DateTime]::UtcNow -lt $deadline -and !$loader.HasExited) {
    Start-Sleep -Milliseconds 300
    if (!$wizard) {
        $wizard = Get-CimInstance Win32_Process -Filter "ParentProcessId = $($loader.Id)" |
            Where-Object Name -Like '*.tmp' | Select-Object -First 1
        if (!$wizard) { continue }
    }
    $controls = [WizardControls]::Read($wizard.ProcessId)
    $visible = $controls.Keys -join ' | '
    if ($visible -ne $lastVisible) { Write-Output "Visible controls: $visible"; $lastVisible = $visible }
    $button = $controls.Keys | Where-Object { $_ -match '^(下一步|安装\(&I\)|完成\(&F\))' } | Select-Object -First 1
    if (!$button) { continue }
    $page = switch -Regex ($button) {
        '^安装' { 'ready'; break }
        '^完成' { 'finish'; break }
        default {
            if (!$seen.Count) { 'welcome' }
            elseif ($controls.ContainsKey($expected)) { 'directory' }
            else { 'tasks' }
        }
    }
    if ($page -in $seen) { continue }
    Write-Output "Wizard $page - $button"
    if (![WizardControls]::PostMessage($controls[$button],0xF5,0,0)) { throw 'BM_CLICK failed.' }
    $seen += $page
}
if (!$loader.HasExited -or $loader.ExitCode -ne 0 -or ($seen -join ',') -ne 'welcome,directory,tasks,ready,finish') {
    throw "Unexpected wizard flow: $seen"
}
