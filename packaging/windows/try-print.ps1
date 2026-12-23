<#
Druckt mit Mindfrei an einen Drucker, der in eine PDF-Datei schreibt („Microsoft Print to PDF“ an
einem Datei-Anschluss), und zählt die Seiten.
#>
$ErrorActionPreference = 'Stop'
$Name = 'Mindfrei-Probe'
# Der Druckdienst darf nicht in die Ordner des Benutzers schreiben: ein eigener, offen für alle
$Dir = Join-Path $env:SystemDrive 'mindfrei-probe'
New-Item -ItemType Directory -Force $Dir | Out-Null
icacls $Dir /grant '*S-1-1-0:(OI)(CI)M' | Out-Null
$File = Join-Path $Dir 'probe.pdf'
Remove-Item $File -ErrorAction SilentlyContinue

Set-Service Spooler -StartupType Manual
Start-Service Spooler
$Driver = 'Microsoft Print To PDF'
if (-not (Get-PrinterDriver -Name $Driver -ErrorAction SilentlyContinue)) { Add-PrinterDriver -Name $Driver }
Add-PrinterPort -Name $File
Add-Printer -Name $Name -DriverName $Driver -PortName $File
try {
  $env:MINDFREI_TEST_PRINTER = $Name
  cargo test --release -p mindfrei-ui-egui --lib real_printer -- --ignored --nocapture
  if ($LASTEXITCODE -ne 0) { throw 'Drucken fehlgeschlagen' }
  foreach ($i in 1..30) {
    if ((Test-Path $File) -and (Get-Item $File).Length -gt 0 -and -not (Get-PrintJob -PrinterName $Name)) { break }
    Start-Sleep 1
  }
  if (-not (Test-Path $File)) {
    Get-PrintJob -PrinterName $Name | Format-List DocumentName, JobStatus, TotalPages, PagesPrinted
    throw 'der Druckauftrag kam nicht an'
  }
  $text = [System.Text.Encoding]::Latin1.GetString([System.IO.File]::ReadAllBytes($File))
  $pages = [regex]::Matches($text, '/Type\s*/Page\b').Count
  Write-Output "$pages Seiten, $($text.Length) Bytes"
  if ($pages -ne 2) { throw 'erwartet waren 2 Seiten' }
} finally {
  Remove-Printer -Name $Name
}
