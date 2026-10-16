# Containers and trust boundaries

| Container | Runs where | Trusts | Does not do |
| --- | --- | --- | --- |
| `app` (Tauri) | Clinic device | Its own site server over LAN | Talk to the internet directly with patient data |
| `zarish-server` | Site server | Local users via its embedded issuer | Accept unauthenticated clinical reads |
| MCP servers | Site server, loopback or LAN | Tokens validated by `zarish-auth` | Write clinical data unless a tool says so |
| Central PostgreSQL (optional) | Headquarters | Authenticated site servers | Hold keys for site data at rest |
| GitHub Pages | github.io | Nobody (public, static) | Serve PHI or set response headers |

Boundaries to test in `zarish-e2e`: anonymous requests are rejected with an RFC 9728 challenge,
MCP tools are read-only by default, personal data never appears in a URL.
