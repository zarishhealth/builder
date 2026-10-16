# builder — Deep-Dive Inventory & Feature Plan

**Date:** 2026-10-16 (UTC)
**Repo:** `zarishhealth/builder` — `https://github.com/zarishhealth/builder`
**Scope:** every file in `/home/ariful/builder` (103 files, excl. `.git`), git local/remote state, `gh` config.
**Method:** full tree walk + per-file reads (4 parallel agents), `git status/diff/log/ls-remote`, `gh repo view/variable/secret/run/pr/release`, `cargo metadata` attempt (toolchain absent — see §7).
**One-line verdict:** strong skeleton with real logic in 3 Rust crates (~5.5k lines), but **only `README.md` is tracked remotely — 102 files exist only locally, CI has never run, and the server image the stack tests against does not exist yet.**

---

## 1. Git + GitHub status (verified 2026-10-16)

### 1.1 Local

| Item | Value |
|---|---|
| Branch | `* main 693ebf6 [origin/main] Update README.md` |
| Log (all) | `693ebf6 Update README.md`, `4a94c7a Initial commit` (both 2026-10-14, `Mohammad Ariful ISLAM <code.and.brain@gmail.com>`) |
| Tags | none (`git tag` empty) |
| Stash | empty |
| `.git/config` | `remote origin = https://github.com/zarishhealth/builder.git`, `branch.main.merge=refs/heads/main`, user `arwazarish <zarishsphere@gmail.com>` |
| `git diff --stat` | `README.md | 16 ++++------------` only tracked modification |
| `git diff README.md` | +`Renamed from ZarishHealth-builder` row; Licence `Apache-2.0 (code), CC-BY-4.0 (docs)` → `Apache-2.0 for all files`; skeleton `v1-4-0` → `v<major>-<minor>-<patch>`; `LICENSES/ Apache-2.0+CC-BY-4.0` → `Apache-2.0 only`; deletes `Made with ❤️` footer |
| `git status -sb` | `## main...origin/main`, `M README.md`, `??` on 27 top-level paths (see 1.3) |

### 1.2 Remote (`gh repo view` JSON, redacted)

```json
{"nameWithOwner":"zarishhealth/builder","url":"https://github.com/zarishhealth/builder",
"visibility":"PRIVATE","isPrivate":true,"defaultBranchRef":{"name":"main"},
"description":"Build, conformance and release-evidence workspace of the ZarishHealth organization.",
"hasIssuesEnabled":true,"hasProjectsEnabled":true,"hasWikiEnabled":false,
"createdAt":"2026-10-14T17:47:03Z","pushedAt":"2026-10-14T17:50:00Z"}
```

Extended API: `has_pages:false, has_discussions:false, archived:false, fork:0/star:0/watchers:0, topics:[], license:null, languages:[]`, merges `squash+merge+rebase:true, auto_merge:false, delete_branch_on_merge:false`, `allow_forking:true`.
`git ls-remote origin`: only `HEAD` + `refs/heads/main` at `693ebf6`. `rev-list HEAD...origin/main = 0 0` — tracked history in sync.
`gh variable list` / `gh secret list` / `gh run list` / `gh pr list` / `gh release list`: **all empty (0)**. Actions permissions: `enabled:true, allowed_actions:all, sha_pinning_required:false`.

### 1.3 The critical fact: 1 tracked file vs 102 local-only files

`git ls-files` = **1 file** (`README.md`). `git status --porcelain -uall` = **103 lines** (1×M + 102×?? expanded).
Untracked top-levels: `.editorconfig, .github/, .gitignore, AGENTS.md, BLUEPRINT.md, CHANGELOG.md, CODEOWNERS, CONTRIBUTING.md, Cargo.lock, Cargo.toml, LICENSE, LICENSES/, REUSE.toml, SECURITY.md, architecture/, clippy.toml, compose/, crates/, deny.toml, docs/, fixtures/, policies/, releases/, rust-toolchain.toml, rustfmt.toml, scripts/`.
Meaning: **the entire workspace — 3 crates, 6 workflows, policies, fixtures, scripts, docs — is unpushed, unreviewed, untested in CI.** Next push is a very large first content push.

### 1.4 Local `gh` auth

`gh auth status`: active `arwazarish` scopes `gist, read:org, repo` (**no `workflow`**); inactive `hpmbgd` has `gist, read:org, repo, workflow`. `~/.config/gh/hosts.yml` holds both, `git_protocol:https`. **Pushing `.github/workflows/*` with the active account may fail with 403 — switch to `hpmbgd` or re-auth with `workflow` scope first.**

### 1.5 Branch protection: impossible on current plan

`branches/main: {protected:false}`. `branches/main/protection` and `rulesets` → `403 "Upgrade to GitHub Pro or make this repository public to enable this feature."` Mitigation until upgrade: CODEOWNERS + required PR reviews by convention, `delete_branch_on_merge:false` → set true manually, enforce `cargo fmt/clippy/test` via `ci.yml` status checks once pushed.

---

## 2. Complete file inventory — what each file says / has

Total: **103 files** (`find . -path ./.git -prune -o -type f -print | wc -l`), **752K** (excl. `.git`). No `target/` committed (`/target` ignored).

### 2.1 Root docs & meta (17 files)

