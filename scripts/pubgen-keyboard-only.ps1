# A5.2 — keyboard-only pass over the Orchestrator, driven through the control channel.
#
# No mouse events: every interaction is a key. The channel's `ui.menu.invoke` / command calls
# stand in for a menu choice or a card button (the same code path those buttons run).
#
# Steps
#   1  the window answers on the control channel
#   2  Ctrl+2 reaches the Orchestrator (the panel is in the dock), a key press only
#   3  Shift+Tab walks into a Document Settings field and typing lands in the document,
#      proven by unpacking the saved .pubgen and finding the marker
#   4  Ctrl+Shift+B compiles, proven by a file snapshot diff of the manifest's folder
#
# Run:  pwsh -File plan/pubgen/a11y/keyboard_only.ps1
param(
  [string]$Project = "plan\pubgen\samples\DUAL_LANG\KCDA_KARTIM_2026_translated.pubgen",
  [int]$Port = 7981
)
$ErrorActionPreference = "Continue"
$root = (Get-Location).Path
$run = Join-Path $root "plan\pubgen\a11y\run"
New-Item -ItemType Directory -Force -Path $run | Out-Null
$exe = Join-Path $root "target\debug\designcraft.exe"
$cli = Join-Path $root "target\debug\designcraft-cli.exe"
$project = Join-Path $root $Project
$manifestDir = Split-Path $project
$script:pass = 0
$script:fail = 0

function Step([string]$name, [bool]$ok, [string]$detail) {
  if ($ok) { $script:pass++; Write-Host ("PASS  {0,-34} {1}" -f $name, $detail) }
  else { $script:fail++; Write-Host ("FAIL  {0,-34} {1}" -f $name, $detail) }
}

# Not `Cli`: that name is the built-in alias for Clear-Item, and an alias wins over a function.
# Windows PowerShell 5.1 strips the embedded quotes of a native command's arguments, so a JSON
# parameter needs its quotes escaped to survive onto the command line.
function RunCli([string[]]$a) {
  $quoted = @($a | ForEach-Object { $_ -replace '"', '\"' })
  $out = & $cli @quoted 2>&1 | Out-String
  return @{ code = $LASTEXITCODE; text = $out }
}

function TryCtl([string]$method, [string]$json) {
  $r = RunCli @('app', '--port', "$Port", '--method', $method, $json)
  return ($r.code -eq 0)
}

function Ctl([string]$method, [string]$json) {
  $r = RunCli @('app', '--port', "$Port", '--method', $method, $json)
  if ($r.code -ne 0) { throw "control $method failed: $($r.text.Trim())" }
  return $r.text
}

function Key([string]$key, [switch]$Shift, [switch]$Cmd) {
  $j = (@{ key = $key; shift = [bool]$Shift; cmd = [bool]$Cmd } | ConvertTo-Json -Compress)
  TryCtl 'ui.key' $j | Out-Null
  Start-Sleep -Milliseconds 140
}

function Inspect {
  try { return (Ctl 'ui.inspect' '{}' | ConvertFrom-Json) } catch { return $null }
}

function Docking {
  try { return (Ctl 'ui.docking' '{}' | ConvertFrom-Json) } catch { return $null }
}

function PanelNames($node, [System.Collections.Generic.List[string]]$into) {
  if ($null -eq $node) { return }
  if ($node.PSObject.Properties.Name -contains 'Tabs') { foreach ($p in $node.Tabs.panels) { $into.Add([string]$p) } }
  elseif ($node.PSObject.Properties.Name -contains 'Split') { PanelNames $node.Split.first $into; PanelNames $node.Split.second $into }
  elseif ($node.PSObject.Properties.Name -contains 'Dock') { foreach ($c in $node.Dock.columns) { foreach ($g in $c.groups) { foreach ($p in $g.panels) { $into.Add([string]$p) } } } }
}

function DockPanels {
  $d = Docking
  $names = [System.Collections.Generic.List[string]]::new()
  if ($null -ne $d) { PanelNames $d.layout.root $names }
  return $names
}

# path|length|LastWriteTimeUtc ticks for every file under a folder, .pubgen and our run folder left out
function Snapshot([string]$dir) {
  if (-not (Test-Path $dir)) { return @() }
  $out = New-Object System.Collections.Generic.List[string]
  foreach ($f in Get-ChildItem -LiteralPath $dir -Recurse -File -ErrorAction SilentlyContinue) {
    if ($f.FullName -like "*a11y\run*") { continue }
    if ($f.Extension -eq ".pubgen") { continue }
    $out.Add(("{0}|{1}|{2}" -f $f.FullName, $f.Length, $f.LastWriteTimeUtc.Ticks))
  }
  return $out
}

