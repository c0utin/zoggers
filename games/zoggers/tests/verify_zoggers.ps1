Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..\..")).Path
$GameDir = Join-Path $RepoRoot "games\zoggers"
$CoreDir = Join-Path $RepoRoot "shared\godot\core"
$KitDir = Join-Path $GameDir "addons\lab_kit"

function Assert-True([bool]$Cond, [string]$Msg) {
    if (-not $Cond) { throw "ZOGGERS CHECK FAILED: $Msg" }
}

Write-Host "[1/3] Verifying shared Lab Kit sync parity..."
foreach ($cf in (Get-ChildItem -Path $CoreDir -Filter "*.gd")) {
    $dst = Join-Path $KitDir $cf.Name
    Assert-True (Test-Path $dst) "Missing synced module: addons/lab_kit/$($cf.Name)"
    Assert-True ((Get-FileHash $cf.FullName -Algorithm SHA256).Hash -eq (Get-FileHash $dst -Algorithm SHA256).Hash) "Out of sync: $($cf.Name)"
}

Write-Host "[2/3] Verifying Godot 4 project, scene, and LabGameMemory integration..."
$proj = Get-Content (Join-Path $GameDir "project.godot") -Raw
$scene = Get-Content (Join-Path $GameDir "scenes\game.tscn") -Raw
$gameSrc = Get-Content (Join-Path $GameDir "scripts\game.gd") -Raw
Assert-True ($proj -match 'run/main_scene="res://scenes/game.tscn"') "project.godot main_scene valid"
Assert-True ($scene -match 'path="res://scripts/game.gd"') "game.tscn links scripts/game.gd"
Assert-True ($gameSrc -match 'LabGameMemory\.new\(\)') "game.gd integrates LabGameMemory"
Assert-True ($gameSrc -match 'LabRunState\.new\(') "game.gd integrates LabRunState"
Assert-True ($gameSrc -match 'LabSfxSynth\.new\(\)') "game.gd integrates LabSfxSynth"

Write-Host "[3/3] Verifying balanced delimiters across all Zoggers GDScript files..."
$allGd = @(Get-ChildItem (Join-Path $GameDir "scripts") -Filter "*.gd") + @(Get-ChildItem $KitDir -Filter "*.gd")
foreach ($f in $allGd) {
    $txt = Get-Content $f.FullName -Raw
    $clean = [regex]::Replace($txt, '"(?:\\.|[^"\\])*"', '""')
    $clean = [regex]::Replace($clean, '#[^\r\n]*', '')
    Assert-True (([regex]::Matches($clean, '\(')).Count -eq ([regex]::Matches($clean, '\)')).Count) "$($f.Name): unmatched ()"
    Assert-True (([regex]::Matches($clean, '\[')).Count -eq ([regex]::Matches($clean, '\]')).Count) "$($f.Name): unmatched []"
    Assert-True (([regex]::Matches($clean, '\{')).Count -eq ([regex]::Matches($clean, '\}')).Count) "$($f.Name): unmatched {}"
}

Write-Host "ALL ZOGGERS VERIFICATION CHECKS PASSED!" -ForegroundColor Green