| File | Says / has | Well | Not well |
|---|---|---|---|
| `README.md` (270 lines) | Entry point: "checks other repos, ships no product code"; metadata table (rename, Rust 2024, Apache-2.0, synthetic-only, BLUEPRINT v2.0.0 §6); responsibilities 1–5 + non-goals; full skeleton tree; naming table; evidence files; quickstart (`bootstrap.sh`, naming-lint, conformance, e2e); CI table + SHA-pinned Actions note; "Skeleton only" status | Best orientation doc; scope honesty; stable-URL rationale | Duplicates BLUEPRINT §6 tree (drift risk); references aspirational files; no badges/MSRV/`reuse lint`; licence contradicts BLUEPRINT §15 mixed licensing |
| `BLUEPRINT.md` (804 lines, v2.0.0 2026-10-14, proposal) | Org-normative: D1–D8 (Axum 0.8/Tokio/SQLx, Tauri v2, local-first, ~14 repos, `/fhir`-only clinical, RFC9457, UUIDv7, kebab); no-domain model; standards table (RFC 3986/9110/8615/9116/8414/9728/9727/9457/9562, OpenAPI 3.1, FHIR R5→R6, MCP 2026-07-28, SemVer/Conventional/SPDX); §4 naming (repos ≤30ch, branches `feat/<issue>-<slug>`, tags `v<semver>`, dirs ≤5, files/Rust/URLs/IDs, closed exceptions); §5 14-repo catalog + teams; §6 per-repo layouts; §7–11 API/FHIR/MCP/well-known/`security.txt Expires 2027-10-14`; §12–16 OAuth/PKCE/sync/conflict/security/REUSE/CI; §17 migration; §18 roadmap; §19 open questions | Exceptionally thorough, self-aware, actionable exit tests | Local copy vs AGENTS.md "truth is in `docs` repo" — no sync pointer; proposal status but enforced as governing; 800+ lines per-repo copy |
| `AGENTS.md` (15 lines) | Check-only; change order blueprint→policies→code in one PR; `cargo test --workspace`; strict clippy, no unwrap/expect outside tests; synthetic-only; kebab/snake/`zarish-<domain>`; `ZARISH_API_ORIGIN`; releases append-only | Terse, unambiguous | Contradicts local BLUEPRINT; env name vs `{API_ORIGIN}` inconsistency; omits fmt/deny |
| `CONTRIBUTING.md` (30 lines) | Defers to org `.github`; setup `clone + bootstrap.sh`; pre-PR `fmt --check, clippy --locked -D warnings, test --locked, check-fixtures.sh`; branches `feat/fix/docs/chore/refactor/test`; Conventional Commits; rule = policy+fail/pass test+`adding-a-rule.md` table; scenario = `adding-a-scenario.md`, synthetic, offline; vulns via SECURITY.md | Concrete checklist, rule+test+docs atomicity | Assumes org `.github`/scripts/docs exist; no deny/audit/reuse/signed-commit/review-count |
| `SECURITY.md` (12 lines) | Private advisory form only (no email domain); no-PHI/no-secrets by design; supported = latest `main` | Correct per BLUEPRINT §14.8 | No SLA, scope table, scanning/push-protection mention |
| `CHANGELOG.md` (16 lines) | Keep-a-Changelog + SemVer; `[Unreleased] Added`: naming-lint (text/JSON/SARIF), conformance (security.txt/catalog/OAuth/SMART/MCP/FHIR/problems/headers/ids/OpenAPI), e2e (6 scenarios), workflows/scripts/compose/architecture/evidence template | Correct format | No versions/dates; aspirational; no `0.1.0` baseline |
| `Cargo.toml` (47) | Workspace `resolver=3, members=["crates/*"]`, `0.1.0/edition2024/rust-version1.97/Apache-2.0/publish=false`; deps anyhow/clap+derive+env/globset/regex/serde+derive/serde_json/serde_yaml_ng/tempfile/thiserror/time+parsing/toml/ureq/url/walkdir + path deps; lints `unsafe=forbid, unwrap/expect/dbg/todo=warn`; release `lto thin, codegen-units 1, strip` | Modern, non-product `publish=false`, shared lints | Glob members; `zarish-e2e` missing from `[workspace.dependencies]`; strictness via CLI flag not manifest |
| `Cargo.lock` (136 pkgs, v4) | Members `zarish-conformance/e2e/naming-lint 0.1.0`; direct `clap 4.6.7, regex 1.13.1, serde 1.0.229, ureq 3.4.2, url 2.5.8…`; transitive `rustls 0.23.46, icu 2.3.x, http 1.5.0…` | Committed, consistent | Dupes (`getrandom 0.2/0.4, windows-sys 0.52/0.61`) — expected, noisy |
| `rust-toolchain.toml` (4) | `channel 1.97.0 + rustfmt/clippy, minimal` | Exact pin, matches MSRV | Patch-pinned, manual Dependabot |
| `rustfmt.toml` (2) | `edition 2024, max_width 120` | Matches workspace, room for spec strings | No import/comment tuning |
| `clippy.toml` (3) | `msrv 1.97, allow-expect/unwrap-in-tests true` | Consistent, test-ergonomic | Minimal, CLI-dependent strictness |
| `deny.toml` (34) | `advisories yanked=deny; licenses allow Apache/MIT/BSD/ISC/MPL/Unicode/Zlib/CDLA, conf 0.9; bans wildcards=deny, multi-versions=warn; sources unknown=deny, crates.io only` | Explicit allowlist | Omits `0BSD/MIT-0`; no exceptions/clarify; multi-version warn-only |
| `REUSE.toml` (7) | `v1, ** → 2026 ZarishHealth maintainers, Apache-2.0` | Valid, matches LICENSE | Contradicts BLUEPRINT §15 (docs CC-BY, brand MIT); no overrides |
| `CODEOWNERS` (6) | `* → maintainers; /crates → +core-rust; /policies → maintainers; /releases → release; /.github/workflows → +release` | Dual-review on crates/workflows/evidence | Teams may not exist; no fixtures/architecture/compose/docs entries |
| `LICENSE` (202) | Standard Apache-2.0 + placeholder `Copyright [yyyy] [name]` | Canonical | Placeholder never filled; single-licence vs §15 |
| `.editorconfig` (15) | `root, utf-8/lf/final-newline/trim, 2-space (4 rs, keep md trailing)` | LF+UTF-8, Rust/Markdown aware | No max-length/shell sections |
| `.gitignore` (7) | `/target, *.log, conformance-report.json, .env*, !compose/env.example, .DS_Store` | Correct anchors, keeps example | Missing IDE/bk/coverage/`releases` staging guard |

