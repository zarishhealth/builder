# Sync flow

Device and server (or two servers) converge through sync sessions (BLUEPRINT 8.3 and 13).

```mermaid
sequenceDiagram
  participant D as Device
  participant S as Server
  D->>S: POST /api/v1/sync-sessions
  S-->>D: 201 syncSessionId
  D->>S: POST …/changes (Protobuf, Idempotency-Key)
  S-->>D: 2xx (a replay with the same key answers the same)
  D->>S: GET …/changes?page_token=
  S-->>D: changes since cursor
  D->>S: POST …/completion
  Note over S: Overlapping clinical edits go to /api/v1/sync-conflicts, never last-writer-wins
```

Covered by `lan_sync`, `offline_reconnect` and `conflict_review_queue`.
