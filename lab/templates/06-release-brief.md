# 06 — Release Brief: {{GAME_NAME}}

> **Stage:** Release (Human Gate Required)  
> **Lead Pillars:** QA, Release & Learning, Production & Operations  
> **Support Pillars:** Direction & Product, Art & Content Production

## 1. Release Candidate Summary
- **Version:** `v0.1.0`
- **Target Channels:** Android (APK/AAB), Web (HTML5)
- **What's New (Player-Facing Changelog):**

## 2. Store Listing & Marketing Assets Checklist
- [ ] Short & full descriptions aligned to Direction & Product hook
- [ ] Portrait gameplay screenshots (3-5 crisp moments)
- [ ] App icon & feature graphic

## 3. Monitoring & Rollback Plan
- **Key Launch Metrics:** Crash-free rate, Day-1 return, median session length, restart rate
- **Prod Incident Routing:** Drop critical bugs into `lab/inbox/` as `prod-incident` to trigger immediate `dev-tools` hotfix loop
- **Rollback Strategy:** Revert to previous tagged build / disable broken feature flag

## 4. Human Release Sign-Off
- Pending approval via `clanker approve --game {{GAME_SLUG}} --gate release`