### 2.2 `crates/zarish-conformance` (19 files, ~2.1k lines) — live HTTP checker

CLI `--base-url ($ZARISH_API_ORIGIN) --fhir-base --mcp-path --mcp-card-path --timeout --format --output --deny-warnings`, exit 0/1/2. `run_all()`: 6 well-known + FHIR + MCP + 404 problem probe.

| File | Has | Assessment |
|---|---|---|
| `Cargo.toml` | clap/regex/serde/json/thiserror/time/ureq/url + `zarish-naming-lint` | Clean reuse for OpenAPI URL rules; empty dev-deps |
| `lib.rs` (126) | `Target` defaults (`/fhir`, `/mcp`, card `DEFAULT_PATH`, `protected_resource=/mcp`, problem prefix, probe `/api/v1/conformance-probe-does-not-exist`); `allow_http()=starts_with("http://")`; `run_all` | `allow_http` too broad (any http host, should be loopback-only); probe `personal_data=false` correct |
| `main.rs` (81) | Thin CLI; `protected_resource_path = mcp_path` | Sensible RFC9728 coupling |
| `finding.rs` (120) | `Status Pass/Warn/Fail/Skip`, `from_problems`, `count/failed/to_text` | `"FAIL"` vs lowercase others — cosmetic |
| `http.rs` (355) | `Request/Response` (lowercased headers, media-type/param helpers), `LiveHttp` (`http_status_as_error false, max_redirects 0`, GET/HEAD/DELETE/OPTIONS + POST/PUT/PATCH, `read_to_vec`, lossy header decode), real `TcpListener` tests | Strongest module; `json()` dup Content-Type minor |
| `testing.rs` (41) | `MockHttp HashMap<(method,path),Response>` exact-match | Adequate; no query/header/body/sequence matching |
| `headers.rs` (198) | `parse_sf_date (@-required), parse_http_date, check_deprecation (Sunset<Deprecation→Fail, missing rel→Warn), check_security_headers (nosniff always, no-store iff personal), check_cors_not_wildcard` | Sound; empty=not-applicable convention must be known |
| `identifiers.rs` (193) | 6 `OnceLock` regexes (UUIDv7 strict, UUID-any, email, `+`/`%2B` phone, 8-digit, ISO-date); `personal_data_in_uri` (strip fragment, blank UUIDs first, path email→phone→digits→date, query denylist+heuristics); `non_uuid_v7_ids/walk` | Good FP avoidance; percent-encoding beyond `%40` not decoded; query ISO-date heuristic subtle but tested |
| `openapi.rs` (95) | `check_document` (3.1.x, `info.version`, delegate URL rules, Error→Fail/Warning→Warn `OPENAPI-URL`); `missing_routes` exact-match | Template-blind (`/sites/{id}` vs `/sites/abc` never equal); never called by `run_all` (dead without wiring) |
| `fhir_capability.rs` (112) | `validate_body` (R5 `5.0.x`, `format∋json`, `rest.mode==server`, `status`); `check` (`GET {base}/metadata`, `application/fhir+json`, `;fhirVersion` tolerated) | Minimal R5 gate, correct leniency |
| `mcp_protocol.rs` (212) | `is_valid_tool_name [A-Za-z0-9_.-]{1,128}`; `call` (Accept json+SSE, `Mcp-Method`); `check` (discover 200, `Mcp-Session-Id→MCP-STATELESS Fail`, tools/list 400-without-header, `check_tools_list`); empty tools passes | Early-return loses signal; empty-list pass debatable |
| `problem_details.rs` (210) | 10 `KNOWN_SLUGS`; `validate` (status, `application/problem+json`, type-prefix, unknown-slug Warn, title, status==HTTP, instance heuristic, `errors[].pointer /`, detail/errors PII scan, 401 WWW-Auth, 429 Retry-After) | Thorough (7 tests); `instance` check weak (any `:` passes); prose 8-digit FP possible |
| `well_known/mod.rs` (67) | `fetch_json` (200-only, allowlist, parse→findings); `check_endpoint` (absolute, https unless allow, no fragment) | Correct sharing |
| `security_txt.rs` (188) | RFC9116 `validate` (Contact, exactly-one future Expires ≤366d else Warn, ≤1 Preferred-Languages, Canonical https, PGP-tolerant); `text/plain; charset=utf-8` gate; blueprint template test | Best-tested WK module |
| `api_catalog.rs` (169) | RFC9727 Linkset (`linkset[]`, anchor, service-desc/doc, ≥1 described; HEAD `rel=api-catalog` else Warn) | Solid |
| `oauth_server_metadata.rs` (152) | RFC8414 (issuer==origin, token/auth required, jwks/reg/revoke optional, response_types non-empty, PKCE S256 required, `plain→Warn`, DCR→Warn, implicit/password→Fail) | Good |
| `oauth_protected_resource.rs` (159) | RFC9728 (`metadata_path`, resource exact, auth_servers ≥1, bearer_methods query→Fail/body→Warn/missing→Warn, scopes missing→Warn) | Full-branch tests |
| `smart_configuration.rs` (138) | grant_types+token required, auth iff code, capabilities required, S256 (plain→Fail — stricter than AS module), issuer/jwks iff openid, no permission-*→Warn | Severity inconsistency intentional per SMART |
| `mcp_discovery.rs` (99) | `DEFAULT_PATH /.well-known/mcp/server-card.json`; name+url required; 404→Skip, else Fail | Minimal by design (not standardised) |

