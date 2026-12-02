<#
.SYNOPSIS
  Zoggers Game Lab — Native Windows PowerShell Autonomous PDCA Auto-Prompter ("Clanker").
  Mirrors lab/clanker.py with identical schemas: stage gates, prod preemption, web-intel radar, and PDCA loops.
#>
[CmdletBinding()]
param(
    [Parameter(Position = 0, Mandatory = $true)]
    [ValidateSet("status", "next", "context", "signal", "propose", "pdca-act", "radar", "memory", "complete", "approve", "reject", "new-game", "doctor", "tool-search", "tool-info", "tool-call")]
    [string]$Command,

    [string]$Game,
    [string]$Format = "",
    [ValidateSet("lazy", "full")]
    [string]$Context = "lazy",
    [ValidateSet("", "constraints", "audience", "aesthetics", "runtime", "decisions", "agent", "sensors", "pdca", "radar")]
    [string]$Slice = "",
    [string]$Pillar = "",
    [string]$Query = "",
    [string]$Category = "",
    [int]$Limit = 6,
    [string]$Tool = "",
    [string]$ArgsJson = "{}",
    [string]$ArgsFile = "",
    [switch]$DryRun,
    [ValidateSet("", "prod-incident", "market", "player-feedback", "feature-idea")]
    [string]$Type = "",
    [ValidateSet("", "critical", "high", "normal", "low")]
    [string]$Severity = "",
    [string]$Title = "",
    [string]$Summary = "",
    [string]$Source = "cli",
    [string]$Hypothesis = "",
    [string]$OutsideEvidence = "",
    [string]$InsideEvidence = "",
    [string]$CheckMetric = "",
    [int]$Impact = 4,
    [int]$Confidence = 4,
    [int]$Novelty = 4,
    [int]$Effort = 2,
    [string]$OwnerPillar = "dev-tools",
    [switch]$NoAutoQueue,
    [string]$Feature = "",
    [ValidateSet("", "standardize", "iterate", "revert")]
    [string]$Verdict = "",
    [switch]$Stale,
    [ValidateSet("show", "add-constraint", "add-non-goal", "add-decision", "add-dont-repeat", "set")]
    [string]$Action = "show",
    [string]$Field = "",
    [string]$Value = "",
    [string]$Rationale = "",
    [string]$Task = "",
    [string]$Notes = "",
    [ValidateSet("", "explore", "define", "release")]
    [string]$Gate = "",
    [string]$By = "human",
    [string]$Slug = "",
    [string]$Name = "",
    [string]$Pitch = "",
    [string]$Root = ""
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

if ([string]::IsNullOrWhiteSpace($Root)) {
    $Root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
} else {
    $Root = (Resolve-Path $Root).Path
}
$LabDir = Join-Path $Root "lab"
$ConfigDir = Join-Path $LabDir "config"
$AgentsDir = Join-Path $Root "agents"
$ToolsDir = Join-Path $Root "tools"
$PriorityRank = @{ "critical" = 0; "high" = 1; "normal" = 2; "low" = 3 }

function Get-UtcNow { (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ") }
function Get-FileStamp { (Get-Date).ToUniversalTime().ToString("yyyyMMddTHHmmssZ") }

function Read-Utf8File([string]$Path) {
    return [System.IO.File]::ReadAllText($Path, [System.Text.Encoding]::UTF8)
}

function Read-JsonFile([string]$Path) {
    return ((Read-Utf8File $Path) | ConvertFrom-Json)
}

function Write-JsonFile([string]$Path, $Object) {
    $parent = Split-Path -Parent $Path
    if ($parent -and -not (Test-Path $parent)) { New-Item -ItemType Directory -Force -Path $parent | Out-Null }
    $json = ($Object | ConvertTo-Json -Depth 14)
    [System.IO.File]::WriteAllText($Path, $json + "`n", (New-Object System.Text.UTF8Encoding($false)))
}

function Write-Utf8File([string]$Path, [string]$Content) {
    $parent = Split-Path -Parent $Path
    if ($parent -and -not (Test-Path $parent)) { New-Item -ItemType Directory -Force -Path $parent | Out-Null }
    [System.IO.File]::WriteAllText($Path, $Content, (New-Object System.Text.UTF8Encoding($false)))
}

function Get-Prop($Obj, [string]$PropName, $Default = $null) {
    if ($null -eq $Obj) { return $Default }
    $prop = $Obj.PSObject.Properties[$PropName]
    if ($null -ne $prop) { return $prop.Value }
    return $Default
}

function Set-Prop($Obj, [string]$PropName, $Value) {
    $Obj | Add-Member -NotePropertyName $PropName -NotePropertyValue $Value -Force
}

function Get-CleanSlug([string]$Val) {
    $s = ($Val.Trim().ToLower() -replace '[^a-z0-9-]+', '-').Trim('-')
    if (-not $s) { throw "Slug must contain alphanumeric characters." }
    return $s
}

$Cycle = Read-JsonFile (Join-Path $ConfigDir "cycle.json")
$Registry = Read-JsonFile (Join-Path $ConfigDir "registry.json")

$StagesById = @{}
foreach ($st in $Cycle.stages) { $StagesById[$st.id] = $st }
$StageOrder = @($Cycle.stages | Sort-Object order | ForEach-Object { $_.id })

$PillarsById = @{}
if (-not (Test-Path $AgentsDir)) { throw "Agents directory not found: $AgentsDir" }
foreach ($mf in @(Get-ChildItem -Path $AgentsDir -Directory | Sort-Object Name)) {
    $aFile = Join-Path $mf.FullName "agent.json"
    if (Test-Path $aFile) {
        $ag = Read-JsonFile $aFile
        if ($ag.role -eq "pillar") {
            if (-not (Get-Prop $ag "dir" $null)) { Set-Prop $ag "dir" "agents/$($mf.Name)" }
            $PillarsById[$ag.id] = $ag
        }
    }
}

function Read-DotEnv {
    $map = @{}
    $envPath = Join-Path $Root ".env"
    if (Test-Path $envPath) {
        foreach ($line in ((Read-Utf8File $envPath) -split "`r?`n")) {
            $s = $line.Trim()
            if (-not $s -or $s.StartsWith("#") -or -not $s.Contains("=")) { continue }
            $eq = $s.IndexOf("=")
            $k = $s.Substring(0, $eq).Trim()
            $v = $s.Substring($eq + 1).Trim().Trim('"').Trim("'")
            $map[$k] = $v
        }
    }
    foreach ($k in @("AMP_TOKEN", "AMP_API_KEY", "AMP_API_BASE_URL", "AMP_PROJECT", "AMP_REFERENCE_THREAD", "AMP_AGENT_MODE")) {
        $ev = [System.Environment]::GetEnvironmentVariable($k)
        if (-not [string]::IsNullOrWhiteSpace($ev)) { $map[$k] = $ev }
    }
    return $map
}

function Invoke-AmpApi([string]$Method, [string]$Endpoint, $Payload = $null) {
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    $envMap = Read-DotEnv
    $token = if ($envMap.ContainsKey("AMP_TOKEN") -and $envMap["AMP_TOKEN"]) { $envMap["AMP_TOKEN"] } elseif ($envMap.ContainsKey("AMP_API_KEY")) { $envMap["AMP_API_KEY"] } else { "" }
    if (-not $token) { throw "AMP_TOKEN (or AMP_API_KEY) is not set in .env or environment." }
    $base = if ($envMap.ContainsKey("AMP_API_BASE_URL")) { $envMap["AMP_API_BASE_URL"].TrimEnd("/") } else { "https://ampcode.com/api/v2" }
    $url = "$base/$($Endpoint.TrimStart('/'))"
    $headers = @{
        "Authorization" = "Bearer $token"
        "Accept" = "application/json"
        "Content-Type" = "application/json"
        "User-Agent" = "zoggers-game-lab/1.0"
    }
    try {
        $reqParams = @{ Uri = $url; Method = $Method; Headers = $headers; TimeoutSec = 30; UseBasicParsing = $true }
        if ($null -ne $Payload) {
            $reqParams.Body = ($Payload | ConvertTo-Json -Depth 10 -Compress)
        }
        $resp = Invoke-WebRequest @reqParams
        $parsed = if ($resp.Content) { $resp.Content | ConvertFrom-Json } else { [PSCustomObject]@{} }
        return [PSCustomObject]@{ status_code = [int]$resp.StatusCode; url = $url; data = $parsed }
    } catch {
        $statusCode = 0
        $errBody = $_.Exception.Message
        $wwwAuth = ""
        if ($_.Exception.Response) {
            try { $statusCode = [int]$_.Exception.Response.StatusCode } catch {}
            try { $wwwAuth = [string]$_.Exception.Response.Headers["WWW-Authenticate"] } catch {}
            try {
                $sr = New-Object System.IO.StreamReader($_.Exception.Response.GetResponseStream())
                $txtBody = $sr.ReadToEnd()
                $sr.Close()
                if (-not [string]::IsNullOrWhiteSpace($txtBody)) { $errBody = $txtBody }
            } catch {}
        }
        $parsedErr = $errBody
        try { $parsedErr = $errBody | ConvertFrom-Json } catch {}
        return [PSCustomObject]@{ status_code = $statusCode; url = $url; www_authenticate = $wwwAuth; error = $parsedErr }
    }
}

function Build-AmpCompileMessage([string]$GameSlug = "", [bool]$ExportWeb = $false) {
    $targets = if ($GameSlug -and $GameSlug -ne "all") { @(Get-GameEntry $GameSlug) } else { @($Registry.games) }
    $cmdLines = @($targets | ForEach-Object { "- Sync & compile ``$($_.slug)``: ``./shared/godot/sync_shared.sh $($_.slug) && godot --headless --path $($_.path) --editor --quit``" }) -join "`n"
    $webStep = if ($ExportWeb) { "`n5. If Godot HTML5/Web export templates are installed, export each game to ``build/web/<slug>/index.html`` and report output sizes." } else { "" }
    return @"
Compile and validate the entire Zoggers Game Lab monorepo in this Amp orb:
1. Run ``./.agents/setup`` to confirm Godot 4 and Python 3 versions (install Godot 4.3+ headless if missing).
2. Run the Game Lab Python tests and Source-of-Truth doctor:
   ``python3 -m unittest lab/tests/test_clanker.py && python3 lab/clanker.py doctor``
3. Sync shared Godot 4 Lab Kit and run headless Godot 4 validation/compile for every game:
$cmdLines
4. If any GDScript parse, type, scene, or resource errors occur, fix them cleanly without violating ``games/<slug>/lab/memory.json`` and re-run until zero errors.$webStep
Summarize exact command exit codes and compile results.
"@
}

function Get-GameEntry([string]$GameSlug) {
    foreach ($g in $Registry.games) {
        if ($g.slug -eq $GameSlug) { return $g }
    }
    throw "Unknown game slug '$GameSlug'."
}

function Get-GameDir([string]$GameSlug) { return (Join-Path $Root (Get-GameEntry $GameSlug).path) }
function Get-StatePath([string]$GameSlug) { return (Join-Path (Join-Path (Get-GameDir $GameSlug) "lab") "state.json") }
function Get-BacklogPath([string]$GameSlug) { return (Join-Path (Join-Path (Get-GameDir $GameSlug) "lab") "backlog.json") }
function Get-MemoryPath([string]$GameSlug) { return (Join-Path (Join-Path (Get-GameDir $GameSlug) "lab") "memory.json") }
function Load-State([string]$GameSlug) { return Read-JsonFile (Get-StatePath $GameSlug) }
function Save-State([string]$GameSlug, $State) { Write-JsonFile (Get-StatePath $GameSlug) $State }

function Load-Backlog([string]$GameSlug) {
    $p = Get-BacklogPath $GameSlug
    if (Test-Path $p) { return Read-JsonFile $p }
    return [PSCustomObject]@{ schema_version = 1; game = $GameSlug; features = @() }
}

function Save-Backlog([string]$GameSlug, $Data) {
    Write-JsonFile (Get-BacklogPath $GameSlug) $Data
}

function Ensure-Memory([string]$GameSlug) {
    $p = Get-MemoryPath $GameSlug
    if (Test-Path $p) { return Read-JsonFile $p }
    $entry = Get-GameEntry $GameSlug
    $tplPath = Join-Path $LabDir "templates\memory.json"
    if (Test-Path $tplPath) {
        $safePitch = if ($entry.pitch) { $entry.pitch.Replace('"', "'") } else { "" }
        $txt = (Get-Content -LiteralPath $tplPath -Raw -Encoding UTF8).Replace("{{GAME_NAME}}", $entry.name).Replace("{{GAME_SLUG}}", $GameSlug).Replace("{{PITCH}}", $safePitch).Replace("{{TIMESTAMP}}", (Get-UtcNow))
        Write-Utf8File $p $txt
        return Read-JsonFile $p
    }
    $fallback = [PSCustomObject]@{
        schema_version = 1; game = $GameSlug; title = $entry.name; updated_at = (Get-UtcNow)
        genre = "TBD"; subgenre = "TBD"; north_star_objective = $entry.pitch
        core_fantasy = ""; unique_hook = ""; monetization_stance = ""
        target_user = [PSCustomObject]@{ primary_persona = ""; play_context = ""; skill_profile = "" }
        design_constraints = @(); non_goals = @(); gameplay_pillars = @(); decisions_log = @(); do_not_repeat = @()
    }
    Write-JsonFile $p $fallback
    return $fallback
}

function Save-Memory([string]$GameSlug, $Data) {
    Set-Prop $Data "updated_at" (Get-UtcNow)
    Write-JsonFile (Get-MemoryPath $GameSlug) $Data
}

function Ensure-TemplateFile([string]$GameSlug, [string]$RelTarget, [string]$RelTemplate) {
    $entry = Get-GameEntry $GameSlug
    $target = Join-Path (Get-GameDir $GameSlug) $RelTarget
    $tplPath = Join-Path $Root $RelTemplate
    if (-not (Test-Path $target) -and (Test-Path $tplPath)) {
        $txt = Get-Content -LiteralPath $tplPath -Raw -Encoding UTF8
        $txt = $txt.Replace("{{GAME_NAME}}", $entry.name).Replace("{{GAME_SLUG}}", $GameSlug).Replace("{{TIMESTAMP}}", (Get-UtcNow))
        Write-Utf8File $target $txt
    }
    return $target
}

function Ensure-StageArtifact([string]$GameSlug, [string]$StageId) {
    $st = $StagesById[$StageId]
    if (-not $st.template) { return }
    foreach ($relArt in $st.required_artifacts) {
        $null = Ensure-TemplateFile $GameSlug $relArt $st.template
    }
}

function Test-MarketScanStale($State) {
    $due = [bool](Get-Prop $State "market_scan_due" $false)
    if ($due) { return $true }
    $interval = [int](Get-Prop $State "market_scan_interval_days" 7)
    if ($interval -le 0) { return $false }
    $lastStr = Get-Prop $State "last_market_scan_at" $null
    if (-not $lastStr) { return $false }
    try {
        $lastDt = [DateTimeOffset]::Parse($lastStr)
        $ageDays = ([DateTimeOffset]::UtcNow - $lastDt).TotalDays
        return ($ageDays -ge $interval)
    } catch {
        return $false
    }
}

function Maybe-QueueMarketRadar([string]$GameSlug, $State, [bool]$IsDryRun = $false) {
    if (-not (Test-MarketScanStale $State)) { return $null }
    foreach ($t in @($State.tasks)) {
        if ($t.status -eq "pending" -and $t.type -eq "market-radar") { return $null }
    }
    $now = Get-UtcNow
    $tid = "radar-$((Get-FileStamp).ToLower())"
    $task = [PSCustomObject]@{
        id = $tid; stage = $State.stage; pillar = "research-validation"; type = "market-radar"
        priority = "high"
        title = "[WEB INTEL] Scan trending games, player reviews & propose next PDCA features"
        description = "Search the live web for trending mobile/web games in this genre, competitor 1-3 star complaints, viral retention mechanics, and fresh indie twists. Update lab/market-radar.md, call ``clanker radar``, and autonomously propose 1-2 scored high-ROI features via ``clanker propose``."
        artifact = "lab/market-radar.md"; status = "pending"; depends_on = $null
        created_at = $now; completed_at = $null; notes = ""
    }
    if (-not $IsDryRun) {
        $null = Ensure-TemplateFile $GameSlug "lab/market-radar.md" "lab/templates/market-radar.md"
        $State.tasks = @($State.tasks) + @($task)
        Set-Prop $State "market_scan_due" $false
        $State.history = @($State.history) + @([PSCustomObject]@{ at = $now; event = "auto_market_radar_queued"; task_id = $tid })
        Save-State $GameSlug $State
    }
    return $task
}

function Ingest-Inbox([bool]$IsDryRun = $false) {
    $inboxDir = Join-Path $LabDir "inbox"
    $routed = @()
    if (-not (Test-Path $inboxDir)) { return $routed }
    $files = @(Get-ChildItem -Path $inboxDir -Filter "*.json" | Sort-Object Name)
    foreach ($f in $files) {
        $sig = Read-JsonFile $f.FullName
        if ($sig.status -ne "new" -and $sig.status -ne "open") { continue }
        $targetSlug = $sig.game
        if (-not $targetSlug -or $targetSlug -eq "all") {
            $active = @($Registry.games | Where-Object { $_.status -eq "active" } | ForEach-Object { $_.slug })
            if ($active.Count -eq 0) { continue }
            $targetSlug = $active[0]
        }
        $statePath = $null
        try { $statePath = Get-StatePath $targetSlug } catch { continue }
        if (-not (Test-Path $statePath)) { continue }

        $state = Load-State $targetSlug
        $sigId = if ($sig.id) { $sig.id } else { $f.BaseName }
        $sigType = if ($sig.type) { $sig.type } else { "feature-idea" }
        $sev = if ($sig.severity) { $sig.severity } elseif ($sigType -eq "prod-incident") { "critical" } else { "normal" }
        $sigTitle = if ($sig.title) { $sig.title } else { $sigId }
        $sigSummary = if ($sig.summary) { $sig.summary } else { "" }
        $now = Get-UtcNow

        $existingIds = @{}
        foreach ($t in @($state.tasks)) { $existingIds[$t.id] = $true }
        $added = @()

        if ($sigType -eq "prod-incident") {
            $fixId = "inc-$sigId-fix"
            $verId = "inc-$sigId-verify"
            if (-not $existingIds.ContainsKey($fixId)) {
                $added += [PSCustomObject]@{
                    id = $fixId; stage = $state.stage; pillar = "dev-tools"; type = "prod-incident"
                    priority = "critical"; title = "[PROD INCIDENT] $sigTitle"
                    description = "$sigSummary`n`nInvestigate root cause, implement minimal fix, write incident report under lab/incidents/$sigId.md, and verify cleanly."
                    artifact = "lab/incidents/$sigId.md"; status = "pending"; depends_on = $null
                    signal_id = $sigId; created_at = $now; completed_at = $null; notes = ""
                }
            }
            if (-not $existingIds.ContainsKey($verId)) {
                $added += [PSCustomObject]@{
                    id = $verId; stage = $state.stage; pillar = "qa-release-learning"; type = "prod-incident-verify"
                    priority = "high"; title = "[VERIFY HOTFIX] $sigTitle"
                    description = "Verify hotfix for prod incident '$sigTitle', check for regressions, and confirm readiness to ship."
                    artifact = "lab/incidents/$sigId.md"; status = "pending"; depends_on = $fixId
                    signal_id = $sigId; created_at = $now; completed_at = $null; notes = ""
                }
            }
        } else {
            $pillar = "direction-product"; $art = "lab/backlog.json"
            if ($sigType -eq "market") { $pillar = "research-validation"; $art = "lab/market-radar.md" }
            elseif ($sigType -eq "player-feedback") { $pillar = "qa-release-learning"; $art = "lab/docs/07-learn-retro.md" }
            $tid = "sig-$sigId"
            if (-not $existingIds.ContainsKey($tid)) {
                $added += [PSCustomObject]@{
                    id = $tid; stage = $state.stage; pillar = $pillar; type = $sigType
                    priority = $sev; title = "[$($sigType.ToUpper())] $sigTitle"
                    description = $sigSummary; artifact = $art; status = "pending"; depends_on = $null
                    signal_id = $sigId; created_at = $now; completed_at = $null; notes = ""
                }
            }
        }

        if (-not $IsDryRun) {
            $state.tasks = @($state.tasks) + $added
            $state.history = @($state.history) + @([PSCustomObject]@{
                at = $now; event = "signal_routed"; signal_id = $sigId; signal_type = $sigType
                tasks_added = @($added | ForEach-Object { $_.id })
            })
            Save-State $targetSlug $state
            $sig.status = "routed"
            Set-Prop $sig "routed_at" $now
            Write-JsonFile $f.FullName $sig
        }
        $routed += [PSCustomObject]@{ signal_id = $sigId; game = $targetSlug; tasks = @($added | ForEach-Object { $_.id }) }
    }
    return $routed
}

function Get-RunnableTasks($State) {
    $done = @{}
    foreach ($t in @($State.tasks)) {
        if ($t.status -eq "completed") { $done[$t.id] = $true }
    }
    $out = @()
    foreach ($t in @($State.tasks)) {
        if ($t.status -ne "pending") { continue }
        $dep = Get-Prop $t "depends_on" $null
        if ($dep -and -not $done.ContainsKey($dep)) { continue }
        $out += $t
    }
    return $out
}

function Get-PriorityScore([string]$Prio) {
    if ($PriorityRank.ContainsKey($Prio)) { return $PriorityRank[$Prio] }
    return 2
}

function Select-NextTask($State) {
    $runnable = @(Get-RunnableTasks $State)
    if ($runnable.Count -eq 0) { return $null }

    $indexed = @()
    for ($i = 0; $i -lt $runnable.Count; $i++) {
        $indexed += [PSCustomObject]@{ idx = $i; prio = (Get-PriorityScore $runnable[$i].priority); created = $runnable[$i].created_at; task = $runnable[$i] }
    }

    $incidents = @($indexed | Where-Object { $_.task.type -eq "prod-incident" -or $_.task.type -eq "prod-incident-verify" })
    if ($incidents.Count -gt 0) {
        return (($incidents | Sort-Object prio, created, idx | Select-Object -First 1).task)
    }

    $eligible = @("stage-task", "gate-rework", "market-radar", "pdca-plan", "pdca-do", "pdca-check", "pdca-act", "market", "player-feedback", "feature-idea")
    $candidates = @($indexed | Where-Object { $_.task.stage -eq $State.stage -or $_.task.type -in $eligible })
    if ($candidates.Count -gt 0) {
        return (($candidates | Sort-Object prio, created, idx | Select-Object -First 1).task)
    }
    return $null
}

function Get-PendingStageTasks($State) {
    return @($State.tasks | Where-Object { $_.status -eq "pending" -and $_.stage -eq $State.stage })
}

function Write-GateBrief([string]$GameSlug, $State, [bool]$IsDryRun = $false) {
    $entry = Get-GameEntry $GameSlug
    $stageId = $State.stage
    $st = $StagesById[$stageId]
    $briefPath = Join-Path (Join-Path (Get-GameDir $GameSlug) "lab\gates") "gate-$stageId.md"
    $tpl = Get-Content -LiteralPath (Join-Path $LabDir "templates\gate-decision.md") -Raw -Encoding UTF8

    $doneLines = @()
    foreach ($t in @($State.tasks | Where-Object { $_.stage -eq $stageId -and $_.status -eq "completed" })) {
        $suffix = if ($t.notes) { " — $($t.notes)" } else { "" }
        $doneLines += "- ``$($t.id)`` ($($t.pillar)): $($t.title)$suffix"
    }
    $artLines = @($st.required_artifacts | ForEach-Object { "- ``$($entry.path)/$_``" })

    $content = $tpl.Replace("{{GAME_NAME}}", $entry.name).Replace("{{GAME_SLUG}}", $GameSlug).Replace("{{GATE_STAGE}}", $stageId).Replace("{{TIMESTAMP}}", (Get-UtcNow)).Replace("{{COMPLETED_TASKS}}", $(if ($doneLines.Count -gt 0) { $doneLines -join "`n" } else { "- (None)" })).Replace("{{ARTIFACTS}}", $(if ($artLines.Count -gt 0) { $artLines -join "`n" } else { "- (None)" }))
    if (-not $IsDryRun) { Write-Utf8File $briefPath $content }
    return $briefPath
}

function Advance-Stage([string]$GameSlug, $State, [bool]$IsDryRun = $false) {
    $cur = $State.stage
    $idx = [Array]::IndexOf($StageOrder, $cur)
    if ($idx + 1 -lt $StageOrder.Count) {
        $nextStage = $StageOrder[$idx + 1]
    } else {
        $nextStage = $StageOrder[0]
        $State.cycle = [int]$State.cycle + 1
        Set-Prop $State "market_scan_due" $true
        foreach ($gid in $Cycle.human_gates) {
            $State.gates.$gid = [PSCustomObject]@{ status = "pending"; approved_by = $null; approved_at = $null; notes = "" }
        }
    }

    $now = Get-UtcNow
    $State.stage = $nextStage
    $stDef = $StagesById[$nextStage]
    $prefix = if ([int]$State.cycle -eq 1) { "" } else { "c$($State.cycle)-" }
    $existing = @{}
    foreach ($t in @($State.tasks)) { $existing[$t.id] = $true }
    $newTasks = @()
    foreach ($dt in @($stDef.default_tasks)) {
        $tid = "$prefix$($dt.id)"
        if (-not $existing.ContainsKey($tid)) {
            $newTasks += [PSCustomObject]@{
                id = $tid; stage = $nextStage; pillar = $dt.pillar; type = "stage-task"
                priority = "normal"; title = $dt.title; description = $dt.description
                artifact = $dt.artifact; status = "pending"; depends_on = $null
                created_at = $now; completed_at = $null; notes = ""
            }
        }
    }
    $State.tasks = @($State.tasks) + $newTasks
    $State.history = @($State.history) + @([PSCustomObject]@{
        at = $now; event = "stage_advanced"; from = $cur; to = $nextStage; cycle = $State.cycle
    })
    if (-not $IsDryRun) {
        Ensure-StageArtifact $GameSlug $nextStage
        Save-State $GameSlug $State
    }
    return $nextStage
}

function Get-RecommendedSlices($TaskObj) {
    $tType = $TaskObj.type
    $pil = $TaskObj.pillar
    if ($tType -eq "prod-incident" -or $tType -eq "prod-incident-verify") { return @("constraints", "runtime", "sensors") }
    if ($tType -eq "market-radar" -or $pil -eq "research-validation") { return @("audience", "constraints", "radar") }
    if ($tType -like "pdca-*") {
        $base = @("constraints", "pdca")
        if ($pil -in @("dev-tools", "art-content-production")) { $base += "runtime" }
        elseif ($pil -in @("game-design", "direction-product")) { $base += "audience" }
        return $base
    }
    if ($pil -in @("dev-tools", "art-content-production")) { return @("constraints", "runtime", "sensors") }
    if ($pil -in @("art-audio-direction", "game-design")) { return @("constraints", "aesthetics", "audience") }
    return @("constraints", "audience", "decisions")
}

function Render-Prompt([string]$GameSlug, $State, $TaskObj, [string]$ContextMode = "lazy") {
    $entry = Get-GameEntry $GameSlug
    $pillarObj = $PillarsById[$TaskObj.pillar]
    $st = $StagesById[$State.stage]
    $agentDir = Get-Prop $pillarObj "dir" ("agents/{0:D2}-{1}" -f [int]$pillarObj.number, $pillarObj.id)
    $agentPromptRel = "$agentDir/prompt.md"
    $agentMemRel = "$agentDir/memory.json"
    $skillRel = ".agents/skills/$($pillarObj.skill)/SKILL.md"
    $gameRel = $entry.path
    $mem = Ensure-Memory $GameSlug
    $tu = Get-Prop $mem "target_user" $null
    $fid = Get-Prop $TaskObj "feature_id" $null

    $extraHandoff = ""
    if ($TaskObj.type -eq "market-radar") {
        $extraHandoff = "`n- After web scan: ``.\lab\clanker.cmd radar -Game $GameSlug -Summary `"<findings>`"`` and ``.\lab\clanker.cmd propose -Game $GameSlug ...``"
    } elseif ($TaskObj.type -eq "pdca-act" -and $fid) {
        $extraHandoff = "`n- Close PDCA verdict: ``.\lab\clanker.cmd pdca-act -Game $GameSlug -Feature $fid -Verdict standardize -Notes `"<evidence>`"``"
    }

    if ($ContextMode -eq "lazy") {
        $slices = @(Get-RecommendedSlices $TaskObj)
        $sliceLines = @()
        foreach ($sName in $slices) {
            $cmd = ".\lab\clanker.cmd context -Game $GameSlug -Slice $sName"
            if ($sName -in @("agent", "sensors")) { $cmd += " -Pillar $($TaskObj.pillar)" }
            if ($sName -eq "pdca" -and $fid) { $cmd += " -Feature $fid" }
            $sliceLines += "- ``$sName`` → ``$cmd``"
        }
        $sliceBlock = $sliceLines -join "`n"
        $pdcaHint = ""
        if ($fid) {
            $bl = Load-Backlog $GameSlug
            $feat = @($bl.features | Where-Object { $_.id -eq $fid } | Select-Object -First 1)
            if ($feat) {
                $pdcaHint = "`n## PDCA Card (``$fid`` · ROI $($feat.roi_score))`n- **Hypothesis:** $($feat.hypothesis)`n- **Check Metric:** $($feat.check_metric)`n"
            }
        }
        $cCnt = @(Get-Prop $mem "design_constraints" @()).Count
        $ngCnt = @(Get-Prop $mem "non_goals" @()).Count
        $dnrCnt = @(Get-Prop $mem "do_not_repeat" @()).Count
        return @"
# Dispatch [LAZY] — Pillar $($pillarObj.number): $($pillarObj.name)

- **Game:** $($entry.name) (``$GameSlug``) · Cycle $($State.cycle) · **$($st.name)** (``$($st.id)``)
- **Task:** ``$($TaskObj.id)`` (``$($TaskObj.type)`` · ``$($TaskObj.priority)``) — **$($TaskObj.title)**
- **Target Artifact:** ``$gameRel/$($TaskObj.artifact)``

## L0 Source-of-Truth Summary
- **Genre:** $(Get-Prop $mem 'genre' 'TBD') ($(Get-Prop $mem 'subgenre' 'TBD'))
- **Objective:** $(Get-Prop $mem 'north_star_objective' '')
- **Target User:** $(Get-Prop $tu 'primary_persona' '')
- **Guardrails:** $cCnt constraints · $ngCnt non-goals · $dnrCnt do-not-repeat (load ``constraints`` before proposing or coding!)

## Task Instructions
$($TaskObj.description)
$pdcaHint
## Lazy Context Loader (Load ONLY What You Need)
- **Agent Playbook & Dept Memory:** ``$agentPromptRel`` · ``$agentMemRel`` (or ``.\lab\clanker.cmd context -Game $GameSlug -Slice agent -Pillar $($TaskObj.pillar)``)
- **Full Game Memory:** ``$gameRel/lab/memory.json``
$sliceBlock
- **Dynamic Tooling (Search → Info → Call):** ``.\lab\clanker.cmd tool-search -Query "<need>"`` → ``tool-info -Tool <id>`` → ``tool-call -Tool <id> -ArgsJson '{...}'``

## Handoff
- Validate Godot if touched: ``godot --headless --path $gameRel --editor --quit``
- Complete: ``.\lab\clanker.cmd complete -Game $GameSlug -Task $($TaskObj.id) -Notes "<summary>"`` (Python: ``python3 lab/clanker.py complete --game $GameSlug --task $($TaskObj.id) --notes "<summary>"``)$extraHandoff
"@
    }

    $agentPromptFs = Join-Path $Root ($agentPromptRel.Replace("/", "\"))
    $agentMemFs = Join-Path $Root ($agentMemRel.Replace("/", "\"))
    $agentPlaybook = if (Test-Path $agentPromptFs) { (Get-Content -LiteralPath $agentPromptFs -Raw -Encoding UTF8).Trim() } else { "" }
    $agentMemSection = ""
    if (Test-Path $agentMemFs) {
        $amem = Read-JsonFile $agentMemFs
        $pats = @(Get-Prop $amem "cross_game_patterns" @())
        $patMd = if ($pats.Count -gt 0) { (@($pats | ForEach-Object { "- $_" }) -join "`n") } else { "- (None recorded yet)" }
        $agentMemSection = "`n### Department Memory (``$agentMemRel``)`n$patMd`n"
    }
    $sharedDir = Join-Path $Root "shared\godot\core"
    $sharedFiles = if (Test-Path $sharedDir) { @(Get-ChildItem -Path $sharedDir -Filter "*.gd" | Sort-Object Name | ForEach-Object { "``$($_.Name)``" }) -join ", " } else { "(none)" }
    $gDir = Get-GameDir $GameSlug
    $codeItems = @()
    $scriptsDir = Join-Path $gDir "scripts"
    if (Test-Path $scriptsDir) {
        foreach ($f in @(Get-ChildItem -Path $scriptsDir -Filter "*.gd" | Sort-Object Name)) { $codeItems += "- ``$gameRel/scripts/$($f.Name)``" }
    }
    foreach ($f in @(Get-ChildItem -Path $gDir -Filter "*.gd" -ErrorAction SilentlyContinue | Sort-Object Name)) { $codeItems += "- ``$gameRel/$($f.Name)``" }
    $codeBlock = if ($codeItems.Count -gt 0) { $codeItems -join "`n" } else { "- (No GDScript files yet)" }

    $insideBlock = (@($pillarObj.inside_sensors | ForEach-Object { "- ``$($_.Replace('<slug>', $GameSlug))``" }) -join "`n")
    $outsideBlock = (@($pillarObj.outside_sensors | ForEach-Object { "- $_" }) -join "`n")
    $kpiBlock = (@($pillarObj.kpis | ForEach-Object { "- $_" }) -join "`n")

    $cList = @(Get-Prop $mem "design_constraints" @())
    $ngList = @(Get-Prop $mem "non_goals" @())
    $gpList = @(Get-Prop $mem "gameplay_pillars" @())
    $decList = @(Get-Prop $mem "decisions_log" @())
    if ($decList.Count -gt 5) { $decList = @($decList | Select-Object -Last 5) }
    $dnrList = @(Get-Prop $mem "do_not_repeat" @())

    $constraintsMd = if ($cList.Count -gt 0) { (@($cList | ForEach-Object { "- $_" }) -join "`n") } else { "- (None set)" }
    $nongoalsMd = if ($ngList.Count -gt 0) { (@($ngList | ForEach-Object { "- $_" }) -join "`n") } else { "- (None set)" }
    $pillarsMd = if ($gpList.Count -gt 0) { (@($gpList | ForEach-Object { "- $_" }) -join "`n") } else { "- (None set)" }
    $decisionsMd = if ($decList.Count -gt 0) { (@($decList | ForEach-Object { "- [$($_.date)] $($_.decision) ($($_.rationale))" }) -join "`n") } else { "- (None yet)" }
    $dnrMd = if ($dnrList.Count -gt 0) { (@($dnrList | ForEach-Object { "- $_" }) -join "`n") } else { "- (None yet)" }

    $memoryBlock = @"

## Central Game Memory (``$gameRel/lab/memory.json`` — Source of Truth)
- **Genre / Subgenre:** $(Get-Prop $mem 'genre' 'TBD') · $(Get-Prop $mem 'subgenre' 'TBD')
- **North Star Objective:** $(Get-Prop $mem 'north_star_objective' '')
- **Core Fantasy:** $(Get-Prop $mem 'core_fantasy' '')
- **Unique Hook:** $(Get-Prop $mem 'unique_hook' '')
- **Target User:** $(Get-Prop $tu 'primary_persona' '') | Context: $(Get-Prop $tu 'play_context' '') | Skill: $(Get-Prop $tu 'skill_profile' '')
- **Monetization Stance:** $(Get-Prop $mem 'monetization_stance' '')

### Hard Design Constraints (DO NOT VIOLATE)
$constraintsMd

### Explicit Non-Goals (Out of Scope)
$nongoalsMd

### Core Gameplay Pillars
$pillarsMd

### Recent Institutional Decisions
$decisionsMd

### Do Not Repeat (Guardrails & Reverted Lessons)
$dnrMd
"@

    $pdcaBlock = ""
    if ($fid) {
        $bl = Load-Backlog $GameSlug
        $feat = @($bl.features | Where-Object { $_.id -eq $fid } | Select-Object -First 1)
        if ($feat) {
            $pdcaBlock = @"

## PDCA Feature Card (``$fid`` · ROI $($feat.roi_score))
- **Feature:** $($feat.title)
- **Plan Hypothesis:** $($feat.hypothesis)
- **Outside Evidence:** $($feat.outside_evidence)
- **Inside Evidence:** $($feat.inside_evidence)
- **Check Metric:** $($feat.check_metric)
"@
        }
    }

    return @"
# Auto-Prompt Dispatch [FULL] — Pillar $($pillarObj.number): $($pillarObj.name)

- **Game:** $($entry.name) (``$GameSlug``) — ``$gameRel``
- **Cycle / Stage:** Cycle $($State.cycle) · **$($st.name)** (``$($st.id)``)
- **Task ID:** ``$($TaskObj.id)`` (``$($TaskObj.type)`` · priority ``$($TaskObj.priority)``)
- **Agent Directory:** ``$agentDir/`` (``$agentPromptRel`` · ``$agentMemRel``)
- **Assigned Pillar Skill:** ``$skillRel``
- **Target Artifact:** ``$gameRel/$($TaskObj.artifact)``

## Role & Mission
You are operating as **Pillar $($pillarObj.number) — $($pillarObj.name)**:
> $($pillarObj.mission)

### Canonical Agent Playbook (``$agentPromptRel``)
$agentPlaybook
$agentMemSection
## Current Stage Goal ($($st.name))
$($st.goal)

## Assigned Task
**$($TaskObj.title)**

$($TaskObj.description)
$memoryBlock$pdcaBlock
## Inside Sensors (Inspect Repo State)
$insideBlock
- **Game Scripts:**
$codeBlock
- **Shared Godot 4 Lab Kit (``shared/godot/core/``):** $sharedFiles

## Outside Sensors (Live Web & Market Intelligence)
$outsideBlock

## Quality Bar & KPIs
$kpiBlock

## Completion & Handoff Protocol
1. Execute the task using **PDCA discipline** (Plan → Do → Check → Act).
2. If you touched Godot files and ``godot`` is installed, run:
   ``godot --headless --path $gameRel --editor --quit``
3. Mark this task complete:
   - Windows: ``.\lab\clanker.cmd complete -Game $GameSlug -Task $($TaskObj.id) -Notes "<short summary>"``
   - Python: ``python3 lab/clanker.py complete --game $GameSlug --task $($TaskObj.id) --notes "<short summary>"``
4. Do NOT bypass human approval gates (``explore``, ``define``, ``release``). Log critical bugs via ``clanker signal -Type prod-incident``.$extraHandoff
"@
}

function Pick-DefaultGame {
    $active = @($Registry.games | Where-Object { $_.status -eq "active" } | ForEach-Object { $_.slug })
    if ($active.Count -eq 0) { throw "No active games in lab/registry.json." }
    foreach ($s in $active) {
        $st = Load-State $s
        foreach ($t in @(Get-RunnableTasks $st)) {
            if ($t.type -eq "prod-incident" -or $t.type -eq "prod-incident-verify") { return $s }
        }
    }
    foreach ($s in $active) {
        $st = Load-State $s
        if ($null -ne (Select-NextTask $st) -or (Test-MarketScanStale $st)) { return $s }
    }
    return $active[0]
}

switch ($Command) {
    "status" {
        $routed = @(Ingest-Inbox $false)
        $targets = if ($Game) { @(Get-GameEntry $Game) } else { @($Registry.games) }
        $gamesOut = @()
        foreach ($g in $targets) {
            $st = Load-State $g.slug
            $bl = Load-Backlog $g.slug
            $stDef = $StagesById[$st.stage]
            $runnable = @(Get-RunnableTasks $st)
            $incCount = @($runnable | Where-Object { $_.type -eq "prod-incident" -or $_.type -eq "prod-incident-verify" }).Count
            $nxt = Select-NextTask $st
            $gateSt = if ($stDef.human_gate) { $st.gates.($st.stage).status } else { "auto" }
            $awaiting = ($null -eq $nxt) -and (@(Get-PendingStageTasks $st).Count -eq 0) -and $stDef.human_gate -and ($gateSt -ne "approved")
            $activePdca = @($bl.features | Where-Object { $_.status -in @("proposed", "in_progress") }).Count
            $radarStale = Test-MarketScanStale $st
            $gamesOut += [PSCustomObject]@{
                slug = $g.slug; name = $g.name; status = $g.status; cycle = $st.cycle
                stage = $st.stage; gate_status = $gateSt; awaiting_approval = $awaiting
                open_incidents = $incCount; active_pdca_features = $activePdca; market_scan_stale = $radarStale
                pending_tasks = @($st.tasks | Where-Object { $_.status -eq "pending" }).Count
                next_task = if ($nxt) { $nxt.id } else { $null }
                next_pillar = if ($nxt) { $nxt.pillar } else { $null }
            }
        }
        $res = [PSCustomObject]@{ factory = $Registry.factory_name; routed_signals = $routed; games = $gamesOut }
        if ($Format -eq "json") {
            $res | ConvertTo-Json -Depth 12
        } else {
            Write-Output "=== $($res.factory) ==="
            if ($routed.Count -gt 0) { Write-Output "Routed $($routed.Count) new inbox signal(s)." }
            foreach ($g in $gamesOut) {
                $gateTag = if ($g.awaiting_approval) { " [AWAITING GATE APPROVAL]" } else { "" }
                $incTag = if ($g.open_incidents -gt 0) { " [INCIDENTS: $($g.open_incidents)]" } else { "" }
                $radTag = if ($g.market_scan_stale) { " [RADAR DUE]" } else { "" }
                $nxtStr = if ($g.next_task) { "$($g.next_pillar) -> $($g.next_task)" } else { "(gate/done)" }
                Write-Output "- $($g.name) ($($g.slug)): cycle $($g.cycle) | stage=$($g.stage) | gate=$($g.gate_status) | pdca=$($g.active_pdca_features) | pending=$($g.pending_tasks) | next=$nxtStr$incTag$radTag$gateTag"
            }
        }
    }

    "next" {
        $routed = @(Ingest-Inbox ([bool]$DryRun))
        $targetSlug = if ($Game) { $Game } else { Pick-DefaultGame }
        $st = Load-State $targetSlug

        $radarTask = Maybe-QueueMarketRadar $targetSlug $st ([bool]$DryRun)
        if ($DryRun -and $null -ne $radarTask) {
            $st.tasks = @($st.tasks) + @($radarTask)
        }

        $taskObj = Select-NextTask $st

        if ($null -eq $taskObj -and @(Get-PendingStageTasks $st).Count -eq 0) {
            $stDef = $StagesById[$st.stage]
            $gInfo = $st.gates.($st.stage)
            if ($stDef.human_gate -and $gInfo.status -ne "approved") {
                $bp = Write-GateBrief $targetSlug $st ([bool]$DryRun)
                $relBrief = $bp.Substring($Root.Length + 1).Replace("\", "/")
                $res = [PSCustomObject]@{
                    action = "awaiting_approval"; game = $targetSlug; cycle = $st.cycle; stage = $st.stage
                    gate_brief = $relBrief; routed_signals = $routed
                    message = "Stage '$($st.stage)' is complete and paused at human approval gate. Review $relBrief and run approve/reject."
                }
                if ($Format -eq "json") { $res | ConvertTo-Json -Depth 12 }
                else { Write-Output "[AWAITING_APPROVAL] $($res.game) ($($res.stage)): $($res.message)" }
                break
            }
            $null = Advance-Stage $targetSlug $st ([bool]$DryRun)
            $taskObj = Select-NextTask $st
        }

        if ($null -eq $taskObj) {
            $res = [PSCustomObject]@{
                action = "idle"; game = $targetSlug; cycle = $st.cycle; stage = $st.stage
                routed_signals = $routed; message = "No runnable tasks remaining."
            }
            if ($Format -eq "json") { $res | ConvertTo-Json -Depth 12 }
            else { Write-Output "[IDLE] $($res.game) ($($res.stage)): $($res.message)" }
            break
        }

        $promptText = Render-Prompt $targetSlug $st $taskObj $Context
        $entry = Get-GameEntry $targetSlug
        $promptRel = "$($entry.path)/lab/prompts/$(Get-FileStamp)-$($taskObj.pillar)-$($taskObj.id).md"
        if (-not $DryRun) { Write-Utf8File (Join-Path $Root $promptRel) $promptText }
        $pillarObj = $PillarsById[$taskObj.pillar]
        $aDir = Get-Prop $pillarObj "dir" ("agents/{0:D2}-{1}" -f [int]$pillarObj.number, $pillarObj.id)
        $res = [PSCustomObject]@{
            action = "run_agent"; context_mode = $Context; approx_tokens = [Math]::Max(1, [int]($promptText.Length / 4))
            game = $targetSlug; cycle = $st.cycle; stage = $st.stage
            pillar = $taskObj.pillar; pillar_name = $pillarObj.name
            agent_dir = $aDir; agent_prompt = "$aDir/prompt.md"; agent_memory = "$aDir/memory.json"
            skill_path = ".agents/skills/$($pillarObj.skill)/SKILL.md"
            task_id = $taskObj.id; task_type = $taskObj.type; priority = $taskObj.priority
            feature_id = (Get-Prop $taskObj "feature_id" $null)
            memory_path = "$($entry.path)/lab/memory.json"
            recommended_slices = @(Get-RecommendedSlices $taskObj)
            prompt_file = $promptRel; routed_signals = $routed; prompt = $promptText
        }
        if ($Format -eq "json") { $res | ConvertTo-Json -Depth 12 }
        else { Write-Output $promptText }
    }

    "context" {
        if (-not $Game -or -not $Slice) { throw "context requires -Game and -Slice." }
        $entry = Get-GameEntry $Game
        $mem = Ensure-Memory $Game
        $gameRel = $entry.path
        $payload = $null
        switch ($Slice) {
            "constraints" {
                $payload = [PSCustomObject]@{
                    slice = "constraints"; game = $Game
                    design_constraints = @(Get-Prop $mem "design_constraints" @())
                    non_goals = @(Get-Prop $mem "non_goals" @())
                    do_not_repeat = @(Get-Prop $mem "do_not_repeat" @())
                }
            }
            "audience" {
                $payload = [PSCustomObject]@{
                    slice = "audience"; game = $Game
                    genre = (Get-Prop $mem "genre" ""); subgenre = (Get-Prop $mem "subgenre" "")
                    north_star_objective = (Get-Prop $mem "north_star_objective" "")
                    unique_hook = (Get-Prop $mem "unique_hook" "")
                    target_user = (Get-Prop $mem "target_user" $null)
                    monetization_stance = (Get-Prop $mem "monetization_stance" "")
                    key_metrics = (Get-Prop $mem "key_metrics" $null)
                }
            }
            "aesthetics" {
                $payload = [PSCustomObject]@{
                    slice = "aesthetics"; game = $Game
                    core_fantasy = (Get-Prop $mem "core_fantasy" "")
                    gameplay_pillars = @(Get-Prop $mem "gameplay_pillars" @())
                    aesthetic_identity = (Get-Prop $mem "aesthetic_identity" $null)
                }
            }
            "runtime" {
                $payload = [PSCustomObject]@{
                    slice = "runtime"; game = $Game
                    platforms = @(Get-Prop $mem "platforms" @())
                    runtime_config = (Get-Prop $mem "runtime_config" $null)
                }
            }
            "decisions" {
                $decs = @(Get-Prop $mem "decisions_log" @())
                if ($decs.Count -gt 8) { $decs = @($decs | Select-Object -Last 8) }
                $payload = [PSCustomObject]@{
                    slice = "decisions"; game = $Game
                    decisions_log = $decs; do_not_repeat = @(Get-Prop $mem "do_not_repeat" @())
                }
            }
            "agent" {
                if (-not $Pillar -or -not $PillarsById.ContainsKey($Pillar)) { throw "Valid -Pillar required for slice 'agent'." }
                $p = $PillarsById[$Pillar]
                $adir = Join-Path $Root ($p.dir.Replace("/", "\"))
                $payload = [PSCustomObject]@{
                    slice = "agent"; pillar = $Pillar; agent_dir = $p.dir
                    prompt = if (Test-Path (Join-Path $adir "prompt.md")) { Read-Utf8File (Join-Path $adir "prompt.md") } else { "" }
                    memory = if (Test-Path (Join-Path $adir "memory.json")) { Read-JsonFile (Join-Path $adir "memory.json") } else { $null }
                }
            }
            "sensors" {
                if (-not $Pillar -or -not $PillarsById.ContainsKey($Pillar)) { throw "Valid -Pillar required for slice 'sensors'." }
                $p = $PillarsById[$Pillar]
                $scDir = Join-Path (Get-GameDir $Game) "scripts"
                $shDir = Join-Path $Root "shared\godot\core"
                $payload = [PSCustomObject]@{
                    slice = "sensors"; game = $Game; pillar = $Pillar
                    inside_sensors = @($p.inside_sensors | ForEach-Object { $_.Replace("<slug>", $Game) })
                    outside_sensors = @($p.outside_sensors)
                    game_scripts = if (Test-Path $scDir) { @(Get-ChildItem $scDir -Filter "*.gd" | Sort-Object Name | ForEach-Object { "$gameRel/scripts/$($_.Name)" }) } else { @() }
                    shared_kit = if (Test-Path $shDir) { @(Get-ChildItem $shDir -Filter "*.gd" | Sort-Object Name | ForEach-Object { $_.Name }) } else { @() }
                }
            }
            "pdca" {
                $bl = Load-Backlog $Game
                $feats = @($bl.features)
                $chosen = if ($Feature) { @($feats | Where-Object { $_.id -eq $Feature } | Select-Object -First 1) } elseif ($feats.Count -gt 0) { $feats[$feats.Count - 1] } else { $null }
                $payload = [PSCustomObject]@{ slice = "pdca"; game = $Game; feature = $chosen }
            }
            "radar" {
                $rp = Join-Path (Join-Path (Get-GameDir $Game) "lab") "market-radar.md"
                $payload = [PSCustomObject]@{
                    slice = "radar"; game = $Game; path = "$gameRel/lab/market-radar.md"
                    content = if (Test-Path $rp) { Read-Utf8File $rp } else { "" }
                }
            }
        }
        $payload | ConvertTo-Json -Depth 12
    }

    "propose" {
        if (-not $Game -or -not $Title -or -not $Hypothesis -or -not $OutsideEvidence -or -not $InsideEvidence -or -not $CheckMetric) {
            throw "propose requires -Game, -Title, -Hypothesis, -OutsideEvidence, -InsideEvidence, and -CheckMetric."
        }
        $null = Get-GameEntry $Game
        if (-not $PillarsById.ContainsKey($OwnerPillar)) { throw "Unknown pillar '$OwnerPillar'." }
        $st = Load-State $Game
        $bl = Load-Backlog $Game
        $now = Get-UtcNow
        $shortTitle = Get-CleanSlug $Title
        if ($shortTitle.Length -gt 24) { $shortTitle = $shortTitle.Substring(0, 24) }
        $stamp = (Get-FileStamp).ToLower()
        $fid = "feat-$shortTitle-$($stamp.Substring($stamp.Length - 6))"
        $roi = [Math]::Round(($Impact * $Confidence * $Novelty) / [Math]::Max(1, $Effort), 2)
        $autoQueue = -not [bool]$NoAutoQueue

        $featObj = [PSCustomObject]@{
            id = $fid; title = $Title; hypothesis = $Hypothesis
            outside_evidence = $OutsideEvidence; inside_evidence = $InsideEvidence; check_metric = $CheckMetric
            scores = [PSCustomObject]@{ impact = $Impact; confidence = $Confidence; novelty = $Novelty; effort = $Effort }
            roi_score = $roi; owner_pillar = $OwnerPillar
            status = if ($autoQueue) { "in_progress" } else { "proposed" }
            verdict = $null; created_at = $now; updated_at = $now
        }
        $bl.features = @($bl.features) + @($featObj)
        Save-Backlog $Game $bl

        $queuedIds = @()
        if ($autoQueue) {
            $planId = "pdca-$fid-plan"
            $doId = "pdca-$fid-do"
            $checkId = "pdca-$fid-check"
            $actId = "pdca-$fid-act"
            $chain = @(
                [PSCustomObject]@{
                    id = $planId; stage = $st.stage; pillar = "game-design"; type = "pdca-plan"; priority = "high"; feature_id = $fid
                    title = "[PDCA PLAN] $Title"; description = "Refine rules, UX ergonomics, numeric tuning, and telemetry events to test hypothesis: $Hypothesis"
                    artifact = "lab/backlog.json"; status = "pending"; depends_on = $null; created_at = $now; completed_at = $null; notes = ""
                },
                [PSCustomObject]@{
                    id = $doId; stage = $st.stage; pillar = $OwnerPillar; type = "pdca-do"; priority = "high"; feature_id = $fid
                    title = "[PDCA DO] Implement $Title"; description = "Build the smallest high-craft vertical slice in Godot 4 for '$Title' and emit telemetry events for '$CheckMetric'."
                    artifact = "lab/docs/04-build-spec.md"; status = "pending"; depends_on = $planId; created_at = $now; completed_at = $null; notes = ""
                },
                [PSCustomObject]@{
                    id = $checkId; stage = $st.stage; pillar = "qa-release-learning"; type = "pdca-check"; priority = "high"; feature_id = $fid
                    title = "[PDCA CHECK] Verify $Title"; description = "Run static/headless checks, playtest edge cases, and evaluate results against Check Metric: $CheckMetric"
                    artifact = "lab/pdca-log.md"; status = "pending"; depends_on = $doId; created_at = $now; completed_at = $null; notes = ""
                },
                [PSCustomObject]@{
                    id = $actId; stage = $st.stage; pillar = "direction-product"; type = "pdca-act"; priority = "high"; feature_id = $fid
                    title = "[PDCA ACT] Verdict for $Title"; description = "Review Check results for '$Title' and run clanker pdca-act with verdict standardize, iterate, or revert."
                    artifact = "lab/pdca-log.md"; status = "pending"; depends_on = $checkId; created_at = $now; completed_at = $null; notes = ""
                }
            )
            $st.tasks = @($st.tasks) + $chain
            $queuedIds = @($planId, $doId, $checkId, $actId)
            $st.history = @($st.history) + @([PSCustomObject]@{ at = $now; event = "pdca_feature_proposed"; feature_id = $fid; roi = $roi })
            Save-State $Game $st
            $null = Ensure-TemplateFile $Game "lab/pdca-log.md" "lab/templates/pdca-log.md"
        }

        [PSCustomObject]@{ game = $Game; feature_id = $fid; roi_score = $roi; queued_tasks = $queuedIds } | ConvertTo-Json -Depth 10
    }

    "pdca-act" {
        if (-not $Game -or -not $Feature -or -not $Verdict) { throw "pdca-act requires -Game, -Feature, and -Verdict." }
        $st = Load-State $Game
        $bl = Load-Backlog $Game
        $feat = $null
        foreach ($f in @($bl.features)) { if ($f.id -eq $Feature) { $feat = $f; break } }
        if ($null -eq $feat) { throw "Feature '$Feature' not found in $Game/lab/backlog.json." }

        $now = Get-UtcNow
        $statusMap = @{ "standardize" = "standardized"; "iterate" = "iterated"; "revert" = "reverted" }
        $feat.status = $statusMap[$Verdict]
        Set-Prop $feat "verdict" $Verdict
        Set-Prop $feat "verdict_notes" $Notes
        Set-Prop $feat "updated_at" $now
        Save-Backlog $Game $bl

        $actId = "pdca-$Feature-act"
        foreach ($t in @($st.tasks)) {
            if ($t.id -eq $actId -and $t.status -eq "pending") {
                $t.status = "completed"; $t.completed_at = $now; $t.notes = "[$($Verdict.ToUpper())] $Notes"
            }
        }

        $followup = $null
        if ($Verdict -eq "iterate") {
            $stamp = (Get-FileStamp).ToLower()
            $followup = "pdca-$Feature-iter-$($stamp.Substring($stamp.Length - 6))"
            $st.tasks = @($st.tasks) + @([PSCustomObject]@{
                id = $followup; stage = $st.stage; pillar = (Get-Prop $feat "owner_pillar" "dev-tools")
                type = "pdca-do"; priority = "high"; feature_id = $Feature
                title = "[PDCA ITERATE] Refine $($feat.title)"; description = "Apply PDCA Act iteration feedback: $Notes"
                artifact = "lab/pdca-log.md"; status = "pending"; depends_on = $null
                created_at = $now; completed_at = $null; notes = ""
            })
        }

        $st.history = @($st.history) + @([PSCustomObject]@{ at = $now; event = "pdca_act"; feature_id = $Feature; verdict = $Verdict; notes = $Notes })
        Save-State $Game $st

        $logPath = Ensure-TemplateFile $Game "lab/pdca-log.md" "lab/templates/pdca-log.md"
        $safeHyp = ($feat.hypothesis -replace '\|', '/')
        $safeNotes = ($Notes -replace '\|', '/')
        $row = "| ``$Feature`` | $($feat.title) | $safeHyp | $safeNotes | **$($Verdict.ToUpper())** | $($now.Substring(0, 10)) |`n"
        [System.IO.File]::AppendAllText($logPath, $row, (New-Object System.Text.UTF8Encoding($false)))

        # Self-learning Central Memory update
        $mem = Ensure-Memory $Game
        if ($Verdict -eq "standardize") {
            $curDec = @(Get-Prop $mem "decisions_log" @())
            $curDec += [PSCustomObject]@{
                date = $now.Substring(0, 10)
                decision = "Standardized $($feat.title) ($Feature)"
                rationale = if ($Notes) { $Notes } else { $feat.hypothesis }
            }
            Set-Prop $mem "decisions_log" $curDec
            Save-Memory $Game $mem
        } elseif ($Verdict -eq "revert") {
            $curDnr = @(Get-Prop $mem "do_not_repeat" @())
            $lesson = "Do not repeat reverted feature '$($feat.title)' ($Feature): $(if ($Notes) { $Notes } else { 'failed hypothesis' })"
            if ($curDnr -notcontains $lesson) { $curDnr += $lesson }
            Set-Prop $mem "do_not_repeat" $curDnr
            Save-Memory $Game $mem
        }

        [PSCustomObject]@{ game = $Game; feature_id = $Feature; verdict = $Verdict; followup_task = $followup } | ConvertTo-Json -Depth 10
    }

    "memory" {
        if (-not $Game) { throw "memory requires -Game." }
        $null = Get-GameEntry $Game
        $mem = Ensure-Memory $Game
        if ($Action -eq "show") {
            $mem | ConvertTo-Json -Depth 12
            break
        }
        if (-not $Value) { throw "memory action '$Action' requires -Value." }
        if ($Action -eq "add-constraint") {
            $arr = @(Get-Prop $mem "design_constraints" @())
            if ($arr -notcontains $Value) { $arr += $Value }
            Set-Prop $mem "design_constraints" $arr
        } elseif ($Action -eq "add-non-goal") {
            $arr = @(Get-Prop $mem "non_goals" @())
            if ($arr -notcontains $Value) { $arr += $Value }
            Set-Prop $mem "non_goals" $arr
        } elseif ($Action -eq "add-dont-repeat") {
            $arr = @(Get-Prop $mem "do_not_repeat" @())
            if ($arr -notcontains $Value) { $arr += $Value }
            Set-Prop $mem "do_not_repeat" $arr
        } elseif ($Action -eq "add-decision") {
            $arr = @(Get-Prop $mem "decisions_log" @())
            $arr += [PSCustomObject]@{ date = (Get-UtcNow).Substring(0, 10); decision = $Value; rationale = if ($Rationale) { $Rationale } else { "Recorded via clanker memory" } }
            Set-Prop $mem "decisions_log" $arr
        } elseif ($Action -eq "set") {
            $allowed = @("genre", "subgenre", "north_star_objective", "core_fantasy", "unique_hook", "monetization_stance")
            if ($Field -notin $allowed) { throw "-Field must be one of: $($allowed -join ', ')" }
            Set-Prop $mem $Field $Value
        }
        Save-Memory $Game $mem
        [PSCustomObject]@{ game = $Game; action = $Action; memory_path = "$((Get-GameEntry $Game).path)/lab/memory.json"; updated_at = $mem.updated_at } | ConvertTo-Json -Depth 10
    }

    "radar" {
        if (-not $Game) { throw "radar requires -Game." }
        $null = Get-GameEntry $Game
        $st = Load-State $Game
        $now = Get-UtcNow
        $null = Ensure-TemplateFile $Game "lab/market-radar.md" "lab/templates/market-radar.md"
        if ($Stale) {
            Set-Prop $st "market_scan_due" $true
            $st.history = @($st.history) + @([PSCustomObject]@{ at = $now; event = "market_scan_marked_due"; summary = $Summary })
        } else {
            Set-Prop $st "last_market_scan_at" $now
            Set-Prop $st "market_scan_due" $false
            $st.history = @($st.history) + @([PSCustomObject]@{ at = $now; event = "market_scan_completed"; summary = $Summary })
        }
        Save-State $Game $st
        [PSCustomObject]@{ game = $Game; last_market_scan_at = (Get-Prop $st "last_market_scan_at" $null); market_scan_due = (Get-Prop $st "market_scan_due" $false) } | ConvertTo-Json -Depth 10
    }

    "signal" {
        if (-not $Game -or -not $Type -or -not $Title -or -not $Summary) { throw "signal requires -Game, -Type, -Title, and -Summary." }
        if ($Game -ne "all") { $null = Get-GameEntry $Game }
        $sev = if ($Severity) { $Severity } elseif ($Type -eq "prod-incident") { "critical" } else { "normal" }
        $shortSlug = (Get-CleanSlug $Title)
        if ($shortSlug.Length -gt 24) { $shortSlug = $shortSlug.Substring(0, 24) }
        $sigId = "$((Get-FileStamp).ToLower())-$shortSlug"
        $payload = [PSCustomObject]@{
            id = $sigId; game = $Game; type = $Type; severity = $sev
            title = $Title; summary = $Summary; source = $Source
            created_at = (Get-UtcNow); status = "new"
        }
        $sigPath = Join-Path $LabDir "inbox\$sigId.json"
        Write-JsonFile $sigPath $payload
        $routed = @(Ingest-Inbox $false)
        [PSCustomObject]@{ signal_id = $sigId; file = "lab/inbox/$sigId.json"; routed = $routed } | ConvertTo-Json -Depth 10
    }

    "complete" {
        if (-not $Game -or -not $Task) { throw "complete requires -Game and -Task." }
        $st = Load-State $Game
        $target = $null
        foreach ($t in @($st.tasks)) { if ($t.id -eq $Task) { $target = $t; break } }
        if ($null -eq $target) { throw "Task '$Task' not found in game '$Game'." }
        $now = Get-UtcNow
        $target.status = "completed"
        $target.completed_at = $now
        $target.notes = $Notes
        $st.history = @($st.history) + @([PSCustomObject]@{ at = $now; event = "task_completed"; task_id = $Task; notes = $Notes })
        Save-State $Game $st

        $rem = @(Get-PendingStageTasks $st).Count
        $stDef = $StagesById[$st.stage]
        $gateReady = ($rem -eq 0) -and $stDef.human_gate -and ($st.gates.($st.stage).status -ne "approved")
        $briefRel = $null
        if ($gateReady) {
            $bp = Write-GateBrief $Game $st $false
            $briefRel = $bp.Substring($Root.Length + 1).Replace("\", "/")
        }
        [PSCustomObject]@{
            game = $Game; task_id = $Task; status = "completed"
            remaining_stage_tasks = $rem; gate_ready = $gateReady; gate_brief = $briefRel
        } | ConvertTo-Json -Depth 10
    }

    "approve" {
        if (-not $Game -or -not $Gate) { throw "approve requires -Game and -Gate." }
        $st = Load-State $Game
        if ($st.stage -ne $Gate) { throw "Game '$Game' is currently in stage '$($st.stage)', not '$Gate'." }
        $now = Get-UtcNow
        $st.gates.$Gate = [PSCustomObject]@{ status = "approved"; approved_by = $By; approved_at = $now; notes = $Notes }
        $st.history = @($st.history) + @([PSCustomObject]@{ at = $now; event = "gate_approved"; gate = $Gate; by = $By; notes = $Notes })
        $nextStage = Advance-Stage $Game $st $false
        [PSCustomObject]@{ game = $Game; approved_gate = $Gate; advanced_to = $nextStage; cycle = $st.cycle } | ConvertTo-Json -Depth 10
    }

    "reject" {
        if (-not $Game -or -not $Gate -or -not $Notes) { throw "reject requires -Game, -Gate, and -Notes." }
        $st = Load-State $Game
        if ($st.stage -ne $Gate) { throw "Game '$Game' is currently in stage '$($st.stage)', not '$Gate'." }
        $stDef = $StagesById[$Gate]
        $lead = $stDef.lead_pillars[0]
        $now = Get-UtcNow
        $tid = "rework-$Gate-$((Get-FileStamp).ToLower())"
        $st.gates.$Gate = [PSCustomObject]@{ status = "changes_requested"; approved_by = $null; approved_at = $null; notes = $Notes }
        $st.tasks = @($st.tasks) + @([PSCustomObject]@{
            id = $tid; stage = $Gate; pillar = $lead; type = "gate-rework"
            priority = "high"; title = "[GATE REWORK] Address $Gate gate feedback"
            description = $Notes
            artifact = if ($stDef.required_artifacts.Count -gt 0) { $stDef.required_artifacts[0] } else { "" }
            status = "pending"; depends_on = $null; created_at = $now; completed_at = $null; notes = ""
        })
        $st.history = @($st.history) + @([PSCustomObject]@{ at = $now; event = "gate_rejected"; gate = $Gate; notes = $Notes; task_id = $tid })
        Save-State $Game $st
        [PSCustomObject]@{ game = $Game; gate = $Gate; status = "changes_requested"; rework_task = $tid } | ConvertTo-Json -Depth 10
    }

    "new-game" {
        if (-not $Slug -or -not $Name) { throw "new-game requires -Slug and -Name." }
        $cleanSlug = Get-CleanSlug $Slug
        foreach ($g in $Registry.games) { if ($g.slug -eq $cleanSlug) { throw "Game '$cleanSlug' already exists in lab/registry.json." } }
        $gdir = Join-Path $Root "games\$cleanSlug"
        New-Item -ItemType Directory -Force -Path (Join-Path $gdir "scenes"), (Join-Path $gdir "scripts"), (Join-Path $gdir "lab\docs"), (Join-Path $gdir "lab\gates"), (Join-Path $gdir "lab\incidents"), (Join-Path $gdir "lab\prompts") | Out-Null
        foreach ($sub in @("docs", "gates", "incidents", "prompts")) {
            Write-Utf8File (Join-Path $gdir "lab\$sub\.gitkeep") ""
        }

        Write-Utf8File (Join-Path $gdir "project.godot") @"
; Engine configuration file.
; $Name — scaffolded by Zoggers Game Lab.
config_version=5

[application]
config/name="$Name"
run/main_scene="res://scenes/main.tscn"
config/features=PackedStringArray("4.3", "GL Compatibility")

[display]
window/size/viewport_width=480
window/size/viewport_height=854
window/size/window_width_override=480
window/size/window_height_override=854
window/stretch/mode="canvas_items"
window/handheld/orientation=1

[rendering]
renderer/rendering_method="gl_compatibility"
renderer/rendering_method.mobile="gl_compatibility"
environment/defaults/default_clear_color=Color(0.04, 0.06, 0.11, 1)
"@
        Write-Utf8File (Join-Path $gdir "scenes\main.tscn") "[gd_scene load_steps=2 format=3]`n`n[ext_resource type=`"Script`" path=`"res://scripts/main.gd`" id=`"1_main`"]`n`n[node name=`"Main`" type=`"Node2D`"]`nscript = ExtResource(`"1_main`")`n"
        Write-Utf8File (Join-Path $gdir "scripts\main.gd") @"
extends Node2D

var memory := LabGameMemory.new()
var hud_title := "$($Name.ToUpper())"


func _ready() -> void:
	memory.reload()
	hud_title = memory.title("$Name").to_upper()


func _draw() -> void:
	var s := get_viewport_rect().size
	draw_string(ThemeDB.fallback_font, Vector2(0, s.y * 0.45), hud_title, HORIZONTAL_ALIGNMENT_CENTER, s.x, 30, Color("#5eead4"))
	draw_string(ThemeDB.fallback_font, Vector2(0, s.y * 0.52), "PROTOTYPE SCAFFOLD", HORIZONTAL_ALIGNMENT_CENTER, s.x, 14, Color("#94a3b8"))
"@
        $sharedCore = Join-Path $Root "shared\godot\core"
        if (Test-Path $sharedCore) {
            $kitDst = Join-Path $gdir "addons\lab_kit"
            New-Item -ItemType Directory -Force -Path $kitDst | Out-Null
            Copy-Item -Path (Join-Path $sharedCore "*.gd") -Destination $kitDst -Force
        }

        $Registry.games = @($Registry.games) + @([PSCustomObject]@{
            slug = $cleanSlug; name = $Name; path = "games/$cleanSlug"
            engine = $Registry.default_engine; status = "active"
            pitch = if ($Pitch) { $Pitch } else { "New Godot 4 portrait game: $Name." }
        })
        Write-JsonFile (Join-Path $ConfigDir "registry.json") $Registry

        $now = Get-UtcNow
        $first = $StagesById["explore"]
        $gatesObj = [PSCustomObject]@{}
        foreach ($gid in $Cycle.human_gates) {
            $gatesObj | Add-Member -NotePropertyName $gid -NotePropertyValue ([PSCustomObject]@{ status = "pending"; approved_by = $null; approved_at = $null; notes = "" })
        }
        $tasks = @()
        foreach ($dt in $first.default_tasks) {
            $tasks += [PSCustomObject]@{
                id = $dt.id; stage = "explore"; pillar = $dt.pillar; type = "stage-task"
                priority = "normal"; title = $dt.title; description = $dt.description
                artifact = $dt.artifact; status = "pending"; depends_on = $null
                created_at = $now; completed_at = $null; notes = ""
            }
        }
        $stateObj = [PSCustomObject]@{
            schema_version = 1; game = $cleanSlug; name = $Name; cycle = 1; stage = "explore"
            market_scan_interval_days = 7; last_market_scan_at = $null; market_scan_due = $false
            gates = $gatesObj; tasks = $tasks
            history = @([PSCustomObject]@{ at = $now; event = "game_scaffolded"; pitch = $Pitch })
        }
        Save-State $cleanSlug $stateObj
        Save-Backlog $cleanSlug ([PSCustomObject]@{ schema_version = 1; game = $cleanSlug; features = @() })
        $null = Ensure-Memory $cleanSlug
        Ensure-StageArtifact $cleanSlug "explore"
        $null = Ensure-TemplateFile $cleanSlug "lab/market-radar.md" "lab/templates/market-radar.md"
        $null = Ensure-TemplateFile $cleanSlug "lab/pdca-log.md" "lab/templates/pdca-log.md"
        [PSCustomObject]@{ slug = $cleanSlug; name = $Name; path = "games/$cleanSlug"; stage = "explore" } | ConvertTo-Json -Depth 10
    }

    "doctor" {
        $errors = @()
        $checks = 0

        # 1. Agents & skill shims
        foreach ($ad in @(Get-ChildItem -Path $AgentsDir -Directory | Sort-Object Name)) {
            $checks++
            foreach ($req in @("agent.json", "prompt.md", "memory.json")) {
                if (-not (Test-Path (Join-Path $ad.FullName $req))) {
                    $errors += "Agent '$($ad.Name)' missing $req"
                }
            }
            $aFile = Join-Path $ad.FullName "agent.json"
            if (Test-Path $aFile) {
                $ag = Read-JsonFile $aFile
                $sk = Get-Prop $ag "skill" $null
                if ($sk) {
                    $shim = Join-Path $Root ".agents\skills\$sk\SKILL.md"
                    if (-not (Test-Path $shim)) { $errors += "Agent '$($ad.Name)' missing skill shim .agents/skills/$sk/SKILL.md" }
                }
            }
        }

        # 2. Cycle pillar refs
        foreach ($st in @($Cycle.stages)) {
            $checks++
            foreach ($p in (@($st.lead_pillars) + @($st.support_pillars))) {
                if (-not $PillarsById.ContainsKey($p)) { $errors += "cycle.json stage '$($st.id)' references unknown pillar '$p'" }
            }
            foreach ($t in @($st.default_tasks)) {
                if (-not $PillarsById.ContainsKey($t.pillar)) { $errors += "cycle.json task '$($t.id)' references unknown pillar '$($t.pillar)'" }
            }
        }

        # 3. Games, Central Memory, shared Lab Kit SHA-256 parity, LabGameMemory binding
        $coreDir = Join-Path $Root "shared\godot\core"
        $coreHashes = @{}
        if (Test-Path $coreDir) {
            foreach ($cf in @(Get-ChildItem -Path $coreDir -Filter "*.gd")) {
                $coreHashes[$cf.Name] = (Get-FileHash $cf.FullName -Algorithm SHA256).Hash
            }
        }

        foreach ($g in @($Registry.games)) {
            $checks++
            $gslug = $g.slug
            $gdir = Join-Path $Root ($g.path.Replace("/", "\"))
            foreach ($req in @("project.godot", "lab\memory.json", "lab\state.json", "lab\backlog.json")) {
                if (-not (Test-Path (Join-Path $gdir $req))) { $errors += "Game '$gslug' missing $req" }
            }
            $mPath = Join-Path $gdir "lab\memory.json"
            if (Test-Path $mPath) {
                $mem = Read-JsonFile $mPath
                foreach ($k in @("game", "title", "genre", "north_star_objective", "target_user", "design_constraints", "non_goals")) {
                    $v = Get-Prop $mem $k $null
                    if ($null -eq $v -or ($v -is [string] -and [string]::IsNullOrWhiteSpace($v)) -or ($v -is [Array] -and $v.Count -eq 0)) {
                        $errors += "Game '$gslug' memory.json missing or empty '$k'"
                    }
                }
            }
            $sPath = Join-Path $gdir "lab\state.json"
            if (Test-Path $sPath) {
                $st = Read-JsonFile $sPath
                foreach ($t in @($st.tasks)) {
                    if (-not $PillarsById.ContainsKey($t.pillar)) { $errors += "Game '$gslug' task '$($t.id)' references unknown pillar '$($t.pillar)'" }
                }
            }
            $kitDir = Join-Path $gdir "addons\lab_kit"
            foreach ($kv in $coreHashes.GetEnumerator()) {
                $dst = Join-Path $kitDir $kv.Key
                if (-not (Test-Path $dst)) { $errors += "Game '$gslug' missing synced addons/lab_kit/$($kv.Key)" }
                elseif (((Get-FileHash $dst -Algorithm SHA256).Hash) -ne $kv.Value) {
                    $errors += "Game '$gslug' addons/lab_kit/$($kv.Key) out of sync with shared/godot/core/$($kv.Key)"
                }
            }
            $scDir = Join-Path $gdir "scripts"
            $bound = $false
            if (Test-Path $scDir) {
                foreach ($sf in @(Get-ChildItem -Path $scDir -Filter "*.gd")) {
                    if ((Get-Content -LiteralPath $sf.FullName -Raw -Encoding UTF8) -match "LabGameMemory") { $bound = $true; break }
                }
            }
            if (-not $bound) { $errors += "Game '$gslug' scripts do not integrate LabGameMemory (res://lab/memory.json)" }
        }

        # 4. Tools registry & meta-tool schema integrity
        $checks++
        $tregPath = Join-Path $ToolsDir "registry.json"
        $tmetaPath = Join-Path $ToolsDir "meta_tools.schema.json"
        if (-not (Test-Path $tregPath)) {
            $errors += "Missing tools/registry.json"
        } else {
            $seenIds = @{}
            foreach ($td in @((Read-JsonFile $tregPath).tools)) {
                $tid = Get-Prop $td "id" ""
                if (-not $tid -or $seenIds.ContainsKey($tid)) { $errors += "Invalid or duplicate tool id in tools/registry.json: '$tid'" }
                $seenIds[$tid] = $true
                foreach ($req in @("category", "summary", "handler", "input_schema")) {
                    if (-not (Get-Prop $td $req $null)) { $errors += "Tool '$tid' missing '$req'" }
                }
            }
        }
        if (-not (Test-Path $tmetaPath)) { $errors += "Missing tools/meta_tools.schema.json" }

        $out = [PSCustomObject]@{ ok = ($errors.Count -eq 0); checks = $checks; errors = $errors }
        $out | ConvertTo-Json -Depth 10
        if ($errors.Count -gt 0) { exit 1 }
    }

    "tool-search" {
        $tregPath = Join-Path $ToolsDir "registry.json"
        if (-not (Test-Path $tregPath)) { throw "Tool registry not found: $tregPath" }
        $allTools = @((Read-JsonFile $tregPath).tools)
        $qNorm = if ($Query) { $Query.Trim().ToLower() } else { "" }
        $tokens = if ($qNorm -and $qNorm -ne "*") { @($qNorm -split '[^a-z0-9._-]+' | Where-Object { $_ }) } else { @() }
        $scored = @()
        foreach ($td in $allTools) {
            if ($Category -and $td.category -ne $Category) { continue }
            if ($tokens.Count -eq 0) {
                $scored += [PSCustomObject]@{ score = 1; id = $td.id; category = $td.category; summary = $td.summary }
                continue
            }
            $tidL = $td.id.ToLower()
            $catL = $td.category.ToLower()
            $tagsL = @($td.tags | ForEach-Object { $_.ToLower() })
            $sumL = $td.summary.ToLower()
            $sc = 0
            if ($qNorm -eq $tidL) { $sc += 20 }
            foreach ($tok in $tokens) {
                if ($tidL.Contains($tok)) { $sc += 8 }
                if ($catL.Contains($tok)) { $sc += 6 }
                if (@($tagsL | Where-Object { $_.Contains($tok) }).Count -gt 0) { $sc += 5 }
                if ($sumL.Contains($tok)) { $sc += 3 }
            }
            if ($sc -gt 0) {
                $scored += [PSCustomObject]@{ score = $sc; id = $td.id; category = $td.category; summary = $td.summary }
            }
        }
        $top = @($scored | Sort-Object @{ Expression = { -$_.score } }, id | Select-Object -First ([Math]::Max(1, $Limit)))
        [PSCustomObject]@{
            query = $Query; category = $(if ($Category) { $Category } else { $null })
            total_tools = $allTools.Count; matches = $top
        } | ConvertTo-Json -Depth 10
    }

    "tool-info" {
        if (-not $Tool) { throw "tool-info requires -Tool." }
        $allTools = @((Read-JsonFile (Join-Path $ToolsDir "registry.json")).tools)
        $found = $null
        foreach ($td in $allTools) { if ($td.id -eq $Tool) { $found = $td; break } }
        if ($null -eq $found) { throw "Unknown tool '$Tool'. Run tool-search first." }
        [PSCustomObject]@{
            id = $found.id; category = $found.category; summary = $found.summary
            tags = @($found.tags); input_schema = $found.input_schema
        } | ConvertTo-Json -Depth 12
    }

    "tool-call" {
        if (-not $Tool) { throw "tool-call requires -Tool." }
        $sw = [System.Diagnostics.Stopwatch]::StartNew()
        $allTools = @((Read-JsonFile (Join-Path $ToolsDir "registry.json")).tools)
        $tDef = $null
        foreach ($td in $allTools) { if ($td.id -eq $Tool) { $tDef = $td; break } }
        if ($null -eq $tDef) { throw "Unknown tool '$Tool'. Run tool-search first." }

        $rawArgs = if ($ArgsFile) { Read-Utf8File $ArgsFile } else { $ArgsJson }
        $argObj = [PSCustomObject]@{}
        if (-not [string]::IsNullOrWhiteSpace($rawArgs)) {
            $trimmedArgs = $rawArgs.Trim()
            try {
                $argObj = $trimmedArgs | ConvertFrom-Json
            } catch {
                # Fallback for Windows cmd.exe quote stripping (e.g. {game:hex-turf} or game=hex-turf,slice=constraints)
                $inner = $trimmedArgs.Trim('{', '}').Trim()
                if ($inner) {
                    $ht = @{}
                    foreach ($pair in ($inner -split ',')) {
                        if ($pair -match '^\s*([^:=]+?)\s*[:=]\s*(.+?)\s*$') {
                            $k = $Matches[1].Trim('"', "'")
                            $v = $Matches[2].Trim('"', "'")
                            if ($v -eq "true") { $ht[$k] = $true }
                            elseif ($v -eq "false") { $ht[$k] = $false }
                            else { $ht[$k] = $v }
                        }
                    }
                    $argObj = [PSCustomObject]$ht
                }
            }
        }
        $schema = $tDef.input_schema
        foreach ($req in @(Get-Prop $schema "required" @())) {
            $v = Get-Prop $argObj $req $null
            if ($null -eq $v -or ($v -is [string] -and [string]::IsNullOrWhiteSpace($v))) {
                throw "Tool '$Tool' missing required argument '$req'."
            }
        }
        $schemaProps = Get-Prop $schema "properties" $null
        if ($null -ne $schemaProps) {
            foreach ($propItem in @($argObj.PSObject.Properties)) {
                $pn = $propItem.Name
                $pDef = Get-Prop $schemaProps $pn $null
                if ($null -ne $pDef) {
                    $allowed = @(Get-Prop $pDef "enum" @())
                    if ($allowed.Count -gt 0 -and ($allowed -notcontains $propItem.Value)) {
                        throw "Argument '$pn'='$($propItem.Value)' invalid for '$Tool'. Allowed: $($allowed -join ', ')"
                    }
                }
            }
        }

        $selfScript = $MyInvocation.MyCommand.Path
        $handler = $tDef.handler
        $resObj = $null

        switch ($handler) {
            "builtin:status" {
                $p = @{ Command = "status"; Root = $Root; Format = "json" }
                if (Get-Prop $argObj "game" $null) { $p.Game = $argObj.game }
                $resObj = (& $selfScript @p) | ConvertFrom-Json
            }
            "builtin:next" {
                $p = @{ Command = "next"; Root = $Root; Format = "json"; Context = (Get-Prop $argObj "context" "lazy") }
                if (Get-Prop $argObj "game" $null) { $p.Game = $argObj.game }
                if ([bool](Get-Prop $argObj "dry_run" $false)) { $p.DryRun = $true }
                $resObj = (& $selfScript @p) | ConvertFrom-Json
            }
            "builtin:context" {
                $p = @{ Command = "context"; Root = $Root; Game = $argObj.game; Slice = $argObj.slice }
                if (Get-Prop $argObj "pillar" $null) { $p.Pillar = $argObj.pillar }
                if (Get-Prop $argObj "feature" $null) { $p.Feature = $argObj.feature }
                $resObj = (& $selfScript @p) | ConvertFrom-Json
            }
            "builtin:memory_show" {
                $resObj = (& $selfScript -Command memory -Root $Root -Game $argObj.game -Action show) | ConvertFrom-Json
            }
            "builtin:memory_update" {
                $p = @{ Command = "memory"; Root = $Root; Game = $argObj.game; Action = $argObj.action; Value = $argObj.value }
                if (Get-Prop $argObj "field" $null) { $p.Field = $argObj.field }
                if (Get-Prop $argObj "rationale" $null) { $p.Rationale = $argObj.rationale }
                $resObj = (& $selfScript @p) | ConvertFrom-Json
            }
            "builtin:propose" {
                $p = @{
                    Command = "propose"; Root = $Root; Game = $argObj.game; Title = $argObj.title
                    Hypothesis = $argObj.hypothesis; OutsideEvidence = $argObj.outside_evidence
                    InsideEvidence = $argObj.inside_evidence; CheckMetric = $argObj.check_metric
                    Impact = [int](Get-Prop $argObj "impact" 4); Confidence = [int](Get-Prop $argObj "confidence" 4)
                    Novelty = [int](Get-Prop $argObj "novelty" 4); Effort = [int](Get-Prop $argObj "effort" 2)
                    OwnerPillar = (Get-Prop $argObj "owner_pillar" "dev-tools")
                }
                if (-not [bool](Get-Prop $argObj "auto_queue" $true)) { $p.NoAutoQueue = $true }
                $resObj = (& $selfScript @p) | ConvertFrom-Json
            }
            "builtin:pdca_act" {
                $resObj = (& $selfScript -Command pdca-act -Root $Root -Game $argObj.game -Feature $argObj.feature -Verdict $argObj.verdict -Notes (Get-Prop $argObj "notes" "")) | ConvertFrom-Json
            }
            "builtin:radar" {
                $p = @{ Command = "radar"; Root = $Root; Game = $argObj.game; Summary = (Get-Prop $argObj "summary" "") }
                if ([bool](Get-Prop $argObj "stale" $false)) { $p.Stale = $true }
                $resObj = (& $selfScript @p) | ConvertFrom-Json
            }
            "builtin:signal" {
                $p = @{ Command = "signal"; Root = $Root; Game = $argObj.game; Type = $argObj.type; Title = $argObj.title; Summary = $argObj.summary; Source = (Get-Prop $argObj "source" "tool-call") }
                if (Get-Prop $argObj "severity" $null) { $p.Severity = $argObj.severity }
                $resObj = (& $selfScript @p) | ConvertFrom-Json
            }
            "builtin:complete" {
                $resObj = (& $selfScript -Command complete -Root $Root -Game $argObj.game -Task $argObj.task -Notes (Get-Prop $argObj "notes" "")) | ConvertFrom-Json
            }
            "builtin:approve" {
                $resObj = (& $selfScript -Command approve -Root $Root -Game $argObj.game -Gate $argObj.gate -By (Get-Prop $argObj "by" "human") -Notes (Get-Prop $argObj "notes" "")) | ConvertFrom-Json
            }
            "builtin:reject" {
                $resObj = (& $selfScript -Command reject -Root $Root -Game $argObj.game -Gate $argObj.gate -Notes $argObj.notes) | ConvertFrom-Json
            }
            "builtin:doctor" {
                $resObj = (& $selfScript -Command doctor -Root $Root) | ConvertFrom-Json
            }
            "builtin:new_game" {
                $resObj = (& $selfScript -Command new-game -Root $Root -Slug $argObj.slug -Name $argObj.name -Pitch (Get-Prop $argObj "pitch" "")) | ConvertFrom-Json
            }
            "builtin:godot_sync_kit" {
                $gdir = Get-GameDir $argObj.game
                $src = Join-Path $Root "shared\godot\core"
                $dst = Join-Path $gdir "addons\lab_kit"
                New-Item -ItemType Directory -Force -Path $dst | Out-Null
                $copied = @()
                foreach ($cf in @(Get-ChildItem -Path $src -Filter "*.gd" | Sort-Object Name)) {
                    Copy-Item -Path $cf.FullName -Destination (Join-Path $dst $cf.Name) -Force
                    $copied += $cf.Name
                }
                $resObj = [PSCustomObject]@{ game = $argObj.game; synced = $copied; target = "$((Get-GameEntry $argObj.game).path)/addons/lab_kit" }
            }
            "builtin:godot_validate" {
                $gdir = Get-GameDir $argObj.game
                $bin = Get-Command godot -ErrorAction SilentlyContinue
                if (-not $bin) { $bin = Get-Command godot4 -ErrorAction SilentlyContinue }
                if (-not $bin) {
                    $resObj = [PSCustomObject]@{ installed = $false; skipped = $true; message = "Godot 4 binary not found in PATH." }
                } else {
                    $outTxt = (& $bin.Source --headless --path $gdir --editor --quit 2>&1) -join "`n"
                    $resObj = [PSCustomObject]@{ installed = $true; exit_code = $LASTEXITCODE; output = $outTxt }
                }
            }
            "builtin:game_verify" {
                $gdir = Get-GameDir $argObj.game
                $tDir = Join-Path $gdir "tests"
                $vFiles = if (Test-Path $tDir) { @(Get-ChildItem -Path $tDir -Filter "verify_*.ps1") } else { @() }
                if (@($vFiles).Count -eq 0) {
                    $resObj = [PSCustomObject]@{ game = $argObj.game; found = $false; message = "No verify_*.ps1 script found under tests/." }
                } else {
                    $vf = @($vFiles)[0]
                    $outTxt = (powershell -NoProfile -ExecutionPolicy Bypass -File $vf.FullName 2>&1) -join "`n"
                    $resObj = [PSCustomObject]@{ game = $argObj.game; script = $vf.FullName.Substring($Root.Length + 1).Replace("\", "/"); exit_code = $LASTEXITCODE; output = $outTxt }
                }
            }
            "builtin:git_status" {
                $nCom = [int](Get-Prop $argObj "commits" 5)
                $stLines = @(git -C $Root status -sb 2>&1 | ForEach-Object { "$_" })
                $logLines = @(git -C $Root log --oneline -n $nCom 2>&1 | ForEach-Object { "$_" })
                $resObj = [PSCustomObject]@{ status = $stLines; recent_commits = $logLines }
            }
            "builtin:amp_thread_get" {
                $tid = $argObj.thread_id
                $lim = [int](Get-Prop $argObj "limit" 20)
                $resObj = Invoke-AmpApi "GET" "threads/$tid/messages?limit=$lim"
            }
            "builtin:amp_thread_reply" {
                $tid = $argObj.thread_id
                $resObj = Invoke-AmpApi "POST" "threads/$tid/messages" ([PSCustomObject]@{ message = $argObj.message })
            }
            "builtin:amp_thread_create" {
                $envMap = Read-DotEnv
                $proj = Get-Prop $argObj "project" $(if ($envMap.ContainsKey("AMP_PROJECT")) { $envMap["AMP_PROJECT"] } else { "" })
                if (-not $proj) { throw "Missing 'project' argument and AMP_PROJECT not set in .env." }
                $body = @{ project = $proj; message = $argObj.message }
                if (Get-Prop $argObj "title" $null) { $body.title = $argObj.title }
                $modeVal = Get-Prop $argObj "agent_mode" $(if ($envMap.ContainsKey("AMP_AGENT_MODE")) { $envMap["AMP_AGENT_MODE"] } else { "" })
                if ($modeVal) { $body.agentMode = $modeVal }
                $lbls = Get-Prop $argObj "labels" $null
                if ($lbls) { $body.labels = @($lbls) }
                $resObj = Invoke-AmpApi "POST" "threads" ([PSCustomObject]$body)
            }
            "builtin:amp_compile" {
                $envMap = Read-DotEnv
                $proj = Get-Prop $argObj "project" $(if ($envMap.ContainsKey("AMP_PROJECT")) { $envMap["AMP_PROJECT"] } else { "" })
                if (-not $proj) { throw "Missing 'project' argument and AMP_PROJECT not set in .env." }
                $gslug = Get-Prop $argObj "game" ""
                $expWeb = [bool](Get-Prop $argObj "export_web" $false)
                $msg = Build-AmpCompileMessage $gslug $expWeb
                $body = @{
                    project = $proj
                    message = $msg
                    title = "Compile Game Lab ($(if ($gslug) { $gslug } else { 'all' }))"
                    labels = @("compile", "godot", "game-lab")
                }
                if ($envMap.ContainsKey("AMP_AGENT_MODE") -and $envMap["AMP_AGENT_MODE"]) { $body.agentMode = $envMap["AMP_AGENT_MODE"] }
                $resObj = Invoke-AmpApi "POST" "threads" ([PSCustomObject]$body)
            }
            default { throw "Unsupported handler '$handler'." }
        }

        $sw.Stop()
        [PSCustomObject]@{ ok = $true; tool = $Tool; duration_ms = [int]$sw.ElapsedMilliseconds; result = $resObj } | ConvertTo-Json -Depth 14
    }
}
