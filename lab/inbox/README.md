# Lab Signal Inbox

Drop external (**outside**) and internal (**inside**) signals here — or create them via the auto-prompter CLI — so pillar agents react automatically like a real studio team.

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

**Python (Linux / macOS / CI / External Scheduler):**
```bash
python3 lab/clanker.py signal --game hex-turf --type market --severity normal --title "Short-session territory games rising" --summary "3-minute tactical hex games are trending in casual strategy charts."
```
