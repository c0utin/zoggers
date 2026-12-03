# Lab Signal Inbox

Drop external (**outside**) and internal (**inside**) signals here, or ask Puck to record them, so the next scheduled or requested Game Lab run can route them to the right pillar.

## Signal Types

- `prod-incident` — Live crash, broken build, regression, or gameplay blocker. **Preempts normal stage work** and routes immediately to `dev-tools` → `qa-release-learning`.
- `market` — Competitor launch, genre trend, monetization shift, or store chart signal. Routes to `research-validation` → `direction-product`.
- `player-feedback` — Store review, Discord/Reddit thread, or playtester note. Routes to `qa-release-learning` / `game-design`.
- `feature-idea` — New mechanic, event mode, or polish proposal. Routes to `direction-product` / `creativity-concepting`.

## Adding a Signal

**PowerShell (Windows):**
```powershell
.\lab\clanker.ps1 signal -Game hex-turf -Type prod-incident -Severity critical -Title "Touch drag stalls on edge hex" -Summary "Players report drag release near right viewport margin leaves tile highlighted."
```

For other systems, add a JSON signal to this folder or ask Puck to record it in the selected game's backlog/state. Puck checks production incidents before routine work.