### 2.3 `crates/zarish-e2e` (10 files, ~550 lines) — scenario runner, lib-only

| File | Has | Assessment |
|---|---|---|
| `Cargo.toml` / `lib.rs` (11) | `serde_json/thiserror/conformance` | No binary — can't `cargo run` scenarios |
| `harness.rs` (69) | `Context{http, token}` (Debug redacts token), `from_env ($ZARISH_API_ORIGIN, $ZARISH_E2E_TOKEN, 15s)`, `send/send_anonymous`, `fixture (CARGO_MANIFEST_DIR/../../fixtures)` | No origin validation; layout-coupled |
| `scenarios/mod.rs` (60) | 6 catalogued, `location_id` UUIDv7 check | Good reuse |
| `auth_token_lifecycle.rs` (103) | `GET /api/v1/sites`: anon→401+`WWW-Authenticate Bearer resource_metadata` (`E2E-AUTH-CHALLENGE`), bad→401, valid→200 else Skip | Name overpromises (no refresh/expiry) |
| `patient_registration.rs` (104) | `POST /fhir/Patient` + `Idempotency-Key e2e-patient-registration-001` → 201+Location UUIDv7+ETag+PII-free; GET Location; POST `_search` urlencoded | Fixed key collides on rerun; `split_once("/fhir/")` brittle on absolute URLs |
| `lan_sync.rs` (87) | `open_session` (`POST /sync-sessions {}`, 201+UUIDv7) → POST changes (empty protobuf) → GET changes → POST completion | Empty-body upload only; never real payload |
| `offline_reconnect.rs` (41) | Same batch ×2, identical status+body (`E2E-RECONNECT-REPLAY`) | Byte-compare flakes on timestamps |
| `conflict_review_queue.rs` (48) | `GET /sync-conflicts` + `PATCH` unknown UUID `…7000-8000…` + `If-Match` → 404 | No positive resolve (justified, mutates state) |
| `mcp_read_only_access.rs` (49) | tools/list + `Mcp-Method`, reuse `check_tools_list`, require `readOnlyHint==true` | Strict, good reuse |
| `tests/scenarios.rs` (151) | 7 scripted MockHttp + kebab-unique + live-gate (`Skip` w/o env, Fail on Fail) | `offline_reconnect` test trivially passes (same 202); patient UUID valid v7 ✓ |

### 2.4 `crates/zarish-naming-lint` (12 files, ~1.7k lines) — policy linter, lib+bin

`check --repo --name --config --format --output --git-refs --deny-warnings`, `rules`, `list-repositories`. Outputs text/JSON/SARIF.

