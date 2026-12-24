# For the Windows runner: what Narrator would be told of the main window, and pictures of every screen.
# Pictures are written into the log as base64, because that is what can be read back afterwards.
# Run it with Windows PowerShell (5.1): its UI Automation tells buttons from panes, PowerShell 7's does not.
param([string]$Exe = ".\calm-pointer-test.exe")
$ErrorActionPreference = "Stop"
$Exe = (Resolve-Path $Exe).Path
$work = Join-Path $env:TEMP "calm-look"
Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force "$work\data\calm-pointer" | Out-Null
$env:APPDATA = "$work\data"
$failed = $false

[Console]::OutputEncoding = [Text.Encoding]::UTF8
Add-Type -AssemblyName UIAutomationClient, UIAutomationClientsideProviders, UIAutomationTypes, System.Drawing
# A script is not a program that .NET loads these for by itself. Without them every Windows control is a "pane".
[System.Windows.Automation.ClientSettings]::RegisterClientSideProviders(
  [UIAutomationClientsideProviders.UIAutomationClientSideProviders]::ClientSideProviderDescriptionTable)
Set-Content "$work\data\calm-pointer\settings.txt" "set_up = true"
$env:CALM_SCALE = "1.0"
$p = Start-Process $Exe -PassThru
Start-Sleep -Seconds 3
$root = [System.Windows.Automation.AutomationElement]::RootElement
$byProcess = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ProcessIdProperty, $p.Id)
$window = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $byProcess)
if ($null -eq $window) { Write-Host "FAIL Narrator: no window found"; $failed = $true }
else {
  $all = $window.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
  $judged = 0
  foreach ($e in $all) {
    $c = $e.Current
    $kind = $c.ControlType.ProgrammaticName -replace "ControlType.", ""
    $r = $c.BoundingRectangle
    Write-Host ("UIA {0,-12} id {1,-4} {2,4} x {3,-4} {4}" -f $kind, $c.AutomationId, $r.Width, $r.Height, $c.Name)
    if ($kind -in "Button", "CheckBox", "RadioButton", "Slider" -and $c.AutomationId -match "^1\d\d$") {
      $judged++
      if ([string]::IsNullOrWhiteSpace($c.Name)) { Write-Host "FAIL Narrator: a $kind has no name"; $failed = $true }
      if ($r.Height -lt 48) { Write-Host "FAIL size: '$($c.Name)' is $($r.Height) px high"; $failed = $true }
    }
  }
  # Toggle, slider, again, two tick boxes and sounds, two languages, key, close.
  if ($judged -lt 10) { Write-Host "FAIL Narrator: only $judged controls could be told apart"; $failed = $true }
  if (-not $failed) { Write-Host "PASS Narrator: all $judged controls of the main window have a name and are 48 px or more" }
}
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
