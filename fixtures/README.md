# fixtures

Synthetic data only. Nothing here describes a real person, site or event.

Rules:

- Every JSON file carries a `synthetic` marker (`meta.tag` for FHIR, `dataClass` elsewhere).
- Names, dates and identifiers are obviously fake (`Testfamily`, `synthetic-001`).
- No phone numbers, national ID numbers, addresses or coordinates of real places.
- File names are lowercase kebab-case and start with `synthetic-`.

`zarish-naming-lint` checks file names; `scripts/check-fixtures.sh` checks the markers.
