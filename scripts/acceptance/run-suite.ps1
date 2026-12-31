# TR-9C 验收运行器：默认回归（外部观察零窗口/零设备/零个人目录写入/零残留进程）与专项/负向任务。
# 用法：
#   pwsh -NoProfile -File scripts/acceptance/run-suite.ps1 -Suite default -Report out/default.json
#   pwsh -NoProfile -File scripts/acceptance/run-suite.ps1 -Suite offscreen-dx12 -Report out/offscreen.json
#   pwsh -NoProfile -File scripts/acceptance/run-suite.ps1 -Suite desktop-window -OptInDesktop -Report out/desktop.json
#   pwsh -NoProfile -File scripts/acceptance/run-suite.ps1 -Suite negative -Report out/negative.json
param(
  [Parameter(Mandatory = $true)][string]$Suite,
  [string]$Report = '',
  [switch]$OptInDesktop,
  [switch]$OptInAudio
)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$manifest = Get-Content -Raw (Join-Path $PSScriptRoot 'manifest.json') | ConvertFrom-Json
$tmp = Join-Path $env:TEMP ('tr-acceptance-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tmp -Force | Out-Null

Add-Type @"
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
public static class TrWinObs {
    delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumWindowsProc cb, IntPtr lParam);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint pid);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hWnd);
    public static string[] VisibleWindowKeys() {
        var list = new List<string>();
        EnumWindows((h, l) => {
            uint pid; GetWindowThreadProcessId(h, out pid);
            if (pid != 0 && IsWindowVisible(h)) list.Add(pid + ":" + h.ToInt64());
            return true;
        }, IntPtr.Zero);
        return list.ToArray();
    }
}
"@

# 设备初始化外部标记（不把静态导入的 d3d12/dxgi/d3dcompiler_47 误当初始化）：
# 创建 D3D12 设备后系统才会按需加载 d3d12core.dll；打开音频设备后才会加载 mmdevapi/audioses。
$deviceModulePattern = '^(d3d12core|mmdevapi|audioses|xaudio2_\d+)\.dll$'

function Get-DescendantPids([int]$RootPid) {
  $all = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId -ErrorAction SilentlyContinue
  $set = New-Object 'System.Collections.Generic.HashSet[int]'
  [void]$set.Add($RootPid)
  $changed = $true
  while ($changed) {
    $changed = $false
    foreach ($p in $all) {
      if ($set.Contains([int]$p.ParentProcessId) -and -not $set.Contains([int]$p.ProcessId)) {
        [void]$set.Add([int]$p.ProcessId); $changed = $true
      }
    }
  }
  return @($set | Where-Object { $_ -ne $RootPid })
}