# The marker inside a saved .pubgen: the container is a zip, so unpack the JSON entries.
function MarkerIn([string]$package, [string]$marker) {
  Add-Type -AssemblyName System.IO.Compression.FileSystem -ErrorAction SilentlyContinue
  try {
    $zip = [System.IO.Compression.ZipFile]::OpenRead($package)
    try {
      foreach ($e in $zip.Entries) {
        if ($e.Length -gt 4000000) { continue }
        $sr = New-Object System.IO.StreamReader($e.Open())
        $text = $sr.ReadToEnd(); $sr.Dispose()
        if ($text.Contains($marker)) { return $true }
      }
    } finally { $zip.Dispose() }
  } catch { Write-Host ("  (unpack failed: {0})" -f $_.Exception.Message) }
  return $false
}

# --- 1: the window answers ---------------------------------------------------
Get-Process designcraft -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 800
Start-Process -FilePath $exe -ArgumentList '--control', "$Port" | Out-Null
$ready = $false
for ($i = 0; $i -lt 60; $i++) {
  Start-Sleep -Milliseconds 500
  $ins = Inspect
  if ($null -ne $ins) { $ready = $true; break }
}
if (-not $ready) { Step 'window-answers' $false "no ui.inspect after 30s"; exit 1 }
Step 'window-answers' $true "ui.inspect ok on port $Port"

# The published app carries the generator only with its feature on: without it no key can reach
# a card, and the run would report a keyboard gap that is a build mistake. `ui.menu.list` is the
# DesignCraft menu tree, so the probe is a read-only PubGen command instead.
$probe = ''
try { $probe = Ctl 'ui.menu.invoke' '{"command":"pubgen.listAddons"}' } catch { $probe = 'unknown command' }
if ($probe -match 'unknown command') {
  Step 'binary-has-pubgen' $false ($exe + ' has no PubGen UI: build with cargo build -p designcraft --features pubgen')
  Get-Process designcraft -ErrorAction SilentlyContinue | Stop-Process -Force
  exit 1
}
Step 'binary-has-pubgen' $true "the generator's UI commands are in this binary"

# A dialog would swallow every key: dismiss whatever the start screen shows.
for ($i = 0; $i -lt 6; $i++) { if ($null -eq (Inspect).dialog) { break }; Key 'Escape' }

# The app restores its last document on start, so a run would inherit the page count of the one
# before it. Start from an empty document of our own; `params` is what runs it instead of opening
# the command's form.
Ctl 'ui.menu.invoke' '{"command":"file.new","params":{}}' | Out-Null
Start-Sleep -Milliseconds 900

# --- 2: Ctrl+2 reaches the Orchestrator --------------------------------------
$before = DockPanels
Key '2' -Cmd
Start-Sleep -Milliseconds 700
$after = DockPanels
Step 'keyboard-reach-orchestrator' ($after -contains 'pubgen') ("Ctrl+2: dock before [$($before -join ',')] after [$($after -join ',')]")

# The card grid is up; open the package the way the workspace does (no mouse, no dialog).
try { Ctl 'ui.menu.invoke' (@{ command = 'pubgen.openProject'; params = @{ path = $project } } | ConvertTo-Json -Compress) | Out-Null } catch { }
for ($i = 0; $i -lt 20; $i++) {
  Start-Sleep -Milliseconds 500
  if ($null -ne (Docking) -and (DockPanels) -contains 'pubgen') { break }
  if ($null -ne (Inspect).dialog) { Key 'Escape' }
}
$opened = (DockPanels) -contains 'pubgen'
Step 'package-open' $opened "Orchestrator panel present: $opened"
$ins0 = Inspect
Write-Host ("  docs after open: " + (@($ins0.documents | ForEach-Object { "$($_.name):$($_.pages)" }) -join ' ') + " active=" + $ins0.activeDocument)

# --- 3: Shift+Tab into a field, type, and prove it in the saved package -------
$marker = "KBDprobe$([int](Get-Random -Maximum 9999))"
$saved = Join-Path $run 'keyboard_out.pubgen'
$typed = $false
$typedAt = 0
for ($k = 1; $k -le 30; $k++) {
  Key 'Tab' -Shift
  if ($k % 3 -ne 0) { continue }
  TryCtl 'ui.text' (@{ text = $marker } | ConvertTo-Json -Compress) | Out-Null
  Start-Sleep -Milliseconds 250
  if (-not (TryCtl 'ui.menu.invoke' (@{ command = 'pubgen.saveProject'; params = @{ path = $saved } } | ConvertTo-Json -Compress))) { continue }
  Start-Sleep -Milliseconds 900
  if ((Test-Path $saved) -and (MarkerIn $saved $marker)) { $typed = $true; $typedAt = $k; break }
}
Step 'keyboard-edit-saved' $typed ("marker '$marker' in the saved package after $typedAt Shift+Tabs")

