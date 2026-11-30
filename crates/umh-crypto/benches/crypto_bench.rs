//! Cryptographic performance benchmark suite for Universal Media Hub.
//!
//! Evaluates throughput and latency for:
//! 1. BLAKE3 hashing throughput (64 B, 64 KB, 1 MB chunks).
//! 2. Ed25519 key generation, digital signing, and strict verification latency.
//! 3. X25519 Diffie-Hellman key agreement latency.
//! 4. ChaCha20-Poly1305 AEAD authenticated encryption and decryption throughput.
//! 5. Hash-chained audit logger append and bulk chain verification latency.
//!
//! Verifies compliance with `NFR-PERF-*` and `NFR-SEC-002`.

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Nonce};
use std::hint::black_box;
use std::time::{Duration, Instant};
use umh_crypto::audit::{
    verify_audit_chain, AuditActor, AuditChainBuilder, AuditClientContext, AuditEventType,
    AuditOutcome,
};
use umh_crypto::hash::hash;
use umh_crypto::identity::DeviceIdentityKeypair;

struct BenchmarkResult {
    operation: &'static str,
    iterations: u64,
    mean_latency_ns: f64,
    throughput_mb_s: Option<f64>,
}

impl BenchmarkResult {
    fn new(
        operation: &'static str,
        iterations: u64,
        total_duration: Duration,
        bytes_per_iter: Option<usize>,
    ) -> Self {
        let mean_latency_ns = total_duration.as_nanos() as f64 / iterations as f64;
        let throughput_mb_s = bytes_per_iter.map(|bytes| {
            let total_bytes = bytes as f64 * iterations as f64;
            let total_secs = total_duration.as_secs_f64();
            total_bytes / (1024.0 * 1024.0) / total_secs
        });

        Self {
            operation,
            iterations,
            mean_latency_ns,
            throughput_mb_s,
        }
    }

    fn print(&self) {
        let latency_str = if self.mean_latency_ns < 1000.0 {
            format!("{:>8.2} ns", self.mean_latency_ns)
        } else if self.mean_latency_ns < 1_000_000.0 {
            format!("{:>8.2} µs", self.mean_latency_ns / 1000.0)
        } else {
            format!("{:>8.2} ms", self.mean_latency_ns / 1_000_000.0)
        };

        let throughput_str = match self.throughput_mb_s {
            Some(mb) if mb >= 1024.0 => format!("{:>8.2} GB/s", mb / 1024.0),
            Some(mb) => format!("{:>8.2} MB/s", mb),
            None => "     N/A  ".to_string(),
        };

        println!(
            "| {:<42} | {:>8} | {} | {} |",
            self.operation, self.iterations, latency_str, throughput_str
        );
    }
}

fn bench_blake3_throughput() -> Vec<BenchmarkResult> {
    let mut results = Vec::new();
    let is_debug = cfg!(debug_assertions);

    // 1. Small chunk: 64 B
    {
        let data = vec![0x42u8; 64];
        let iters = if is_debug { 1_000 } else { 50_000 };
        // Warmup
        for _ in 0..100 {
            black_box(hash(black_box(&data)));
        }
        let start = Instant::now();
        for _ in 0..iters {
            black_box(hash(black_box(&data)));
        }
        let elapsed = start.elapsed();
        results.push(BenchmarkResult::new(
            "BLAKE3 Hash (64 Bytes)",
            iters,
            elapsed,
            Some(64),
        ));
    }

    // 2. Medium chunk: 64 KB
    {
        let data = vec![0x42u8; 64 * 1024];
        let iters = if is_debug { 100 } else { 5_000 };
        // Warmup
        for _ in 0..10 {
            black_box(hash(black_box(&data)));
        }
        let start = Instant::now();
        for _ in 0..iters {
            black_box(hash(black_box(&data)));
        }
        let elapsed = start.elapsed();
        results.push(BenchmarkResult::new(
            "BLAKE3 Hash (64 KB)",
            iters,
            elapsed,
            Some(64 * 1024),
        ));
    }

    // 3. Large chunk: 1 MB
    {
        let data = vec![0x42u8; 1024 * 1024];
        let iters = if is_debug { 20 } else { 500 };
        // Warmup
        for _ in 0..5 {
            black_box(hash(black_box(&data)));
        }
        let start = Instant::now();
        for _ in 0..iters {
            black_box(hash(black_box(&data)));
        }
        let elapsed = start.elapsed();
        results.push(BenchmarkResult::new(
            "BLAKE3 Hash (1 MB)",
            iters,
            elapsed,
            Some(1024 * 1024),
        ));
    }

    results
}

