# Authentication flow

1. A client calls a protected path without a token.
2. The server answers `401` with `WWW-Authenticate: Bearer resource_metadata="…"` (RFC 9728) and an
   RFC 9457 problem body of type `unauthenticated`.
3. The client reads `/.well-known/oauth-protected-resource/<path>`, finds the authorization server, and
   reads `/.well-known/oauth-authorization-server` (RFC 8414; `issuer` must equal the origin).
4. The client obtains a token and repeats the call with `Authorization: Bearer …`.

Covered by `auth_token_lifecycle` and the `WK-OAUTH-*` conformance checks.
