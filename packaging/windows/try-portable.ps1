<#
Probiert das portable Paket aus: entpacken, starten, nichts im Profil des Benutzers.
  pwsh packaging/windows/try-portable.ps1 -Zip mindfrei-windows-x86_64-portable.zip
#>
param([Parameter(Mandatory)] [string] $Zip)
$ErrorActionPreference = 'Stop'
function Check([string] $What, [bool] $Ok) {
  if (-not $Ok) { throw "nicht erfüllt: $What" }
  Write-Output "ok  $What"
}

$Dir = Join-Path $env:TEMP "mindfrei portable $PID"
Expand-Archive $Zip $Dir
Check 'Programme und Kennung liegen im Paket' ((Test-Path "$Dir\mindfrei.exe") -and (Test-Path "$Dir\mindfrei-cli.exe") -and (Test-Path "$Dir\portable.txt"))

# Ein eigenes leeres Profil: Was dort auftaucht, hat Mindfrei geschrieben
$Profil = Join-Path $env:TEMP "mindfrei-profil-$PID"
New-Item -ItemType Directory -Force $Profil | Out-Null
$before = $env:APPDATA
$env:APPDATA = $Profil
try {
  & "$Dir\mindfrei-cli.exe" new "$Dir\probe.mm" Probe
  Check 'mindfrei-cli läuft' ($LASTEXITCODE -eq 0)
  & "$Dir\mindfrei-cli.exe" run "$Dir\probe.mm" color.save '{"name":"Probe","color":"#123456"}'
  Check 'Befehl zum Speichern einer Farbe' ($LASTEXITCODE -eq 0)
  Check 'eigene Farben liegen neben dem Programm' (Test-Path "$Dir\Data\Farben.json")
  $app = Start-Process "$Dir\mindfrei.exe" -PassThru
  Start-Sleep 5
  if ($app.HasExited) {
    # Auch ohne Grafikkarte muss das Fenster aufgehen (Direct3D 12 mit WARP, siehe launch.rs)
    Check "mindfrei.exe läuft weiter (endete mit $('0x{0:X}' -f $app.ExitCode))" $false
  } else {
    $drawing = @($app.Modules.ModuleName | Where-Object { $_ -match '^(opengl32|d3d12|d3d10warp)\.dll$' })
    Write-Output "Fenster: '$($app.MainWindowTitle)', gezeichnet mit: $($drawing -join ', ')"
    # Fenster schließen: erst dann schreibt Mindfrei die Einstellungen sicher
    [void] $app.CloseMainWindow()
    if ($app.WaitForExit(15000)) {
      Check 'Einstellungen liegen neben dem Programm' (Test-Path "$Dir\Data\app.ron")
    } else {
      $app.Kill()
      Check 'das Fenster lässt sich schließen' $false
    }
  }
  Get-ChildItem "$Dir\Data" | Format-Table Name, Length
  $left = @(Get-ChildItem $Profil -Recurse | Where-Object { $_.FullName.Substring($Profil.Length) -match 'mindfrei' })
  Check "nichts im Profil des Benutzers ($($left.Name))" ($left.Count -eq 0)
} finally {
  $env:APPDATA = $before
}