| File | Has | Assessment |
|---|---|---|
| `config.rs` (281) | `NamingFile` (7 sections, deny-unknown), `Exceptions` (7 lists), `include_str!(policies/…)` builtins, `Compiled` (17 regex + 2 globsets + 4 sets), stem allowlist | Build-path coupled; thin negative tests |
| `lib.rs` (194) | `lint_repository` (name→WalkDir sorted→dir/file→collision→license→Cargo→toolchain→OpenAPI→git refs→sort); parse failures → `NL-CFG-001` warning (lenient) | Skipped files counted but not violated (harmless inconsistency); `ignore_dirs` only prune |
| `report.rs` (254) | `Severity/Error`, `Violation{rule,path,message,hint}`, `RULES` 27 entries (REPO 5, REF 2, DIR 2, FILE 7, LIC 1, URL 7, RUST 6, CFG 1), SARIF 2.1.0 | SARIF levels correct; stable IDs |
| `main.rs` (145) | Subcommands, multi-repo `\n` join, exit 0/1/2 | No name validation in `list-repositories` |
| `rules/repository.rs` (104) | NL-REPO-001 pattern, -002 len, -003 forbidden (split `-`, fold case), -004 org-prefix, -005 distro | Exceptions bypass all |
| `rules/branch_and_tag.rs` (140) | Branch any-regex or `dependabot//renovate/` prefix; tag semver/`crate-v`; `for-each-ref`, skip `origin/HEAD`, silent fail | Prefix-only bot bypass unchecked; silent git failure |
| `rules/directory.rs` (93) | NL-DIR-001 kebab unless skipped, `src/`-subtree snake allowed, exempt-dirs; -002 depth>max Warn | `contains("src")` over-broad (`docs/src/Foo_Bar` passes) |
| `rules/file.rs` (269) | `.rs→snake, .proto, .sql-in-migrations timestamp, .md-in-adr NNNN-kebab, translation early-accept, dotfiles, kebab; NL-FILE-007 collisions; NL-LIC-001 >1 LICENSE error` | **Zero-LICENSE not flagged** (gap); SQL-outside-migrations = normal (documented) |
| `rules/rust_package.rs` (149) | Virtual skip; NL-RUST-001 pattern, -002 suffix, -003 dir-mismatch Warn, edition/rust-version Warn; `edition.workspace` silently accepted | Inherited edition gap intentional but lenient |
| `rules/url_segment.rs` (300) | `/`-start, exempt bypass, trailing-slash -002, `{param}` camelCase, literal kebab, `.`→-003, verb→-004 Warn, PII→-007, depth>max -006 Warn; query snake+PII; OpenAPI `$ref` local-only | Largest, highest quality; `openapi.json→-003` known intentional |
| `tests/repository_checks.rs` (156) | 6 tempdir integration (well-named, drafts matrix ≥8 errors, collisions/skips, OpenAPI yaml, toolchain Warn, missing-dir, real-git) | Strong e2e coverage |

### 2.5 Policies / scripts / compose / docs / architecture / fixtures / releases / GitHub (46 files)

**Policies:** `naming.toml` (84, machine §4: repo/branch/tag/file/rust/url + `version=1`, `translation (?P<base>)` non-portable, magic 30/5/2); `repositories.toml` (24, 13 repos + commented optionals, hardcoded org); `allowed-exceptions.toml` (47, categorized, `NOTE` admits `tool_files` drift from BLUEPRINT §4.9, broad `LICENSES/**`/`input/**` skips, `node_modules` dup).

**Scripts (all `set -eu`, all executable gaps noted):** `bootstrap.sh` (19, cargo/rustup/git check + `build --locked`; no docker/jq/gh/shellcheck); `check-fixtures.sh` (24, `*.json` only, `for $(find)` splits on spaces, `"synthetic"` substring + email/phone/digit heuristics, misses yaml/csv/coords); `collect-evidence.sh` (67, `gh release download` + commit SHA, `SHA256SUMS` excl. evidence, `*.cdx→sbom`, `*.intoto→provenance`, `evidence.md Approved by pending`, `test-report pending`; append-only guard, `mktemp+trap`; no sig verification, GNU `xargs -r`, trusts tag→commit); `evidence-dir-name.sh` (13, lowercase + `./+→-`; no validation, `--` collapse, `_`/`:` handling); `run-conformance.sh` (14, dual JSON+text, preserves exit; no token/mcp-card passthrough, `|| true` masks second run); `verify-evidence.sh` (42, non-empty + SHA regex + CycloneDX `bomFormat` + `jq` JSON; **shape-only**, no hash/date/field/cross-check, requires jq unchecked).

**Compose:** `compose.yaml` (27, `zarish-builder/server ${ZARISH_SERVER_IMAGE:?}`, `127.0.0.1:8080`, `ZARISH_LISTEN/DATA_DIR/PUBLIC_ORIGIN/ISSUER_MODE=embedded`, `zarish health --readyz` healthcheck — comment admits assumption); `compose.postgres.yaml` (27, `postgres:17`, `POSTGRES_DB/USER=zarish`, password `:?`, `pg_isready`, `depends_on healthy`, `DATABASE_URL` with password in URL); `env.example` (5, IMAGE/ORIGIN/TOKEN/PASSWORD; omits LISTEN/DATA_DIR/ISSUER/DATABASE_URL, no scope guidance). Base-vs-overlay split good; **image doesn't exist → stack + conformance/e2e workflows are no-ops**; no restart/limits/logging/networks; PG major-pin only.

**Docs:** `adding-a-rule.md` (13, 6-step blueprint→toml→`rules/<topic>.rs`+`RULES`→unit→integration→self-lint, stable IDs); `adding-a-scenario.md` (11, snake file, `run→Vec<Finding>`, kebab register, synthetic, `E2E-` IDs, MockHttp, skip-never-fail, hermetic); `release-evidence.md` (18, dispatch→collect→verify→PR, `release` fills Approved+report, never-edit; admits **no crypto verification**); `running-locally.md` (47, tools, CLIs + exits 0/1/2, `cp env.example .env.local`, MCP 404→skip; stack unrunnable, skip can mask coverage).