fn bench_ed25519() -> Vec<BenchmarkResult> {
    let mut results = Vec::new();
    let is_debug = cfg!(debug_assertions);

    // 1. Keypair generation
    {
        let iters = if is_debug { 100 } else { 2_000 };
        for _ in 0..10 {
            black_box(DeviceIdentityKeypair::generate());
        }
        let start = Instant::now();
        for _ in 0..iters {
            black_box(DeviceIdentityKeypair::generate());
        }
        let elapsed = start.elapsed();
        results.push(BenchmarkResult::new(
            "Ed25519 Keypair Generation",
            iters,
            elapsed,
            None,
        ));
    }

    // 2. Message signing (256 B payload)
    {
        let keypair = DeviceIdentityKeypair::generate();
        let message = [0x5au8; 256];
        let iters = if is_debug { 100 } else { 10_000 };
        for _ in 0..10 {
            black_box(keypair.sign(black_box(&message)));
        }
        let start = Instant::now();
        for _ in 0..iters {
            black_box(keypair.sign(black_box(&message)));
        }
        let elapsed = start.elapsed();
        results.push(BenchmarkResult::new(
            "Ed25519 Sign (256 B Payload)",
            iters,
            elapsed,
            Some(256),
        ));
    }

    // 3. Signature verification (256 B payload)
    {
        let keypair = DeviceIdentityKeypair::generate();
        let message = [0x5au8; 256];
        let signature = keypair.sign(&message);
        let pk = keypair.signing_public();
        let iters = if is_debug { 100 } else { 10_000 };
        for _ in 0..10 {
            let _ = black_box(DeviceIdentityKeypair::verify(
                black_box(&pk),
                black_box(&message),
                black_box(&signature),
            ));
        }
        let start = Instant::now();
        for _ in 0..iters {
            let _ = black_box(DeviceIdentityKeypair::verify(
                black_box(&pk),
                black_box(&message),
                black_box(&signature),
            ));
        }
        let elapsed = start.elapsed();
        results.push(BenchmarkResult::new(
            "Ed25519 Verify (256 B Payload)",
            iters,
            elapsed,
            Some(256),
        ));
    }

    results
}

fn bench_x25519() -> Vec<BenchmarkResult> {
    let mut results = Vec::new();
    let is_debug = cfg!(debug_assertions);

    let alice = DeviceIdentityKeypair::generate();
    let bob = DeviceIdentityKeypair::generate();
    let bob_pub = bob.agreement_public();

    let iters = if is_debug { 100 } else { 5_000 };
    for _ in 0..10 {
        black_box(alice.diffie_hellman(black_box(&bob_pub)));
    }
    let start = Instant::now();
    for _ in 0..iters {
        black_box(alice.diffie_hellman(black_box(&bob_pub)));
    }
    let elapsed = start.elapsed();
    results.push(BenchmarkResult::new(
        "X25519 Diffie-Hellman Key Exchange",
        iters,
        elapsed,
        None,
    ));

    results
}

fn bench_chacha20poly1305() -> Vec<BenchmarkResult> {
    let mut results = Vec::new();
    let is_debug = cfg!(debug_assertions);

    let key = [0x42u8; 32];
    let cipher = ChaCha20Poly1305::new(&key.into());
    let nonce = Nonce::from_slice(b"unique nonce"); // 12-bytes
    let chunk_size = 64 * 1024; // 64 KB
    let plaintext = vec![0x77u8; chunk_size];
    let ciphertext = cipher
        .encrypt(nonce, plaintext.as_ref())
        .expect("Encryption succeeds");

    // 1. Encryption throughput
    {
        let iters = if is_debug { 50 } else { 2_000 };
        for _ in 0..5 {
            black_box(
                cipher
                    .encrypt(black_box(nonce), black_box(plaintext.as_ref()))
                    .unwrap(),
            );
        }
        let start = Instant::now();
        for _ in 0..iters {
            black_box(
                cipher
                    .encrypt(black_box(nonce), black_box(plaintext.as_ref()))
                    .unwrap(),
            );
        }
        let elapsed = start.elapsed();
        results.push(BenchmarkResult::new(
            "ChaCha20-Poly1305 Encrypt (64 KB)",
            iters,
            elapsed,
            Some(chunk_size),
        ));
    }

    // 2. Decryption throughput
    {
        let iters = if is_debug { 50 } else { 2_000 };
        for _ in 0..5 {
            black_box(
                cipher
                    .decrypt(black_box(nonce), black_box(ciphertext.as_ref()))
                    .unwrap(),
            );
        }
        let start = Instant::now();
        for _ in 0..iters {
            black_box(
                cipher
                    .decrypt(black_box(nonce), black_box(ciphertext.as_ref()))
                    .unwrap(),
            );
        }
        let elapsed = start.elapsed();
        results.push(BenchmarkResult::new(
            "ChaCha20-Poly1305 Decrypt (64 KB)",
            iters,
            elapsed,
            Some(chunk_size),
        ));
    }

    results
}

