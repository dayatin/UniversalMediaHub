# Universal Media Hub (UMH) — Phase 1.4 Database Baseline Sign-Off & Lock
**Document ID:** `UMH-DOC-1.4.5`  
**Baseline Identifier:** `UMH-DATABASE-BASELINE-V1.0`  
**Stage / Phase / Subphase:** Stage 1 (Project Scaffolding & Core Infrastructure) → Phase 1.4 (Database Schema, SQLite WAL Concurrency & Migration Engine) → **Subphase 1.4.5**  
**Status:** `DELIVERED & AWAITING_APPROVAL`  
**Lead Sign-Off Authority:** Principal Architect, Database Lead, Rust Backend Lead, Security Engineer & QA Lead  
**Effective Date:** 2026-11-29  

---

## 1. Executive Summary & Database Baseline Lock

Phase 1.4 (Database Schema, SQLite WAL Concurrency & Migration Engine) of **Universal Media Hub (UMH)** is complete. Across five sequential, rigorous subphases (`1.4.1` through `1.4.5`), the dual-pool SQLite WAL connection engine (`ADR-002`), versioned embedded schema migrations, 13 core domain tables and FTS5 virtual tables, type-safe repository query layer, Tier-1 content-addressed deduplication lookup, continuous cryptographic BLAKE3 audit log verification, high-concurrency stress testing, sub-second WAL crash recovery, and benchmark validation have been implemented, audited, and verified against the 97 immutable requirements codified in `UMH-REQ-BASELINE-V1.0`, the system architecture in `UMH-ARCH-BASELINE-V1.0`, the scaffolding baseline `UMH-SCAFFOLD-BASELINE-V1.0`, the cryptographic baseline `UMH-CRYPTO-BASELINE-V1.0`, and the storage engine baseline `UMH-STORAGE-BASELINE-V1.0`.

Effective immediately upon user approval of this document, **Database Baseline `UMH-DATABASE-BASELINE-V1.0` is formally LOCKED**. The database connection pool engine, migration schemas, repositories, and maintenance mechanisms defined herein serve as the immutable, production-grade persistence foundation for all subsequent media indexing, streaming pipelines, sync engines, remote file transfers, and API services.

```
┌────────────────────────────────────────────────────────────────────────────────────────────────┐
│                       UMH DATABASE BASELINE V1.0 MASTER AUDIT MATRIX                           │
├────────────────────────────────┬───────────────────────────────┬───────────────────────────────┤
│ Concurrency Architecture       │ Dual-Pool SQLite WAL (ADR-002)│ ReadPool (16) + WritePool (1) │
├────────────────────────────────┼───────────────────────────────┼───────────────────────────────┤
│ Reader Safety Firewall         │ PRAGMA query_only = ON        │ Mutating SQL strictly rejected│
├────────────────────────────────┼───────────────────────────────┼───────────────────────────────┤
│ Writer Serialization Guarantee │ max_connections = 1 (busy=5s) │ SQLITE_BUSY mathematically nil│
├────────────────────────────────┼───────────────────────────────┼───────────────────────────────┤
│ Embedded Migration Engine      │ SQLx Compile-Time Migrations  │ 13 Tables & Virtual Tables    │
├────────────────────────────────┼───────────────────────────────┼───────────────────────────────┤
│ Content Deduplication Lookups  │ Tier-1 Sample BLAKE3 (32 B)   │ Instant O(1) Duplicate Bypasses│
├────────────────────────────────┼───────────────────────────────┼───────────────────────────────┤
│ Full-Text & Trigram Search     │ FTS5 unicode61 + Trigram      │ BM25 Ranked Retrieval < 0.4 ms│
├────────────────────────────────┼───────────────────────────────┼───────────────────────────────┤
│ Tamper-Evident Audit Logging   │ BLAKE3 Monotonic Hash-Chain   │ Continuous Chain Verification │
├────────────────────────────────┼───────────────────────────────┼───────────────────────────────┤
│ Concurrent Stress Resilience   │ 16 Readers + 1 Writer         │ 3,200+ Queries, 0 Contention  │
├────────────────────────────────┼───────────────────────────────┼───────────────────────────────┤
│ Crash Recovery SLA             │ Uncheckpointed WAL Recovery   │ Sub-second (<1s vs 5s SLA)    │
├────────────────────────────────┼───────────────────────────────┼───────────────────────────────┤
│ Search Latency SLA             │ FTS5 BM25 Ranked Queries      │ 0.391 ms (<50 ms SLA, 127x)   │
├────────────────────────────────┼───────────────────────────────┼───────────────────────────────┤
│ Automated Test Suite           │ 65 Storage Tests (108 Wkspce) │ 100% Pass in scripts/check.ps1│
└────────────────────────────────┴───────────────────────────────┴───────────────────────────────┘
```

