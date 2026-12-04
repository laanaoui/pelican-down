<#
.SYNOPSIS
  Build and package Pelican Down for Windows.

.DESCRIPTION
  Writes to dist\ (or $env:DIST):
    pelican-down-<version>-windows-<arch>.msi           per-user installer with a setup wizard (WiX v5)
    pelican-down-<version>-windows-<arch>-portable.zip  pelican-down.exe + portable.txt
    pelican-down-setup-<version>-<arch>.exe             the program's own one-file setup

  Needs Rust (MSVC toolchain) and, for the MSI, WiX v5:
    dotnet tool install --global wix --version 5.0.2
    wix extension add -g WixToolset.UI.wixext/5.0.2
  Without wix on PATH the MSI is skipped with a warning.

  Signing: set WINDOWS_CERT_PFX (path) and WINDOWS_CERT_PASSWORD to sign with signtool.
  Without them nothing is signed.

.EXAMPLE
  powershell -File packaging\windows\package.ps1 -Arch x64
#>
param(
  [ValidateSet('x64', 'x86', 'arm64')] [string] $Arch = 'x64',
  [switch] $SkipBuild,
  # Another Rust target, e.g. x86_64-pc-windows-gnu where MSVC isn't installed.
  [string] $Target
)
$ErrorActionPreference = 'Stop'
$Root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path

function Invoke-Native([string] $What, [scriptblock] $Block) {
  Write-Output "==> $What"
  & $Block
  if ($LASTEXITCODE -ne 0) { throw "$What failed with exit code $LASTEXITCODE" }
}

# The version lives in Cargo.toml's [package] section.
$Version = $env:PELICAN_DOWN_VERSION
if (-not $Version) {
  $m = Select-String -Path (Join-Path $Root 'Cargo.toml') -Pattern '^\s*version\s*=\s*"([^"]+)"' | Select-Object -First 1
  $Version = $m.Matches[0].Groups[1].Value
}
$MsiVersion = ($Version -split '-')[0]
if (-not $Target) { $Target = @{ x64 = 'x86_64-pc-windows-msvc'; x86 = 'i686-pc-windows-msvc'; arm64 = 'aarch64-pc-windows-msvc' }[$Arch] }
$Dist = if ($env:DIST) { $env:DIST } else { Join-Path $Root 'dist' }
$TargetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $Root 'target' }
New-Item -ItemType Directory -Force -Path $Dist | Out-Null
Write-Output "Pelican Down $Version for Windows $Arch ($Target)"

if (-not $SkipBuild) {
  # Static C runtime: no Visual C++ redistributable needed.
  $flagVar = 'CARGO_TARGET_' + ($Target.ToUpper() -replace '-', '_') + '_RUSTFLAGS'
  [Environment]::SetEnvironmentVariable($flagVar, '-C target-feature=+crt-static')
  Invoke-Native "cargo build ($Target)" { cargo build --release --locked --target $Target }
}
$Exe = Join-Path $TargetDir "$Target\release\pelican-down.exe"
if (-not (Test-Path $Exe)) { throw "missing $Exe; build first" }

# The exe must match -Arch and be a GUI program (PE subsystem 2), so no console window opens.
$bytes = [IO.File]::ReadAllBytes($Exe)
$pe = [BitConverter]::ToInt32($bytes, 0x3C)
$machine = [BitConverter]::ToUInt16($bytes, $pe + 4)
$subsystem = [BitConverter]::ToUInt16($bytes, $pe + 0x5C)
$want = @{ x64 = 0x8664; x86 = 0x14C; arm64 = 0xAA64 }[$Arch]
if ($machine -ne $want) { throw ("pelican-down.exe is for machine 0x{0:X}, expected 0x{1:X}" -f $machine, $want) }
if ($subsystem -ne 2) { throw "pelican-down.exe has PE subsystem $subsystem, expected 2 (Windows GUI)" }

