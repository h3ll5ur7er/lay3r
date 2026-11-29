# ADR-008 SQLite and a content-addressed blob store

- **Status:** accepted
- **Context:** A single-household, single-node server on SD or NVMe storage. Models and G-code are large binary files.
- **Decision:** SQLite in WAL mode for metadata. Files live in content-addressed stores with one root per kind (`blobs/models/…`, `blobs/artifacts/…`, each `<sha256[0..2]>/<sha256>`). That lets deviced get read-only access to `blobs/artifacts` alone (gap G-4). The hash is the identity, and user file names are metadata only (no path traversal, free de-duplication). Only ResourceAccess crates touch either.
- **Consequences:** Moving to Postgres or S3 later is a change inside ResourceAccess (V-12).
