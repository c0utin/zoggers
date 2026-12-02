import shutil
import tempfile
import unittest
from pathlib import Path

import sys
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import clanker  # noqa: E402

REPO_ROOT = Path(__file__).resolve().parents[2]


class TestGameLabClanker(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = Path(tempfile.mkdtemp(prefix="zoggers-lab-test-"))
        shutil.copytree(REPO_ROOT / "agents", self.tmp / "agents")
        shutil.copytree(REPO_ROOT / ".agents" / "skills", self.tmp / ".agents" / "skills")
        shutil.copytree(REPO_ROOT / "tools", self.tmp / "tools")
        shutil.copytree(REPO_ROOT / "lab", self.tmp / "lab")
        shutil.copytree(REPO_ROOT / "shared", self.tmp / "shared")
        (self.tmp / "games").mkdir(parents=True, exist_ok=True)
        clanker.write_json(self.tmp / "lab" / "config" / "registry.json", {
            "schema_version": 1,
            "factory_name": "Test Game Lab",
            "default_engine": "godot-4.3-compatibility",
            "default_platforms": ["android-portrait", "web-html5"],
            "games": [],
        })
        for f in (self.tmp / "lab" / "inbox").glob("*.json"):
            f.unlink()

    def tearDown(self) -> None:
        shutil.rmtree(self.tmp, ignore_errors=True)

    def test_full_pdca_radar_incident_and_gate_flow(self) -> None:
        eng = clanker.GameLabEngine(self.tmp)
        created = eng.cmd_new_game("test-hex", "Test Hex", "Quick hex duel")
        self.assertEqual(created["stage"], "explore")
        self.assertTrue((self.tmp / "games" / "test-hex" / "lab" / "memory.json").exists())
        self.assertTrue((self.tmp / "games" / "test-hex" / "lab" / "market-radar.md").exists())
        self.assertTrue((self.tmp / "games" / "test-hex" / "lab" / "pdca-log.md").exists())

        eng = clanker.GameLabEngine(self.tmp)
        eng.cmd_memory("test-hex", action="set", field="genre", value="Tactical Hex Roguelite")
        eng.cmd_memory("test-hex", action="add-constraint", value="Under 60s per match")
        first = eng.cmd_next("test-hex", dry_run=True)
        first_full = eng.cmd_next("test-hex", dry_run=True, context_mode="full")
        self.assertEqual(first["context_mode"], "lazy")
        self.assertLess(first["approx_tokens"], first_full["approx_tokens"])
        self.assertEqual(first["agent_dir"], "agents/02-research-validation")
        self.assertIn("Tactical Hex Roguelite", first["prompt"])
        self.assertIn("Under 60s per match", first_full["prompt"])
        c_slice = eng.cmd_context("test-hex", "constraints")
        self.assertIn("Under 60s per match", c_slice["design_constraints"])
        # Prod incident preemption
        eng.cmd_signal("test-hex", "prod-incident", "Touch freeze", "Input freezes on edge tap.")
        preempt = eng.cmd_next("test-hex")
        self.assertEqual(preempt["pillar"], "dev-tools")
        eng.cmd_complete("test-hex", preempt["task_id"], "Fixed clamp")
        verify = eng.cmd_next("test-hex")
        self.assertEqual(verify["pillar"], "qa-release-learning")
        eng.cmd_complete("test-hex", verify["task_id"], "Verified")

        # Stale radar auto-dispatch
        eng.cmd_radar("test-hex", summary="Force sweep", mark_stale=True)
        rad = eng.cmd_next("test-hex")
        self.assertEqual(rad["task_type"], "market-radar")
        self.assertEqual(rad["pillar"], "research-validation")
        eng.cmd_radar("test-hex", summary="Done sweep", mark_stale=False)
        eng.cmd_complete("test-hex", rad["task_id"], "Updated radar")

        # Autonomous PDCA feature loop
        prop = eng.cmd_propose(
            "test-hex", "Cascade Flips", "Chain flips boost fun",
            "Hexa Sort reviews", "Prototype lacked cascades", "Wave depth >= 2 works",
            impact=5, confidence=5, novelty=4, effort=2,
        )
        self.assertEqual(prop["roi_score"], 50.0)
        for expected_type in ("pdca-plan", "pdca-do", "pdca-check"):
            nxt = eng.cmd_next("test-hex")
            self.assertEqual(nxt["task_type"], expected_type)
            eng.cmd_complete("test-hex", nxt["task_id"], "Done")
        act_nxt = eng.cmd_next("test-hex")
        self.assertEqual(act_nxt["task_type"], "pdca-act")
        act_res = eng.cmd_pdca_act("test-hex", prop["feature_id"], "standardize", "Beat hypothesis")
        self.assertEqual(act_res["verdict"], "standardize")
        mem = eng.cmd_memory("test-hex", action="show")
        self.assertTrue(any("Cascade Flips" in d["decision"] for d in mem["decisions_log"]))

        bad = eng.cmd_propose("test-hex", "Heavy Shop", "Shop", "None", "None", "Metric", auto_queue=False)
        eng.cmd_pdca_act("test-hex", bad["feature_id"], "revert", "Too bloated")
        mem2 = eng.cmd_memory("test-hex", action="show")
        self.assertTrue(any("Heavy Shop" in x for x in mem2["do_not_repeat"]))

        # Gate pause, reject rework, approve -> define
        for tid in ("explore-market-scan", "explore-concepts", "explore-direction-pitch"):
            eng.cmd_complete("test-hex", tid, "Done")
        gated = eng.cmd_next("test-hex")
        self.assertEqual(gated["action"], "awaiting_approval")
        rej = eng.cmd_reject("test-hex", "explore", "Sharpen hook")
        eng.cmd_complete("test-hex", rej["rework_task"], "Sharpened")
        app = eng.cmd_approve("test-hex", "explore", by="rafael", notes="Go")
        self.assertEqual(app["advanced_to"], "define")
        self.assertTrue((self.tmp / "games" / "test-hex" / "lab" / "docs" / "02-define-gdd.md").exists())

        doc = eng.cmd_doctor()
        self.assertTrue(doc["ok"], f"Doctor failed: {doc['errors']}")

        # Lazy Tool Search -> Tool Info -> Tool Call
        ts = eng.cmd_tool_search("godot sync")
        self.assertEqual(ts["matches"][0]["id"], "godot.sync_kit")
        ti = eng.cmd_tool_info("godot.sync_kit")
        self.assertIn("game", ti["input_schema"]["required"])
        tc = eng.cmd_tool_call("godot.sync_kit", {"game": "test-hex"})
        self.assertTrue(tc["ok"])
        self.assertIn("game_memory.gd", tc["result"]["synced"])


if __name__ == "__main__":
    unittest.main()
