<#
Druckt mit Mindfrei an einen Drucker, der in eine PDF-Datei schreibt („Microsoft Print to PDF“ an
einem Datei-Anschluss), und zählt die Seiten.
#>
$ErrorActionPreference = 'Stop'
$Name = 'Mindfrei-Probe'
$File = Join-Path $env:TEMP 'mindfrei-probe.pdf'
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
  $text = [System.Text.Encoding]::Latin1.GetString([System.IO.File]::ReadAllBytes($File))
  $pages = [regex]::Matches($text, '/Type\s*/Page\b').Count
  Write-Output "$pages Seiten, $($text.Length) Bytes"
  if ($pages -ne 2) { throw 'erwartet waren 2 Seiten' }
} finally {
  Remove-Printer -Name $Name
}
