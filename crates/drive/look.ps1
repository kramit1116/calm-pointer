# For the Windows runner: what Narrator would be told of the main window, and pictures of every screen.
# Pictures are written into the log as base64, because that is what can be read back afterwards.
param([string]$Exe = ".\calm-pointer-test.exe", [string]$Drive = "target\release\drive.exe")
$ErrorActionPreference = "Stop"
$Drive = (Resolve-Path $Drive).Path
$Exe = (Resolve-Path $Exe).Path
$work = Join-Path $env:TEMP "calm-look"
Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force "$work\data\calm-pointer" | Out-Null
$env:APPDATA = "$work\data"
$failed = $false

[Console]::OutputEncoding = [Text.Encoding]::UTF8
Add-Type -AssemblyName System.Drawing
Set-Content "$work\data\calm-pointer\settings.txt" "set_up = true"
$env:CALM_SCALE = "1.0"
$p = Start-Process $Exe -PassThru
Start-Sleep -Seconds 3
# What Narrator is told is asked by the checking program, which speaks to Windows' accessibility service itself.
& $Drive --names $p.Id
if ($LASTEXITCODE -ne 0) { $failed = $true }
Stop-Process -Id $p.Id -Force
# Only one copy runs at a time: the next must not find this one still there.
Wait-Process -Id $p.Id -ErrorAction SilentlyContinue
Start-Sleep -Seconds 1

foreach ($shot in "en 1.5", "hi 1.5", "en 1.0", "hi 2.0") {
  $lang, $scale = $shot -split " "
  $env:CALM_LANG = $lang
  $env:CALM_SCALE = $scale
  $env:CALM_SHOTS = "$work\$lang-$scale"
  $p = Start-Process $Exe -PassThru
  if (-not $p.WaitForExit(30000)) { Stop-Process -Id $p.Id -Force; Write-Host "FAIL pictures: $shot did not end"; $failed = $true }
  if (-not (Test-Path "$work\$lang-$scale")) { Write-Host "FAIL pictures: none for $shot"; $failed = $true; continue }
  foreach ($bmp in Get-ChildItem "$work\$lang-$scale\*.bmp") {
    # At the other scales only the main screen, to keep the log short.
    if ($scale -ne "1.5" -and $bmp.BaseName -ne "main") { continue }
    $image = [System.Drawing.Image]::FromFile($bmp.FullName)
    $memory = New-Object System.IO.MemoryStream
    $image.Save($memory, [System.Drawing.Imaging.ImageFormat]::Png)
    $image.Dispose()
    Write-Host "SHOT $lang-$scale-$($bmp.BaseName) $([Convert]::ToBase64String($memory.ToArray()))"
  }
}
if ($failed) { exit 1 }
