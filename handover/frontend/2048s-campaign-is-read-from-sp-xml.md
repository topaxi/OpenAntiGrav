---
status: ready-to-wire
titles: [2048]
updated: 2026-12-25
summary: "2048 event card: unlock page, personal record row and slide-in not drawn; elimination end test and MP.xml unread"
---

# 2048 campaign: what the event card and `SP.xml` still leave

`SP.xml` (events, objectives, unlock graph, XP rank gate, craft rules) is read and wired:
[2048-campaign.md](../../docs/formats/2048-campaign.md). The card is
`oag_ui::frontend::event_card`, evidence in
[campaign-event-card.md](../../docs/ghidra/functions/vita-2048-eu-v104/campaign-event-card.md) and
[weapon-callout.md](../../docs/ghidra/functions/vita-2048-eu-v104/weapon-callout.md). Capture a card
with `--until card:N:EVENT NAME` (unlocked events only).

## Open

In order of player impact.

- **Page kind `3`, the unlock page, is not drawn** (`CampaignEventCard_DrawUnlockPage_q`,
  `0x81052810`). `ShipModelData_PostLoad` (`0x812d1808`) writes `event+0x7c` with the craft whose
  `m_pCampaignUnlock` names the event, so it is reachable on the eight events that open a craft.
- **The leaderboard's personal record row is not drawn.** `oag_records::Store` keeps only the medal
  for a campaign event, so it needs a per-event result store.
- **The card's slide-in and fade are not drawn.**
- **Two values are chosen:** the forced craft's scale (0.7) on the objective page's glyph row
  (`event_card/objective.rs`) and the trophy heading's fit width 320 (`event_card/trophy.rs`).
- **Page order and weapon callout placement are unverified on a live frame.** The only card
  reference is `data/reference/2048-frontend/14-campaign-map-event-card-unity-square.png`; none
  shows weapons, a trophy event or a passed event.
- **A thin vertical line at the left edge of the callout icons** appears in our captures. Unchecked:
  texture content or sampling.
- **Elimination's end test is unread.** Our race ends on the elite score, chosen
  (`elimination_score_target`; 2048-campaign.md, "The objective law").
- **`Data\xml\MP.xml`'s season and level schema is unread** beyond its field census.