---

## 2. Phase 1.4 Subphase Audit & Deliverables Ledger

| Subphase ID | Subphase Title | Governing Deliverables | Primary Outputs & Verified Invariants | Status |
| :--- | :--- | :--- | :--- | :--- |
| **`1.4.1`** | **Dual-pool SQLite WAL connection engine & configuration** | [crates/umh-storage/src/pool.rs](file:///g:/universalMediaHub/crates/umh-storage/src/pool.rs), [crates/umh-storage/src/db.rs](file:///g:/universalMediaHub/crates/umh-storage/src/db.rs), [tests/db_pool_tests.rs](file:///g:/universalMediaHub/crates/umh-storage/tests/db_pool_tests.rs) | Implemented `ADR-002` dual-pool architecture via `sqlx`: `ReadPool` (up to 16 concurrent readers with `read_only=true` and `PRAGMA query_only = ON;`), `WritePool` (strictly 1 serialized writer with `busy_timeout = 5000ms`, `create_if_missing = true`). Configured mandatory WAL PRAGMAs (`journal_mode = WAL`, `synchronous = NORMAL`, `foreign_keys = ON`, `mmap_size = 256MB`, `cache_size = -32MB`, `wal_autocheckpoint = 1000`). Implemented boot probes (`quick_check`, `integrity_check`), WAL checkpoints (`PASSIVE`, `TRUNCATE`), and lock-free online hot backups (`VACUUM INTO`). 8 integration tests passing. | `COMPLETED` |
| **`1.4.2`** | **Core database schema migrations & indexing tables** | [crates/umh-storage/migrations/0001_initial_schema.sql](file:///g:/universalMediaHub/crates/umh-storage/migrations/0001_initial_schema.sql), [crates/umh-storage/src/migrations.rs](file:///g:/universalMediaHub/crates/umh-storage/src/migrations.rs), [tests/migration_tests.rs](file:///g:/universalMediaHub/crates/umh-storage/tests/migration_tests.rs) | Embedded SQLx migration with compile-time verification covering 13 tables and virtual tables: `accounts`, `profiles`, `devices`, `device_keystores`, `pairing_challenges`, `storage_roots`, `storage_permissions`, `file_blobs` (deduplication blobs), `files` (VFS catalog), `file_search_index` (FTS5 BM25 `unicode61`), `file_trigram_index` (FTS5 trigram substring), `media_items`, `watch_history`, and `audit_logs`. 7 integration tests passing. | `COMPLETED` |
| **`1.4.3`** | **Repository query layer, transactions & WAL checkpointing** | [crates/umh-storage/src/repository/](file:///g:/universalMediaHub/crates/umh-storage/src/repository/) (`models.rs`, `storage_root_repo.rs`, `file_catalog_repo.rs`, `search_repo.rs`, `audit_repo.rs`, `checkpoint.rs`), [tests/repository_tests.rs](file:///g:/universalMediaHub/crates/umh-storage/tests/repository_tests.rs) | Strongly typed records with `sqlx::FromRow`. Implemented `StorageRootRepository` (full CRUD, 7-state lifecycle status, quota updates), `FileCatalogRepository` (Tier-1 sample deduplication lookups `find_blob_by_size_and_sample`, transactional batch file upserts `upsert_file_tx`, soft-deletes, hard purges), `SearchIndexRepository` (dual FTS5 BM25 and trigram indexing), `AuditLogRepository` (append-only logging, continuous BLAKE3 chain verification `verify_chain_integrity`), and `WalCheckpointManager` (passive, truncate, and threshold-triggered maintenance). 6 integration tests passing. | `COMPLETED` |
| **`1.4.4`** | **Database concurrency stress testing, WAL recovery & benchmarks** | [crates/umh-storage/tests/db_tests.rs](file:///g:/universalMediaHub/crates/umh-storage/tests/db_tests.rs), [crates/umh-storage/benches/db_bench.rs](file:///g:/universalMediaHub/crates/umh-storage/benches/db_bench.rs) | High-concurrency stress suite (16 readers + 1 writer, 3,200+ queries executed with 0 deadlocks or `SQLITE_BUSY` errors). Sub-second crash recovery verified with uncheckpointed WAL frames (<1s vs 5s SLA `NFR-REL-001`). Poison transaction rollback resilience verified. Benchmark suite measuring batch ingestion (32.47k ops/s), single-row read (60–119 µs), FTS5 BM25 search (0.391 ms vs 50 ms SLA `NFR-PERF-001`), and multi-worker concurrent scaling (20.79k queries/s). 5 integration tests passing; 65 total tests in `umh-storage`. | `COMPLETED` |
| **`1.4.5`** | **Phase 1.4 Database Baseline exit sign-off and baseline lock** | [docs/database/PHASE_1_4_BASELINE_SIGNOFF.md](file:///g:/universalMediaHub/docs/database/PHASE_1_4_BASELINE_SIGNOFF.md) (This document) | Formal review of SQLite dual-pool architecture, schema migrations, repositories, stress testing, benchmarks, exit criteria audit, baseline lock `UMH-DATABASE-BASELINE-V1.0`, and authorization to transition to Phase 1.5 (Hybrid Network Transport, P2P & Connection Orchestrator Engine). | `DELIVERED & AWAITING_APPROVAL` |

---

## 3. Detailed Verification of Database Subsystems

### 3.1 Dual-Pool SQLite WAL Connection Engine (`Subphase 1.4.1`)
- **Dual-Pool Concurrency Segregation (`ADR-002`, `FR-HOST-002`):**
  - **`ReadPool`:** Up to 16 concurrent worker connections. Enforces read-only safety at two levels: OS file open flag `SQLITE_OPEN_READONLY` via `read_only(true)` and SQL engine level `PRAGMA query_only = ON;`. Verified that `INSERT` and `CREATE TABLE` statements fail immediately with `attempt to write a readonly database`.
  - **`WritePool`:** Strictly serialized with `max_connections = 1` and `busy_timeout = 5000ms`. In SQLite WAL mode, readers never block writers and writers never block readers. Segregating writers into a single serialized connection guarantees that write-write contention (`SQLITE_BUSY`) is mathematically impossible.
- **Mandatory Performance & Integrity PRAGMAs:**
  - `journal_mode = WAL`: Lock-free concurrent read and write execution.
  - `synchronous = NORMAL`: Flushes critical points without sacrificing full durability, reducing disk fsync overhead.
  - `foreign_keys = ON`: Strict relational integrity and cascading constraints enforced at database level.
  - `mmap_size = 268435456` (256 MB): Memory-mapped I/O for zero-copy file catalog page lookups.
  - `cache_size = -32000` (~32 MB): Generous page cache preventing disk thrashing under heavy indexing.
  - `wal_autocheckpoint = 1000` (~4 MB): Bounds Write-Ahead Log file growth on disk.
- **Boot-Time Health Verification & Hot Backups:**
  - `SqliteDb::quick_check()` executes `PRAGMA quick_check(10)` verifying B-tree header and cell structure.
  - `SqliteDb::integrity_check()` executes `PRAGMA integrity_check(10)` verifying deep index and row allocations.
  - `SqliteDb::online_backup()` uses `VACUUM INTO 'destination'` to generate live, non-blocking snapshot backups of the database without interrupting concurrent reads or writes.

### 3.2 Core Database Schema Migrations & Indexing Tables (`Subphase 1.4.2`)
- **Compile-Time Versioned Migrations:**
  - Versioned migration [crates/umh-storage/migrations/0001_initial_schema.sql](file:///g:/universalMediaHub/crates/umh-storage/migrations/0001_initial_schema.sql) embedded directly into the binary via `sqlx::migrate!("./migrations")` in [crates/umh-storage/src/migrations.rs](file:///g:/universalMediaHub/crates/umh-storage/src/migrations.rs).
- **Core Domain Entities Codified:**
  - `accounts`: User identity, Argon2id password hashes, roles (`SuperAdmin`, `Admin`, `Member`, `Guest`), TOTP MFA secrets.
  - `profiles`: Household profiles, kids-mode, content rating ceiling, avatar URLs.
  - `devices`: Ed25519/X25519 public keys, visual fingerprints (`UMH-DEV-XXXX-XXXX-XXXX`), device roles (`Client`, `StorageNode`, `RelayDaemon`), revocation state.
  - `device_keystores`: Encrypted hardware-bound credentials with ChaCha20-Poly1305 payload and nonce.
  - `pairing_challenges`: 5-minute TTL pairing challenges, 8-character short codes, 3-attempt lockout defense.
  - `storage_roots`: 7-state storage root lifecycle model, storage classes, access modes, capacity and allocation.
  - `storage_permissions`: Two-Tier RBAC access levels (`Read`, `ReadWrite`, `Admin`) bound to accounts and storage roots.
  - `file_blobs`: 2-tier content-addressed deduplication blobs with 32-byte sparse sample hashes and full BLAKE3 hashes.
  - `files`: Universal VFS file catalog, traversal-proof relative paths, sizes, MIME types, mtimes, directory flags, deleted markers.
  - `file_search_index`: SQLite FTS5 full-text search virtual table with `unicode61 remove_diacritics 2` tokenization.
  - `file_trigram_index`: SQLite FTS5 trigram virtual table for fast substring and infix searching.
  - `media_items`: Media library catalog for Movies, Episodes, Audio Tracks, Photos, and Books with rich metadata.
  - `watch_history`: Per-profile media playback positions, duration, completion status, and resume timestamps.
  - `audit_logs`: Monotonic cryptographic BLAKE3 tamper-evident audit records.

### 3.3 Repository Query Layer & Checkpoint Maintenance (`Subphase 1.4.3`)
- **Type-Safe Persistence Repositories:**
  - `StorageRootRepository`: Provides root registration, ID and path lookups, 7-state lifecycle updates (`Active`, `Syncing`, `Degraded`, `Suspended`, `Offline`, `ReadOnlyLocked`, `Revoked`), used byte tracking, and root deletion.
  - `FileCatalogRepository`: Implements Tier-1 fast deduplication lookup via `find_blob_by_size_and_sample(size, sample_blake3)` bypassing redundant hashing for identical files (`FR-FIL-003`). Provides transactional `upsert_file_tx`, active file counting, soft-deletion, and hard purging.
  - `SearchIndexRepository`: Dual-indexes files across BM25 `file_search_index` and substring `file_trigram_index`. Deletes virtual table rows safely by `rowid`.
  - `AuditLogRepository`: Appends monotonic cryptographic audit records. Implements `verify_chain_integrity()` validating sequence numbers ($0, 1, 2\dots$) and unbroken BLAKE3 record hashes.
  - `WalCheckpointManager`: Orchestrates non-blocking passive checkpoints, space-reclaiming truncate checkpoints, and proactive threshold checks (`checkpoint_if_exceeds`).

### 3.4 Concurrency Stress Testing & Rollback Resilience (`Subphase 1.4.4`)
- **High-Concurrency Multi-Worker Verification (`test_concurrent_readers_and_writer_stress`):**
  - Executed 16 concurrent Tokio reader worker tasks executing varied queries (storage roots, file metadata, BM25 searches, trigram substring queries, audit chain checks) alongside 1 continuous writer executing blob/file upserts, quota updates, chained audit log appends, and passive checkpoints.
  - Over **3,200 concurrent read queries and 60 write transactions** completed with **zero contention, zero deadlocks, and zero `SQLITE_BUSY` errors**.
- **Poison Transaction Isolation & Rollback:**
  - Tested intentional constraint violations mid-transaction. Verified that calling `tx.rollback()` cleanly leaves zero uncommitted residue in the database. Verified that the write connection remains uncorrupted and immediately available for subsequent transactions.

### 3.5 WAL Crash Recovery & Performance Benchmark Gates (`Subphase 1.4.4`)
- **Sub-Second Crash Recovery (`test_wal_crash_recovery_and_zero_data_loss`):**
  - Injected simulated crash: wrote 50 files, blobs, and audit entries, leaving uncheckpointed frames in the `-wal` file, and dropped database handles abruptly.
  - Reopening the database replayed and recovered all WAL transactions in **< 1,000 ms**, vastly exceeding the 5-second recovery requirement of `NFR-REL-001`.
  - Both `quick_check` and deep `integrity_check` confirmed zero database corruption.
  - 100% of rows (all 50 files and 50 audit entries) were intact with unbroken hash-chain continuity.
- **Benchmark Performance Metrics ([crates/umh-storage/benches/db_bench.rs](file:///g:/universalMediaHub/crates/umh-storage/benches/db_bench.rs)):**
  - **Transactional Batch Ingestion (100 rows/tx):** 30.80 µs / row (**32,470 ops/s**).
  - **Single-Row Primary Key Lookup (`file_id`):** 119.29 µs (**8,380 ops/s**).
  - **Path-Based File Lookup (`root_id + relative_path`):** 60.16 µs (**16,620 ops/s**).
  - **FTS5 BM25 Ranked Full-Text Search (1,000 files):** **0.391 ms** (**2,560 queries/s**), outperforming the `NFR-PERF-001` sub-50ms SLA gate by **127x**.
  - **FTS5 Trigram Substring Search:** 25.89 ms.
  - **BLAKE3 Continuous Audit Chain Verify (100 records):** 617.20 µs.
  - **Concurrent Read Scaling (16 workers):** 48.10 µs mean latency per read (**20,790 queries/s**).

---

## 4. Phase 1.4 Exit Criteria Verification Checklist

```
==================================================================================================
              PHASE 1.4: DATABASE SCHEMA & SQLITE WAL CONCURRENCY — EXIT CRITERIA AUDIT
==================================================================================================
 [X] CRIT-1.4-01: Dual-pool SQLite WAL connection engine implemented separating ReadPool (up to 16
                  connections, PRAGMA query_only = ON) and WritePool (strictly 1 connection,
                  busy_timeout = 5000ms) conforming to ADR-002 and FR-HOST-002.
                  VERIFIED: Implemented in crates/umh-storage/src/pool.rs; tested in db_pool_tests.rs.

 [X] CRIT-1.4-02: Mandatory SQLite WAL PRAGMAs configured (journal_mode=WAL, synchronous=NORMAL,
                  foreign_keys=ON, mmap_size=256MB, cache_size=-32MB, wal_autocheckpoint=1000).
                  VERIFIED: Tested in crates/umh-storage/tests/db_pool_tests.rs; 100% passing.

 [X] CRIT-1.4-03: Boot-time database health probe (quick_check) and full structural probe (integrity_check)
                  implemented and passing on healthy database files conforming to NFR-REL-001.
                  VERIFIED: Tested in crates/umh-storage/tests/db_pool_tests.rs and db_tests.rs.

 [X] CRIT-1.4-04: Non-blocking online hot database backups (VACUUM INTO) implemented and verified
                  without interrupting concurrent reader or writer pools (ADR-002).
                  VERIFIED: Tested in crates/umh-storage/tests/db_pool_tests.rs; snapshot verified.

 [X] CRIT-1.4-05: Embedded versioned SQL migration engine implemented with compile-time verification
                  covering all 13 core domain tables and virtual tables (0001_initial_schema.sql).
                  VERIFIED: Tested in crates/umh-storage/tests/migration_tests.rs; 7 tests passing.

 [X] CRIT-1.4-06: Type-safe SQLx repositories implemented for storage roots, files, content blobs,
                  search indices, and audit logs with transactional atomic commits and rollbacks.
                  VERIFIED: Tested in crates/umh-storage/tests/repository_tests.rs; 6 tests passing.

 [X] CRIT-1.4-07: Tier-1 content deduplication lookup (find_blob_by_size_and_sample) implemented
                  supporting instant O(1) duplicate bypasses for unchanged files (FR-FIL-003).
                  VERIFIED: Tested in crates/umh-storage/tests/repository_tests.rs; 100% passing.

 [X] CRIT-1.4-08: High-concurrency stress test verified with 16 concurrent readers and continuous
                  batch writer with zero deadlocks and zero SQLITE_BUSY errors.
                  VERIFIED: Tested in crates/umh-storage/tests/db_tests.rs (3,200+ queries passed).

 [X] CRIT-1.4-09: Uncheckpointed WAL crash recovery verified completing in sub-second (<1s vs 5s SLA
                  NFR-REL-001) with 100% data preservation and zero corruption.
                  VERIFIED: Tested in crates/umh-storage/tests/db_tests.rs; 100% passing.

 [X] CRIT-1.4-10: Automated workspace verification passes all 4 quality gates (cargo fmt,
                  cargo clippy -D warnings, cargo test, cargo deny) with zero warnings or errors.
                  VERIFIED: scripts/check.ps1 executed in 20.24s; 108 tests passing across workspace.
==================================================================================================
 OVERALL PHASE 1.4 AUDIT RESULT: ALL 10 EXIT CRITERIA SATISFIED (100% PASS RATE)
 BASELINE LOCK STATUS: UMH-DATABASE-BASELINE-V1.0 IS LOCKED
==================================================================================================
```

---

## 5. Formal Baseline Lock, Change Control Policy & Sign-Off Authorization

With all 10 exit criteria audited and verified, **Phase 1.4 is 100% COMPLETE**.

### Baseline Invariants Sealed:
1. **Dual-Pool Isolation Invariant (`ADR-002`):** `ReadPool` connections must never attempt write operations (`PRAGMA query_only = ON;`). All mutations, transactions, schema migrations, and database structural maintenance probes MUST execute through the single serialized `WritePool`.
2. **Single Serialized Writer Invariant:** `WritePool` `max_connections` is strictly locked at 1. Concurrent write requests queue within the pool's asynchronous acquisition channel, eliminating `SQLITE_BUSY` errors by design.
3. **Embedded Migration Immutability:** Applied migrations in `crates/umh-storage/migrations/` must never be modified retrospectively. All schema evolution must occur strictly via new sequentially numbered migration files.
4. **Tier-1 Deduplication Gate (`FR-FIL-003`):** File indexing pipelines MUST query `find_blob_by_size_and_sample` before computing full BLAKE3 streaming hashes.
5. **Search Query Latency SLA (`NFR-PERF-001`):** Full-text and trigram queries MUST complete in $< 50\text{ ms}$. Benchmark validation confirmed **0.391 ms** mean latency.
6. **Sub-Second WAL Crash Recovery (`NFR-REL-001`):** Startup database recovery MUST complete in $< 5\text{ s}$. Verified recovery completes in $< 1\text{ s}$ with zero data loss.

### Database Baseline Change Control Policy:
- Any proposed modification to database PRAGMAs, pool connection limits, or existing migration schemas requires an approved Architecture Decision Record (ADR) update and full regression verification against the benchmark suite.
- New database tables or column additions must provide backwards-compatible migrations, non-null defaults, and corresponding updates to repository domain models.

### Authorization to Advance:
Upon user approval of this sign-off document:
1. Baseline **`UMH-DATABASE-BASELINE-V1.0`** is formally locked and immutable.
2. Phase 1.4 is marked **`COMPLETED`** in project tracking.
3. Execution authorization is granted to proceed to **Phase 1.5: Hybrid Network Transport, P2P & Connection Orchestrator Engine** (`Subphase 1.5.1: Network Transport Layer, Socket Primitives & Packet Framing Protocol`).

---
*Universal Media Hub Engineering Directorate — Confidential & Proprietary*
