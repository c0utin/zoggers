Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$Clanker = Join-Path $RepoRoot "lab\clanker.ps1"
$Tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("zoggers-lab-test-" + [Guid]::NewGuid().ToString("N").Substring(0, 8))

function Assert-Eq($Actual, $Expected, [string]$Msg) {
    if ($Actual -ne $Expected) {
        throw "ASSERTION FAILED ($Msg): expected '$Expected', got '$Actual'"
    }
}

try {
    New-Item -ItemType Directory -Force -Path $Tmp, (Join-Path $Tmp "games"), (Join-Path $Tmp ".agents") | Out-Null
    Copy-Item -Recurse -Force (Join-Path $RepoRoot "agents") (Join-Path $Tmp "agents")
    Copy-Item -Recurse -Force (Join-Path $RepoRoot ".agents\skills") (Join-Path $Tmp ".agents\skills")
    Copy-Item -Recurse -Force (Join-Path $RepoRoot "tools") (Join-Path $Tmp "tools")
    Copy-Item -Recurse -Force (Join-Path $RepoRoot "lab") (Join-Path $Tmp "lab")
    if (Test-Path (Join-Path $RepoRoot "shared")) {
        Copy-Item -Recurse -Force (Join-Path $RepoRoot "shared") (Join-Path $Tmp "shared")
    }
    Get-ChildItem (Join-Path $Tmp "lab\inbox") -Filter "*.json" -ErrorAction SilentlyContinue | Remove-Item -Force

    $emptyReg = @{
        schema_version = 1; factory_name = "Test Lab"; default_engine = "godot-4.3-compatibility"
        default_platforms = @("android-portrait", "web-html5"); games = @()
    } | ConvertTo-Json -Depth 6
    [System.IO.File]::WriteAllText((Join-Path $Tmp "lab\config\registry.json"), $emptyReg, (New-Object System.Text.UTF8Encoding($false)))

    Write-Host "[1/9] Testing new-game scaffold (with memory.json, market-radar & pdca-log)..."
    $newOut = & $Clanker new-game -Root $Tmp -Slug "test-hex" -Name "Test Hex" -Pitch "Quick hex duel" | ConvertFrom-Json
    Assert-Eq $newOut.stage "explore" "new game starts in explore"
    Assert-Eq (Test-Path (Join-Path $Tmp "games\test-hex\project.godot")) $true "project.godot created"
    Assert-Eq (Test-Path (Join-Path $Tmp "games\test-hex\lab\memory.json")) $true "memory.json created"
    Assert-Eq (Test-Path (Join-Path $Tmp "games\test-hex\lab\market-radar.md")) $true "market-radar.md created"
    Assert-Eq (Test-Path (Join-Path $Tmp "games\test-hex\lab\pdca-log.md")) $true "pdca-log.md created"

    Write-Host "[2/9] Testing Central Memory CLI, lazy loading token budget & on-demand slices..."
    $null = & $Clanker memory -Root $Tmp -Game "test-hex" -Action set -Field genre -Value "Tactical Hex Roguelite"
    $null = & $Clanker memory -Root $Tmp -Game "test-hex" -Action add-constraint -Value "Under 60s per match"
    $null = & $Clanker memory -Root $Tmp -Game "test-hex" -Action add-non-goal -Value "No energy timers"
    $first = & $Clanker next -Root $Tmp -Game "test-hex" -Format json | ConvertFrom-Json
    $firstFull = & $Clanker next -Root $Tmp -Game "test-hex" -Context full -Format json -DryRun | ConvertFrom-Json
    Assert-Eq $first.action "run_agent" "first action is run_agent"
    Assert-Eq $first.context_mode "lazy" "default context_mode is lazy"
    Assert-Eq ($first.approx_tokens -lt $firstFull.approx_tokens) $true "lazy prompt strictly smaller than full prompt"
    Assert-Eq ($first.prompt -match "Tactical Hex Roguelite") $true "L0 genre injected into lazy prompt"
    Assert-Eq ($first.prompt -match "Lazy Context Loader") $true "lazy loader pointers included"
    Assert-Eq ($firstFull.prompt -match "Under 60s per match") $true "full mode inlines constraints"
    Assert-Eq ($firstFull.prompt -match "No energy timers") $true "full mode inlines non-goals"
    Assert-Eq $first.pillar "research-validation" "first pillar is research-validation"
    Assert-Eq $first.agent_dir "agents/02-research-validation" "agent_dir points to agents/02-research-validation"
    Assert-Eq $first.memory_path "games/test-hex/lab/memory.json" "memory_path exposed in JSON"

    $cSlice = & $Clanker context -Root $Tmp -Game "test-hex" -Slice constraints | ConvertFrom-Json
    Assert-Eq ($cSlice.design_constraints -contains "Under 60s per match") $true "context constraints slice returns constraint"
    Assert-Eq ($cSlice.non_goals -contains "No energy timers") $true "context constraints slice returns non-goal"
    $aSlice = & $Clanker context -Root $Tmp -Game "test-hex" -Slice agent -Pillar "research-validation" | ConvertFrom-Json
    Assert-Eq ($aSlice.prompt.Length -gt 50) $true "context agent slice returns playbook on demand"

    Write-Host "[3/8] Testing prod-incident preemption (dev-tools -> qa verify)..."
    $null = & $Clanker signal -Root $Tmp -Game "test-hex" -Type prod-incident -Title "Touch freeze" -Summary "Freezes near edge"
    $preempt = & $Clanker next -Root $Tmp -Game "test-hex" -Format json | ConvertFrom-Json
    Assert-Eq $preempt.pillar "dev-tools" "prod incident routes to dev-tools"
    $null = & $Clanker complete -Root $Tmp -Game "test-hex" -Task $preempt.task_id -Notes "Fixed clamp"
    $verify = & $Clanker next -Root $Tmp -Game "test-hex" -Format json | ConvertFrom-Json
    Assert-Eq $verify.pillar "qa-release-learning" "verify routes to qa-release-learning"
    $null = & $Clanker complete -Root $Tmp -Game "test-hex" -Task $verify.task_id -Notes "Verified"

    Write-Host "[4/8] Testing autonomous stale Market Radar auto-dispatch..."
    $null = & $Clanker radar -Root $Tmp -Game "test-hex" -Stale -Summary "Force web trend scan"
    $radarNext = & $Clanker next -Root $Tmp -Game "test-hex" -Format json | ConvertFrom-Json
    Assert-Eq $radarNext.task_type "market-radar" "stale radar queues market-radar task"
    Assert-Eq $radarNext.pillar "research-validation" "market-radar routes to research-validation"
    $null = & $Clanker radar -Root $Tmp -Game "test-hex" -Summary "Scanned top hex games"
    $null = & $Clanker complete -Root $Tmp -Game "test-hex" -Task $radarNext.task_id -Notes "Radar updated"

    Write-Host "[5/8] Testing autonomous PDCA feature proposal (Plan -> Do -> Check -> Act)..."
    $prop = & $Clanker propose -Root $Tmp -Game "test-hex" -Title "Cascade Flips" `
        -Hypothesis "Chain flips boost replayability" -OutsideEvidence "Hexa Sort 5-star reviews" `
        -InsideEvidence "Prototype lacked chain combos" -CheckMetric "Wave depth >= 2 works" `
        -Impact 5 -Confidence 5 -Novelty 4 -Effort 2 | ConvertFrom-Json
    Assert-Eq $prop.roi_score 50 "ROI calculation matches (5*5*4)/2 = 50"
    Assert-Eq $prop.queued_tasks.Count 4 "4 linked PDCA tasks queued"

    $pPlan = & $Clanker next -Root $Tmp -Game "test-hex" -Format json | ConvertFrom-Json
    Assert-Eq $pPlan.task_type "pdca-plan" "PDCA starts with Plan (game-design)"
    Assert-Eq $pPlan.pillar "game-design" "Plan pillar is game-design"
    $null = & $Clanker complete -Root $Tmp -Game "test-hex" -Task $pPlan.task_id -Notes "Spec locked"

    $pDo = & $Clanker next -Root $Tmp -Game "test-hex" -Format json | ConvertFrom-Json
    Assert-Eq $pDo.task_type "pdca-do" "PDCA moves to Do (dev-tools)"
    $null = & $Clanker complete -Root $Tmp -Game "test-hex" -Task $pDo.task_id -Notes "Implemented"

    $pCheck = & $Clanker next -Root $Tmp -Game "test-hex" -Format json | ConvertFrom-Json
    Assert-Eq $pCheck.task_type "pdca-check" "PDCA moves to Check (qa-release-learning)"
    $null = & $Clanker complete -Root $Tmp -Game "test-hex" -Task $pCheck.task_id -Notes "Verified"

    $pAct = & $Clanker next -Root $Tmp -Game "test-hex" -Format json | ConvertFrom-Json
    Assert-Eq $pAct.task_type "pdca-act" "PDCA moves to Act (direction-product)"

    Write-Host "[6/9] Testing PDCA Act self-learning memory updates (standardize -> decisions_log, revert -> do_not_repeat)..."
    $actRes = & $Clanker pdca-act -Root $Tmp -Game "test-hex" -Feature $prop.feature_id -Verdict standardize -Notes "Beat hypothesis" | ConvertFrom-Json
    Assert-Eq $actRes.verdict "standardize" "PDCA Act recorded standardize"
    $logTxt = Get-Content (Join-Path $Tmp "games\test-hex\lab\pdca-log.md") -Raw
    Assert-Eq ($logTxt -match "STANDARDIZE") $true "pdca-log.md recorded STANDARDIZE row"
    $memAfterStd = & $Clanker memory -Root $Tmp -Game "test-hex" -Action show | ConvertFrom-Json
    Assert-Eq ($memAfterStd.decisions_log.Count -ge 1) $true "standardize appended to memory decisions_log"

    $badProp = & $Clanker propose -Root $Tmp -Game "test-hex" -Title "Complex Shop Menu" `
        -Hypothesis "Shop boosts engagement" -OutsideEvidence "None" -InsideEvidence "None" -CheckMetric "Session time" -NoAutoQueue | ConvertFrom-Json
    $null = & $Clanker pdca-act -Root $Tmp -Game "test-hex" -Feature $badProp.feature_id -Verdict revert -Notes "Violated quick-session focus"
    $memAfterRev = & $Clanker memory -Root $Tmp -Game "test-hex" -Action show | ConvertFrom-Json
    Assert-Eq ($memAfterRev.do_not_repeat.Count -ge 1) $true "revert appended lesson to memory do_not_repeat"

    Write-Host "[7/9] Testing Explore human gate pause & reject rework..."
    foreach ($tid in @("explore-market-scan", "explore-concepts", "explore-direction-pitch")) {
        $null = & $Clanker complete -Root $Tmp -Game "test-hex" -Task $tid -Notes "Completed"
    }
    $gated = & $Clanker next -Root $Tmp -Game "test-hex" -Format json | ConvertFrom-Json
    Assert-Eq $gated.action "awaiting_approval" "pauses at human gate"
    $rej = & $Clanker reject -Root $Tmp -Game "test-hex" -Gate explore -Notes "Sharpen hook" | ConvertFrom-Json
    $rework = & $Clanker next -Root $Tmp -Game "test-hex" -Format json | ConvertFrom-Json
    Assert-Eq $rework.task_id $rej.rework_task "rework task prioritized"
    $null = & $Clanker complete -Root $Tmp -Game "test-hex" -Task $rej.rework_task -Notes "Hook sharpened"

    Write-Host "[8/9] Testing gate approve -> Define transition..."
    $app = & $Clanker approve -Root $Tmp -Game "test-hex" -Gate explore -By "rafael" -Notes "Go" | ConvertFrom-Json
    Assert-Eq $app.advanced_to "define" "approved gate advances to define"
    Assert-Eq (Test-Path (Join-Path $Tmp "games\test-hex\lab\docs\02-define-gdd.md")) $true "define GDD materialized in lab/docs/"

    Write-Host "[9/10] Testing clanker doctor source-of-truth integrity check..."
    $doc = & $Clanker doctor -Root $Tmp | ConvertFrom-Json
    Assert-Eq $doc.ok $true "clanker doctor passes with zero source-of-truth drift"

    Write-Host "[10/10] Testing lazy Tool Search -> Tool Info -> Unified Tool Call..."
    $ts = & $Clanker tool-search -Root $Tmp -Query "godot sync" | ConvertFrom-Json
    Assert-Eq ($ts.matches.Count -ge 1) $true "tool-search returns matching tools"
    Assert-Eq $ts.matches[0].id "godot.sync_kit" "top match for 'godot sync' is godot.sync_kit"
    $ti = & $Clanker tool-info -Root $Tmp -Tool "godot.sync_kit" | ConvertFrom-Json
    Assert-Eq ($ti.input_schema.required -contains "game") $true "tool-info exposes JSON schema required fields"
    $tcSync = & $Clanker tool-call -Root $Tmp -Tool "godot.sync_kit" -ArgsJson '{"game":"test-hex"}' | ConvertFrom-Json
    Assert-Eq $tcSync.ok $true "tool-call godot.sync_kit succeeds"
    Assert-Eq ($tcSync.result.synced -contains "game_memory.gd") $true "godot.sync_kit synced game_memory.gd"
    $tcCtx = & $Clanker tool-call -Root $Tmp -Tool "lab.context.load" -ArgsJson '{"game":"test-hex","slice":"constraints"}' | ConvertFrom-Json
    Assert-Eq $tcCtx.ok $true "tool-call lab.context.load succeeds"
    Assert-Eq ($tcCtx.result.design_constraints -contains "Under 60s per match") $true "tool-call context slice returns constraint"

    Write-Host "ALL 10 TOOLING, SOURCE-OF-TRUTH, PDCA & CLANKER TESTS PASSED!" -ForegroundColor Green
} finally {
    if (Test-Path $Tmp) { Remove-Item -Recurse -Force $Tmp }
}
