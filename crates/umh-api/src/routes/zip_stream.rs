//! Shared `O(1)`-memory 64 KiB chunked PKZIP (`STORE`) streaming archive builder (`Subphase 4.1.2` / `5.1.2`).

#![forbid(unsafe_code)]

use std::io::SeekFrom;
use std::path::PathBuf;

use axum::{
    body::{Body, Bytes},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
};
use futures_util::stream;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio::sync::mpsc;

const CRC32_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut crc = i as u32;
        let mut j = 0;
        while j < 8 {
            if (crc & 1) != 0 {
                crc = 0xEDB8_8320 ^ (crc >> 1);
            } else {
                crc >>= 1;
            }
            j += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
};

fn crc32_update(mut crc: u32, chunk: &[u8]) -> u32 {
    crc = !crc;
    for &b in chunk {
        let idx = ((crc ^ u32::from(b)) & 0xFF) as usize;
        crc = CRC32_TABLE[idx] ^ (crc >> 8);
    }
    !crc
}

struct CentralDirRecord {
    filename: Vec<u8>,
    crc32: u32,
    size: u32,
    local_offset: u32,
}

/// Sanitizes an archive stem into an ASCII filename-safe string.
pub(crate) fn sanitize_archive_stem(raw: Option<&str>, default_stem: &str) -> String {
    raw.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            s.chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                        c
                    } else {
                        '-'
                    }
                })
                .collect::<String>()
        })
        .unwrap_or_else(|| default_stem.to_string())
}

/// Streams `(host_path, zip_relative_name)` entries as a valid uncompressed `STORE` PKZIP archive.
///
/// Uses a bounded 8-slot channel and a single 64 KiB read buffer (`O(1)` heap memory).
pub(crate) fn stream_zip_archive(entries: Vec<(PathBuf, String)>, archive_stem: &str) -> Response {
    let (tx, rx) = mpsc::channel::<Result<Bytes, std::io::Error>>(8);
    tokio::spawn(async move {
        let mut cd_records: Vec<CentralDirRecord> = Vec::with_capacity(entries.len());
        let mut offset: u64 = 0;
        let mut chunk_buf = vec![0u8; 64 * 1024];

        for (host_path, entry_name) in entries {
            let Ok(mut file) = tokio::fs::File::open(&host_path).await else {
                continue;
            };
            let mut crc: u32 = 0;
            let mut size_u64: u64 = 0;
            loop {
                match file.read(&mut chunk_buf).await {
                    Ok(0) => break,
                    Ok(n) => {
                        crc = crc32_update(crc, &chunk_buf[..n]);
                        size_u64 += n as u64;
                    }
                    Err(e) => {
                        let _ = tx.send(Err(e)).await;
                        return;
                    }
                }
            }
            if size_u64 > u64::from(u32::MAX) || offset > u64::from(u32::MAX) {
                continue;
            }
            if let Err(e) = file.seek(SeekFrom::Start(0)).await {
                let _ = tx.send(Err(e)).await;
                return;
            }

            let size = size_u64 as u32;
            let local_offset = offset as u32;
            let name_bytes = entry_name.into_bytes();
            let name_len = name_bytes.len() as u16;

            let mut lfh = Vec::with_capacity(30 + name_bytes.len());
            lfh.extend_from_slice(&0x0403_4B50u32.to_le_bytes());
            lfh.extend_from_slice(&20u16.to_le_bytes());
            lfh.extend_from_slice(&0x0800u16.to_le_bytes());
            lfh.extend_from_slice(&0u16.to_le_bytes());
            lfh.extend_from_slice(&0u16.to_le_bytes());
            lfh.extend_from_slice(&0x5981u16.to_le_bytes());
            lfh.extend_from_slice(&crc.to_le_bytes());
            lfh.extend_from_slice(&size.to_le_bytes());
            lfh.extend_from_slice(&size.to_le_bytes());
            lfh.extend_from_slice(&name_len.to_le_bytes());
            lfh.extend_from_slice(&0u16.to_le_bytes());
            lfh.extend_from_slice(&name_bytes);

            offset += lfh.len() as u64;
            if tx.send(Ok(Bytes::from(lfh))).await.is_err() {
                return;
            }

            loop {
                match file.read(&mut chunk_buf).await {
                    Ok(0) => break,
                    Ok(n) => {
                        offset += n as u64;
                        if tx
                            .send(Ok(Bytes::copy_from_slice(&chunk_buf[..n])))
                            .await
                            .is_err()
                        {
                            return;
                        }
                    }
                    Err(e) => {
                        let _ = tx.send(Err(e)).await;
                        return;
                    }
                }
            }

            cd_records.push(CentralDirRecord {
                filename: name_bytes,
                crc32: crc,
                size,
                local_offset,
            });
        }

        let cd_offset = offset as u32;
        let mut cd_buf = Vec::new();
        for rec in &cd_records {
            let name_len = rec.filename.len() as u16;
            cd_buf.extend_from_slice(&0x0201_4B50u32.to_le_bytes());
            cd_buf.extend_from_slice(&20u16.to_le_bytes());
            cd_buf.extend_from_slice(&20u16.to_le_bytes());
            cd_buf.extend_from_slice(&0x0800u16.to_le_bytes());
            cd_buf.extend_from_slice(&0u16.to_le_bytes());
            cd_buf.extend_from_slice(&0u16.to_le_bytes());
            cd_buf.extend_from_slice(&0x5981u16.to_le_bytes());
            cd_buf.extend_from_slice(&rec.crc32.to_le_bytes());
            cd_buf.extend_from_slice(&rec.size.to_le_bytes());
            cd_buf.extend_from_slice(&rec.size.to_le_bytes());
            cd_buf.extend_from_slice(&name_len.to_le_bytes());
            cd_buf.extend_from_slice(&0u16.to_le_bytes());
            cd_buf.extend_from_slice(&0u16.to_le_bytes());
            cd_buf.extend_from_slice(&0u16.to_le_bytes());
            cd_buf.extend_from_slice(&0u16.to_le_bytes());
            cd_buf.extend_from_slice(&0u32.to_le_bytes());
            cd_buf.extend_from_slice(&rec.local_offset.to_le_bytes());
            cd_buf.extend_from_slice(&rec.filename);
        }

        let cd_size = cd_buf.len() as u32;
        let entry_count = cd_records.len() as u16;
        cd_buf.extend_from_slice(&0x0605_4B50u32.to_le_bytes());
        cd_buf.extend_from_slice(&0u16.to_le_bytes());
        cd_buf.extend_from_slice(&0u16.to_le_bytes());
        cd_buf.extend_from_slice(&entry_count.to_le_bytes());
        cd_buf.extend_from_slice(&entry_count.to_le_bytes());
        cd_buf.extend_from_slice(&cd_size.to_le_bytes());
        cd_buf.extend_from_slice(&cd_offset.to_le_bytes());
        cd_buf.extend_from_slice(&0u16.to_le_bytes());

        let _ = tx.send(Ok(Bytes::from(cd_buf))).await;
    });

    let body_stream = stream::unfold(rx, |mut rx| async move {
        rx.recv().await.map(|item| (item, rx))
    });

    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/zip".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{archive_stem}.zip\""),
            ),
            (header::CACHE_CONTROL, "no-store".to_string()),
        ],
        Body::from_stream(body_stream),
    )
        .into_response()
}
