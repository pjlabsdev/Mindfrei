<#
Probiert den Installer aus, für den angemeldeten Benutzer und ohne Rückfragen:
alte Fassung installieren, mit Mindfreis eigener Update-Funktion erneuern, während mindfrei-cli
läuft, Programm starten, entfernen.
  pwsh packaging/windows/try-msi.ps1 -Old alt.msi -New neu.msi
#>
param(
  [Parameter(Mandatory)] [string] $Old,
  [Parameter(Mandatory)] [string] $New
)
$ErrorActionPreference = 'Stop'
$Dir = Join-Path $env:LOCALAPPDATA 'Programs\Mindfrei'
$Link = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Mindfrei.lnk'
$Log = Join-Path $env:TEMP 'mindfrei-msi.log'

function Check([string] $What, [bool] $Ok) {
  if (-not $Ok) { throw "nicht erfüllt: $What" }
  Write-Output "ok  $What"
}
function Msi([string] $Verb, [string] $File) {
  $p = Start-Process msiexec -ArgumentList $Verb, "`"$File`"", '/qn', '/norestart', '/l*v', "`"$Log`"" -Wait -PassThru
  if ($p.ExitCode -notin 0, 3010) {
    Get-Content $Log -Tail 80
    throw "msiexec $Verb $File`: $($p.ExitCode)"
  }
  Write-Output "ok  msiexec $Verb ($($p.ExitCode))"
}
function Entries {
  @(Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*', 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*' -ErrorAction SilentlyContinue |
    Where-Object { $_.PSObject.Properties['DisplayName'] -and $_.DisplayName -eq 'Mindfrei' })
}

$Old = (Resolve-Path $Old).Path
$New = (Resolve-Path $New).Path
Msi '/i' $Old
Check 'Programme liegen im Ordner des Benutzers' ((Test-Path "$Dir\mindfrei.exe") -and (Test-Path "$Dir\mindfrei-cli.exe"))
Check 'Kennung für Updates liegt daneben' (Test-Path "$Dir\installed-by-msi.txt")
Check 'Startmenü' (Test-Path $Link)
Check 'ein Eintrag unter Installierte Apps' ((Entries).Count -eq 1)
Check 'Öffnen mit für .mm' ((Get-Item 'HKCU:\Software\Classes\.mm\OpenWithProgids').Property -contains 'Mindfrei.Map')
Check 'Standardprogramm für .mm unberührt' ($null -eq (Get-Item 'HKCU:\Software\Classes\.mm').GetValue(''))
Check 'mindfrei-cli läuft' ([bool] (& "$Dir\mindfrei-cli.exe" commands))

# ein MCP-Server, der während des Updates weiterläuft
$start = [System.Diagnostics.ProcessStartInfo]::new("$Dir\mindfrei-cli.exe")
$start.ArgumentList.Add('mcp')
$start.RedirectStandardInput = $true
$start.UseShellExecute = $false
$server = [System.Diagnostics.Process]::Start($start)
Start-Sleep 1
Check 'MCP-Server läuft vor dem Update' (-not $server.HasExited)

$env:MINDFREI_TEST_MSI = $New
$env:MINDFREI_TEST_MSI_EXE = "$Dir\mindfrei.exe"
cargo test --release -p mindfrei-ui-egui --lib real_msi -- --ignored --nocapture
if ($LASTEXITCODE -ne 0) { throw 'Update fehlgeschlagen' }
Check 'MCP-Server läuft nach dem Update weiter' (-not $server.HasExited)
Check 'Programme sind wieder da' ((Test-Path "$Dir\mindfrei.exe") -and (Test-Path "$Dir\mindfrei-cli.exe") -and (Test-Path $Link))
$left = Entries
Check "nur noch die neue Fassung ($($left.DisplayVersion))" ($left.Count -eq 1 -and $left[0].DisplayVersion -ne '0.0.1')
Get-ChildItem $Dir | Format-Table Name, Length

# Ohne Grafikkarte darf sich das Fenster beschweren, aber keine Bibliothek darf fehlen
$app = Start-Process "$Dir\mindfrei.exe" -PassThru
Start-Sleep 5
if ($app.HasExited) {
  Write-Output "mindfrei.exe endete mit $('0x{0:X}' -f $app.ExitCode)"
  Check 'keine fehlende Bibliothek' ($app.ExitCode -notin -1073741515, -1073741511)
} else {
  Write-Output 'ok  mindfrei.exe läuft'
  $app.Kill()
}

$server.Kill()
$server.WaitForExit()
Start-Sleep 1
Msi '/x' $New
Check 'Startmenü wieder leer' (-not (Test-Path $Link))
Check 'Eintrag entfernt' ((Entries).Count -eq 0)
Check 'Öffnen mit entfernt' (-not (Test-Path 'HKCU:\Software\Classes\Mindfrei.Map'))
Get-ChildItem $Dir -ErrorAction SilentlyContinue | Format-Table Name, Length
Check 'Ordner entfernt' (-not (Test-Path $Dir))