$Stage = Join-Path $TargetDir "windows-package\$Arch"
Remove-Item -Recurse -Force $Stage -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force -Path $Stage | Out-Null
Copy-Item $Exe $Stage

function Sign-File([string] $Path) {
  if (-not $env:WINDOWS_CERT_PFX) { Write-Warning "not signed (no WINDOWS_CERT_PFX): $(Split-Path -Leaf $Path)"; return }
  $tool = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\signtool.exe" -ErrorAction SilentlyContinue | Sort-Object FullName | Select-Object -Last 1
  if (-not $tool) { throw 'signtool.exe not found (install the Windows SDK)' }
  Invoke-Native "sign $(Split-Path -Leaf $Path)" {
    & $tool.FullName sign /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 /f $env:WINDOWS_CERT_PFX /p $env:WINDOWS_CERT_PASSWORD $Path
  }
}
Sign-File (Join-Path $Stage 'pelican-down.exe')

# An .ico made of the add-on's PNG pictures (PNG-in-ICO, as the program's own setup does).
$Ico = Join-Path $Stage 'pelican-down.ico'
$pngs = 16, 32, 48, 128, 256 | ForEach-Object { , [IO.File]::ReadAllBytes((Join-Path $Root "browser-addon\icon$_.png")) }
$sizes = 16, 32, 48, 128, 0  # 0 means 256 in an .ico
$ms = New-Object IO.MemoryStream
$w = New-Object IO.BinaryWriter $ms
$w.Write([UInt16]0); $w.Write([UInt16]1); $w.Write([UInt16]$pngs.Count)
$offset = 6 + 16 * $pngs.Count
for ($i = 0; $i -lt $pngs.Count; $i++) {
  $w.Write([byte]$sizes[$i]); $w.Write([byte]$sizes[$i]); $w.Write([byte]0); $w.Write([byte]0)
  $w.Write([UInt16]1); $w.Write([UInt16]32); $w.Write([UInt32]$pngs[$i].Length); $w.Write([UInt32]$offset)
  $offset += $pngs[$i].Length
}
foreach ($p in $pngs) { $w.Write($p) }
$w.Flush(); [IO.File]::WriteAllBytes($Ico, $ms.ToArray()); $w.Dispose()

# ---- MSI ----
$Msi = Join-Path $Dist "pelican-down-$Version-windows-$Arch.msi"
if (Get-Command wix -ErrorAction SilentlyContinue) {
  Invoke-Native 'wix build' {
    wix build (Join-Path $PSScriptRoot 'pelican-down.wxs') -arch $Arch -ext WixToolset.UI.wixext `
      -d "Version=$MsiVersion" -d "BinDir=$Stage" -d "IconPath=$Ico" -o $Msi
  }
  Remove-Item -Force -ErrorAction SilentlyContinue ([IO.Path]::ChangeExtension($Msi, '.wixpdb'))
  Sign-File $Msi
} else {
  Write-Warning 'wix not found, so no MSI (dotnet tool install --global wix --version 5.0.2)'
  $Msi = $null
}

# ---- portable zip ----
$Portable = Join-Path $TargetDir "windows-package\pelican-down-$Version-windows-$Arch-portable"
Remove-Item -Recurse -Force $Portable -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force -Path $Portable | Out-Null
Copy-Item (Join-Path $Stage 'pelican-down.exe') $Portable
Copy-Item (Join-Path $PSScriptRoot 'portable.txt') $Portable
$Zip = Join-Path $Dist "pelican-down-$Version-windows-$Arch-portable.zip"
Remove-Item -Force $Zip -ErrorAction SilentlyContinue
Compress-Archive -Path $Portable -DestinationPath $Zip

# ---- the program's own setup (the same exe under the name that starts the setup) ----
$Setup = Join-Path $Dist "pelican-down-setup-$Version-$Arch.exe"
Copy-Item (Join-Path $Stage 'pelican-down.exe') $Setup -Force

Get-Item @($Msi, $Zip, $Setup | Where-Object { $_ }) | Format-Table Name, Length
