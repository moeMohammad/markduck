# Installs MarkDuck silently, checks the registry, opens documents, uninstalls.
#
#   packaging/tests/windows.ps1 packaging/out/MarkDuck_0.1.0_x64-setup.exe
param([Parameter(Mandatory)] [string] $Installer)
$ErrorActionPreference = 'Stop'
$root = Resolve-Path "$PSScriptRoot/../.."
$version = node "$root/packaging/set-version.mjs" --print
$out = New-Item -ItemType Directory -Force "$root/packaging/out/tests/windows"
$exe = "$env:LOCALAPPDATA\MarkDuck\markduck.exe"
$extensions = '.md', '.markdown', '.mdown', '.mkd'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes

function Step($text) { Write-Host "== $text" }
function Screenshot($name) {
  $area = [Windows.Forms.SystemInformation]::VirtualScreen
  $bitmap = [Drawing.Bitmap]::new($area.Width, $area.Height)
  [Drawing.Graphics]::FromImage($bitmap).CopyFromScreen($area.Location, [Drawing.Point]::Empty, $area.Size)
  $bitmap.Save("$out\$name.png")
}
function Fail($text) {
  try { Screenshot failure } catch { }
  throw "FAIL: $text"
}
function Wait-For($seconds, [scriptblock] $condition) {
  $end = (Get-Date).AddSeconds($seconds)
  while ((Get-Date) -lt $end) {
    if (& $condition) { return $true }
    Start-Sleep -Milliseconds 100
  }
  return $false
}
# $null when the key or the value is missing, '' when it is there but empty.
function Reg($key, $name = '') {
  $k = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($key)
  if (-not $k) { return $null }
  try {
    if ($k.GetValueNames() -notcontains $name) { return $null }
    return [string] $k.GetValue($name)
  } finally { $k.Close() }
}
# Each document has a square of its own colour. The title would be right even for a
# file that could not be opened.
function Shows($name, $colour) {
  Screenshot $name
  $wanted = [Drawing.ColorTranslator]::FromHtml($colour).ToArgb()
  $bitmap = [Drawing.Bitmap]::new("$out\$name.png")
  $pixels = 0
  # Every fourth pixel both ways, because GetPixel is slow.
  for ($y = 0; $y -lt $bitmap.Height; $y += 4) {
    for ($x = 0; $x -lt $bitmap.Width; $x += 4) { if ($bitmap.GetPixel($x, $y).ToArgb() -eq $wanted) { $pixels++ } }
  }
  $bitmap.Dispose()
  return $pixels -ge 100
}
function Title { (Get-Process markduck -ErrorAction Ignore | Where-Object MainWindowTitle).MainWindowTitle }

$work = New-Item -ItemType Directory "$env:TEMP\markduck test $(Get-Random)" # with a space, on purpose
Copy-Item "$PSScriptRoot\*.md", "$PSScriptRoot\*.png" $work
$classes = 'Software\Classes'

# Someone else's association, which must survive both directions untouched.
$theirs = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey("$classes\.markdown")
$theirs.SetValue('', 'Someone.Else')
$theirs.Close()
$defaults = @{}
foreach ($ext in $extensions) { $defaults[$ext] = Reg "$classes\$ext" }

Step 'install'
$setup = Start-Process $Installer -ArgumentList '/S' -Wait -PassThru
if ($setup.ExitCode) { Fail "installer exit code $($setup.ExitCode)" }
if (-not (Test-Path $exe)) { Fail "nothing installed at $exe" }

Step 'registry'
$command = "`"$exe`" `"%1`""
foreach ($ext in $extensions) {
  if ((Reg "$classes\$ext") -ne $defaults[$ext]) { Fail "$ext default changed to '$(Reg "$classes\$ext")'" }
  if ($null -eq (Reg "$classes\$ext\OpenWithProgids" 'MarkDuck.md')) { Fail "$ext not in OpenWithProgids" }
  if ($null -eq (Reg "$classes\Applications\markduck.exe\SupportedTypes" $ext)) { Fail "$ext not in SupportedTypes" }
  $verb = "$classes\SystemFileAssociations\$ext\shell\MarkDuck"
  if ((Reg $verb) -ne 'Open with MarkDuck') { Fail "$ext has no verb" }
  if ((Reg "$verb\command") -ne $command) { Fail "$ext verb runs '$(Reg "$verb\command")'" }
}
if ((Reg "$classes\MarkDuck.md\shell\open\command") -ne $command) { Fail 'ProgID command' }
$reported = & $exe --version | Out-String
if ($reported.Trim() -ne "markduck $version") { Fail "--version says '$reported'" }

