#!/usr/bin/env python3
"""
Zoggers Game Lab — Autonomous PDCA & Auto-Prompter Engine ("Clanker")

Zero-dependency Python 3 CLI designed to be invoked by any external scheduler
(cron, GitHub Actions, Task Scheduler, Antigravity automation, etc.) or manually.

Commands:
  status    Show factory overview, active stages, open incidents, PDCA backlog, and gates.
  next      Sync inbox, trigger stale market-radar discovery, enforce gates, emit next prompt.
  signal    Create an outside/inside signal (prod-incident, market, player-feedback, feature-idea).
  propose   Autonomously propose a scored PDCA feature card and queue Plan->Do->Check->Act tasks.
  pdca-act  Close a PDCA loop with verdict (standardize | iterate | revert) and log lessons.
  radar     Record completion of a live web market/trend scan (or mark stale to force rescan).
  complete  Mark a pillar task complete with handoff notes.
  approve   Approve a human stage gate (explore, define, release) to unlock progression.
  reject    Send a human gate back for iteration with feedback tasks queued.
  new-game  Scaffold a new Godot 4 game + lab workspace and register it in lab/registry.json.
"""

from __future__ import annotations

import argparse
import datetime as dt
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path
from typing import Any

PRIORITY_RANK = {"critical": 0, "high": 1, "normal": 2, "low": 3}


def utc_now() -> str:
    return dt.datetime.now(dt.timezone.utc).replace(microsecond=0).isoformat().replace("+00:00", "Z")


def parse_utc(value: str | None) -> dt.datetime | None:
    if not value:
        return None
    try:
        return dt.datetime.fromisoformat(value.replace("Z", "+00:00"))
    except ValueError:
        return None


def file_stamp() -> str:
    return dt.datetime.now(dt.timezone.utc).strftime("%Y%m%dT%H%M%SZ")


def read_json(path: Path) -> Any:
    return json.loads(path.read_text(encoding="utf-8"))


def write_json(path: Path, data: Any) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def sanitize_slug(value: str) -> str:
    slug = re.sub(r"[^a-z0-9-]+", "-", value.strip().lower()).strip("-")
    if not slug:
        raise ValueError("Slug must contain alphanumeric characters.")
    return slug


