<#
Probiert mehrere Mindmaps in eigenen Fenstern mit dem portablen Paket aus. Auf Rechnern ohne
Grafikkarte zeichnet Mindfrei dabei mit Direct3D 12 (siehe launch.rs).
  pwsh packaging/windows/try-windows.ps1 -Zip mindfrei-windows-x86_64-portable.zip
#>
param([Parameter(Mandatory)] [string] $Zip)
$ErrorActionPreference = 'Stop'
Add-Type -Name User -Namespace Win -UsingNamespace System.Text, System.Collections.Generic -MemberDefinition @'
delegate bool Each(IntPtr window, IntPtr extra);
[DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr extra);
[DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
[DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr window, StringBuilder text, int size);
[DllImport("user32.dll")] public static extern bool PostMessage(IntPtr window, uint message, IntPtr a, IntPtr b);
public static Dictionary<string, IntPtr> Of(uint wanted) {
  var found = new Dictionary<string, IntPtr>();
  EnumWindows((w, _) => {
    GetWindowThreadProcessId(w, out uint process);
    var text = new StringBuilder(300);
    if (process == wanted && IsWindowVisible(w) && GetWindowText(w, text, 300) > 0) found[text.ToString()] = w;
    return true;
  }, IntPtr.Zero);
  return found;
}
'@

$Dir = Join-Path $env:TEMP "mindfrei fenster $PID"
Expand-Archive $Zip $Dir
foreach ($name in 'Eins', 'Zwei', 'Drei') {
  & "$Dir\mindfrei-cli.exe" new "$Dir\$name.mm" $name
  if ($LASTEXITCODE) { throw "mindfrei-cli endete mit $LASTEXITCODE" }
}
# Wartet, bis genau diese Mindmaps ein sichtbares Fenster haben
function Expect([string] $What, [string[]] $Names) {
  for ($i = 0; $i -lt 40; $i++) {
    $app.Refresh()
    if ($app.HasExited) { throw "${What}: mindfrei.exe endete mit $($app.ExitCode)" }
    $open = [Win.User]::Of($app.Id)
    $missing = $Names | Where-Object { $n = $_; -not ($open.Keys -match $n) }
    if (-not $missing -and $open.Count -eq $Names.Count) { Write-Output "ok  $What"; return }
    Start-Sleep -Milliseconds 500
  }
  throw "nicht erfüllt: $What, offen sind: $($open.Keys -join ' | ')"
}
function Open([string] $Name) { Start-Process "$Dir\mindfrei.exe" "`"$Dir\$Name.mm`"" -PassThru }
function Close-Map([string] $Name) {
  $open = [Win.User]::Of($app.Id)
  $key = $open.Keys -match $Name | Select-Object -First 1
  [void] [Win.User]::PostMessage($open[$key], 0x10, 0, 0) # WM_CLOSE
}

$app = Open 'Eins'
try {
  Expect 'die erste Mindmap ist offen' @('Eins')
  [void] (Open 'Zwei')
  Expect 'die zweite bekommt ein eigenes Fenster im selben Programm' @('Eins', 'Zwei')
  Close-Map 'Eins'
  Expect 'das erste Fenster geht zu, das zweite bleibt' @('Zwei')
  [void] (Open 'Drei')
  Expect 'auch danach öffnet sich ein neues Fenster' @('Zwei', 'Drei')
  $drawing = @($app.Modules.ModuleName | Where-Object { $_ -match '^(opengl32|d3d12|d3d10warp)\.dll$' })
  Write-Output "gezeichnet mit: $($drawing -join ', ')"
  Close-Map 'Zwei'
  Close-Map 'Drei'
  if (-not $app.WaitForExit(15000)) { throw 'mindfrei.exe läuft nach dem letzten Fenster weiter' }
  Write-Output 'ok  mit dem letzten Fenster endet das Programm'
} finally {
  if (-not $app.HasExited) { $app.Kill() }
}