function Invoke-Observed([string]$File, [string[]]$ChildArgs, [hashtable]$ExtraEnv, [int]$TimeoutSec = 1800) {
  $canary = Join-Path $tmp ('canary-' + [Guid]::NewGuid().ToString('N'))
  New-Item -ItemType Directory -Path $canary -Force | Out-Null
  $outFile = Join-Path $tmp ('stdout-' + [Guid]::NewGuid().ToString('N') + '.log')
  $errFile = Join-Path $tmp ('stderr-' + [Guid]::NewGuid().ToString('N') + '.log')
  $childTmp = Join-Path $tmp ('tmp-' + [Guid]::NewGuid().ToString('N'))
  New-Item -ItemType Directory -Path $childTmp -Force | Out-Null
  # 子进程临时目录放运行器独占临时区（E 盘），个人目录 canary 只用于检测私有目录写入。
  $envs = @{ USERPROFILE = $canary; HOME = $canary; TMP = $childTmp; TEMP = $childTmp }
  if ($ExtraEnv) { foreach ($k in $ExtraEnv.Keys) { $envs[$k] = $ExtraEnv[$k] } }
  $proc = Start-Process -FilePath $File -ArgumentList $ChildArgs -PassThru -NoNewWindow -RedirectStandardOutput $outFile -RedirectStandardError $errFile -Environment $envs
  $childPid = $proc.Id
  $seenWindows = New-Object 'System.Collections.Generic.HashSet[string]'
  $seenModules = New-Object 'System.Collections.Generic.HashSet[string]'
  $residue = @()
  $deadline = (Get-Date).AddSeconds($TimeoutSec)
  $tick = 0
  while (-not $proc.HasExited) {
    if ((Get-Date) -gt $deadline) { try { $proc.Kill($true) } catch {}; throw "observed child timed out after ${TimeoutSec}s" }
    $desc = @(Get-DescendantPids $childPid)
    $pids = @($childPid) + $desc
    foreach ($k in [TrWinObs]::VisibleWindowKeys()) {
      $pidText = ($k -split ':')[0]
      if ($pids -contains [int]$pidText) { [void]$seenWindows.Add($k) }
    }
    if ($tick % 4 -eq 0) {
      foreach ($p in $pids) {
        try {
          foreach ($m in (Get-Process -Id $p -ErrorAction SilentlyContinue).Modules) {
            if ($m.ModuleName -match $deviceModulePattern) { [void]$seenModules.Add($m.ModuleName.ToLower()) }
          }
        } catch {}
      }
    }
    $tick++
    Start-Sleep -Milliseconds 100
    $proc.Refresh()
  }
  $exit = $proc.ExitCode
  Start-Sleep -Milliseconds 400
  $residue = @(Get-DescendantPids $childPid | Where-Object { Get-Process -Id $_ -ErrorAction SilentlyContinue })
  $canaryFiles = @(Get-ChildItem -LiteralPath $canary -Recurse -Force -ErrorAction SilentlyContinue | ForEach-Object { $_.FullName.Substring($canary.Length).TrimStart('\') })
  return @{
    ExitCode = $exit
    StdOut = (Get-Content -Raw $outFile -ErrorAction SilentlyContinue)
    StdErr = (Get-Content -Raw $errFile -ErrorAction SilentlyContinue)
    WindowsCreated = @($seenWindows).Count
    WindowKeys = @($seenWindows)
    DeviceModules = @($seenModules | Sort-Object)
    ProcessResidue = @($residue).Count
    ResiduePids = @($residue)
    PrivateDirWrites = @($canaryFiles)
  }
}

$head = (& git -C $root rev-parse HEAD 2>$null)
$status = (& git -C $root status --porcelain 2>$null) -join "`n"
$lockHash = (Get-FileHash (Join-Path $root 'Cargo.lock') -Algorithm SHA256).Hash
$fingerprint = @{ git_head = "$head"; working_tree_dirty = [bool]$status; cargo_lock_sha256 = $lockHash }

function First-Diff([string]$Text) {
  if (-not $Text) { return $null }
  $lines = $Text -split "`r?`n"
  foreach ($ln in $lines) {
    if ($ln -match 'environment blocked:') { return $ln.Trim() }
  }
  foreach ($ln in $lines) {
    if ($ln -match "panicked at|assertion `|FAILED|error\[") { return $ln.Trim() }
  }
  return $null
}

$items = @()
$suiteStatus = 'passed'
$notes = @()

if ($Suite -eq 'default') {
  # 先构建（允许 cargo/rustup 使用真实 profile），再用已构建测试可执行文件在隔离 canary 下运行并由外部观察。
  $buildErr = Join-Path $tmp 'build.err'
  $jsonLines = & cargo test --manifest-path (Join-Path $root 'Cargo.toml') --workspace --locked --no-run --message-format=json 2>$buildErr
  if ($LASTEXITCODE -ne 0) { $suiteStatus = 'failed'; $notes += "default build failed: $(Get-Content -Raw $buildErr -ErrorAction SilentlyContinue)" }
  $exes = @()
  foreach ($line in $jsonLines) {
    try { $obj = $line | ConvertFrom-Json } catch { continue }
    if ($obj.reason -eq 'compiler-artifact' -and $obj.profile.test -eq $true -and $obj.executable) {
      $exes += @{ name = ($obj.target.name + ':' + ($obj.target.kind -join ',')); path = $obj.executable }
    }
  }
  $totalWindows = 0; $allModules = @(); $writes = @(); $residue = 0; $executed = 0
  $binObs = @()
  foreach ($exe in $exes) {
    $obs = Invoke-Observed -File $exe.path -ChildArgs @('--test-threads=1') -ExtraEnv @{} -TimeoutSec 2400
    $totalWindows += $obs.WindowsCreated
    $allModules += $obs.DeviceModules
    $writes += $obs.PrivateDirWrites
    $residue += $obs.ProcessResidue
    $binObs += [ordered]@{
      binary = $exe.name; exit_code = $obs.ExitCode; windows_created = $obs.WindowsCreated
      device_modules = @($obs.DeviceModules); private_dir_writes = @($obs.PrivateDirWrites)
      process_residue = $obs.ProcessResidue
    }
    $text = ($obs.StdOut + "`n" + $obs.StdErr)
    foreach ($ln in ($obs.StdOut -split "`r?`n")) {
      if ($ln -match '^test (.+?) \.\.\. (ok|FAILED|ignored)(?:, (.*))?$') {
        $name = $Matches[1]; $res = $Matches[2]; $why = $Matches[3]
        $status = switch ($res) { 'ok' { 'passed' } 'FAILED' { 'failed' } default { 'ignored' } }
        if ($res -ne 'ignored') { $executed++ }
        $items += [ordered]@{
          binary = $exe.name; test = $name; category = 'default'
          declared = ($res -ne 'ignored')
          executed = ($res -ne 'ignored')
          status = $status
          skip_reason = if ($res -eq 'ignored') { $why } else { $null }
          child_exit_code = if ($res -eq 'FAILED') { 101 } else { 0 }
          first_diff = if ($res -eq 'FAILED') { First-Diff $text } else { $null }
        }
        if ($res -eq 'FAILED') { $suiteStatus = 'failed' }
      }
    }
    if ($obs.ExitCode -ne 0) { $suiteStatus = 'failed'; $notes += "test binary $($exe.name) exited $($obs.ExitCode)" }
  }
  $zeroOk = ($totalWindows -eq 0) -and (@($allModules).Count -eq 0) -and (@($writes).Count -eq 0) -and ($residue -eq 0)
  if (-not $zeroOk) { $suiteStatus = 'failed'; $notes += "default observation invariant violated: windows=$totalWindows modules=$(@($allModules) -join ',') writes=$(@($writes) -join ',') residue=$residue" }
  $result = [ordered]@{
    schema = 'terraria.acceptance.report/v1'
    suite = 'default'; category = 'default'; platform = 'windows'
    requirements = @('no desktop session', 'no GPU', 'no personal save directory')
    device_actual = 'none (not initialized)'
    input_fingerprint = $fingerprint
    observer = [ordered]@{ windows_created = $totalWindows; device_modules = @($allModules | Sort-Object -Unique); private_dir_writes = @($writes); process_residue = $residue }
    declared_executable_count = $exes.Count; executed_test_count = $executed
    status = $suiteStatus; notes = $notes; items = $items; binary_observations = $binObs
  }
}
elseif ($Suite -eq 'negative') {
  foreach ($neg in $manifest.negative) {
    $def = $manifest.specialized.($neg.suite)
    $test = $def.tests[0]
    $envs = @{}
    foreach ($p in $def.opt_in_env.PSObject.Properties) { $envs[$p.Name] = [string]$p.Value }
    foreach ($p in $neg.env.PSObject.Properties) { $envs[$p.Name] = [string]$p.Value }
    $outFile = Join-Path $tmp ('neg-' + $neg.name + '.log')
    $oldEnv = @{}
    foreach ($k in $envs.Keys) { $oldEnv[$k] = [Environment]::GetEnvironmentVariable($k); [Environment]::SetEnvironmentVariable($k, $envs[$k]) }
    Push-Location $root
    try { $out = (& cargo test -q -p $test.package --lib $test.name -- --exact --ignored --nocapture 2>&1 | Out-String); $code = $LASTEXITCODE }
    finally { Pop-Location; foreach ($k in $envs.Keys) { [Environment]::SetEnvironmentVariable($k, $oldEnv[$k]) } }
    Set-Content -Path $outFile -Value $out -Encoding utf8
    $blocked = ($code -ne 0) -and ($out -match 'environment blocked:')
    $status = if ($blocked) { 'blocked_as_expected' } else { 'negative_failed' }
    if (-not $blocked) { $suiteStatus = 'failed' }
    $items += [ordered]@{
      name = $neg.name; suite = $neg.suite; test = $test.name; category = 'negative'
      declared = $true; executed = $true; status = $status; child_exit_code = $code
      expected = $neg.expect; skip_reason = if ($blocked) { First-Diff $out } else { $null }
      first_diff = if ($blocked) { $null } else { First-Diff $out }
    }
  }
  $result = [ordered]@{
    schema = 'terraria.acceptance.report/v1'; suite = 'negative'; category = 'negative'; platform = 'windows'
    input_fingerprint = $fingerprint; status = $suiteStatus; notes = $notes; items = $items
  }
}
else {
  if (-not $manifest.specialized.PSObject.Properties.Name.Contains($Suite)) { throw "unknown suite: $Suite" }
  $def = $manifest.specialized.$Suite
  $envs = @{}
  $optInAllowed = $true
  if ($Suite -eq 'desktop-window' -and -not $OptInDesktop) { $optInAllowed = $false }
  if ($Suite -eq 'device-audio' -and -not $OptInAudio) { $optInAllowed = $false }
  if ($optInAllowed) { foreach ($p in $def.opt_in_env.PSObject.Properties) { $envs[$p.Name] = [string]$p.Value } }
  $declared = @($def.tests).Count
  $executed = 0; $blockedCount = 0; $failedCount = 0
  $devices = @()
  foreach ($test in $def.tests) {
    $oldEnv = @{}
    foreach ($k in $envs.Keys) { $oldEnv[$k] = [Environment]::GetEnvironmentVariable($k); [Environment]::SetEnvironmentVariable($k, $envs[$k]) }
    Push-Location $root
    try { $out = (& cargo test -q -p $test.package --lib $test.name -- --exact --ignored --nocapture 2>&1 | Out-String); $code = $LASTEXITCODE }
    finally { Pop-Location; foreach ($k in $envs.Keys) { [Environment]::SetEnvironmentVariable($k, $oldEnv[$k]) } }
    $executed++
    $status = 'failed'; $skip = $null
    if ($code -eq 0) { $status = 'passed' }
    elseif ($out -match 'environment blocked:') { $status = 'blocked'; $skip = First-Diff $out; $blockedCount++ }
    else { $failedCount++; }
    if ($status -eq 'passed') {
      foreach ($m in [regex]::Matches($out, 'device=([^\r\n]+)')) { $devices += $m.Groups[1].Value.Trim() }
    }
    $items += [ordered]@{
      package = $test.package; test = $test.name; category = $def.category
      declared = $true; executed = $true; status = $status; child_exit_code = $code
      skip_reason = $skip; first_diff = if ($status -eq 'failed') { First-Diff $out } else { $null }
    }
  }
  if ($executed -lt $declared) { $failedCount++; $notes += "under-executed: declared=$declared executed=$executed" }
  if ($failedCount -gt 0) { $suiteStatus = 'failed' }
  elseif ($blockedCount -gt 0) { $suiteStatus = 'blocked' }
  $result = [ordered]@{
    schema = 'terraria.acceptance.report/v1'; suite = $Suite; category = $def.category; platform = 'windows'
    requirements = @($def.requirements)
    device_actual = if ($devices.Count -gt 0) { ($devices | Select-Object -Unique) -join '; ' } else { 'not detected' }
    declared_count = $declared; executed_count = $executed
    input_fingerprint = $fingerprint; status = $suiteStatus; notes = $notes; items = $items
  }
}

$result['runner_exit_code'] = if ($result.status -eq 'passed') { 0 } elseif ($result.status -eq 'blocked') { 3 } else { 2 }
if ($Report) {
  $dir = Split-Path -Parent $Report
  if ($dir) { New-Item -ItemType Directory -Path $dir -Force | Out-Null }
  $result | ConvertTo-Json -Depth 10 | Set-Content -Path $Report -Encoding utf8
}
$result | ConvertTo-Json -Depth 6 | Write-Host
Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
if ($result.status -eq 'passed') { exit 0 } elseif ($result.status -eq 'blocked') { exit 3 } else { exit 2 }