class GameLabEngine:
    def __init__(self, root: Path) -> None:
        self.root = root.resolve()
        self.lab_dir = self.root / "lab"
        self.config_dir = self.lab_dir / "config"
        self.agents_dir = self.root / "agents"
        self.tools_dir = self.root / "tools"
        self.cycle = read_json(self.config_dir / "cycle.json")
        self.registry = read_json(self.config_dir / "registry.json")
        self.stages_by_id = {s["id"]: s for s in self.cycle["stages"]}
        self.stage_order = [s["id"] for s in sorted(self.cycle["stages"], key=lambda s: s["order"])]
        self.pillars_by_id = self._load_pillar_agents()

    def _load_pillar_agents(self) -> dict[str, Any]:
        pillars: dict[str, Any] = {}
        if not self.agents_dir.exists():
            raise FileNotFoundError(f"Agents directory not found: {self.agents_dir}")
        for manifest_path in sorted(self.agents_dir.glob("*/agent.json")):
            agent = read_json(manifest_path)
            if agent.get("role") == "pillar":
                agent.setdefault("dir", f"agents/{manifest_path.parent.name}")
                pillars[agent["id"]] = agent
        return pillars

    def game_entry(self, slug: str) -> dict[str, Any]:
        for g in self.registry["games"]:
            if g["slug"] == slug:
                return g
        raise KeyError(f"Unknown game slug '{slug}'. Registered: {[g['slug'] for g in self.registry['games']]}")

    def game_dir(self, slug: str) -> Path:
        return self.root / self.game_entry(slug)["path"]

    def state_path(self, slug: str) -> Path:
        return self.game_dir(slug) / "lab" / "state.json"

    def backlog_path(self, slug: str) -> Path:
        return self.game_dir(slug) / "lab" / "backlog.json"

    def memory_path(self, slug: str) -> Path:
        return self.game_dir(slug) / "lab" / "memory.json"

    def load_state(self, slug: str) -> dict[str, Any]:
        return read_json(self.state_path(slug))

    def save_state(self, slug: str, state: dict[str, Any]) -> None:
        write_json(self.state_path(slug), state)

    def load_backlog(self, slug: str) -> dict[str, Any]:
        p = self.backlog_path(slug)
        if p.exists():
            return read_json(p)
        return {"schema_version": 1, "game": slug, "features": []}

    def save_backlog(self, slug: str, data: dict[str, Any]) -> None:
        write_json(self.backlog_path(slug), data)

    def ensure_memory(self, slug: str) -> dict[str, Any]:
        p = self.memory_path(slug)
        if p.exists():
            return read_json(p)
        entry = self.game_entry(slug)
        tpl = self.lab_dir / "templates" / "memory.json"
        if tpl.exists():
            text = (
                tpl.read_text(encoding="utf-8")
                .replace("{{GAME_NAME}}", entry["name"])
                .replace("{{GAME_SLUG}}", slug)
                .replace("{{PITCH}}", entry.get("pitch", "").replace('"', "'"))
                .replace("{{TIMESTAMP}}", utc_now())
            )
            data = json.loads(text)
        else:
            data = {
                "schema_version": 1,
                "game": slug,
                "title": entry["name"],
                "updated_at": utc_now(),
                "genre": "TBD",
                "subgenre": "TBD",
                "north_star_objective": entry.get("pitch", ""),
                "design_constraints": [],
                "non_goals": [],
                "gameplay_pillars": [],
                "decisions_log": [],
                "do_not_repeat": [],
            }
        write_json(p, data)
        return data

    def save_memory(self, slug: str, data: dict[str, Any]) -> None:
        data["updated_at"] = utc_now()
        write_json(self.memory_path(slug), data)

    def ensure_template_file(self, slug: str, rel_target: str, rel_template: str) -> Path:
        entry = self.game_entry(slug)
        target = self.game_dir(slug) / rel_target
        tpl = self.root / rel_template
        if not target.exists() and tpl.exists():
            text = (
                tpl.read_text(encoding="utf-8")
                .replace("{{GAME_NAME}}", entry["name"])
                .replace("{{GAME_SLUG}}", slug)
                .replace("{{TIMESTAMP}}", utc_now())
            )
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(text, encoding="utf-8")
        return target

    def ensure_stage_artifact(self, slug: str, stage_id: str) -> None:
        stage = self.stages_by_id[stage_id]
        template_rel = stage.get("template")
        if not template_rel:
            return
        for rel_art in stage.get("required_artifacts", []):
            self.ensure_template_file(slug, rel_art, template_rel)

    def is_market_scan_stale(self, state: dict[str, Any]) -> bool:
        interval = int(state.get("market_scan_interval_days", 7))
        if interval <= 0:
            return False
        last = parse_utc(state.get("last_market_scan_at"))
        if last is None:
            return False  # Only auto-trigger once a baseline or explicit stale marker exists
        age = dt.datetime.now(dt.timezone.utc) - last
        return age.total_seconds() >= interval * 86400

    def maybe_queue_market_radar(self, slug: str, state: dict[str, Any], dry_run: bool = False) -> dict[str, Any] | None:
        force_stale = bool(state.get("market_scan_due", False))
        if not force_stale and not self.is_market_scan_stale(state):
            return None
        # Don't duplicate if a market-radar task is already pending
        for t in state["tasks"]:
            if t.get("status") == "pending" and t.get("type") == "market-radar":
                return None
        now = utc_now()
        tid = f"radar-{file_stamp().lower()}"
        task = {
            "id": tid,
            "stage": state["stage"],
            "pillar": "research-validation",
            "type": "market-radar",
            "priority": "high",
            "title": "[WEB INTEL] Scan trending games, player reviews & propose next PDCA features",
            "description": (
                "Search the live web for trending mobile/web games in this genre, competitor 1-3 star complaints, "
                "viral retention mechanics, and fresh indie twists. Update lab/market-radar.md, call `clanker radar`, "
                "and autonomously propose 1-2 scored high-ROI features via `clanker propose`."
            ),
            "artifact": "lab/market-radar.md",
            "status": "pending",
            "depends_on": None,
            "created_at": now,
            "completed_at": None,
            "notes": "",
        }
        if not dry_run:
            self.ensure_template_file(slug, "lab/market-radar.md", "lab/templates/market-radar.md")
            state["tasks"].append(task)
            state["market_scan_due"] = False
            state["history"].append({"at": now, "event": "auto_market_radar_queued", "task_id": tid})
            self.save_state(slug, state)
        return task

    def ingest_inbox(self, dry_run: bool = False) -> list[dict[str, Any]]:
        inbox_dir = self.lab_dir / "inbox"
        routed: list[dict[str, Any]] = []
        if not inbox_dir.exists():
            return routed

        for sig_file in sorted(inbox_dir.glob("*.json")):
            sig = read_json(sig_file)
            if sig.get("status") not in ("new", "open"):
                continue
            target_slug = sig.get("game")
            if target_slug == "all" or not target_slug:
                active = [g["slug"] for g in self.registry["games"] if g.get("status") == "active"]
                if not active:
                    continue
                target_slug = active[0]
            try:
                state = self.load_state(target_slug)
            except (KeyError, FileNotFoundError):
                continue

            sig_id = sig.get("id") or sig_file.stem
            sig_type = sig.get("type", "feature-idea")
            severity = sig.get("severity", "critical" if sig_type == "prod-incident" else "normal")
            title = sig.get("title", sig_id)
            summary = sig.get("summary", "")
            now = utc_now()

            existing_ids = {t["id"] for t in state["tasks"]}
            new_tasks: list[dict[str, Any]] = []

            if sig_type == "prod-incident":
                fix_id = f"inc-{sig_id}-fix"
                ver_id = f"inc-{sig_id}-verify"
                if fix_id not in existing_ids:
                    new_tasks.append({
                        "id": fix_id,
                        "stage": state["stage"],
                        "pillar": "dev-tools",
                        "type": "prod-incident",
                        "priority": "critical",
                        "title": f"[PROD INCIDENT] {title}",
                        "description": f"{summary}\n\nInvestigate root cause, implement minimal fix, write incident report under lab/incidents/{sig_id}.md, and verify cleanly.",
                        "artifact": f"lab/incidents/{sig_id}.md",
                        "status": "pending",
                        "depends_on": None,
                        "signal_id": sig_id,
                        "created_at": now,
                        "completed_at": None,
                        "notes": "",
                    })
                if ver_id not in existing_ids:
                    new_tasks.append({
                        "id": ver_id,
                        "stage": state["stage"],
                        "pillar": "qa-release-learning",
                        "type": "prod-incident-verify",
                        "priority": "high",
                        "title": f"[VERIFY HOTFIX] {title}",
                        "description": f"Verify hotfix for prod incident '{title}', check for regressions, and confirm readiness to ship.",
                        "artifact": f"lab/incidents/{sig_id}.md",
                        "status": "pending",
                        "depends_on": fix_id,
                        "signal_id": sig_id,
                        "created_at": now,
                        "completed_at": None,
                        "notes": "",
                    })
            else:
                pillar_map = {
                    "market": ("research-validation", "lab/market-radar.md"),
                    "player-feedback": ("qa-release-learning", "lab/docs/07-learn-retro.md"),
                    "feature-idea": ("direction-product", "lab/backlog.json"),
                }
                pillar, artifact = pillar_map.get(sig_type, ("direction-product", "lab/backlog.json"))
                task_id = f"sig-{sig_id}"
                if task_id not in existing_ids:
                    new_tasks.append({
                        "id": task_id,
                        "stage": state["stage"],
                        "pillar": pillar,
                        "type": sig_type,
                        "priority": severity,
                        "title": f"[{sig_type.upper()}] {title}",
                        "description": summary,
                        "artifact": artifact,
                        "status": "pending",
                        "depends_on": None,
                        "signal_id": sig_id,
                        "created_at": now,
                        "completed_at": None,
                        "notes": "",
                    })

            if not dry_run:
                state["tasks"].extend(new_tasks)
                state["history"].append({
                    "at": now,
                    "event": "signal_routed",
                    "signal_id": sig_id,
                    "signal_type": sig_type,
                    "tasks_added": [t["id"] for t in new_tasks],
                })
                self.save_state(target_slug, state)
                sig["status"] = "routed"
                sig["routed_at"] = now
                write_json(sig_file, sig)

            routed.append({"signal_id": sig_id, "game": target_slug, "tasks": [t["id"] for t in new_tasks]})
        return routed

    def _runnable_tasks(self, state: dict[str, Any]) -> list[dict[str, Any]]:
        done_ids = {t["id"] for t in state["tasks"] if t["status"] == "completed"}
        runnable = []
        for task in state["tasks"]:
            if task["status"] != "pending":
                continue
            dep = task.get("depends_on")
            if dep and dep not in done_ids:
                continue
            runnable.append(task)
        return runnable

    def _select_task(self, state: dict[str, Any]) -> dict[str, Any] | None:
        runnable = self._runnable_tasks(state)
        if not runnable:
            return None

        # Priority 1: Prod incidents always preempt everything
        incidents = [t for t in runnable if t.get("type") in ("prod-incident", "prod-incident-verify")]
        if incidents:
            incidents.sort(key=lambda t: (PRIORITY_RANK.get(t.get("priority", "normal"), 2), t.get("created_at", "")))
            return incidents[0]

        # Priority 2: Active stage tasks, PDCA feature tasks, market-radar, and routed signals
        eligible_types = {
            "stage-task", "gate-rework", "market-radar",
            "pdca-plan", "pdca-do", "pdca-check", "pdca-act",
            "market", "player-feedback", "feature-idea",
        }
        candidates = [
            t for t in runnable
            if t.get("stage") == state["stage"] or t.get("type") in eligible_types
        ]
        if candidates:
            candidates.sort(
                key=lambda t: (PRIORITY_RANK.get(t.get("priority", "normal"), 2), t.get("created_at", ""))
            )
            return candidates[0]
        return None

    def _pending_stage_tasks(self, state: dict[str, Any]) -> list[dict[str, Any]]:
        return [t for t in state["tasks"] if t["status"] == "pending" and t.get("stage") == state["stage"]]

    def _write_gate_brief(self, slug: str, state: dict[str, Any], dry_run: bool = False) -> Path:
        entry = self.game_entry(slug)
        stage_id = state["stage"]
        stage = self.stages_by_id[stage_id]
        brief_path = self.game_dir(slug) / "lab" / "gates" / f"gate-{stage_id}.md"
        tpl = (self.lab_dir / "templates" / "gate-decision.md").read_text(encoding="utf-8")
        done_tasks = [
            f"- `{t['id']}` ({t['pillar']}): {t['title']}" + (f" — {t['notes']}" if t.get("notes") else "")
            for t in state["tasks"]
            if t.get("stage") == stage_id and t["status"] == "completed"
        ]
        artifacts = [f"- `{entry['path']}/{a}`" for a in stage.get("required_artifacts", [])]
        content = (
            tpl.replace("{{GAME_NAME}}", entry["name"])
            .replace("{{GAME_SLUG}}", slug)
            .replace("{{GATE_STAGE}}", stage_id)
            .replace("{{TIMESTAMP}}", utc_now())
            .replace("{{COMPLETED_TASKS}}", "\n".join(done_tasks) or "- (No completed tasks logged yet)")
            .replace("{{ARTIFACTS}}", "\n".join(artifacts) or "- (None)")
        )
        if not dry_run:
            brief_path.parent.mkdir(parents=True, exist_ok=True)
            brief_path.write_text(content, encoding="utf-8")
        return brief_path

    def _advance_stage(self, slug: str, state: dict[str, Any], dry_run: bool = False) -> str:
        cur = state["stage"]
        idx = self.stage_order.index(cur)
        if idx + 1 < len(self.stage_order):
            next_stage = self.stage_order[idx + 1]
        else:
            next_stage = self.stage_order[0]
            state["cycle"] = int(state.get("cycle", 1)) + 1
            state["market_scan_due"] = True  # Trigger fresh web-intel sweep on every new cycle
            for gate_id in self.cycle["human_gates"]:
                state["gates"][gate_id] = {"status": "pending", "approved_by": None, "approved_at": None, "notes": ""}

        now = utc_now()
        state["stage"] = next_stage
        stage_def = self.stages_by_id[next_stage]
        prefix = "" if state["cycle"] == 1 else f"c{state['cycle']}-"
        existing_ids = {t["id"] for t in state["tasks"]}
        for dt_task in stage_def.get("default_tasks", []):
            tid = f"{prefix}{dt_task['id']}"
            if tid not in existing_ids:
                state["tasks"].append({
                    "id": tid,
                    "stage": next_stage,
                    "pillar": dt_task["pillar"],
                    "type": "stage-task",
                    "priority": "normal",
                    "title": dt_task["title"],
                    "description": dt_task["description"],
                    "artifact": dt_task.get("artifact", ""),
                    "status": "pending",
                    "depends_on": None,
                    "created_at": now,
                    "completed_at": None,
                    "notes": "",
                })
        state["history"].append({
            "at": now,
            "event": "stage_advanced",
            "from": cur,
            "to": next_stage,
            "cycle": state["cycle"],
        })
        if not dry_run:
            self.ensure_stage_artifact(slug, next_stage)
            self.save_state(slug, state)
        return next_stage

    def _recommended_slices(self, task: dict[str, Any]) -> list[str]:
        t_type = task.get("type", "stage-task")
        pillar = task.get("pillar", "")
        if t_type in ("prod-incident", "prod-incident-verify"):
            return ["constraints", "runtime", "sensors"]
        if t_type == "market-radar" or pillar == "research-validation":
            return ["audience", "constraints", "radar"]
        if t_type.startswith("pdca-"):
            base = ["constraints", "pdca"]
            if pillar in ("dev-tools", "art-content-production"):
                base.append("runtime")
            elif pillar in ("game-design", "direction-product"):
                base.append("audience")
            return base
        if pillar in ("dev-tools", "art-content-production"):
            return ["constraints", "runtime", "sensors"]
        if pillar in ("art-audio-direction", "game-design"):
            return ["constraints", "aesthetics", "audience"]
        return ["constraints", "audience", "decisions"]

    def _render_prompt(self, slug: str, state: dict[str, Any], task: dict[str, Any], context_mode: str = "lazy") -> str:
        entry = self.game_entry(slug)
        pillar = self.pillars_by_id[task["pillar"]]
        stage = self.stages_by_id[state["stage"]]
        agent_dir = pillar.get("dir", f"agents/{pillar['number']:02d}-{pillar['id']}")
        agent_prompt_rel = f"{agent_dir}/prompt.md"
        agent_mem_rel = f"{agent_dir}/memory.json"
        skill_rel = f".agents/skills/{pillar['skill']}/SKILL.md"
        game_rel = entry["path"]
        mem = self.ensure_memory(slug)
        tu = mem.get("target_user", {})
        fid = task.get("feature_id")

        extra_handoff = ""
        if task.get("type") == "market-radar":
            extra_handoff = (
                f"\n- After scanning web trends: `clanker radar --game {slug} --summary \"...\"` and `clanker propose --game {slug} ...`"
            )
        elif task.get("type") == "pdca-act" and fid:
            extra_handoff = (
                f"\n- Close PDCA verdict: `clanker pdca-act --game {slug} --feature {fid} --verdict standardize|iterate|revert --notes \"...\"`"
            )

        if context_mode == "lazy":
            slices = self._recommended_slices(task)
            slice_cmds = "\n".join(
                f"- `{s}` → `python3 lab/clanker.py context --game {slug} --slice {s}"
                + (f" --pillar {task['pillar']}" if s in ("agent", "sensors") else "")
                + (f" --feature {fid}" if s == "pdca" and fid else "")
                + "`"
                for s in slices
            )
            pdca_hint = ""
            if fid:
                backlog = self.load_backlog(slug)
                feat = next((f for f in backlog.get("features", []) if f["id"] == fid), None)
                if feat:
                    pdca_hint = (
                        f"\n## PDCA Card (`{fid}` · ROI {feat.get('roi_score', '?')})\n"
                        f"- **Hypothesis:** {feat.get('hypothesis', '')}\n"
                        f"- **Check Metric:** {feat.get('check_metric', '')}\n"
                    )
            return f"""# Dispatch [LAZY] — Pillar {pillar['number']}: {pillar['name']}

- **Game:** {entry['name']} (`{slug}`) · Cycle {state['cycle']} · **{stage['name']}** (`{stage['id']}`)
- **Task:** `{task['id']}` (`{task['type']}` · `{task['priority']}`) — **{task['title']}**
- **Target Artifact:** `{game_rel}/{task.get('artifact', '')}`

## L0 Source-of-Truth Summary
- **Genre:** {mem.get('genre', 'TBD')} ({mem.get('subgenre', 'TBD')})
- **Objective:** {mem.get('north_star_objective', '')}
- **Target User:** {tu.get('primary_persona', '')}
- **Guardrails:** {len(mem.get('design_constraints', []))} constraints · {len(mem.get('non_goals', []))} non-goals · {len(mem.get('do_not_repeat', []))} do-not-repeat (load `constraints` before proposing or coding!)

## Task Instructions
{task['description']}
{pdca_hint}
## Lazy Context Loader (Load ONLY What You Need)
- **Agent Playbook & Dept Memory:** `{agent_prompt_rel}` · `{agent_mem_rel}` (or `clanker context --game {slug} --slice agent --pillar {task['pillar']}`)
- **Full Game Memory:** `{game_rel}/lab/memory.json`
{slice_cmds}
- **Dynamic Tooling (Search → Info → Call):** `clanker tool-search --query "<need>"` → `tool-info --tool <id>` → `tool-call --tool <id> --args '{{...}}'`

## Handoff
- Validate Godot if touched: `godot --headless --path {game_rel} --editor --quit`
- Complete: `python3 lab/clanker.py complete --game {slug} --task {task['id']} --notes "<summary>"` (Windows: `.\\lab\\clanker.cmd complete -Game {slug} -Task {task['id']} -Notes "<summary>"`){extra_handoff}
"""

        # Full self-contained mode (--context full) for stateless API runners without file/tool access
        agent_prompt_path = self.root / agent_prompt_rel
        agent_mem_path = self.root / agent_mem_rel
        agent_playbook = agent_prompt_path.read_text(encoding="utf-8").strip() if agent_prompt_path.exists() else ""
        agent_mem_section = ""
        if agent_mem_path.exists():
            amem = read_json(agent_mem_path)
            patterns = "\n".join(f"- {p}" for p in amem.get("cross_game_patterns", [])) or "- (None recorded yet)"
            agent_mem_section = f"\n### Department Memory (`{agent_mem_rel}`)\n{patterns}\n"

        shared_dir = self.root / "shared" / "godot" / "core"
        shared_files = sorted(p.name for p in shared_dir.glob("*.gd")) if shared_dir.exists() else []
        game_scripts_dir = self.game_dir(slug) / "scripts"
        game_scripts = sorted(p.name for p in game_scripts_dir.glob("*.gd")) if game_scripts_dir.exists() else []
        root_gd = sorted(p.name for p in self.game_dir(slug).glob("*.gd"))
        inside_code = [f"{game_rel}/scripts/{f}" for f in game_scripts] + [f"{game_rel}/{f}" for f in root_gd]

        inside_list = "\n".join(f"- `{s.replace('<slug>', slug)}`" for s in pillar["inside_sensors"])
        outside_list = "\n".join(f"- {s}" for s in pillar["outside_sensors"])
        kpi_list = "\n".join(f"- {k}" for k in pillar["kpis"])
        code_list = "\n".join(f"- `{c}`" for c in inside_code) or "- (No GDScript files yet)"
        shared_list = ", ".join(f"`{f}`" for f in shared_files) or "(none)"

        constraints_md = "\n".join(f"- {c}" for c in mem.get("design_constraints", [])) or "- (None set)"
        nongoals_md = "\n".join(f"- {ng}" for ng in mem.get("non_goals", [])) or "- (None set)"
        pillars_md = "\n".join(f"- {gp}" for gp in mem.get("gameplay_pillars", [])) or "- (None set)"
        decisions_md = "\n".join(
            f"- [{d.get('date', '')}] {d.get('decision', '')} ({d.get('rationale', '')})"
            for d in mem.get("decisions_log", [])[-5:]
        ) or "- (None yet)"
        dnr_md = "\n".join(f"- {x}" for x in mem.get("do_not_repeat", [])) or "- (None yet)"
        memory_section = f"""
## Central Game Memory (`{game_rel}/lab/memory.json` — Source of Truth)
- **Genre / Subgenre:** {mem.get('genre', 'TBD')} · {mem.get('subgenre', 'TBD')}
- **North Star Objective:** {mem.get('north_star_objective', '')}
- **Core Fantasy:** {mem.get('core_fantasy', '')}
- **Unique Hook:** {mem.get('unique_hook', '')}
- **Target User:** {tu.get('primary_persona', '')} | Context: {tu.get('play_context', '')} | Skill: {tu.get('skill_profile', '')}
- **Monetization Stance:** {mem.get('monetization_stance', '')}

### Hard Design Constraints (DO NOT VIOLATE)
{constraints_md}

### Explicit Non-Goals (Out of Scope)
{nongoals_md}

### Core Gameplay Pillars
{pillars_md}

### Recent Institutional Decisions
{decisions_md}

### Do Not Repeat (Guardrails & Reverted Lessons)
{dnr_md}
"""
        pdca_section = ""
        if fid:
            backlog = self.load_backlog(slug)
            feat = next((f for f in backlog.get("features", []) if f["id"] == fid), None)
            if feat:
                pdca_section = f"""
## PDCA Feature Card (`{fid}` · ROI {feat.get('roi_score', '?')})
- **Feature:** {feat['title']}
- **Plan Hypothesis:** {feat.get('hypothesis', '')}
- **Outside Evidence:** {feat.get('outside_evidence', '')}
- **Inside Evidence:** {feat.get('inside_evidence', '')}
- **Check Metric:** {feat.get('check_metric', '')}
"""
        return f"""# Auto-Prompt Dispatch [FULL] — Pillar {pillar['number']}: {pillar['name']}

- **Game:** {entry['name']} (`{slug}`) — `{game_rel}`
- **Cycle / Stage:** Cycle {state['cycle']} · **{stage['name']}** (`{stage['id']}`)
- **Task ID:** `{task['id']}` (`{task['type']}` · priority `{task['priority']}`)
- **Agent Directory:** `{agent_dir}/` (`{agent_prompt_rel}` · `{agent_mem_rel}`)
- **Assigned Pillar Skill:** `{skill_rel}`
- **Target Artifact:** `{game_rel}/{task.get('artifact', '')}`

## Role & Mission
You are operating as **Pillar {pillar['number']} — {pillar['name']}**:
> {pillar['mission']}

### Canonical Agent Playbook (`{agent_prompt_rel}`)
{agent_playbook}
{agent_mem_section}
## Current Stage Goal ({stage['name']})
{stage['goal']}

## Assigned Task
**{task['title']}**

{task['description']}
{memory_section}{pdca_section}
## Inside Sensors (Inspect Repo State)
{inside_list}
- **Game Scripts:**
{code_list}
- **Shared Godot 4 Lab Kit (`shared/godot/core/`):** {shared_list}

## Outside Sensors (Live Web & Market Intelligence)
{outside_list}

## Quality Bar & KPIs
{kpi_list}

## Completion & Handoff Protocol
1. Execute the task using **PDCA discipline** (Plan → Do → Check → Act).
2. If you touched Godot files and `godot` is installed, run:
   `godot --headless --path {game_rel} --editor --quit`
3. Mark this task complete:
   - Python: `python3 lab/clanker.py complete --game {slug} --task {task['id']} --notes "<short summary>"`
   - Windows: `.\\lab\\clanker.cmd complete -Game {slug} -Task {task['id']} -Notes "<short summary>"`
4. Do NOT bypass human approval gates (`explore`, `define`, `release`). Log critical bugs via `clanker signal --type prod-incident`.{extra_handoff}
"""

    def pick_default_game(self) -> str:
        active = [g["slug"] for g in self.registry["games"] if g.get("status") == "active"]
        if not active:
            raise RuntimeError("No active games in lab/registry.json.")
        for slug in active:
            state = self.load_state(slug)
            for task in self._runnable_tasks(state):
                if task.get("type") in ("prod-incident", "prod-incident-verify"):
                    return slug
        for slug in active:
            state = self.load_state(slug)
            if self._select_task(state) is not None or state.get("market_scan_due") or self.is_market_scan_stale(state):
                return slug
        return active[0]

    def cmd_status(self, game_slug: str | None = None) -> dict[str, Any]:
        routed = self.ingest_inbox(dry_run=False)
        games_out = []
        targets = [self.game_entry(game_slug)] if game_slug else self.registry["games"]
        for g in targets:
            slug = g["slug"]
            state = self.load_state(slug)
            backlog = self.load_backlog(slug)
            stage_id = state["stage"]
            stage = self.stages_by_id[stage_id]
            runnable = self._runnable_tasks(state)
            incidents = [t for t in runnable if t.get("type") in ("prod-incident", "prod-incident-verify")]
            next_task = self._select_task(state)
            gate_status = state["gates"].get(stage_id, {}).get("status") if stage.get("human_gate") else "auto"
            awaiting_gate = bool(
                next_task is None
                and not self._pending_stage_tasks(state)
                and stage.get("human_gate")
                and gate_status != "approved"
            )
            active_pdca = len([f for f in backlog.get("features", []) if f.get("status") in ("proposed", "in_progress")])
            games_out.append({
                "slug": slug,
                "name": g["name"],
                "status": g["status"],
                "cycle": state["cycle"],
                "stage": stage_id,
                "gate_status": gate_status,
                "awaiting_approval": awaiting_gate,
                "open_incidents": len(incidents),
                "active_pdca_features": active_pdca,
                "market_scan_stale": bool(state.get("market_scan_due") or self.is_market_scan_stale(state)),
                "pending_tasks": len([t for t in state["tasks"] if t["status"] == "pending"]),
                "next_task": next_task["id"] if next_task else None,
                "next_pillar": next_task["pillar"] if next_task else None,
            })
        return {"factory": self.registry["factory_name"], "routed_signals": routed, "games": games_out}

    def cmd_next(self, game_slug: str | None = None, dry_run: bool = False, context_mode: str = "lazy") -> dict[str, Any]:
        routed = self.ingest_inbox(dry_run=dry_run)
        slug = game_slug or self.pick_default_game()
        state = self.load_state(slug)

        # Autonomous Web Intelligence trigger when market scan is due/stale
        radar_task = self.maybe_queue_market_radar(slug, state, dry_run=dry_run)
        if dry_run and radar_task is not None:
            state["tasks"].append(radar_task)

        task = self._select_task(state)

        if task is None and not self._pending_stage_tasks(state):
            stage_id = state["stage"]
            stage = self.stages_by_id[stage_id]
            gate_info = state["gates"].get(stage_id, {"status": "pending"})
            if stage.get("human_gate") and gate_info.get("status") != "approved":
                brief_path = self._write_gate_brief(slug, state, dry_run=dry_run)
                rel_brief = str(brief_path.relative_to(self.root)).replace("\\", "/")
                return {
                    "action": "awaiting_approval",
                    "game": slug,
                    "cycle": state["cycle"],
                    "stage": stage_id,
                    "gate_brief": rel_brief,
                    "routed_signals": routed,
                    "message": f"Stage '{stage_id}' is complete and paused at human approval gate. Review {rel_brief} and run approve/reject.",
                }
            self._advance_stage(slug, state, dry_run=dry_run)
            task = self._select_task(state)

        if task is None:
            return {
                "action": "idle",
                "game": slug,
                "cycle": state["cycle"],
                "stage": state["stage"],
                "routed_signals": routed,
                "message": "No runnable tasks remaining.",
            }

        prompt_text = self._render_prompt(slug, state, task, context_mode=context_mode)
        prompt_rel = f"{self.game_entry(slug)['path']}/lab/prompts/{file_stamp()}-{task['pillar']}-{task['id']}.md"
        if not dry_run:
            prompt_path = self.root / prompt_rel
            prompt_path.parent.mkdir(parents=True, exist_ok=True)
            prompt_path.write_text(prompt_text, encoding="utf-8")

        pillar = self.pillars_by_id[task["pillar"]]
        agent_dir = pillar.get("dir", f"agents/{pillar['number']:02d}-{pillar['id']}")
        return {
            "action": "run_agent",
            "context_mode": context_mode,
            "approx_tokens": max(1, len(prompt_text) // 4),
            "game": slug,
            "cycle": state["cycle"],
            "stage": state["stage"],
            "pillar": task["pillar"],
            "pillar_name": pillar["name"],
            "agent_dir": agent_dir,
            "agent_prompt": f"{agent_dir}/prompt.md",
            "agent_memory": f"{agent_dir}/memory.json",
            "skill_path": f".agents/skills/{pillar['skill']}/SKILL.md",
            "task_id": task["id"],
            "task_type": task["type"],
            "priority": task["priority"],
            "feature_id": task.get("feature_id"),
            "memory_path": f"{self.game_entry(slug)['path']}/lab/memory.json",
            "recommended_slices": self._recommended_slices(task),
            "prompt_file": prompt_rel,
            "routed_signals": routed,
            "prompt": prompt_text,
        }

    def cmd_context(
        self,
        game_slug: str,
        slice_name: str,
        pillar_id: str | None = None,
        feature_id: str | None = None,
    ) -> dict[str, Any]:
        """Lazy-load a single focused context slice so agents never blow their context budget."""
        entry = self.game_entry(game_slug)
        mem = self.ensure_memory(game_slug)
        game_rel = entry["path"]

        if slice_name == "constraints":
            return {
                "slice": "constraints",
                "game": game_slug,
                "design_constraints": mem.get("design_constraints", []),
                "non_goals": mem.get("non_goals", []),
                "do_not_repeat": mem.get("do_not_repeat", []),
            }
        if slice_name == "audience":
            return {
                "slice": "audience",
                "game": game_slug,
                "genre": mem.get("genre"),
                "subgenre": mem.get("subgenre"),
                "north_star_objective": mem.get("north_star_objective"),
                "unique_hook": mem.get("unique_hook"),
                "target_user": mem.get("target_user"),
                "monetization_stance": mem.get("monetization_stance"),
                "key_metrics": mem.get("key_metrics"),
            }
        if slice_name == "aesthetics":
            return {
                "slice": "aesthetics",
                "game": game_slug,
                "core_fantasy": mem.get("core_fantasy"),
                "gameplay_pillars": mem.get("gameplay_pillars", []),
                "aesthetic_identity": mem.get("aesthetic_identity", {}),
            }
        if slice_name == "runtime":
            return {
                "slice": "runtime",
                "game": game_slug,
                "platforms": mem.get("platforms", []),
                "runtime_config": mem.get("runtime_config", {}),
            }
        if slice_name == "decisions":
            return {
                "slice": "decisions",
                "game": game_slug,
                "decisions_log": mem.get("decisions_log", [])[-8:],
                "do_not_repeat": mem.get("do_not_repeat", []),
            }
        if slice_name == "agent":
            if not pillar_id or pillar_id not in self.pillars_by_id:
                raise ValueError(f"--pillar required for slice 'agent'. Valid: {sorted(self.pillars_by_id.keys())}")
            p = self.pillars_by_id[pillar_id]
            adir = self.root / p["dir"]
            return {
                "slice": "agent",
                "pillar": pillar_id,
                "agent_dir": p["dir"],
                "prompt": (adir / "prompt.md").read_text(encoding="utf-8") if (adir / "prompt.md").exists() else "",
                "memory": read_json(adir / "memory.json") if (adir / "memory.json").exists() else {},
            }
        if slice_name == "sensors":
            if not pillar_id or pillar_id not in self.pillars_by_id:
                raise ValueError(f"--pillar required for slice 'sensors'. Valid: {sorted(self.pillars_by_id.keys())}")
            p = self.pillars_by_id[pillar_id]
            scripts_dir = self.game_dir(game_slug) / "scripts"
            shared_dir = self.root / "shared" / "godot" / "core"
            return {
                "slice": "sensors",
                "game": game_slug,
                "pillar": pillar_id,
                "inside_sensors": [s.replace("<slug>", game_slug) for s in p.get("inside_sensors", [])],
                "outside_sensors": p.get("outside_sensors", []),
                "game_scripts": [f"{game_rel}/scripts/{f.name}" for f in sorted(scripts_dir.glob("*.gd"))] if scripts_dir.exists() else [],
                "shared_kit": [f.name for f in sorted(shared_dir.glob("*.gd"))] if shared_dir.exists() else [],
            }
        if slice_name == "pdca":
            bl = self.load_backlog(game_slug)
            feats = bl.get("features", [])
            chosen = next((f for f in feats if f["id"] == feature_id), None) if feature_id else (feats[-1] if feats else None)
            return {"slice": "pdca", "game": game_slug, "feature": chosen}
        if slice_name == "radar":
            rpath = self.game_dir(game_slug) / "lab" / "market-radar.md"
            return {
                "slice": "radar",
                "game": game_slug,
                "path": f"{game_rel}/lab/market-radar.md",
                "content": rpath.read_text(encoding="utf-8") if rpath.exists() else "",
            }
        raise ValueError(f"Unknown slice '{slice_name}'.")

    def cmd_propose(
        self,
        game_slug: str,
        title: str,
        hypothesis: str,
        outside_evidence: str,
        inside_evidence: str,
        check_metric: str,
        impact: int = 4,
        confidence: int = 4,
        novelty: int = 4,
        effort: int = 2,
        owner_pillar: str = "dev-tools",
        auto_queue: bool = True,
    ) -> dict[str, Any]:
        self.game_entry(game_slug)
        if owner_pillar not in self.pillars_by_id:
            raise ValueError(f"Unknown pillar '{owner_pillar}'.")
        state = self.load_state(game_slug)
        backlog = self.load_backlog(game_slug)
        now = utc_now()
        fid = f"feat-{sanitize_slug(title)[:24]}-{file_stamp()[-6:].lower()}"
        roi = round((impact * confidence * novelty) / max(1, effort), 2)

        feature = {
            "id": fid,
            "title": title,
            "hypothesis": hypothesis,
            "outside_evidence": outside_evidence,
            "inside_evidence": inside_evidence,
            "check_metric": check_metric,
            "scores": {"impact": impact, "confidence": confidence, "novelty": novelty, "effort": effort},
            "roi_score": roi,
            "owner_pillar": owner_pillar,
            "status": "in_progress" if auto_queue else "proposed",
            "verdict": None,
            "created_at": now,
            "updated_at": now,
        }
        backlog.setdefault("features", []).append(feature)
        self.save_backlog(game_slug, backlog)

        queued_ids: list[str] = []
        if auto_queue:
            plan_id = f"pdca-{fid}-plan"
            do_id = f"pdca-{fid}-do"
            check_id = f"pdca-{fid}-check"
            act_id = f"pdca-{fid}-act"
            chain = [
                {
                    "id": plan_id,
                    "stage": state["stage"],
                    "pillar": "game-design",
                    "type": "pdca-plan",
                    "priority": "high",
                    "feature_id": fid,
                    "title": f"[PDCA PLAN] {title}",
                    "description": f"Refine rules, UX ergonomics, numeric tuning, and telemetry events to test hypothesis: {hypothesis}",
                    "artifact": "lab/backlog.json",
                    "status": "pending",
                    "depends_on": None,
                    "created_at": now,
                    "completed_at": None,
                    "notes": "",
                },
                {
                    "id": do_id,
                    "stage": state["stage"],
                    "pillar": owner_pillar,
                    "type": "pdca-do",
                    "priority": "high",
                    "feature_id": fid,
                    "title": f"[PDCA DO] Implement {title}",
                    "description": f"Build the smallest high-craft vertical slice in Godot 4 for '{title}' and emit telemetry events for '{check_metric}'.",
                    "artifact": "lab/docs/04-build-spec.md",
                    "status": "pending",
                    "depends_on": plan_id,
                    "created_at": now,
                    "completed_at": None,
                    "notes": "",
                },
                {
                    "id": check_id,
                    "stage": state["stage"],
                    "pillar": "qa-release-learning",
                    "type": "pdca-check",
                    "priority": "high",
                    "feature_id": fid,
                    "title": f"[PDCA CHECK] Verify {title}",
                    "description": f"Run static/headless checks, playtest edge cases, and evaluate results against Check Metric: {check_metric}",
                    "artifact": "lab/pdca-log.md",
                    "status": "pending",
                    "depends_on": do_id,
                    "created_at": now,
                    "completed_at": None,
                    "notes": "",
                },
                {
                    "id": act_id,
                    "stage": state["stage"],
                    "pillar": "direction-product",
                    "type": "pdca-act",
                    "priority": "high",
                    "feature_id": fid,
                    "title": f"[PDCA ACT] Verdict for {title}",
                    "description": f"Review Check results for '{title}' and run `clanker pdca-act` with verdict standardize, iterate, or revert.",
                    "artifact": "lab/pdca-log.md",
                    "status": "pending",
                    "depends_on": check_id,
                    "created_at": now,
                    "completed_at": None,
                    "notes": "",
                },
            ]
            state["tasks"].extend(chain)
            queued_ids = [t["id"] for t in chain]
            state["history"].append({"at": now, "event": "pdca_feature_proposed", "feature_id": fid, "roi": roi})
            self.save_state(game_slug, state)
            self.ensure_template_file(game_slug, "lab/pdca-log.md", "lab/templates/pdca-log.md")

        return {"game": game_slug, "feature_id": fid, "roi_score": roi, "queued_tasks": queued_ids}

    def cmd_pdca_act(self, game_slug: str, feature_id: str, verdict: str, notes: str = "") -> dict[str, Any]:
        if verdict not in ("standardize", "iterate", "revert"):
            raise ValueError("verdict must be standardize, iterate, or revert.")
        state = self.load_state(game_slug)
        backlog = self.load_backlog(game_slug)
        feat = next((f for f in backlog.get("features", []) if f["id"] == feature_id), None)
        if feat is None:
            raise KeyError(f"Feature '{feature_id}' not found in {game_slug}/lab/backlog.json.")

        now = utc_now()
        status_map = {"standardize": "standardized", "iterate": "iterated", "revert": "reverted"}
        feat["status"] = status_map[verdict]
        feat["verdict"] = verdict
        feat["verdict_notes"] = notes
        feat["updated_at"] = now
        self.save_backlog(game_slug, backlog)

        # Complete matching pdca-act task if pending
        act_task_id = f"pdca-{feature_id}-act"
        for t in state["tasks"]:
            if t["id"] == act_task_id and t["status"] == "pending":
                t["status"] = "completed"
                t["completed_at"] = now
                t["notes"] = f"[{verdict.upper()}] {notes}"

        followup_task = None
        if verdict == "iterate":
            followup_task = f"pdca-{feature_id}-iter-{file_stamp()[-6:].lower()}"
            state["tasks"].append({
                "id": followup_task,
                "stage": state["stage"],
                "pillar": feat.get("owner_pillar", "dev-tools"),
                "type": "pdca-do",
                "priority": "high",
                "feature_id": feature_id,
                "title": f"[PDCA ITERATE] Refine {feat['title']}",
                "description": f"Apply PDCA Act iteration feedback: {notes}",
                "artifact": "lab/pdca-log.md",
                "status": "pending",
                "depends_on": None,
                "created_at": now,
                "completed_at": None,
                "notes": "",
            })

        state["history"].append({
            "at": now,
            "event": "pdca_act",
            "feature_id": feature_id,
            "verdict": verdict,
            "notes": notes,
        })
        self.save_state(game_slug, state)

        log_path = self.ensure_template_file(game_slug, "lab/pdca-log.md", "lab/templates/pdca-log.md")
        safe_hyp = feat.get("hypothesis", "").replace("|", "/")
        safe_notes = notes.replace("|", "/")
        row = f"| `{feature_id}` | {feat['title']} | {safe_hyp} | {safe_notes} | **{verdict.upper()}** | {now[:10]} |\n"
        with log_path.open("a", encoding="utf-8") as fh:
            fh.write(row)

        # Self-learning Central Memory update
        mem = self.ensure_memory(game_slug)
        if verdict == "standardize":
            mem.setdefault("decisions_log", []).append({
                "date": now[:10],
                "decision": f"Standardized {feat['title']} ({feature_id})",
                "rationale": notes or feat.get("hypothesis", ""),
            })
            self.save_memory(game_slug, mem)
        elif verdict == "revert":
            lesson = f"Do not repeat reverted feature '{feat['title']}' ({feature_id}): {notes or 'failed hypothesis'}"
            if lesson not in mem.setdefault("do_not_repeat", []):
                mem["do_not_repeat"].append(lesson)
            self.save_memory(game_slug, mem)

        return {"game": game_slug, "feature_id": feature_id, "verdict": verdict, "followup_task": followup_task}

    def cmd_memory(
        self,
        game_slug: str,
        action: str = "show",
        field: str = "",
        value: str = "",
        rationale: str = "",
    ) -> dict[str, Any]:
        self.game_entry(game_slug)
        mem = self.ensure_memory(game_slug)
        if action == "show":
            return mem
        if not value:
            raise ValueError(f"memory action '{action}' requires --value.")
        if action == "add-constraint":
            if value not in mem.setdefault("design_constraints", []):
                mem["design_constraints"].append(value)
        elif action == "add-non-goal":
            if value not in mem.setdefault("non_goals", []):
                mem["non_goals"].append(value)
        elif action == "add-dont-repeat":
            if value not in mem.setdefault("do_not_repeat", []):
                mem["do_not_repeat"].append(value)
        elif action == "add-decision":
            mem.setdefault("decisions_log", []).append({
                "date": utc_now()[:10],
                "decision": value,
                "rationale": rationale or "Recorded via clanker memory",
            })
        elif action == "set":
            allowed = {"genre", "subgenre", "north_star_objective", "core_fantasy", "unique_hook", "monetization_stance"}
            if field not in allowed:
                raise ValueError(f"--field must be one of: {sorted(allowed)}")
            mem[field] = value
        else:
            raise ValueError(f"Unknown memory action '{action}'.")
        self.save_memory(game_slug, mem)
        return {"game": game_slug, "action": action, "memory_path": f"{self.game_entry(game_slug)['path']}/lab/memory.json", "updated_at": mem["updated_at"]}

    def cmd_radar(self, game_slug: str, summary: str = "", mark_stale: bool = False) -> dict[str, Any]:
        self.game_entry(game_slug)
        state = self.load_state(game_slug)
        now = utc_now()
        self.ensure_template_file(game_slug, "lab/market-radar.md", "lab/templates/market-radar.md")
        if mark_stale:
            state["market_scan_due"] = True
            state["history"].append({"at": now, "event": "market_scan_marked_due", "summary": summary})
        else:
            state["last_market_scan_at"] = now
            state["market_scan_due"] = False
            state["history"].append({"at": now, "event": "market_scan_completed", "summary": summary})
        self.save_state(game_slug, state)
        return {
            "game": game_slug,
            "last_market_scan_at": state.get("last_market_scan_at"),
            "market_scan_due": state.get("market_scan_due", False),
        }

    def cmd_signal(
        self,
        game_slug: str,
        sig_type: str,
        title: str,
        summary: str,
        severity: str | None = None,
        source: str = "cli",
    ) -> dict[str, Any]:
        if game_slug != "all":
            self.game_entry(game_slug)
        sev = severity or ("critical" if sig_type == "prod-incident" else "normal")
        sig_id = f"{file_stamp().lower()}-{sanitize_slug(title)[:24]}"
        payload = {
            "id": sig_id,
            "game": game_slug,
            "type": sig_type,
            "severity": sev,
            "title": title,
            "summary": summary,
            "source": source,
            "created_at": utc_now(),
            "status": "new",
        }
        sig_path = self.lab_dir / "inbox" / f"{sig_id}.json"
        write_json(sig_path, payload)
        routed = self.ingest_inbox(dry_run=False)
        return {"signal_id": sig_id, "file": str(sig_path.relative_to(self.root)).replace("\\", "/"), "routed": routed}

    def cmd_complete(self, game_slug: str, task_id: str, notes: str = "") -> dict[str, Any]:
        state = self.load_state(game_slug)
        target = next((t for t in state["tasks"] if t["id"] == task_id), None)
        if target is None:
            raise KeyError(f"Task '{task_id}' not found in game '{game_slug}'.")
        now = utc_now()
        target["status"] = "completed"
        target["completed_at"] = now
        target["notes"] = notes
        state["history"].append({"at": now, "event": "task_completed", "task_id": task_id, "notes": notes})
        self.save_state(game_slug, state)

        remaining = self._pending_stage_tasks(state)
        stage = self.stages_by_id[state["stage"]]
        gate_ready = len(remaining) == 0 and bool(stage.get("human_gate")) and state["gates"][state["stage"]]["status"] != "approved"
        brief_rel = None
        if gate_ready:
            brief_rel = str(self._write_gate_brief(game_slug, state).relative_to(self.root)).replace("\\", "/")
        return {
            "game": game_slug,
            "task_id": task_id,
            "status": "completed",
            "remaining_stage_tasks": len(remaining),
            "gate_ready": gate_ready,
            "gate_brief": brief_rel,
        }

    def cmd_approve(self, game_slug: str, gate: str, by: str = "human", notes: str = "") -> dict[str, Any]:
        if gate not in self.cycle["human_gates"]:
            raise ValueError(f"'{gate}' is not a human gate. Valid gates: {self.cycle['human_gates']}")
        state = self.load_state(game_slug)
        if state["stage"] != gate:
            raise ValueError(f"Game '{game_slug}' is currently in stage '{state['stage']}', not '{gate}'.")
        now = utc_now()
        state["gates"][gate] = {"status": "approved", "approved_by": by, "approved_at": now, "notes": notes}
        state["history"].append({"at": now, "event": "gate_approved", "gate": gate, "by": by, "notes": notes})
        next_stage = self._advance_stage(game_slug, state, dry_run=False)
        return {"game": game_slug, "approved_gate": gate, "advanced_to": next_stage, "cycle": state["cycle"]}

    def cmd_reject(self, game_slug: str, gate: str, notes: str) -> dict[str, Any]:
        if gate not in self.cycle["human_gates"]:
            raise ValueError(f"'{gate}' is not a human gate. Valid gates: {self.cycle['human_gates']}")
        state = self.load_state(game_slug)
        if state["stage"] != gate:
            raise ValueError(f"Game '{game_slug}' is currently in stage '{state['stage']}', not '{gate}'.")
        stage = self.stages_by_id[gate]
        lead_pillar = stage["lead_pillars"][0]
        now = utc_now()
        tid = f"rework-{gate}-{file_stamp().lower()}"
        state["gates"][gate] = {"status": "changes_requested", "approved_by": None, "approved_at": None, "notes": notes}
        state["tasks"].append({
            "id": tid,
            "stage": gate,
            "pillar": lead_pillar,
            "type": "gate-rework",
            "priority": "high",
            "title": f"[GATE REWORK] Address {gate} gate feedback",
            "description": notes,
            "artifact": stage["required_artifacts"][0] if stage.get("required_artifacts") else "",
            "status": "pending",
            "depends_on": None,
            "created_at": now,
            "completed_at": None,
            "notes": "",
        })
        state["history"].append({"at": now, "event": "gate_rejected", "gate": gate, "notes": notes, "task_id": tid})
        self.save_state(game_slug, state)
        return {"game": game_slug, "gate": gate, "status": "changes_requested", "rework_task": tid}

    def cmd_new_game(self, slug_raw: str, name: str, pitch: str = "") -> dict[str, Any]:
        slug = sanitize_slug(slug_raw)
        if any(g["slug"] == slug for g in self.registry["games"]):
            raise ValueError(f"Game '{slug}' already exists in lab/registry.json.")
        gdir = self.root / "games" / slug
        (gdir / "scenes").mkdir(parents=True, exist_ok=True)
        (gdir / "scripts").mkdir(parents=True, exist_ok=True)
        for sub in ("docs", "gates", "incidents", "prompts"):
            (gdir / "lab" / sub).mkdir(parents=True, exist_ok=True)
            (gdir / "lab" / sub / ".gitkeep").write_text("", encoding="utf-8")

        (gdir / "project.godot").write_text(
            f"""; Engine configuration file.
; {name} — scaffolded by Zoggers Game Lab.
config_version=5

[application]
config/name="{name}"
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
""",
            encoding="utf-8",
        )
        (gdir / "scenes" / "main.tscn").write_text(
            '[gd_scene load_steps=2 format=3]\n\n[ext_resource type="Script" path="res://scripts/main.gd" id="1_main"]\n\n[node name="Main" type="Node2D"]\nscript = ExtResource("1_main")\n',
            encoding="utf-8",
        )
        (gdir / "scripts" / "main.gd").write_text(
            f"""extends Node2D

var memory := LabGameMemory.new()
var hud_title := "{name.upper()}"


func _ready() -> void:
\tmemory.reload()
\thud_title = memory.title("{name}").to_upper()


func _draw() -> void:
\tvar s := get_viewport_rect().size
\tdraw_string(ThemeDB.fallback_font, Vector2(0, s.y * 0.45), hud_title, HORIZONTAL_ALIGNMENT_CENTER, s.x, 30, Color("#5eead4"))
\tdraw_string(ThemeDB.fallback_font, Vector2(0, s.y * 0.52), "PROTOTYPE SCAFFOLD", HORIZONTAL_ALIGNMENT_CENTER, s.x, 14, Color("#94a3b8"))
""",
            encoding="utf-8",
        )
        shared_core = self.root / "shared" / "godot" / "core"
        if shared_core.exists():
            kit_dst = gdir / "addons" / "lab_kit"
            kit_dst.mkdir(parents=True, exist_ok=True)
            for gd in shared_core.glob("*.gd"):
                shutil.copy2(gd, kit_dst / gd.name)

        self.registry["games"].append({
            "slug": slug,
            "name": name,
            "path": f"games/{slug}",
            "engine": self.registry["default_engine"],
            "status": "active",
            "pitch": pitch or f"New Godot 4 portrait game: {name}.",
        })
        write_json(self.config_dir / "registry.json", self.registry)

        first_stage = self.stages_by_id["explore"]
        now = utc_now()
        state = {
            "schema_version": 1,
            "game": slug,
            "name": name,
            "cycle": 1,
            "stage": "explore",
            "market_scan_interval_days": 7,
            "last_market_scan_at": None,
            "market_scan_due": False,
            "gates": {g: {"status": "pending", "approved_by": None, "approved_at": None, "notes": ""} for g in self.cycle["human_gates"]},
            "tasks": [
                {
                    "id": t["id"],
                    "stage": "explore",
                    "pillar": t["pillar"],
                    "type": "stage-task",
                    "priority": "normal",
                    "title": t["title"],
                    "description": t["description"],
                    "artifact": t.get("artifact", ""),
                    "status": "pending",
                    "depends_on": None,
                    "created_at": now,
                    "completed_at": None,
                    "notes": "",
                }
                for t in first_stage["default_tasks"]
            ],
            "history": [{"at": now, "event": "game_scaffolded", "pitch": pitch}],
        }
        self.save_state(slug, state)
        self.save_backlog(slug, {"schema_version": 1, "game": slug, "features": []})
        self.ensure_memory(slug)
        self.ensure_stage_artifact(slug, "explore")
        self.ensure_template_file(slug, "lab/market-radar.md", "lab/templates/market-radar.md")
        self.ensure_template_file(slug, "lab/pdca-log.md", "lab/templates/pdca-log.md")
        return {"slug": slug, "name": name, "path": f"games/{slug}", "stage": "explore"}

    def cmd_doctor(self) -> dict[str, Any]:
        errors: list[str] = []
        checks = 0

        # 1. Verify all agent directories & skill shims
        for adir in sorted(p for p in self.agents_dir.iterdir() if p.is_dir()):
            checks += 1
            for req in ("agent.json", "prompt.md", "memory.json"):
                if not (adir / req).exists():
                    errors.append(f"Agent '{adir.name}' missing {req}")
            if (adir / "agent.json").exists():
                ag = read_json(adir / "agent.json")
                skill = ag.get("skill")
                if skill:
                    shim = self.root / ".agents" / "skills" / skill / "SKILL.md"
                    if not shim.exists():
                        errors.append(f"Agent '{adir.name}' missing skill shim .agents/skills/{skill}/SKILL.md")

        # 2. Verify cycle.json references valid pillars
        for st in self.cycle["stages"]:
            checks += 1
            for p in st.get("lead_pillars", []) + st.get("support_pillars", []):
                if p not in self.pillars_by_id:
                    errors.append(f"cycle.json stage '{st['id']}' references unknown pillar '{p}'")
            for t in st.get("default_tasks", []):
                if t["pillar"] not in self.pillars_by_id:
                    errors.append(f"cycle.json task '{t['id']}' references unknown pillar '{t['pillar']}'")

        # 3. Verify games, Central Memory, shared Lab Kit sync, and LabGameMemory binding
        shared_core = self.root / "shared" / "godot" / "core"
        core_hashes = {}
        if shared_core.exists():
            for f in shared_core.glob("*.gd"):
                core_hashes[f.name] = hashlib.sha256(f.read_bytes()).hexdigest()

        for g in self.registry["games"]:
            checks += 1
            slug = g["slug"]
            gdir = self.root / g["path"]
            for req in ("project.godot", "lab/memory.json", "lab/state.json", "lab/backlog.json"):
                if not (gdir / req).exists():
                    errors.append(f"Game '{slug}' missing {req}")
            mem_file = gdir / "lab" / "memory.json"
            if mem_file.exists():
                mem = read_json(mem_file)
                for key in ("game", "title", "genre", "north_star_objective", "target_user", "design_constraints", "non_goals"):
                    if not mem.get(key):
                        errors.append(f"Game '{slug}' memory.json missing or empty '{key}'")
            st_file = gdir / "lab" / "state.json"
            if st_file.exists():
                st = read_json(st_file)
                for t in st.get("tasks", []):
                    if t.get("pillar") not in self.pillars_by_id:
                        errors.append(f"Game '{slug}' task '{t.get('id')}' references unknown pillar '{t.get('pillar')}'")
            kit_dir = gdir / "addons" / "lab_kit"
            for name, digest in core_hashes.items():
                dst = kit_dir / name
                if not dst.exists():
                    errors.append(f"Game '{slug}' missing synced addons/lab_kit/{name}")
                elif hashlib.sha256(dst.read_bytes()).hexdigest() != digest:
                    errors.append(f"Game '{slug}' addons/lab_kit/{name} out of sync with shared/godot/core/{name}")
            scripts_dir = gdir / "scripts"
            gd_texts = [p.read_text(encoding="utf-8") for p in scripts_dir.glob("*.gd")] if scripts_dir.exists() else []
            if not any("LabGameMemory" in txt for txt in gd_texts):
                errors.append(f"Game '{slug}' scripts do not integrate LabGameMemory (res://lab/memory.json)")

        # 4. Verify tools/ registry & meta-tool schemas
        checks += 1
        treg = self.tools_dir / "registry.json"
        tmeta = self.tools_dir / "meta_tools.schema.json"
        if not treg.exists():
            errors.append("Missing tools/registry.json")
        else:
            seen_ids: set[str] = set()
            for t in read_json(treg).get("tools", []):
                tid = t.get("id", "")
                if not tid or tid in seen_ids:
                    errors.append(f"Invalid or duplicate tool id in tools/registry.json: '{tid}'")
                seen_ids.add(tid)
                for req in ("category", "summary", "handler", "input_schema"):
                    if not t.get(req):
                        errors.append(f"Tool '{tid}' missing '{req}'")
        if not tmeta.exists():
            errors.append("Missing tools/meta_tools.schema.json")

        return {"ok": len(errors) == 0, "checks": checks, "errors": errors}

    def _load_dotenv(self) -> dict[str, str]:
        env_map: dict[str, str] = {}
        env_path = self.root / ".env"
        if env_path.exists():
            for line in env_path.read_text(encoding="utf-8").splitlines():
                s = line.strip()
                if not s or s.startswith("#") or "=" not in s:
                    continue
                k, v = s.split("=", 1)
                env_map[k.strip()] = v.strip().strip('"').strip("'")
        for k in ("AMP_TOKEN", "AMP_API_KEY", "AMP_API_BASE_URL", "AMP_PROJECT", "AMP_REFERENCE_THREAD", "AMP_AGENT_MODE"):
            if os.environ.get(k):
                env_map[k] = os.environ[k]
        return env_map

    def _amp_request(self, method: str, endpoint: str, payload: dict[str, Any] | None = None) -> dict[str, Any]:
        env_map = self._load_dotenv()
        token = env_map.get("AMP_TOKEN") or env_map.get("AMP_API_KEY", "")
        if not token:
            raise RuntimeError("AMP_TOKEN (or AMP_API_KEY) is not set in .env or environment.")
        base = env_map.get("AMP_API_BASE_URL", "https://ampcode.com/api/v2").rstrip("/")
        url = f"{base}/{endpoint.lstrip('/')}"
        data = json.dumps(payload).encode("utf-8") if payload is not None else None
        req = urllib.request.Request(
            url,
            data=data,
            method=method,
            headers={
                "Authorization": f"Bearer {token}",
                "Accept": "application/json",
                "Content-Type": "application/json",
                "User-Agent": "zoggers-game-lab/1.0",
            },
        )
        try:
            with urllib.request.urlopen(req, timeout=30) as resp:
                body = resp.read().decode("utf-8")
                return {"status_code": resp.status, "url": url, "data": json.loads(body) if body else {}}
        except urllib.error.HTTPError as exc:
            err_body = exc.read().decode("utf-8", errors="replace")
            try:
                parsed_err = json.loads(err_body)
            except Exception:
                parsed_err = err_body
            return {"status_code": exc.code, "url": url, "error": parsed_err}

    def _build_amp_compile_message(self, game_slug: str | None = None, export_web: bool = False) -> str:
        targets = [self.game_entry(game_slug)] if (game_slug and game_slug != "all") else self.registry["games"]
        game_cmds = "\n".join(
            f"- Sync & compile `{g['slug']}`: `./shared/godot/sync_shared.sh {g['slug']} && godot --headless --path {g['path']} --editor --quit`"
            for g in targets
        )
        web_step = "\n5. If Godot HTML5/Web export templates are installed, export each game to `build/web/<slug>/index.html` and report output sizes." if export_web else ""
        return (
            "Compile and validate the entire Zoggers Game Lab monorepo in this Amp orb:\n"
            "1. Run `./.agents/setup` to confirm Godot 4 and Python 3 versions (install Godot 4.3+ headless if missing).\n"
            "2. Run the Game Lab Python tests and Source-of-Truth doctor:\n"
            "   `python3 -m unittest lab/tests/test_clanker.py && python3 lab/clanker.py doctor`\n"
            "3. Sync shared Godot 4 Lab Kit and run headless Godot 4 validation/compile for every game:\n"
            f"{game_cmds}\n"
            "4. If any GDScript parse, type, scene, or resource errors occur, fix them cleanly without violating `games/<slug>/lab/memory.json` and re-run until zero errors."
            f"{web_step}\n"
            "Summarize exact command exit codes and compile results."
        )

    def _load_tools(self) -> list[dict[str, Any]]:
        treg = self.tools_dir / "registry.json"
        if not treg.exists():
            raise FileNotFoundError(f"Tool registry not found: {treg}")
        return read_json(treg).get("tools", [])

    def cmd_tool_search(self, query: str = "", category: str | None = None, limit: int = 6) -> dict[str, Any]:
        tools = self._load_tools()
        q = (query or "").strip().lower()
        tokens = [tok for tok in re.split(r"[^a-z0-9._-]+", q) if tok] if q not in ("", "*") else []
        scored: list[tuple[int, dict[str, Any]]] = []
        for t in tools:
            if category and t.get("category") != category:
                continue
            if not tokens:
                scored.append((1, t))
                continue
            tid = t["id"].lower()
            cat = t.get("category", "").lower()
            tags = [x.lower() for x in t.get("tags", [])]
            summary = t.get("summary", "").lower()
            score = 0
            if q == tid:
                score += 20
            for tok in tokens:
                if tok in tid:
                    score += 8
                if tok == cat or tok in cat:
                    score += 6
                if any(tok in tg for tg in tags):
                    score += 5
                if tok in summary:
                    score += 3
            if score > 0:
                scored.append((score, t))
        scored.sort(key=lambda item: (-item[0], item[1]["id"]))
        matches = [
            {"id": t["id"], "category": t["category"], "score": sc, "summary": t["summary"]}
            for sc, t in scored[: max(1, limit)]
        ]
        return {"query": query, "category": category, "total_tools": len(tools), "matches": matches}

    def cmd_tool_info(self, tool_id: str) -> dict[str, Any]:
        for t in self._load_tools():
            if t["id"] == tool_id:
                return {
                    "id": t["id"],
                    "category": t["category"],
                    "summary": t["summary"],
                    "tags": t.get("tags", []),
                    "input_schema": t["input_schema"],
                }
        raise KeyError(f"Unknown tool '{tool_id}'. Run tool-search first.")

    def cmd_tool_call(self, tool_id: str, args: dict[str, Any]) -> dict[str, Any]:
        started = time.perf_counter()
        tool = next((t for t in self._load_tools() if t["id"] == tool_id), None)
        if tool is None:
            raise KeyError(f"Unknown tool '{tool_id}'. Run tool-search first.")

        schema = tool.get("input_schema", {})
        props = schema.get("properties", {})
        for req in schema.get("required", []):
            if req not in args or args[req] is None or args[req] == "":
                raise ValueError(f"Tool '{tool_id}' missing required argument '{req}'.")
        for k, v in args.items():
            if k in props and "enum" in props[k] and v not in props[k]["enum"]:
                raise ValueError(f"Argument '{k}'='{v}' invalid for '{tool_id}'. Allowed: {props[k]['enum']}")

        handler = tool["handler"]
        result: Any
        if handler == "builtin:status":
            result = self.cmd_status(args.get("game"))
        elif handler == "builtin:next":
            result = self.cmd_next(args.get("game"), dry_run=bool(args.get("dry_run", False)), context_mode=args.get("context", "lazy"))
        elif handler == "builtin:context":
            result = self.cmd_context(args["game"], args["slice"], args.get("pillar"), args.get("feature"))
        elif handler == "builtin:memory_show":
            result = self.cmd_memory(args["game"], action="show")
        elif handler == "builtin:memory_update":
            result = self.cmd_memory(args["game"], action=args["action"], field=args.get("field", ""), value=args["value"], rationale=args.get("rationale", ""))
        elif handler == "builtin:propose":
            result = self.cmd_propose(
                args["game"], args["title"], args["hypothesis"], args["outside_evidence"],
                args["inside_evidence"], args["check_metric"],
                int(args.get("impact", 4)), int(args.get("confidence", 4)),
                int(args.get("novelty", 4)), int(args.get("effort", 2)),
                args.get("owner_pillar", "dev-tools"), bool(args.get("auto_queue", True)),
            )
        elif handler == "builtin:pdca_act":
            result = self.cmd_pdca_act(args["game"], args["feature"], args["verdict"], args.get("notes", ""))
        elif handler == "builtin:radar":
            result = self.cmd_radar(args["game"], args.get("summary", ""), bool(args.get("stale", False)))
        elif handler == "builtin:signal":
            result = self.cmd_signal(args["game"], args["type"], args["title"], args["summary"], args.get("severity"), args.get("source", "tool-call"))
        elif handler == "builtin:complete":
            result = self.cmd_complete(args["game"], args["task"], args.get("notes", ""))
        elif handler == "builtin:approve":
            result = self.cmd_approve(args["game"], args["gate"], args.get("by", "human"), args.get("notes", ""))
        elif handler == "builtin:reject":
            result = self.cmd_reject(args["game"], args["gate"], args["notes"])
        elif handler == "builtin:doctor":
            result = self.cmd_doctor()
        elif handler == "builtin:new_game":
            result = self.cmd_new_game(args["slug"], args["name"], args.get("pitch", ""))
        elif handler == "builtin:godot_sync_kit":
            gdir = self.game_dir(args["game"])
            src = self.root / "shared" / "godot" / "core"
            dst = gdir / "addons" / "lab_kit"
            dst.mkdir(parents=True, exist_ok=True)
            copied = []
            for f in sorted(src.glob("*.gd")):
                shutil.copy2(f, dst / f.name)
                copied.append(f.name)
            result = {"game": args["game"], "synced": copied, "target": f"{self.game_entry(args['game'])['path']}/addons/lab_kit"}
        elif handler == "builtin:godot_validate":
            gpath = self.game_dir(args["game"])
            binary = shutil.which("godot") or shutil.which("godot4")
            if not binary:
                result = {"installed": False, "skipped": True, "message": "Godot 4 binary not found in PATH."}
            else:
                proc = subprocess.run([binary, "--headless", "--path", str(gpath), "--editor", "--quit"], capture_output=True, text=True)
                result = {"installed": True, "exit_code": proc.returncode, "stdout": proc.stdout[-1500:], "stderr": proc.stderr[-1500:]}
        elif handler == "builtin:game_verify":
            gdir = self.game_dir(args["game"])
            ps_script = next((gdir / "tests").glob("verify_*.ps1"), None) if (gdir / "tests").exists() else None
            if ps_script is None:
                result = {"game": args["game"], "found": False, "message": "No verify_*.ps1 script found under tests/."}
            else:
                proc = subprocess.run(["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(ps_script)], capture_output=True, text=True)
                result = {"game": args["game"], "script": str(ps_script.relative_to(self.root)).replace("\\", "/"), "exit_code": proc.returncode, "output": (proc.stdout + proc.stderr).strip()}
        elif handler == "builtin:git_status":
            n_commits = int(args.get("commits", 5))
            st_p = subprocess.run(["git", "-C", str(self.root), "status", "-sb"], capture_output=True, text=True)
            log_p = subprocess.run(["git", "-C", str(self.root), "log", "--oneline", "-n", str(n_commits)], capture_output=True, text=True)
            result = {"status": st_p.stdout.strip().splitlines(), "recent_commits": log_p.stdout.strip().splitlines()}
        elif handler == "builtin:amp_thread_get":
            tid = args["thread_id"]
            lim = int(args.get("limit", 20))
            result = self._amp_request("GET", f"threads/{tid}/messages?limit={lim}")
        elif handler == "builtin:amp_thread_reply":
            tid = args["thread_id"]
            result = self._amp_request("POST", f"threads/{tid}/messages", {"message": args["message"]})
        elif handler == "builtin:amp_thread_create":
            env_map = self._load_dotenv()
            project = args.get("project") or env_map.get("AMP_PROJECT", "")
            if not project:
                raise ValueError("Missing 'project' argument and AMP_PROJECT not set in .env.")
            body: dict[str, Any] = {"project": project, "message": args["message"]}
            if args.get("title"):
                body["title"] = args["title"]
            mode = args.get("agent_mode") or env_map.get("AMP_AGENT_MODE")
            if mode:
                body["agentMode"] = mode
            if args.get("labels"):
                body["labels"] = args["labels"]
            result = self._amp_request("POST", "threads", body)
        elif handler == "builtin:amp_compile":
            env_map = self._load_dotenv()
            project = args.get("project") or env_map.get("AMP_PROJECT", "")
            if not project:
                raise ValueError("Missing 'project' argument and AMP_PROJECT not set in .env.")
            gslug = args.get("game")
            msg = self._build_amp_compile_message(gslug, bool(args.get("export_web", False)))
            body = {
                "project": project,
                "message": msg,
                "title": f"Compile Game Lab ({gslug or 'all'})",
                "labels": ["compile", "godot", "game-lab"],
            }
            if env_map.get("AMP_AGENT_MODE"):
                body["agentMode"] = env_map["AMP_AGENT_MODE"]
            result = self._amp_request("POST", "threads", body)
        else:
            raise ValueError(f"Unsupported handler '{handler}'.")

        elapsed_ms = int((time.perf_counter() - started) * 1000)
        return {"ok": True, "tool": tool_id, "duration_ms": elapsed_ms, "result": result}


def build_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(prog="clanker", description="Zoggers Game Lab Autonomous PDCA Auto-Prompter")
    p.add_argument("--root", default=str(Path(__file__).resolve().parent.parent), help="Repository root path")
    sub = p.add_subparsers(dest="command", required=True)

    s_status = sub.add_parser("status", help="Show factory status")
    s_status.add_argument("--game", default=None)
    s_status.add_argument("--format", choices=["text", "json"], default="text")

    s_next = sub.add_parser("next", help="Generate next auto-prompt or gate status")
    s_next.add_argument("--game", default=None)
    s_next.add_argument("--format", choices=["markdown", "json"], default="markdown")
    s_next.add_argument("--context", choices=["lazy", "full"], default="lazy", help="lazy (default, token-lean pointers) or full (self-contained)")
    s_next.add_argument("--dry-run", action="store_true")

    s_ctx = sub.add_parser("context", help="Lazy-load a focused context slice on demand")
    s_ctx.add_argument("--game", required=True)
    s_ctx.add_argument("--slice", required=True, choices=["constraints", "audience", "aesthetics", "runtime", "decisions", "agent", "sensors", "pdca", "radar"])
    s_ctx.add_argument("--pillar", default=None)
    s_ctx.add_argument("--feature", default=None)

    s_sig = sub.add_parser("signal", help="Add an outside/inside signal to lab/inbox")
    s_sig.add_argument("--game", required=True)
    s_sig.add_argument("--type", required=True, choices=["prod-incident", "market", "player-feedback", "feature-idea"])
    s_sig.add_argument("--title", required=True)
    s_sig.add_argument("--summary", required=True)
    s_sig.add_argument("--severity", choices=["critical", "high", "normal", "low"], default=None)
    s_sig.add_argument("--source", default="cli")

    s_prop = sub.add_parser("propose", help="Propose a scored PDCA feature and queue Plan->Do->Check->Act")
    s_prop.add_argument("--game", required=True)
    s_prop.add_argument("--title", required=True)
    s_prop.add_argument("--hypothesis", required=True)
    s_prop.add_argument("--outside-evidence", required=True)
    s_prop.add_argument("--inside-evidence", required=True)
    s_prop.add_argument("--check-metric", required=True)
    s_prop.add_argument("--impact", type=int, default=4)
    s_prop.add_argument("--confidence", type=int, default=4)
    s_prop.add_argument("--novelty", type=int, default=4)
    s_prop.add_argument("--effort", type=int, default=2)
    s_prop.add_argument("--owner-pillar", default="dev-tools")
    s_prop.add_argument("--no-auto-queue", action="store_true")

    s_act = sub.add_parser("pdca-act", help="Close a PDCA loop with verdict standardize|iterate|revert")
    s_act.add_argument("--game", required=True)
    s_act.add_argument("--feature", required=True)
    s_act.add_argument("--verdict", required=True, choices=["standardize", "iterate", "revert"])
    s_act.add_argument("--notes", default="")

    s_rad = sub.add_parser("radar", help="Record web market-radar scan completion or mark due")
    s_rad.add_argument("--game", required=True)
    s_rad.add_argument("--summary", default="")
    s_rad.add_argument("--stale", action="store_true")

    s_mem = sub.add_parser("memory", help="Inspect or update a game's Central Memory (memory.json)")
    s_mem.add_argument("--game", required=True)
    s_mem.add_argument("--action", choices=["show", "add-constraint", "add-non-goal", "add-decision", "add-dont-repeat", "set"], default="show")
    s_mem.add_argument("--field", default="")
    s_mem.add_argument("--value", default="")
    s_mem.add_argument("--rationale", default="")

    s_done = sub.add_parser("complete", help="Mark a pillar task complete")
    s_done.add_argument("--game", required=True)
    s_done.add_argument("--task", required=True)
    s_done.add_argument("--notes", default="")

    s_app = sub.add_parser("approve", help="Approve a human stage gate")
    s_app.add_argument("--game", required=True)
    s_app.add_argument("--gate", required=True, choices=["explore", "define", "release"])
    s_app.add_argument("--by", default="human")
    s_app.add_argument("--notes", default="")

    s_rej = sub.add_parser("reject", help="Request changes at a human stage gate")
    s_rej.add_argument("--game", required=True)
    s_rej.add_argument("--gate", required=True, choices=["explore", "define", "release"])
    s_rej.add_argument("--notes", required=True)

    s_new = sub.add_parser("new-game", help="Scaffold a new Godot 4 game in the factory")
    s_new.add_argument("--slug", required=True)
    s_new.add_argument("--name", required=True)
    s_new.add_argument("--pitch", default="")

    sub.add_parser("doctor", help="Audit monorepo source-of-truth integrity across agents, config, games, and Lab Kit")

    s_ts = sub.add_parser("tool-search", help="Search registered Game Lab tools lazily by keyword or category")
    s_ts.add_argument("--query", default="")
    s_ts.add_argument("--category", default=None)
    s_ts.add_argument("--limit", type=int, default=6)

    s_ti = sub.add_parser("tool-info", help="Lazy-load the JSON input schema for one tool")
    s_ti.add_argument("--tool", required=True)

    s_tc = sub.add_parser("tool-call", help="Execute a registered tool with validated JSON arguments")
    s_tc.add_argument("--tool", required=True)
    s_tc.add_argument("--args", default="{}")
    s_tc.add_argument("--args-file", default=None)
    return p


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    engine = GameLabEngine(Path(args.root))

    if args.command == "status":
        res = engine.cmd_status(args.game)
        if args.format == "json":
            print(json.dumps(res, indent=2))
        else:
            print(f"=== {res['factory']} ===")
            if res["routed_signals"]:
                print(f"Routed {len(res['routed_signals'])} new inbox signal(s).")
            for g in res["games"]:
                gate_tag = " [AWAITING GATE APPROVAL]" if g["awaiting_approval"] else ""
                inc_tag = f" [INCIDENTS: {g['open_incidents']}]" if g["open_incidents"] else ""
                rad_tag = " [RADAR DUE]" if g["market_scan_stale"] else ""
                nxt = f"{g['next_pillar']} -> {g['next_task']}" if g["next_task"] else "(gate/done)"
                print(
                    f"- {g['name']} ({g['slug']}): cycle {g['cycle']} | stage={g['stage']} | gate={g['gate_status']} "
                    f"| pdca={g['active_pdca_features']} | pending={g['pending_tasks']} | next={nxt}{inc_tag}{rad_tag}{gate_tag}"
                )
        return 0

    if args.command == "next":
        res = engine.cmd_next(args.game, dry_run=args.dry_run, context_mode=args.context)
        if args.format == "json":
            print(json.dumps(res, indent=2))
        elif res["action"] == "run_agent":
            print(res["prompt"])
        else:
            print(f"[{res['action'].upper()}] {res['game']} ({res['stage']}): {res['message']}")
        return 0

    if args.command == "context":
        print(json.dumps(engine.cmd_context(args.game, args.slice, args.pillar, args.feature), indent=2))
        return 0

    if args.command == "signal":
        print(json.dumps(engine.cmd_signal(args.game, args.type, args.title, args.summary, args.severity, args.source), indent=2))
        return 0

    if args.command == "propose":
        print(json.dumps(engine.cmd_propose(
            args.game, args.title, args.hypothesis, args.outside_evidence, args.inside_evidence,
            args.check_metric, args.impact, args.confidence, args.novelty, args.effort,
            args.owner_pillar, not args.no_auto_queue,
        ), indent=2))
        return 0

    if args.command == "pdca-act":
        print(json.dumps(engine.cmd_pdca_act(args.game, args.feature, args.verdict, args.notes), indent=2))
        return 0

    if args.command == "radar":
        print(json.dumps(engine.cmd_radar(args.game, args.summary, args.stale), indent=2))
        return 0

    if args.command == "memory":
        print(json.dumps(engine.cmd_memory(args.game, args.action, args.field, args.value, args.rationale), indent=2))
        return 0

    if args.command == "complete":
        print(json.dumps(engine.cmd_complete(args.game, args.task, args.notes), indent=2))
        return 0

    if args.command == "approve":
        print(json.dumps(engine.cmd_approve(args.game, args.gate, args.by, args.notes), indent=2))
        return 0

    if args.command == "reject":
        print(json.dumps(engine.cmd_reject(args.game, args.gate, args.notes), indent=2))
        return 0

    if args.command == "new-game":
        print(json.dumps(engine.cmd_new_game(args.slug, args.name, args.pitch), indent=2))
        return 0

    if args.command == "doctor":
        res = engine.cmd_doctor()
        print(json.dumps(res, indent=2))
        return 0 if res["ok"] else 1

    if args.command == "tool-search":
        print(json.dumps(engine.cmd_tool_search(args.query, args.category, args.limit), indent=2))
        return 0

    if args.command == "tool-info":
        print(json.dumps(engine.cmd_tool_info(args.tool), indent=2))
        return 0

    if args.command == "tool-call":
        raw_args = Path(args.args_file).read_text(encoding="utf-8") if args.args_file else args.args
        parsed_args = json.loads(raw_args) if raw_args else {}
        if not isinstance(parsed_args, dict):
            raise ValueError("--args must decode to a JSON object.")
        print(json.dumps(engine.cmd_tool_call(args.tool, parsed_args), indent=2))
        return 0

    return 1


if __name__ == "__main__":
    sys.exit(main())
