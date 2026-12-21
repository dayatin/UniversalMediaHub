//! API routes and HTTP endpoint definitions (`FR-HOST-001`, `FR-NET-001`).

#![forbid(unsafe_code)]

pub mod admin;
pub mod ai;
pub mod analytics;
pub mod auth;
pub mod casting;
pub mod collections;
pub mod docs;
pub(crate) mod enrich;
pub mod federation;
pub mod federation_proxy;
pub mod files;
pub mod health;
pub mod media;
pub mod metrics;
pub mod network;
pub mod pairing;
pub mod photos_ops;
pub mod relay;
pub mod remote_access;
pub mod shares;
pub mod storage;
pub mod streaming;
pub mod sync;
pub mod system;
pub(crate) mod zip_stream;
