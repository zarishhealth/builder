# System context

Views are maintained as Mermaid sources in `diagrams/`. Decisions and their reasons are ADRs in the
`docs` repository (`docs/architecture/adr/`); this folder only draws the system.

```mermaid
flowchart LR
  staff[Clinic staff] --> app[app: Tauri shell]
  app --> server[zarish-server<br/>Axum, SQLite]
  server -->|/fhir| fhir[(FHIR resources)]
  server -->|/api/v1| api[Native API]
  server -->|/mcp| mcp[MCP servers]
  server <-->|sync| peer[Other site servers]
  server -->|optional| hq[(Central PostgreSQL)]
  ig[fhir repo: Implementation Guide<br/>github.io] -. canonical URLs .-> server
  docs[docs repo<br/>github.io] -. problem types .-> server
```

Static documents (Implementation Guide, problem-type pages, OpenAPI files, `security.txt`) live on
`https://zarishhealth.github.io/`. Everything that needs headers or state (OAuth metadata, FHIR, MCP,
the native API) is served by `zarish-server` at `{API_ORIGIN}`.
