<#
.SYNOPSIS
  Build and package Publication Generator Studio (pgs.exe) as an MSIX for Microsoft Store.

.DESCRIPTION
  Builds `pgs` with `--features store` (static CRT, no self-updater, no startup HKCU writes,
  and Store-compliant branding) and packs `dist/release/pgs-<version>-windows-<arch>.msix`
  using `makeappx.exe` from the Windows 10/11 SDK.

  Before uploading to Microsoft Partner Center, pass your assigned Partner Center Publisher ID
  and reserved Identity Name:
    pwsh packaging/windows/package-msix.ps1 -Arch x64 -Publisher "CN=YOUR-GUID" -IdentityName "YourPublisher.PublicationGeneratorStudio"
#>
param(
  [ValidateSet('x64', 'x86', 'arm64')] [string] $Arch = 'x64',
  [string] $Publisher = $env:MSIX_PUBLISHER,
  [string] $IdentityName = $env:MSIX_IDENTITY_NAME,
  [string] $MsixVersion = $env:MSIX_VERSION,
  [switch] $SkipBuild
)
$ErrorActionPreference = 'Stop'
$Root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path

if (-not $Publisher) {
  $Publisher = 'CN=4C1FC810-D358-4069-AEA0-D3A356B62CCF'
}
if (-not $IdentityName) {
  $IdentityName = 'BudiYunior.PublicationGeneratorStudioPGS'
}

# Read [workspace.package] version from Cargo.toml and normalize to 4-part numeric MSIX version (X.Y.Z.0).
$CargoVersion = $null
$inPkg = $false
foreach ($line in Get-Content (Join-Path $Root 'Cargo.toml')) {
  if ($line -match '^\s*\[') { $inPkg = ($line.Trim() -eq '[workspace.package]'); continue }
  if ($inPkg -and $line -match '^\s*version\s*=\s*"([^"]+)"') { $CargoVersion = $Matches[1]; break }
}
if (-not $CargoVersion) { throw 'could not read [workspace.package] version from Cargo.toml' }
if (-not $MsixVersion) {
  # MSIX requires strictly 4-part numeric Major.Minor.Build.Revision (no pre-release tags).
  # Prefer the PGS version after "-pgs." (e.g. "0.22.0-pgs.0.9.9" -> "0.9.9.0").
  $numeric = if ($CargoVersion -match '-pgs\.([0-9]+(?:\.[0-9]+)*)') {
    $Matches[1]
  } else {
    ($CargoVersion -split '-')[0]
  }
  $parts = $numeric.Split('.')
  while ($parts.Count -lt 4) { $parts += '0' }
  $MsixVersion = ($parts[0..3] -join '.')
}

$Target = switch ($Arch) { 'x64' { 'x86_64-pc-windows-msvc' } 'x86' { 'i686-pc-windows-msvc' } 'arm64' { 'aarch64-pc-windows-msvc' } }
$Dist = if ($env:DIST) { $env:DIST } else { Join-Path $Root 'dist\release' }
$TargetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $Root 'target' }
New-Item -ItemType Directory -Force -Path $Dist | Out-Null

function Invoke-Native([string] $What, [scriptblock] $Block) {
  Write-Output "==> $What"
  & $Block
  if ($LASTEXITCODE -ne 0) { throw "$What failed with exit code $LASTEXITCODE" }
}

# Resolve Simentor Supabase project config (publishable key, never a secret) so crates/simentor/build.rs
# embeds it directly into pgs.exe for Microsoft Store MSIX installs.
$SettingsReal = @((Join-Path $PSScriptRoot 'appsettings.json'), (Join-Path $Root 'appsettings.json')) |
  Where-Object { Test-Path $_ } | Select-Object -First 1
$supabaseUrl = if ($env:SIMENTOR_URL) { $env:SIMENTOR_URL } elseif ($env:VITE_SUPABASE_URL) { $env:VITE_SUPABASE_URL } else { $env:SUPABASE_URL }
$publishableKey = if ($env:SIMENTOR_ANON_KEY) { $env:SIMENTOR_ANON_KEY } elseif ($env:VITE_SUPABASE_ANON_KEY) { $env:VITE_SUPABASE_ANON_KEY } else { $env:SUPABASE_ANON_KEY }
if ((-not $supabaseUrl -or -not $publishableKey) -and $SettingsReal) {
  try {
    $parsedSettings = Get-Content -Raw $SettingsReal | ConvertFrom-Json
    if (-not $supabaseUrl -and $parsedSettings.SupabaseUrl) { $supabaseUrl = [string]$parsedSettings.SupabaseUrl }
    if (-not $publishableKey -and $parsedSettings.PublishableKey) { $publishableKey = [string]$parsedSettings.PublishableKey }
    if (-not $publishableKey -and $parsedSettings.AnonKey) { $publishableKey = [string]$parsedSettings.AnonKey }
  } catch {
    Write-Warning "Failed to parse ${SettingsReal}: $_"
  }
}
$dotEnv = Join-Path $Root '.env'
if ((-not $supabaseUrl -or -not $publishableKey) -and (Test-Path $dotEnv)) {
  $envVals = @{}
  foreach ($line in Get-Content $dotEnv) {
    $trimmed = $line.Trim()
    if (-not $trimmed -or $trimmed.StartsWith('#')) { continue }
    $eq = $trimmed.IndexOf('=')
    if ($eq -gt 0) {
      $k = $trimmed.Substring(0, $eq).Trim()
      $v = $trimmed.Substring($eq + 1).Trim().Trim('"').Trim("'")
      $envVals[$k] = $v
    }
  }
  if (-not $supabaseUrl) {
    $supabaseUrl = if ($envVals['SIMENTOR_URL']) { $envVals['SIMENTOR_URL'] } elseif ($envVals['VITE_SUPABASE_URL']) { $envVals['VITE_SUPABASE_URL'] } else { $envVals['SUPABASE_URL'] }
  }
  if (-not $publishableKey) {
    $publishableKey = if ($envVals['SIMENTOR_ANON_KEY']) { $envVals['SIMENTOR_ANON_KEY'] } elseif ($envVals['VITE_SUPABASE_ANON_KEY']) { $envVals['VITE_SUPABASE_ANON_KEY'] } else { $envVals['SUPABASE_ANON_KEY'] }
  }
}
if ($supabaseUrl -and $publishableKey) {
  $env:SIMENTOR_URL = $supabaseUrl.Trim().TrimEnd('/')
  $env:SIMENTOR_ANON_KEY = $publishableKey.Trim()
  Write-Output "==> Simentor endpoint resolved for embedding into pgs.exe ($($env:SIMENTOR_URL))"
} else {
  Write-Warning 'Simentor config not found (appsettings.json / .env / SIMENTOR_URL+SIMENTOR_ANON_KEY); Store build will not embed Simentor endpoints.'
}