Step 'open'
$env:MARKDUCK_TIMING = "$work\timing"
$app = Start-Process $exe -ArgumentList "`"$work\sample.md`"" -PassThru
if (-not (Wait-For 60 { (Test-Path "$work\timing") -and (Select-String -Quiet shown "$work\timing") })) { Fail 'never shown' }
if (-not (Wait-For 5 { (Title) -match 'sample\.md' })) { Fail "window title '$(Title)'" }
Start-Sleep 3 # math and diagram arrive after the window
if (-not (Shows window '#F2B705')) { Fail 'sample.md is not on the screen' }

Step 'second launch'
$second = Start-Process $exe -ArgumentList "`"$work\second.md`"" -PassThru
if (-not $second.WaitForExit(20000)) { Fail 'the second launch did not hand over and exit' }
if (-not (Wait-For 10 { (Title) -match 'second\.md' })) { Fail "the second file did not reach the window, title '$(Title)'" }
Start-Sleep 1
if (-not (Shows second '#2F6FED')) { Fail 'second.md is not on the screen' }
Stop-Process -Id $app.Id
$app.WaitForExit()

Step 'verb with two files selected'
# The same call Explorer makes for a context menu entry.
$items = (New-Object -ComObject Shell.Application).Namespace("$work").Items()
$items.Filter(0x40, '*.md')
if ($items.Count -ne 2) { Fail "selected $($items.Count) files" }
$items.InvokeVerbEx('MarkDuck')
$tabs = [Windows.Automation.PropertyCondition]::new(
  [Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::TabItem)
$both = Wait-For 30 {
  $window = Get-Process markduck -ErrorAction Ignore | Where-Object MainWindowHandle | Select-Object -First 1
  $window -and ([Windows.Automation.AutomationElement]::FromHandle($window.MainWindowHandle).FindAll('Descendants', $tabs).Count -eq 2)
}
Screenshot verb
if (-not $both) { Fail 'the verb did not open one tab per file' }
if (-not (Wait-For 10 { @(Get-Process markduck).Count -eq 1 })) { Fail 'more than one process stayed' }

# The first start sets up WebView2's folder and takes much longer than the next.
Copy-Item "$work\timing" "$out\timing.txt"
Get-Content "$work\timing"

Step 'uninstall'
# The app is still open: the uninstaller has to cope with that too.
Start-Process "$env:LOCALAPPDATA\MarkDuck\uninstall.exe" -ArgumentList '/S' -Wait
# It copies itself elsewhere and returns at once.
if (-not (Wait-For 60 { -not (Test-Path "$env:LOCALAPPDATA\MarkDuck") })) { Fail 'program folder left behind' }
Start-Sleep 2
foreach ($ext in $extensions) {
  if ((Reg "$classes\$ext") -ne $defaults[$ext]) { Fail "$ext default is now '$(Reg "$classes\$ext")'" }
}
foreach ($place in $classes, 'Software\MarkDuck', 'Software\Microsoft\Windows\CurrentVersion\Uninstall') {
  $key = ''
  $left = reg query "HKCU\$place" /s /f markduck 2>$null | ForEach-Object {
    if ($_ -match '^HKEY') { $key = $_ }
    # Explorer's own cache of the names of programs it has seen, not ours to clear.
    if ($_ -match 'markduck' -and $key -notmatch 'MuiCache') { "$key  $_" }
  }
  if ($left) { Fail "left in the registry:`n$($left -join "`n")" }
}
$left = Get-ChildItem -Recurse -Filter *MarkDuck* "$env:APPDATA\Microsoft\Windows\Start Menu", ([Environment]::GetFolderPath('Desktop'))
if ($left) { Fail "shortcuts left: $left" }
Write-Host 'OK'
exit 0 # reg query sets a failing exit code when it finds nothing, as it should