**Architecture:** `context.md` + `context.mmd` (static github.io vs stateful `{API_ORIGIN}`, inline mermaid duplicates source); `containers.md` + `containers.mmd` (best file — trust boundaries mapped to e2e probes, but no check-ID mapping); `auth-flow.md/mmd` (RFC9728 401→protected-resource→AS, linked to `auth_token_lifecycle`/`WK-OAUTH-*`, terse, mmd hardcodes `/api/v1/sites`); `sync-flow.md/mmd` (sessions→changes Protobuf+Idempotency→page_token→completion, never-last-writer-wins, linked to 3 scenarios; mmd drops Protobuf/Idempotency/conflict note). ADRs live in `docs` repo — diagrams without decisions; no md↔mmd sync check.

**Fixtures (3 JSON + README):** `README` (synthetic-only, `meta.tag`/`dataClass`, `synthetic-*`); `fhir/patients/synthetic-patient-001.json` (`tag synthetic`, `synthetic-001`, `Testfamily/Syntheticgiven/other/1990-01-01`); `forms/synthetic-registration-form.json` (`synthetic-registration`); `sync/synthetic-empty-batch.json` (`changes:[]`, zero-bytes Protobuf note). Obviously fake, correctly marked, enforced by lint+script. **Minimal: 1 patient/form/empty batch; no invalid/conflict/paginated; `1990-01-01` plausible-looking; no non-JSON.**

**Releases:** `README` (append-only, `<repo>-<tag>` kebab via script, 5-file table, collect/verify commands); `template/evidence.md` (7-row Repository/Tag/Commit/Published/Collected/Approved/Missing); `test-report.md` (3 bullets, manual links); `SHA256SUMS`; `sbom.cdx.json` (CycloneDX 1.6 skeleton); `provenance.intoto.jsonl` (in-toto v1). Placeholders hand-filled (typo/link-rot risk); verify doesn't cross-check; no real release dirs yet.

**GitHub:** `ISSUE_TEMPLATE/config.yml` + `PULL_REQUEST_TEMPLATE.md` (What/Why/Checks: fmt/clippy/test, rule policy+fixtures, no-PII, Conventional Commits); `ci.yml` (PR+main, `fmt --check/clippy -D/test --locked`, `cargo-deny` unpinned/uncached, `shellcheck+check-fixtures`, concurrency cancel); `naming-lint.yml` (PR+nightly+dispatch, list→matrix `check --repo checkouts/… --git-refs`, `fail-fast false`; double checkout wasteful, `fetch-depth 0` heavy, private-repo PAT question); `conformance.yml` (PR+nightly+dispatch, `if ZARISH_SERVER_IMAGE`, compose up→run→upload report+log→down; **skipped today**, no PG overlay); `e2e.yml` (**schedule+dispatch only, no PR** — nightly-at-best signal, same skip, no artifacts); `release-evidence.yml` (`repository_dispatch release-published` + dispatch, collect→verify→`chore/0-evidence-<dir>`→`gh pr create`; `contents:write+prs:write`; `0` looks like placeholder issue number; no payload validation); `security.yml` (PR+weekly, `cargo-audit` unpinned + `dependency-review`; 3-tool overlap deny/audit/review undocumented; no SBOM here).

---

## 3. What is well

1. **Scope discipline:** check-only, no product code; non-goals explicit; `publish=false`, `unsafe=forbid`.
2. **Real logic, not stubs:** conformance covers 6 well-known + FHIR R5 + MCP + problems + headers + IDs + OpenAPI with `MockHttp` unit tests + live `TcpListener` tests; naming-lint has 27 stable rule IDs + SARIF + tempdir integration; e2e has 6 MockHttp-scripted scenarios with skip-not-fail hermetics.
3. **RFC precision:** 9116/8414/9728/9727/9457/9651 citations, blueprint-template tests, exit-code contracts (0/1/2).
4. **Policy-as-data:** TOML-driven lint, compiled regex/glob, helpful rename hints, `RULES` registry.
5. **Evidence hygiene:** append-only, deterministic dir names, shape verification, synthetic-only enforced twice (lint + script).
6. **Least-privilege CI:** `contents:read` default, secret-minimal e2e, loopback-only compose publish, token-redacting `Debug`.

## 4. What is not well (ranked)

