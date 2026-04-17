#Requires -Version 5.1
<#
.SYNOPSIS
    Adds / uses an "Open in Devcontainer" Windows Explorer context menu entry.

.DESCRIPTION
    Run with no arguments to install.
    The script copies itself to AppData and writes the HKCU registry entries
    (no admin required).

    devcontainer.json is resolved in this order:
      1. .devcontainer/devcontainer.json
      2. devcontainer.json

.PARAMETER Open
    Open the given folder in VS Code as a devcontainer.
    Called automatically by the context menu entry.

.PARAMETER Uninstall
    Remove the context menu entry and delete the installed copy.

.EXAMPLE
    # Install
    .\open-devcontainer.ps1

    # One-liner from the web
    irm https://raw.githubusercontent.com/.../open-devcontainer.ps1 -OutFile "$env:TEMP\odc.ps1"; & "$env:TEMP\odc.ps1"

    # Uninstall
    .\open-devcontainer.ps1 -Uninstall
#>
param(
    [string] $Open,
    [switch] $Uninstall
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$MenuKey   = 'OpenInDevcontainer'
$MenuLabel = 'Open in Devcontainer'
$InstallDir  = Join-Path $env:APPDATA 'OpenInDevcontainer'
$ScriptDest  = Join-Path $InstallDir  'open-devcontainer.ps1'
$FolderShell = "HKCU:\Software\Classes\Directory\shell\$MenuKey"
$BgShell     = "HKCU:\Software\Classes\Directory\Background\shell\$MenuKey"

# ── JSONC comment stripping ────────────────────────────────────────────────────
function Remove-JsoncComments([string]$Text) {
    $sb = [System.Text.StringBuilder]::new($Text.Length)
    $i  = 0
    $inStr = $false
    while ($i -lt $Text.Length) {
        $c = $Text[$i]
        if ($inStr) {
            if ($c -eq '\' -and $i + 1 -lt $Text.Length) {
                $null = $sb.Append($c).Append($Text[$i + 1])
                $i += 2; continue
            }
            if ($c -eq '"') { $inStr = $false }
            $null = $sb.Append($c)
        } else {
            if ($c -eq '"') {
                $inStr = $true
                $null = $sb.Append($c)
            } elseif ($c -eq '/' -and $i + 1 -lt $Text.Length -and $Text[$i + 1] -eq '/') {
                while ($i -lt $Text.Length -and $Text[$i] -ne "`n") { $i++ }
                continue
            } elseif ($c -eq '/' -and $i + 1 -lt $Text.Length -and $Text[$i + 1] -eq '*') {
                $i += 2
                while ($i + 1 -lt $Text.Length -and -not ($Text[$i] -eq '*' -and $Text[$i + 1] -eq '/')) { $i++ }
                $i += 2; continue
            } else {
                $null = $sb.Append($c)
            }
        }
        $i++
    }
    return $sb.ToString()
}

# ── Workspace resolution ───────────────────────────────────────────────────────
function Get-ContainerWorkspace([string]$FolderPath) {
    $default = "/workspaces/$(Split-Path $FolderPath -Leaf)"

    $candidates = @(
        (Join-Path $FolderPath '.devcontainer' 'devcontainer.json'),
        (Join-Path $FolderPath 'devcontainer.json')
    )

    foreach ($jsonPath in $candidates) {
        if (-not (Test-Path $jsonPath)) { continue }
        try {
            $raw  = Get-Content $jsonPath -Raw -Encoding UTF8
            $data = Remove-JsoncComments $raw | ConvertFrom-Json
            if ($data.workspaceFolder) { return $data.workspaceFolder }
        } catch { <# malformed — fall through #> }
        break  # found a file but no workspaceFolder key; stop searching
    }

    return $default
}

# ── Open in devcontainer ───────────────────────────────────────────────────────
function Open-InDevcontainer([string]$FolderPath) {
    $folder = (Resolve-Path $FolderPath).ProviderPath

    $hexPath  = ([System.BitConverter]::ToString(
                    [System.Text.Encoding]::UTF8.GetBytes($folder)
                 )).Replace('-', '').ToLower()
    $workspace = Get-ContainerWorkspace $folder
    $uri = "vscode-remote://dev-container+$hexPath$workspace"

    $code = (Get-Command code -ErrorAction SilentlyContinue)?.Source
    if (-not $code) {
        $fallback = 'C:\Program Files\Microsoft VS Code\bin\code.cmd'
        if (Test-Path $fallback) { $code = $fallback }
        else { throw "VS Code not found. Install VS Code and ensure 'code' is in PATH." }
    }

    Start-Process -FilePath $code -ArgumentList '--folder-uri', $uri -WindowStyle Hidden
}

# ── Registry helpers ───────────────────────────────────────────────────────────
function Install-ContextMenu {
    # Persist script so the registry entry always has a stable path
    $null = New-Item -ItemType Directory -Force -Path $InstallDir
    Copy-Item -LiteralPath $PSCommandPath -Destination $ScriptDest -Force

    $ps   = 'powershell.exe -WindowStyle Hidden -NonInteractive -File'
    $base = "$ps `"$ScriptDest`" -Open"

    foreach ($entry in @(
        @{ Key = $FolderShell; Cmd = "$base `"%1`"" },
        @{ Key = $BgShell;     Cmd = "$base `"%V`"" }
    )) {
        $null = New-Item -Path $entry.Key            -Force
        Set-ItemProperty  -Path $entry.Key -Name '(default)' -Value $MenuLabel
        Set-ItemProperty  -Path $entry.Key -Name 'Icon'      -Value 'C:\Program Files\Microsoft VS Code\Code.exe,0'
        $null = New-Item -Path "$($entry.Key)\command" -Force
        Set-ItemProperty  -Path "$($entry.Key)\command" -Name '(default)' -Value $entry.Cmd
    }

    Write-Host "Installed '$MenuLabel' context menu entry." -ForegroundColor Green
    Write-Host "Right-click any folder in Explorer to use it."
    Write-Host "(On Windows 11 choose 'Show more options' if the entry is not visible.)"
}

function Uninstall-ContextMenu {
    foreach ($key in @($FolderShell, $BgShell)) {
        if (Test-Path $key) { Remove-Item -Path $key -Recurse -Force }
    }
    if (Test-Path $InstallDir) { Remove-Item -Path $InstallDir -Recurse -Force }
    Write-Host "Uninstalled '$MenuLabel'." -ForegroundColor Green
}

# ── Dispatch ───────────────────────────────────────────────────────────────────
if ($MyInvocation.InvocationName -ne '.') {
    if ($Uninstall)  { Uninstall-ContextMenu }
    elseif ($Open)   { Open-InDevcontainer $Open }
    else             { Install-ContextMenu }
}