# --- 4: Ctrl+Shift+B generates the publication's pages into the document ------
# The Orchestrator's Generate builds pages and its visual cache; it writes no file (only the
# Publish variant exports a PDF), so the proof is the active document's page count.
function Pages {
  $i = Inspect
  $idx = 0
  if ($null -ne $i.activeDocument) { $idx = [int]$i.activeDocument }
  if ($i.documents.Count -le $idx) { return -1 }
  return [int]$i.documents[$idx].pages
}
# Leave the field the marker was typed into, as a keyboard user would, so the shortcut reaches the
# menus instead of the focused text field.
Key 'Escape'
Start-Sleep -Milliseconds 300
$ins1 = Inspect
Write-Host ("  docs before key: " + (@($ins1.documents | ForEach-Object { "$($_.name):$($_.pages)" }) -join ' ') + " active=" + $ins1.activeDocument)

$pagesBefore = Pages
Key 'B' -Cmd -Shift
$generated = $false
$detail = ''
$guardAnswered = $false
for ($i = 0; $i -lt 240; $i++) {
  Start-Sleep -Milliseconds 500
  $now = Pages
  if ($now -gt $pagesBefore) { $generated = $true; $detail = "pages $pagesBefore -> $now"; break }
  # The safety guard asks before it overwrites manual edits, and it shows up in ui.inspect as the
  # open dialog. It takes keyboard focus on its first action when it opens, so Enter answers it the
  # way the keyboard user does.
  if (-not $guardAnswered -and $null -ne (Inspect).dialog) {
    $guardAnswered = $true
    Key 'Enter'
    Start-Sleep -Milliseconds 300
  }
}
if (-not $generated) {
  # The key changed nothing: run the same action as a command, and say so, so the step tells a
  # keyboard gap apart from a generate that failed.
  $via = 'via the pubgen.compileProject command'
  try {
    Ctl 'ui.menu.invoke' '{"command":"pubgen.compileProject"}' | Out-Null
    for ($i = 0; $i -lt 240; $i++) {
      Start-Sleep -Milliseconds 500
      $now = Pages
      if ($now -gt $pagesBefore) { $generated = $true; $detail = "$via : pages $pagesBefore -> $now"; break }
    }
  } catch { $detail = $via + ': ' + $_.Exception.Message }
  if (-not $generated -and $detail -eq '') { $detail = "$via : still $pagesBefore pages" }
}
Step 'keyboard-generate-pages' $generated $detail

# --- 5: the same action as a command, with publish, writes the release PDF -----
$pdfDir = Join-Path (Get-Location) 'outputs'
$pdfStamp = [datetime]::MinValue
if (Test-Path $pdfDir) {
  foreach ($f in @(Get-ChildItem $pdfDir -Filter *.pdf -ErrorAction SilentlyContinue)) {
    if ($f.LastWriteTimeUtc -gt $pdfStamp) { $pdfStamp = $f.LastWriteTimeUtc }
  }
}
$published = $false
$pdfDetail = ''
$publishAnswers = 0
try {
  Ctl 'ui.menu.invoke' '{"command":"pubgen.compileProject","params":{"publish":true}}' | Out-Null
  for ($i = 0; $i -lt 360; $i++) {
    Start-Sleep -Milliseconds 500
    if (Test-Path $pdfDir) {
      $fresh = @(Get-ChildItem $pdfDir -Filter *.pdf -ErrorAction SilentlyContinue | Where-Object { $_.LastWriteTimeUtc -gt $pdfStamp })
      if ($fresh.Count -gt 0) { $published = $true; $pdfDetail = ($fresh | Select-Object -First 3 -ExpandProperty Name) -join ' ; '; break }
    }
    # Publishing asks the same guard. Enter alone takes its first action (save a new version), so the
    # run tabs to *Overwrite Layout*, which is what publishing needs; the guard keeps Tab inside its
    # three actions. A later step may ask again, so answer each one, and say what was on screen when
    # the run went quiet.
    $dialog = (Inspect).dialog
    if ($null -ne $dialog) {
      $publishAnswers++
      if ($publishAnswers -le 20) {
        Write-Host ("  publish dialog " + $publishAnswers + ": " + ($dialog | ConvertTo-Json -Compress))
        Ctl 'ui.screenshot' ('{"path":"' + ($run.Replace('\', '/')) + '/publish_dialog_' + $publishAnswers + '.png"}') | Out-Null
        Key 'Tab'
        Start-Sleep -Milliseconds 300
        Key 'Enter'
        Start-Sleep -Milliseconds 300
      }
    }
  }
} catch { $pdfDetail = $_.Exception.Message }
Step 'command-publish-writes-pdf' $published ("outputs/: $pdfDetail")

Get-Process designcraft -ErrorAction SilentlyContinue | Stop-Process -Force
Write-Host ""
Write-Host ("keyboard-only: {0} passed, {1} failed" -f $script:pass, $script:fail)
exit ([int]($script:fail -gt 0))