fn bench_audit_chain() -> Vec<BenchmarkResult> {
    let mut results = Vec::new();
    let is_debug = cfg!(debug_assertions);
    let host_id = "umh-bench-host-01";

    let ctx = AuditClientContext {
        client_ip: "127.0.0.1".into(),
        device_fingerprint: Some("UMH-DEV-1234-5678-90AB".into()),
        connection_tier: "Localhost".into(),
    };

    // 1. Append latency
    {
        let mut builder = AuditChainBuilder::new(host_id);
        let iters = if is_debug { 500 } else { 10_000 };
        let start = Instant::now();
        for i in 0..iters {
            black_box(builder.append(
                1_700_000_000_000 + i,
                AuditActor::System,
                AuditEventType::FileCreated,
                format!("urn:umh:file:{i}"),
                ctx.clone(),
                AuditOutcome::Success,
                r#"{"bytes":1024}"#,
            ));
        }
        let elapsed = start.elapsed();
        results.push(BenchmarkResult::new(
            "Audit Chain Append (1 Record)",
            iters,
            elapsed,
            None,
        ));
    }

    // 2. Bulk verification latency (1,000 records)
    {
        let mut builder = AuditChainBuilder::new(host_id);
        for i in 0..1_000 {
            builder.append(
                1_700_000_000_000 + i,
                AuditActor::System,
                AuditEventType::FileCreated,
                format!("urn:umh:file:{i}"),
                ctx.clone(),
                AuditOutcome::Success,
                r#"{"bytes":1024}"#,
            );
        }
        let records = builder.records().to_vec();

        let iters = if is_debug { 20 } else { 500 };
        for _ in 0..5 {
            black_box(verify_audit_chain(black_box(host_id), black_box(&records)));
        }
        let start = Instant::now();
        for _ in 0..iters {
            black_box(verify_audit_chain(black_box(host_id), black_box(&records)));
        }
        let elapsed = start.elapsed();
        results.push(BenchmarkResult::new(
            "Audit Chain Verify (1,000 Records)",
            iters,
            elapsed,
            None,
        ));
    }

    results
}

fn main() {
    println!("\n==========================================================================================");
    println!(" Universal Media Hub (UMH) — Cryptographic Benchmark Suite");
    println!(" Conformance verification for NFR-PERF-001, NFR-SEC-002");
    println!("==========================================================================================");
    println!(
        "| {:<42} | {:>8} | {:>11} | {:>10} |",
        "Cryptographic Primitive / Operation", "Iters", "Mean Latency", "Throughput"
    );
    println!(
        "|--------------------------------------------|----------|-------------|------------|"
    );

    let all_results = vec![
        bench_blake3_throughput(),
        bench_ed25519(),
        bench_x25519(),
        bench_chacha20poly1305(),
        bench_audit_chain(),
    ];

    for group in &all_results {
        for res in group {
            res.print();
        }
    }

    println!("==========================================================================================");

    // Enforce Non-Functional Requirements (SLA Gates in release/bench profile)
    if !cfg!(debug_assertions) {
        for group in &all_results {
            for res in group {
                match res.operation {
                    "BLAKE3 Hash (1 MB)" => {
                        let throughput = res.throughput_mb_s.unwrap_or(0.0);
                        assert!(
                            throughput >= 100.0,
                            "BLAKE3 throughput below NFR-PERF threshold (expected >= 100 MB/s, got {throughput:.2} MB/s)"
                        );
                    }
                    "Ed25519 Sign (256 B Payload)" => {
                        let latency_us = res.mean_latency_ns / 1000.0;
                        assert!(
                            latency_us < 1000.0,
                            "Ed25519 sign latency exceeds NFR-SEC-002 threshold (expected < 1000 µs, got {latency_us:.2} µs)"
                        );
                    }
                    "Ed25519 Verify (256 B Payload)" => {
                        let latency_us = res.mean_latency_ns / 1000.0;
                        assert!(
                            latency_us < 2000.0,
                            "Ed25519 verify latency exceeds NFR-SEC-002 threshold (expected < 2000 µs, got {latency_us:.2} µs)"
                        );
                    }
                    "X25519 Diffie-Hellman Key Exchange" => {
                        let latency_us = res.mean_latency_ns / 1000.0;
                        assert!(
                            latency_us < 2000.0,
                            "X25519 DH latency exceeds threshold (expected < 2000 µs, got {latency_us:.2} µs)"
                        );
                    }
                    _ => {}
                }
            }
        }
        println!(
            "[PASS] All cryptographic primitives satisfy UMH performance and latency SLA gates.\n"
        );
    } else {
        println!("[NOTE] Running under debug profile; release SLA latency assertions deferred to `cargo bench`.\n");
    }
}
