param(
    [Parameter(Mandatory = $true)]
    [string]$Game
)
Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$Root = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$Src = Join-Path $Root "shared\godot\core"
$Dst = Join-Path $Root "games\$Game\addons\lab_kit"

if (-not (Test-Path (Join-Path $Root "games\$Game\project.godot"))) {
    throw "Game '$Game' not found under games/$Game."
}

New-Item -ItemType Directory -Force -Path $Dst | Out-Null
Copy-Item -Path (Join-Path $Src "*.gd") -Destination $Dst -Force
Write-Host "Synced shared/godot/core/*.gd -> games/$Game/addons/lab_kit/"
