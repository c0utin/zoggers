# Human Gate Decision Brief: {{GAME_NAME}} — {{GATE_STAGE}}

- **Game:** {{GAME_NAME}} (`{{GAME_SLUG}}`)
- **Gate Stage:** `{{GATE_STAGE}}`
- **Generated At:** {{TIMESTAMP}}

## Completed Stage Work
{{COMPLETED_TASKS}}

## Key Artifacts to Review
{{ARTIFACTS}}

## Decision Commands
- **Approve & Advance:**
  - PowerShell: `.\lab\clanker.ps1 approve -Game {{GAME_SLUG}} -Gate {{GATE_STAGE}} -Notes "Approved"`
  - Python: `python3 lab/clanker.py approve --game {{GAME_SLUG}} --gate {{GATE_STAGE}} --notes "Approved"`
- **Request Iteration:**
  - PowerShell: `.\lab\clanker.ps1 reject -Game {{GAME_SLUG}} -Gate {{GATE_STAGE}} -Notes "<what to fix>"`
  - Python: `python3 lab/clanker.py reject --game {{GAME_SLUG}} --gate {{GATE_STAGE}} --notes "<what to fix>"`