if (-not $SkipBuild) {
  $flagVar = 'CARGO_TARGET_' + ($Target.ToUpper() -replace '-', '_') + '_RUSTFLAGS'
  [Environment]::SetEnvironmentVariable($flagVar, '-C target-feature=+crt-static')
  $env:PGS_REQUIRE_WINRES = '1'
  Invoke-Native "cargo build ($Target, store)" {
    cargo build --release --locked -p pgs --features store --target $Target
  }
}

$ExePath = Join-Path $TargetDir "$Target\release\pgs.exe"
if (-not (Test-Path $ExePath)) { throw "Missing binary: $ExePath" }

# Locate makeappx.exe in Windows Kits 10.
$MakeAppx = Get-ChildItem "C:\Program Files (x86)\Windows Kits\10\bin" -Recurse -Filter makeappx.exe -ErrorAction SilentlyContinue |
  Where-Object { $_.FullName -match "\\$Arch\\makeappx\.exe$" } |
  Sort-Object FullName -Descending |
  Select-Object -First 1 -ExpandProperty FullName
if (-not $MakeAppx) {
  $MakeAppx = (Get-Command makeappx.exe -ErrorAction SilentlyContinue).Source
}
if (-not $MakeAppx) { throw 'makeappx.exe not found (install Windows 10/11 SDK)' }

$Stage = Join-Path $Dist "msix-stage-$Arch"
if (Test-Path $Stage) { Remove-Item -Recurse -Force $Stage }
New-Item -ItemType Directory -Force -Path (Join-Path $Stage 'Assets') | Out-Null

Copy-Item $ExePath (Join-Path $Stage 'pgs.exe')
Copy-Item (Join-Path $Root 'NOTICE') (Join-Path $Stage 'NOTICE')
Copy-Item (Join-Path $Root 'LICENSE-MIT') (Join-Path $Stage 'LICENSE-MIT')
Copy-Item (Join-Path $Root 'LICENSE-APACHE') (Join-Path $Stage 'LICENSE-APACHE')
Copy-Item (Join-Path $PSScriptRoot 'msix\Assets\*') (Join-Path $Stage 'Assets')
if ($SettingsReal) {
  Copy-Item $SettingsReal (Join-Path $Stage 'appsettings.json')
} elseif ($supabaseUrl -and $publishableKey) {
  $settingsJson = [ordered]@{
    SupabaseUrl    = $supabaseUrl.Trim().TrimEnd('/')
    PublishableKey = $publishableKey.Trim()
  } | ConvertTo-Json
  [System.IO.File]::WriteAllText((Join-Path $Stage 'appsettings.json'), "$settingsJson`n", [System.Text.UTF8Encoding]::new($false))
}
$AddonsSrc = Join-Path $Root 'assets\addons'
if (Test-Path $AddonsSrc) {
  $StageAddons = Join-Path $Stage 'assets\addons'
  New-Item -ItemType Directory -Force -Path $StageAddons | Out-Null
  Copy-Item -Recurse -Force (Join-Path $AddonsSrc '*') $StageAddons
}
$ImgThemeSrc = Join-Path $Root 'assets\templates\image_theme'
if (Test-Path $ImgThemeSrc) {
  $StageImgTheme = Join-Path $Stage 'assets\templates\image_theme'
  New-Item -ItemType Directory -Force -Path $StageImgTheme | Out-Null
  Copy-Item -Recurse -Force (Join-Path $ImgThemeSrc '*') $StageImgTheme
}

$ManifestTpl = Get-Content -Raw (Join-Path $PSScriptRoot 'msix\AppxManifest.xml.in')
$Manifest = $ManifestTpl `
  -replace '@IDENTITY_NAME@', $IdentityName `
  -replace '@PUBLISHER@', $Publisher `
  -replace '@MSIX_VERSION@', $MsixVersion `
  -replace '@ARCH@', $Arch
[System.IO.File]::WriteAllText((Join-Path $Stage 'AppxManifest.xml'), $Manifest, [System.Text.UTF8Encoding]::new($false))

$OutMsix = Join-Path $Dist "pgs-$MsixVersion-windows-$Arch.msix"
if (Test-Path $OutMsix) { Remove-Item -Force $OutMsix }

Invoke-Native "makeappx pack ($OutMsix)" {
  & $MakeAppx pack /d $Stage /p $OutMsix /o
}

Write-Output "Built MSIX: $OutMsix"
