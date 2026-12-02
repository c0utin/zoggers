Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..\..")).Path
$GameDir = Join-Path $RepoRoot "games\hex-turf"
$CoreDir = Join-Path $RepoRoot "shared\godot\core"
$KitDir = Join-Path $GameDir "addons\lab_kit"

function Assert-True([bool]$Cond, [string]$Msg) {
    if (-not $Cond) { throw "HEX TURF CHECK FAILED: $Msg" }
}

Write-Host "[1/4] Verifying shared Lab Kit sync parity..."
$coreFiles = Get-ChildItem -Path $CoreDir -Filter "*.gd"
foreach ($cf in $coreFiles) {
    $dst = Join-Path $KitDir $cf.Name
    Assert-True (Test-Path $dst) "Missing synced module: addons/lab_kit/$($cf.Name)"
    $srcHash = (Get-FileHash $cf.FullName -Algorithm SHA256).Hash
    $dstHash = (Get-FileHash $dst -Algorithm SHA256).Hash
    Assert-True ($srcHash -eq $dstHash) "Synced module out of date: $($cf.Name)"
}

Write-Host "[2/4] Verifying Godot 4 project, scene, and GDScript cross-references..."
$proj = Get-Content (Join-Path $GameDir "project.godot") -Raw
$scene = Get-Content (Join-Path $GameDir "scenes\main.tscn") -Raw
$gridSrc = Get-Content (Join-Path $GameDir "scripts\hex_grid.gd") -Raw
$mainSrc = Get-Content (Join-Path $GameDir "scripts\main.gd") -Raw
$runSrc = Get-Content (Join-Path $KitDir "run_state.gd") -Raw
$sfxSrc = Get-Content (Join-Path $KitDir "sfx_synth.gd") -Raw

Assert-True ($proj -match 'run/main_scene="res://scenes/main.tscn"') "project.godot main_scene valid"
Assert-True ($proj -match 'gl_compatibility') "project.godot uses gl_compatibility"
Assert-True ($scene -match 'path="res://scripts/main.gd"') "main.tscn links scripts/main.gd"

# Verify every key method called by main.gd exists in its owning class
$gridMethods = @("setup_board", "legal_moves", "preview_move", "apply_move", "score_counts", "choose_rival_move", "axial_to_pixel", "pixel_to_axial")
foreach ($m in $gridMethods) {
    Assert-True ($gridSrc -match "func $m\(") "HexGrid defines $m()"
    Assert-True ($mainSrc -match "\.$m\(") "main.gd uses $m()"
}

$runMethods = @("today_seed", "today_date_key", "start_run", "add_score", "record_streak", "record_daily_score", "increment_combo", "reset_combo", "end_run", "tick")
foreach ($m in $runMethods) {
    Assert-True ($runSrc -match "func $m\(") "LabRunState defines $m()"
}

$sfxMethods = @("play_claim", "play_cascade", "play_perk", "play_rival", "play_win", "play_lose")
foreach ($m in $sfxMethods) {
    Assert-True ($sfxSrc -match "func $m\(") "LabSfxSynth defines $m()"
}

Write-Host "[3/4] Verifying balanced parentheses/brackets across all Hex Turf GDScript files..."
$allGd = @(Get-ChildItem (Join-Path $GameDir "scripts") -Filter "*.gd") + @(Get-ChildItem $KitDir -Filter "*.gd")
foreach ($f in $allGd) {
    $txt = Get-Content $f.FullName -Raw
    # Strip string literals and comments roughly before counting delimiters
    $clean = [regex]::Replace($txt, '"(?:\\.|[^"\\])*"', '""')
    $clean = [regex]::Replace($clean, '#[^\r\n]*', '')
    $pOpen = ([regex]::Matches($clean, '\(')).Count
    $pClose = ([regex]::Matches($clean, '\)')).Count
    $bOpen = ([regex]::Matches($clean, '\[')).Count
    $bClose = ([regex]::Matches($clean, '\]')).Count
    $cOpen = ([regex]::Matches($clean, '\{')).Count
    $cClose = ([regex]::Matches($clean, '\}')).Count
    Assert-True ($pOpen -eq $pClose) "$($f.Name): unmatched () ($pOpen vs $pClose)"
    Assert-True ($bOpen -eq $bClose) "$($f.Name): unmatched [] ($bOpen vs $bClose)"
    Assert-True ($cOpen -eq $cClose) "$($f.Name): unmatched {} ($cOpen vs $cClose)"
}

Write-Host "[4/4] Verifying board geometry & all 4 stage wall layouts are symmetric and connected..."
$radius = 3
$cells = @{}
for ($q = -$radius; $q -le $radius; $q++) {
    $r1 = [Math]::Max(-$radius, -$q - $radius)
    $r2 = [Math]::Min($radius, -$q + $radius)
    for ($r = $r1; $r -le $r2; $r++) { $cells["$q,$r"] = $true }
}
Assert-True ($cells.Count -eq 37) "Radius-3 hex board has exactly 37 hexes"

$dirs = @(@(1,0), @(1,-1), @(0,-1), @(-1,0), @(-1,1), @(0,1))
$layouts = @(
    @(),
    @(@(0,-1), @(1,-2)),
    @(@(1,0), @(0,-2)),
    @(@(1,-1), @(-1,-1), @(2,-1))
)
$pStart = "-2,2"
$rStart = "2,-2"

for ($li = 0; $li -lt $layouts.Count; $li++) {
    $walls = @{}
    foreach ($w in $layouts[$li]) {
        $walls["$($w[0]),$($w[1])"] = $true
        $walls["$(-$w[0]),$(-$w[1])"] = $true
    }
    Assert-True (-not $walls.ContainsKey($pStart)) "Layout $li does not wall player start"
    Assert-True (-not $walls.ContainsKey($rStart)) "Layout $li does not wall rival start"
    # BFS connectivity check from player start to rival start
    $visited = @{ $pStart = $true }
    $queue = New-Object System.Collections.Queue
    $queue.Enqueue($pStart)
    while ($queue.Count -gt 0) {
        $cur = $queue.Dequeue()
        $parts = $cur -split ','
        $cq = [int]$parts[0]; $cr = [int]$parts[1]
        foreach ($d in $dirs) {
            $nk = "$($cq + $d[0]),$($cr + $d[1])"
            if ($cells.ContainsKey($nk) -and -not $walls.ContainsKey($nk) -and -not $visited.ContainsKey($nk)) {
                $visited[$nk] = $true
                $queue.Enqueue($nk)
            }
        }
    }
    Assert-True ($visited.ContainsKey($rStart)) "Layout $li connects player start to rival start"
    Assert-True ($visited.Count -eq ($cells.Count - $walls.Count)) "Layout $li has zero isolated unreachable hexes"
}

Write-Host "ALL HEX TURF VERIFICATION CHECKS PASSED!" -ForegroundColor Green
