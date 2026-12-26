#Requires -Version 7.0
[CmdletBinding()]
param(
    [ValidateSet('timings','strings','semantic','autocomplete','editor','editor-small','appearance','feedback','borrow','borrow-small','conflict','conflict-small','practice','sequence','sequence-small','files','files-small','case','case-small','batch','batch-small','regression','regression-small','stop','normal','zoom','lab','narrow')]
    [string[]]$Scene = @('timings','autocomplete','editor','editor-small','appearance','feedback','borrow','borrow-small','conflict','conflict-small','practice','sequence','sequence-small','files','files-small','case','case-small','batch','batch-small','regression','regression-small','stop','normal','zoom','lab','narrow')
)

$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath (Join-Path $PSScriptRoot '..')
try {
    # A replay build must never replace the regular client used by package checks.
    mise exec -- cargo build --release --locked --features ui-replay -p rustlab-app --target-dir target/ui-replay
    if ($LASTEXITCODE -ne 0) { throw '回放版本构建失败' }
    $client = (Resolve-Path -LiteralPath 'target/ui-replay/release/rustlab-app.exe').Path
    $counts = @{strings=231; semantic=191; autocomplete=208; editor=339; 'editor-small'=339; appearance=405; feedback=185; stop=61; normal=227; zoom=89; lab=155; narrow=227}
    foreach ($name in $Scene) {
        $folder = switch ($name) {
            'normal' {'replay'}
            'narrow' {'narrow'}
            'timings' {'timings'}
            default {"$name-replay"}
        }
        $dir = Join-Path $PWD "target/$folder"
        $log = Join-Path $PWD "target/$name-error.log"
        $arguments = if ($name -eq 'normal') {'--replay'} else {"--replay --$name"}
        $start = Get-Date
        $instance = Start-Process -FilePath $client -ArgumentList $arguments -WindowStyle Hidden -PassThru -RedirectStandardError $log
        if (!$instance.WaitForExit(360000)) { throw "回放超时 $name，测试进程号 $($instance.Id)" }
        if ($instance.ExitCode -ne 0) {
            Get-Content -LiteralPath $log -Tail 16
            throw "回放失败 $name，退出码 $($instance.ExitCode)"
        }
        if ($name -eq 'timings') {
            $csv = Get-Item -LiteralPath (Join-Path $dir 'frame-times.csv')
            $rows = @(Import-Csv -LiteralPath $csv.FullName)
            if ($csv.LastWriteTime -lt $start -or $rows.Count -ne 680) { throw '帧计时记录不完整' }
            foreach ($field in 'interval_ms','update_ms') {
                $series = @($rows | ForEach-Object { [double]$_.$field } | Sort-Object)
                $p95 = $series[[int][math]::Ceiling($series.Count*0.95)-1]
                $p99 = $series[[int][math]::Ceiling($series.Count*0.99)-1]
                $slow = @($series | Where-Object { $_ -gt (1000/60) }).Count
                Write-Output "$field   P95 $p95   P99 $p99   Max $($series[-1])   超过 16.67 ms 共 $slow / $($rows.Count)"
            }
        } else {
            $indices = if ($name -in 'sequence','sequence-small') {
                10,20,24,30,38,54,72,105,126,144,181,196,200,206,213,228,265,283,318,358,429,460,480
            } elseif ($name -in 'files','files-small') {
                10,20,24,30,38,54,72,97,113,140,165,204,224,266,288,330,359,379,403,433,456,479,500,519,541,575,620,645,690,730
            } elseif ($name -in 'regression','regression-small') {
                10,29,53,102,125,153,187,209,234,284,309,318,332,357,403,436,477,505,535,548,555,566,578,607,633,667,707,741,763,789,841,899,958,992,1036,1053,1069,1089,1106,1139,1159,1172,1187,1220,1267,1297,1325,1364,1380
            } elseif ($name -in 'batch','batch-small') {
                9,37,69,81,88,111,125,143,162,182,202,247,273,284,313,326,351,368,407,453,482,493,507,527,541,572,610,653,671,679,693,728,758,800,850,872,893,910,953,1008
            } elseif ($name -in 'case','case-small') {
                10,26,40,47,55,63,80,101,121,135,139,144,150,157,164,174,198,211,221,239,250,290,332,349,401,425,444,456,465,483,512,535,555,570,590,602,610,636,700
            } elseif ($name -eq 'practice') {
                9,28,66,87,113,166,208
            } elseif ($name -in 'conflict','conflict-small') {
                3,21,35,37,48,50,61,68,82,96,98,113,124,155,172,216,236,288
            } elseif ($name -in 'borrow','borrow-small') {
                3,21,37,50,68,96,124,172,216,236,288
            } else {
                0..($counts[$name]-1)
            }
            foreach ($i in $indices) {
                $file = Get-Item -LiteralPath (Join-Path $dir ('frame-{0:D3}.png' -f $i))
                if ($file.LastWriteTime -lt $start -or $file.Length -eq 0) { throw "缺少有效回放帧 $($file.FullName)" }
            }
            Write-Output "$name   $($indices.Count) 帧   $dir"
        }
    }
} finally {
    Pop-Location
}