| # | Issue | Impact | Where |
|---|---|---|---|
| 1 | 102/103 files unpushed, CI never run | No backup/review/signal; remote `license:null/languages:[]` | §1.3 |
| 2 | Server image doesn't exist → conformance/e2e are no-ops | Half the value proposition untestable | `compose.yaml:5`, `conformance.yml:12`, `e2e.yml` |
| 3 | No branch protection possible (private/free 403) | `main` unprotected until upgrade/public | §1.5 |
| 4 | Active `gh` token lacks `workflow` scope | Workflow push fails | §1.4 |
| 5 | `allow_http` accepts any `http://` host | Conformance passes insecure remote | `conformance/src/lib.rs:51` |
| 6 | OpenAPI fetch never wired into `run_all`; `missing_routes` template-blind | Dead code + false missing | `openapi.rs:41`, `lib.rs:57` |
| 7 | Zero-LICENSE not flagged; `src`-snake over-broad; skipped counted | Lint holes | `file.rs`, `directory.rs:12`, `lib.rs:106` |
| 8 | Fixed idempotency keys; empty sync upload; byte-compare replay; no e2e binary | Flaky/weak e2e, can't `cargo run` | `patient_registration.rs`, `lan_sync.rs:50`, `offline_reconnect.rs` |
| 9 | `verify-evidence.sh` shape-only; no attestation crypto; `SHA256SUMS` unchecked | Trust gap | `verify-evidence.sh`, `release-evidence.md:17` |
| 10 | BLUEPRINT copy vs `docs` truth; `tool_files` drift; md↔mmd drift; README↔BLUEPRINT tree drift | Process drift, two sources of truth | `AGENTS.md:2`, `allowed-exceptions.toml:47`, `architecture/` |
| 11 | Licence single-Apache vs §15 mixed; `LICENSE` placeholder; `licenseInfo:null` | REUSE/legal signal wrong | `REUSE.toml`, `LICENSE:202` |
| 12 | e2e has no PR trigger; conformance no PG overlay; `cargo-deny/audit` unpinned/uncached; double checkout; `chore/0-evidence` placeholder | Slow/noisy/weak CI | `.github/workflows/` |
| 13 | Fixtures minimal (1+1+1); `check-fixtures.sh` JSON-only, space-splitting | Coverage + robustness | `fixtures/`, `check-fixtures.sh:6` |
| 14 | `collect-evidence.sh` GNU-only `xargs -r`, trusts tag→commit; `env.example` incomplete; PG password in URL; no restart/limits | Portability/ops | `scripts/`, `compose/` |
| 15 | No `cargo` in this env — **verification by execution impossible here**; `cargo metadata` JSON parse failed | Must verify on dev machine/CI | §7 |

---

## 5. Enhancements to become feature-rich (backlog)

### P0 — Land the repo (this week)
- [ ] Re-auth / switch to `workflow`-scoped account (`gh auth switch -h github.com -u hpmbgd` or `gh auth refresh -s workflow`), verify `gh auth status`.
- [ ] Split first push: (a) `git add .editorconfig .gitignore rust-toolchain.toml rustfmt.toml clippy.toml deny.toml REUSE.toml LICENSE LICENSES/ AGENTS.md SECURITY.md CONTRIBUTING.md CODEOWNERS`, commit `chore(repo): bootstrap meta`; (b) `policies/ fixtures/ docs/ architecture/ compose/ scripts/`, commit `feat(policies): …`; (c) `crates/`, commit per crate; (d) `.github/`, commit `ci(github): …`; (e) `BLUEPRINT.md CHANGELOG.md README.md Cargo.*`, commit. Push each as PR if collaborators exist, else direct + tag.
- [ ] Set repo metadata after push: `gh repo edit --add-topic healthcare,infrastructure,rust,conformance,fhir,mcp --homepage ""`, verify `licenseInfo` detects Apache-2.0, `languages` shows Rust.
- [ ] Decide branch protection path: upgrade to Pro / make public (if policy allows) / document CODEOWNERS-only convention + `gh repo edit --delete-branch-on-merge`.

### P1 — Make CI real (next 2 weeks)
- [ ] Pin `cargo-deny`/`cargo-audit` versions + `Swatinem/rust-cache`, replace `cargo install --locked` with `taiki-e/cargo-install-action` or `binstall`; add `reuse lint`, `gitleaks`, `Spectral/Buf/link-check` per BLUEPRINT §16 required checks.
- [ ] Fix `naming-lint.yml` double checkout, use `fetch-depth 1` + `--filter blob:none` or sparse checkout; add `contents:read` PAT fallback doc for private repos.
- [ ] Give `e2e.yml` a `pull_request` trigger (label-gated if costly) + artifact upload parity with conformance; add PG-overlay matrix job (`compose -f compose.yaml -f compose.postgres.yaml`).
- [ ] Rename evidence branch `chore/0-evidence-*` → `chore(<repo>)/evidence-<tag>` or `chore/releases: …` to satisfy intent; add Conventional-Commit lint (`commitlint`).
- [ ] Add `sha_pinning_required:true` once workflows land (currently `false`).

### P2 — Harden the three crates (month 1–2)
**Conformance:** loopback-only `allow_http` (`127.0.0.0/8, ::1` + `localhost`); wire OpenAPI fetch (`GET /openapi.json|/api-docs + Link `service-desc``) into `run_all`; template-aware `missing_routes` (OpenAPI path regex); redirect-chain + HSTS + TLS-expiry checks; strengthen `instance` URI validation; FHIR search + identifier-rules; MCP full method coverage (`resources/prompts`, pagination, `progress`); query/header/body-aware `MockHttp`.
**Naming-lint:** flag zero-LICENSE (`NL-LIC-002`); narrow `src/` exception to Rust roots (`Cargo.toml` ancestor); exclude skipped from `checked_files` or document; OpenAPI request/response schema naming; `allowed_prefixes` regex (not pure prefix); warn on `read_git_refs` failure with `--strict-refs`; parallel `WalkDir` (`rayon`/`ignore` crate); break `include_str!` coupling (resolve from `--config` dir).
**E2E:** add `src/main.rs` runner (`list`/`run --scenario --json`); UUIDv7-suffixed idempotency keys per run; real (synthetic) protobuf payload + empty-batch case; lenient replay compare (canonical JSON / ignore timestamps); token-refresh/expiry + pagination + negative FHIR + concurrency scenarios; `Send+Sync` Http, parallel runs, per-scenario timeouts/retries.

