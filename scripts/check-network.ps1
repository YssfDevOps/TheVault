<#
.SYNOPSIS
  Comprueba que local-vault no abre conexiones de red mientras la usas.
.DESCRIPTION
  Arranca el ejecutable (o vigila uno que ya esté abierto con -Attach) y, durante -Seconds
  segundos, lista las conexiones TCP y los puertos UDP de su proceso y de todos sus
  descendientes, incluidos los procesos de WebView2 (msedgewebview2.exe).
  Termina con código 1 si aparece cualquier conexión que no sea de loopback.
  Úsalo SIN la regla de firewall, para medir lo que la app intenta por sí misma.
.EXAMPLE
  .\scripts\check-network.ps1 -ExePath .\src-tauri\target\release\local-vault.exe -Seconds 120
#>
param(
    [Parameter(Mandatory = $true)][string]$ExePath,
    [int]$Seconds = 120,
    [switch]$Attach,
    # Solo para probar el propio script con otro programa.
    [string[]]$ArgumentList = @()
)

$ErrorActionPreference = 'Stop'
$full = (Resolve-Path -LiteralPath $ExePath).Path
$name = [IO.Path]::GetFileNameWithoutExtension($full)

if ($Attach) {
    $root = Get-Process -Name $name -ErrorAction Stop | Where-Object { $_.Path -eq $full } | Select-Object -First 1
    if (-not $root) { Write-Error "No hay ningún $name abierto desde $full"; exit 2 }
} else {
    if ($ArgumentList.Count -gt 0) {
        $root = Start-Process -FilePath $full -ArgumentList $ArgumentList -PassThru -WindowStyle Hidden
    } else {
        $root = Start-Process -FilePath $full -PassThru
    }
}

function Get-Tree([int]$RootId) {
    $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId, Name
    $ids = [Collections.Generic.HashSet[int]]::new()
    [void]$ids.Add($RootId)
    do {
        $added = $false
        foreach ($p in $all) {
            if ($ids.Contains([int]$p.ParentProcessId) -and $ids.Add([int]$p.ProcessId)) { $added = $true }
        }
    } while ($added)
    $names = @{}
    foreach ($p in $all) { if ($ids.Contains([int]$p.ProcessId)) { $names[[int]$p.ProcessId] = $p.Name } }
    return $names
}

function Test-Loopback([string]$Address) {
    return $Address -in @('127.0.0.1', '::1', '0.0.0.0', '::') -or $Address.StartsWith('127.')
}

Write-Output "Vigilando $name (PID $($root.Id)) durante $Seconds s. Usa la app con normalidad."
$seen = @{}
$deadline = (Get-Date).AddSeconds($Seconds)
$maxTree = 0
while ((Get-Date) -lt $deadline) {
    if ($root.HasExited) { Write-Output 'La app se ha cerrado.'; break }
    $tree = Get-Tree $root.Id
    $maxTree = [Math]::Max($maxTree, $tree.Count)
    foreach ($c in Get-NetTCPConnection -ErrorAction SilentlyContinue) {
        $pid_ = [int]$c.OwningProcess
        if (-not $tree.ContainsKey($pid_)) { continue }
        if ((Test-Loopback $c.RemoteAddress) -and (Test-Loopback $c.LocalAddress)) { continue }
        if ($c.State -eq 'Listen' -and (Test-Loopback $c.LocalAddress)) { continue }
        $key = "TCP $($tree[$pid_]) $($c.LocalAddress):$($c.LocalPort) -> $($c.RemoteAddress):$($c.RemotePort) $($c.State)"
        if (-not $seen.ContainsKey($key)) { $seen[$key] = $true; Write-Output "INESPERADA: $key" }
    }
    foreach ($u in Get-NetUDPEndpoint -ErrorAction SilentlyContinue) {
        $pid_ = [int]$u.OwningProcess
        if (-not $tree.ContainsKey($pid_)) { continue }
        # Un puerto UDP en 0.0.0.0 ya puede hablar con la red (mDNS, DNS, QUIC): cuenta.
        if ($u.LocalAddress -eq '::1' -or $u.LocalAddress.StartsWith('127.')) { continue }
        $key = "UDP $($tree[$pid_]) $($u.LocalAddress):$($u.LocalPort)"
        if (-not $seen.ContainsKey($key)) { $seen[$key] = $true; Write-Output "INESPERADA: $key" }
    }
    Start-Sleep -Milliseconds 250
}

Write-Output "Procesos vigilados (máximo a la vez): $maxTree"
if ($seen.Count -gt 0) {
    Write-Output "FALLO: $($seen.Count) conexión(es) de red inesperada(s)."
    exit 1
}
Write-Output 'OK: ninguna conexión de red fuera de este equipo.'
exit 0
