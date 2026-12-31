#requires -Version 7
param(
  [Parameter(Mandatory=$true)][string]$Cli,
  [Parameter(Mandatory=$true)][string]$OriginalPath,
  [Parameter(Mandatory=$true)][string]$Profile,
  [int]$Rounds = 3,
  [Parameter(Mandatory=$true)][string]$Report
)
# TR-9G opt-in 正式 CLI 生命周期复验：启动 -> 键盘进场到 playing -> WM_CLOSE 退出 -> 重开。
# 不调用 SetForegroundWindow，不移动系统鼠标；仅向该进程主窗口投递定向窗口消息。
# 必须显式传 -Profile 指向隔离 USERPROFILE，绝不使用真实用户目录。
$ErrorActionPreference = 'Stop'
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Tr9gWin {
  [DllImport("user32.dll", SetLastError=true)] public static extern bool PostMessageW(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam);
}
"@
$WM_KEYDOWN = 0x0100
$WM_KEYUP = 0x0101
$WM_CLOSE = 0x0010
$VK_RETURN = 0x0D

if (-not (Test-Path -LiteralPath (Join-Path $Profile 'Documents\My Games\Terraria\Players'))) {
  throw "isolated profile has no seeded Players directory: $Profile"
}
$saveRoot = Join-Path $Profile 'Documents\My Games\Terraria'
$statePath = Join-Path (Split-Path -Parent $Report) 'tr9g-lifecycle-state.json'
$roundsOut = @()
function Save-State([string]$path, [string]$screen) {
  $line = Get-Content -LiteralPath $path -Raw -ErrorAction SilentlyContinue
  if ($line -match "screen=$([regex]::Escape($screen))\b") { return $true }
  return $false
}
function Hash-Saves {
  $items = Get-ChildItem -LiteralPath $saveRoot -Recurse -File -Include *.plr,*.wld,*.bak |
    Sort-Object FullName | ForEach-Object {
      [ordered]@{ path = $_.FullName.Substring($saveRoot.Length + 1); size = $_.Length; sha256 = (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash; mtime = $_.LastWriteTimeUtc.ToString('o') }
    }
  return @($items)
}
function Send-Enter([IntPtr]$h) {
  [void][Tr9gWin]::PostMessageW($h, $WM_KEYDOWN, [IntPtr]$VK_RETURN, [IntPtr]0)
  Start-Sleep -Milliseconds 120
  [void][Tr9gWin]::PostMessageW($h, $WM_KEYUP, [IntPtr]$VK_RETURN, [IntPtr]0)
}
function Wait-Screen([string]$path, [string]$screen, [int]$timeoutMs = 20000) {
  $deadline = (Get-Date).AddMilliseconds($timeoutMs)
  while ((Get-Date) -lt $deadline) {
    if (Save-State $path $screen) { return $true }
    Start-Sleep -Milliseconds 200
  }
  return $false
}

for ($i = 1; $i -le $Rounds; $i++) {
  $roundState = Join-Path (Split-Path -Parent $Report) ("tr9g-lifecycle-round{0}.status" -f $i)
  $outLog = Join-Path (Split-Path -Parent $Report) ("tr9g-lifecycle-round{0}.out.log" -f $i)
  $errLog = Join-Path (Split-Path -Parent $Report) ("tr9g-lifecycle-round{0}.err.log" -f $i)
  Remove-Item -LiteralPath $roundState,$outLog,$errLog -Force -ErrorAction SilentlyContinue
  $psi = [System.Diagnostics.ProcessStartInfo]::new()
  $psi.FileName = (Get-Command node).Source
  $psi.Arguments = "`"$Cli`" emulate --path `"$OriginalPath`""
  $psi.WorkingDirectory = Split-Path -Parent (Split-Path -Parent $Cli)
  $psi.UseShellExecute = $false
  $psi.RedirectStandardOutput = $true
  $psi.RedirectStandardError = $true
  $psi.Environment['USERPROFILE'] = $Profile
  $psi.Environment['HOME'] = $Profile
  $psi.Environment['TR_DEV_STATUS'] = '1'
  $psi.Environment['TR_DEV_STATUS_PATH'] = $roundState
  $proc = [System.Diagnostics.Process]::new()
  $proc.StartInfo = $psi
  $started = $proc.Start()
  $outTask = $proc.StandardOutput.ReadToEndAsync()
  $errTask = $proc.StandardError.ReadToEndAsync()
  $hwnd = [IntPtr]::Zero
  $deadline = (Get-Date).AddSeconds(20)
  while ((Get-Date) -lt $deadline -and $hwnd -eq [IntPtr]::Zero) {
    Start-Sleep -Milliseconds 200
    $proc.Refresh()
    if ($proc.HasExited) { break }
    $hwnd = $proc.MainWindowHandle
  }
  $windowSeen = $hwnd -ne [IntPtr]::Zero
  Start-Sleep -Seconds 2
  $keysSent = 0
  $playing = $false
  if ($windowSeen -and -not $proc.HasExited) {
    # 标题 Enter -> 角色选择；选中唯一自有角色 Enter -> 世界选择；
    # 首次 Enter 仅高亮世界，第二次 Enter 进场。状态文件只在 playing 后由产品写出。
    for ($n = 1; $n -le 4; $n++) {
      Send-Enter $hwnd
      $keysSent++
      Start-Sleep -Milliseconds 700
    }
    $playing = Wait-Screen $roundState 'playing' 20000
  }
  Start-Sleep -Seconds 2
  if (-not $proc.HasExited -and $hwnd -ne [IntPtr]::Zero) {
    [void][Tr9gWin]::PostMessageW($hwnd, $WM_CLOSE, [IntPtr]0, [IntPtr]0)
  }
  $exited = $proc.WaitForExit(20000)
  if (-not $exited) { try { $proc.Kill($true) } catch {} }
  try { $proc.WaitForExit(5000) | Out-Null } catch {}
  $outTask.Wait(5000) | Out-Null
  $errTask.Wait(5000) | Out-Null
  Set-Content -LiteralPath $outLog -Value $outTask.Result -Encoding utf8
  Set-Content -LiteralPath $errLog -Value $errTask.Result -Encoding utf8
  $proc.Refresh()
  $residue = $false
  try { $residue = -not $proc.HasExited } catch {}
  if ($proc.HasExited) {
    try { $p2 = Get-Process -Id $proc.Id -ErrorAction Stop; $residue = $true } catch {}
  }
  $roundsOut += [ordered]@{
    round = $i
    pid = $proc.Id
    window_handle = $hwnd.ToInt64()
    window_seen = $windowSeen
    keys_sent = $keysSent
    playing = $playing
    exit_code = if ($proc.HasExited) { $proc.ExitCode } else { $null }
    exited_gracefully = $exited -and $proc.HasExited
    process_residue = $residue
    saves_after = Hash-Saves
  }
}
$reportObj = [ordered]@{ schema = 'terraria.desktop-lifecycle/v2'; status = 'unknown'; rounds = $roundsOut }
$failed = @($roundsOut | Where-Object { -not $_.window_seen -or -not $_.playing -or -not $_.exited_gracefully -or $_.process_residue -or $_.exit_code -ne 0 })
$reportObj.status = if ($failed.Count -eq 0 -and $roundsOut.Count -eq $Rounds) { 'passed' } else { 'failed' }
$reportObj | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $Report -Encoding utf8
Write-Host ("lifecycle status={0} rounds={1} failed={2}" -f $reportObj.status, $roundsOut.Count, $failed.Count)
if ($reportObj.status -ne 'passed') { exit 1 }