### P3 — Evidence, fixtures, docs, compose (month 2–3)
- [ ] Crypto verification: `cosign`/`sigstore` attestations, `gh attestation verify`, cross-check `SHA256SUMS` vs downloaded assets, validate `evidence.md` required fields + RFC3339 dates; generate `test-report.md` from CI run IDs instead of hand-filled links.
- [ ] Fixtures: invalid/conflict/paginated/Unicode/edge patients, multi-form, non-empty sync batches, binary (protobuf) fixtures; extend `check-fixtures.sh` to yaml/csv, fix word-splitting (`find -print0`), verify `meta.tag`/`dataClass` placement not substring.
- [ ] Licensing: fill `LICENSE` copyright, add `LICENSES/CC-BY-4.0.txt + MIT.txt`, per-path `REUSE.toml` overrides (code Apache, docs CC-BY, brand MIT) to match BLUEPRINT §15; run `reuse lint` in CI.
- [ ] Compose: `restart: unless-stopped`, resource limits, logging, dedicated network; pin `postgres:17.x`; secret-file for DB password (not URL interpolation); document all env vars + `E2E_TOKEN` scopes in `env.example`; `healthcheck` fallback (`wget/curl /livez`) until `zarish health` exists.
- [ ] Architecture: single-source mermaid (include, not duplicate), md↔mmd consistency check in CI, check-ID mapping table (boundary → `WK-*/E2E-*`), ADRs pointer with deep links to `docs` repo.
- [ ] Observability/feature depth: conformance HTML/SARIF reports + baseline diff (`--baseline`); naming-lint `--fix` (safe renames) + IDE integration (VS Code extension / `cargo install`); e2e chaos (kill -9 server mid-sync, clock skew); `zarish-conformance serve` mock server for TDD; SBOM generation in `security.yml` (`cargo cyclonedx`); `cargo semver-checks`, `cargo doc --no-deps` + Pages deploy.

---

## 6. Suggested commit/PR sequence (concrete)

```sh
gh auth status                        # ensure workflow scope
git add .editorconfig .gitignore rust-toolchain.toml rustfmt.toml clippy.toml deny.toml REUSE.toml LICENSE LICENSES/ AGENTS.md SECURITY.md CONTRIBUTING.md CODEOWNERS
git commit -m "chore(repo): bootstrap meta and licensing"
git add policies/ fixtures/ docs/ architecture/ compose/ scripts/
git commit -m "feat(policies): naming rules, synthetic fixtures, compose stack and docs"
git add crates/zarish-naming-lint && git commit -m "feat(naming-lint): policy linter with text/JSON/SARIF reports"
git add crates/zarish-conformance && git commit -m "feat(conformance): live HTTP checker for well-known/FHIR/MCP/problems"
git add crates/zarish-e2e && git commit -m "feat(e2e): six hermetic scenarios with MockHttp tests"
git add .github/ && git commit -m "ci(github): fmt/clippy/test/deny plus naming/conformance/e2e/evidence/security"
git add BLUEPRINT.md README.md CHANGELOG.md Cargo.toml Cargo.lock
git commit -m "docs(blueprint): adopt v2.0.0 and workspace manifest"
./scripts/check-fixtures.sh && shellcheck scripts/*.sh
git push -u origin main
gh repo edit --add-topic healthcare,infrastructure,rust,conformance,fhir,mcp
```

Then: open `release-evidence.yml` test via `gh workflow run release-evidence.yml -f repository=builder -f tag=v0.1.0` (after first tag), watch `gh run list`, fix CI failures iteratively.

---

## 7. Verification notes & limits

- `cargo test --workspace --locked` **not executed**: `cargo: command not found` in this environment (toolchain `1.97.0` pinned but not installed). All crate assessments are by code reading + subagent cross-checks, not test runs. Re-run on dev machine or after first CI green.
- `gh` remote reads succeeded (`repo view`, `ls-remote`, `api branches/rulesets`); `variable/secret/run/pr/release` lists returned empty (consistent with never-pushed workflows).
- Token values redacted from `hosts.yml`; scopes quoted from `gh auth status`.
- File counts via `find … | sort` + `du -sh --exclude=.git` (752K); `.gitignore` quoted verbatim.

## 8. Sources (local paths)

`README.md, BLUEPRINT.md, AGENTS.md, CONTRIBUTING.md, SECURITY.md, CHANGELOG.md, Cargo.toml, Cargo.lock, rust-toolchain.toml, rustfmt.toml, clippy.toml, deny.toml, REUSE.toml, CODEOWNERS, LICENSE, .editorconfig, .gitignore, crates/*/Cargo.toml + src/**/*.rs + tests/*, policies/*.toml, scripts/*.sh, compose/*, docs/*.md, architecture/*.md + diagrams/*.mmd, fixtures/**/*, releases/template/* + releases/README.md, .github/workflows/*.yml`, `git status/diff/log/branch/remote/config`, `gh repo view/auth status/variable/secret/run/pr/release`, `gh api repos/zarishhealth/builder(+/branches/main/protection,/rulesets,/actions/{variables,secrets})`.
