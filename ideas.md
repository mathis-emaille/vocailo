# Idées pour plus tard

## Bot Discord d'enregistrement (façon Craig)
- Un bot rejoint le salon vocal et reçoit **une piste Opus par participant** (avec son pseudo).
- Avantages : diarisation exacte et gratuite (aucune IA de diarisation), voix superposées bien gérées, audio non mixé, visible par tous (consentement), fonctionne sans le PC de l'utilisateur.
- Limites : serveurs Discord uniquement (pas les MP/groupes), bot à héberger, doit gérer le chiffrement E2EE **DAVE** (vérifier `@discordjs/voice` / `songbird`).
- Hébergement envisagé : serveur Linux (RX 6900 XT, 32 Go RAM), à côté du backend de transcription.
- Intégration possible : l'app desktop sert de dashboard (start/stop, sessions, téléchargements).
