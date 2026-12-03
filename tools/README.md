# Game Lab Tooling Registry (`tools/`)

The registry documents optional workflow integrations. Puck operates directly on the repository and uses Amp's connected tools; it does not need a local scripting runtime.

1. **`tool-search`** — Search registered tools by natural-language query or category; returns compact IDs + 1-line summaries.
2. **`tool-info`** — Lazy-load the full JSON Schema (`input_schema`) and examples for one specific tool before calling it.
3. **`tool-call`** — Validate JSON arguments against the tool's schema and execute it with a structured `{ ok, tool, duration_ms, result }` envelope.

## Files
- `tools/registry.json` — Catalog of optional integrations (workflow, memory, PDCA, research, Godot, QA, ops, git).
- `tools/meta_tools.schema.json` — JSON Schema for external LLM/MCP integrations. Puck schedules do not require this adapter.

## Quick Examples

**Windows:**
```powershell
.\lab\clanker.cmd tool-search -Query "godot sync"
.\lab\clanker.cmd tool-info -Tool godot.sync_kit
.\lab\clanker.cmd tool-call -Tool godot.sync_kit -ArgsJson '{"game":"hex-turf"}'
```

**Puck:** Ask it to inspect `tools/registry.json` when a task needs a listed integration; otherwise it works directly in the repository.
