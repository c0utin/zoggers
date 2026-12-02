# Game Lab Tooling Layer (`tools/`)

Instead of bloating prompts with dozens of tool schemas or relying only on static agent prose, the Game Lab uses **Lazy Tool Discovery + Unified Tool Calling**:

1. **`tool-search`** — Search registered tools by natural-language query or category; returns compact IDs + 1-line summaries.
2. **`tool-info`** — Lazy-load the full JSON Schema (`input_schema`) and examples for one specific tool before calling it.
3. **`tool-call`** — Validate JSON arguments against the tool's schema and execute it with a structured `{ ok, tool, duration_ms, result }` envelope.

## Files
- `tools/registry.json` — Canonical catalog of all executable Game Lab tools (workflow, memory, PDCA, research, Godot, QA, ops, git).
- `tools/meta_tools.schema.json` — Drop-in JSON Schema definitions for the 3 meta-tools (`tool_search`, `tool_info`, `tool_call`) ready to register with Gemini, Claude, OpenAI, or an MCP server in your external scheduler.

## Quick Examples

**Windows:**
```powershell
.\lab\clanker.cmd tool-search -Query "godot sync"
.\lab\clanker.cmd tool-info -Tool godot.sync_kit
.\lab\clanker.cmd tool-call -Tool godot.sync_kit -ArgsJson '{"game":"hex-turf"}'
```

**Python (Linux / macOS / CI / External Scheduler):**
```bash
python3 lab/clanker.py tool-search --query "pdca propose"
python3 lab/clanker.py tool-info --tool lab.pdca.propose
python3 lab/clanker.py tool-call --tool lab.doctor --args '{}'
```
