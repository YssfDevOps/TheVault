<#
.SYNOPSIS
  Bloquea todo el tráfico de salida de local-vault con el Firewall de Windows.
.DESCRIPTION
  Crea (o, con -Remove, quita) una regla de salida para el ejecutable indicado.
  Se puede ejecutar varias veces: si la regla ya existe, la sustituye.
  Hay que ejecutarlo como administrador.
.EXAMPLE
  .\scripts\firewall.ps1 -ExePath "$env:LOCALAPPDATA\local-vault\local-vault.exe"
.EXAMPLE
  .\scripts\firewall.ps1 -ExePath "...\local-vault.exe" -Remove
#>
param(
    [Parameter(Mandatory = $true)][string]$ExePath,
    [switch]$Remove
)

$ErrorActionPreference = 'Stop'
$RuleName = 'local-vault (bloquear salida)'

$principal = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    Write-Error 'Ejecuta este script como administrador (clic derecho en PowerShell > Ejecutar como administrador).'
    exit 1
}

# Quitar cualquier versión anterior de la regla; netsh falla si no existe, y eso está bien.
& netsh advfirewall firewall delete rule name="$RuleName" | Out-Null

if ($Remove) {
    Write-Output "Regla «$RuleName» eliminada."
    exit 0
}

$full = (Resolve-Path -LiteralPath $ExePath).Path
& netsh advfirewall firewall add rule name="$RuleName" dir=out action=block program="$full" enable=yes profile=any | Out-Null
if ($LASTEXITCODE -ne 0) {
    Write-Error 'netsh no pudo crear la regla.'
    exit 1
}
Write-Output "Regla «$RuleName» creada para $full"
