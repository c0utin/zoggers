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
  - Puck: approve only after the user explicitly says to approve this gate.
- **Request Iteration:**
  - PowerShell: `.\lab\clanker.ps1 reject -Game {{GAME_SLUG}} -Gate {{GATE_STAGE}} -Notes "<what to fix>"`
  - Puck: record the user's requested changes and keep the gate open until they approve it.
