# Ideas for later

## Discord recording bot (Craig style)
- A bot joins the voice channel and receives **one Opus track per participant** (with their username).
- Pros: exact and free diarization (no diarization AI), overlapping voices handled well, unmixed audio, visible to everyone (consent), works without the user's PC.
- Limits: Discord servers only (not DMs/groups), bot must be hosted, must handle **DAVE** E2EE encryption (check `@discordjs/voice` / `songbird`).
- Planned hosting: Linux server (RX 6900 XT, 32 GB RAM), next to the transcription backend.
- Possible integration: the desktop app acts as a dashboard (start/stop, sessions, downloads).
