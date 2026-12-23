<#
Baut mindfrei-windows-x86_64.msi aus fertig übersetzten Programmen (WiX 5).
  pwsh packaging/windows/package.ps1 -Bin target\release -Version 1.2.3 -Out dist
Nötig: dotnet tool install --global wix --version 5.0.2
#>
param(
  [Parameter(Mandatory)] [string] $Bin,
  [Parameter(Mandatory)] [string] $Version,
  [Parameter(Mandatory)] [string] $Out
)
$ErrorActionPreference = 'Stop'
$Root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$Bin = (Resolve-Path $Bin).Path
New-Item -ItemType Directory -Force -Path $Out | Out-Null

# Der Installer kennt nur Zahlen: aus 1.2.3-rc.1 wird 1.2.3
$Number = ($Version -split '[-+]')[0]

# Ohne die C-Laufzeit im Programm startet Mindfrei nicht auf jedem Rechner (.cargo/config.toml)
foreach ($exe in 'mindfrei.exe', 'mindfrei-cli.exe') {
  $text = [System.Text.Encoding]::ASCII.GetString([System.IO.File]::ReadAllBytes((Join-Path $Bin $exe)))
  if ($text -match '(?i)vcruntime\d+(_\d+)?\.dll') { throw "$exe braucht $($Matches[0])" }
}

$Msi = Join-Path $Out 'mindfrei-windows-x86_64.msi'
wix build (Join-Path $PSScriptRoot 'mindfrei.wxs') -arch x64 -d "Version=$Number" -d "Bin=$Bin" -d "Root=$Root" -pdbtype none -o $Msi
if ($LASTEXITCODE -ne 0) { throw "wix build: $LASTEXITCODE" }
Get-Item $Msi | Format-List Name, Length
