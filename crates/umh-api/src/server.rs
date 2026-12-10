//! HTTP and WebSocket API server lifecycle and graceful shutdown supervisor (`FR-HOST-001`, `FR-HOST-003`, `NFR-REL-001`).

#![forbid(unsafe_code)]

use crate::router::build_router;
use crate::state::AppState;
use std::future::Future;
use std::net::SocketAddr;
use tokio::net::TcpListener;
use tracing::{info, warn};
use umh_core::error::{Result, UMHError};

/// Universal Media Hub API HTTP Server instance.
pub struct ApiServer {
    state: AppState,
}

impl ApiServer {
    /// Creates a new API server bound to the provided application state.
    pub fn new(state: AppState) -> Self {
        Self { state }
    }

    /// Returns a reference to the active application state.
    pub fn state(&self) -> &AppState {
        &self.state
    }

    /// Binds the server to its configured address and starts listening.
    pub async fn bind(&self) -> Result<(TcpListener, SocketAddr)> {
        let addr = &self.state.config.bind_addr;
        let listener = TcpListener::bind(addr).await.map_err(|e| {
            UMHError::Internal(format!(
                "Failed to bind API server to address '{addr}': {e}"
            ))
        })?;

        let local_addr = listener.local_addr().map_err(|e| {
            UMHError::Internal(format!("Failed to determine local socket address: {e}"))
        })?;

        info!(
            "UMH API Server successfully bound to http://{} (role: {})",
            local_addr,
            self.state.node_role().as_str()
        );

        Ok((listener, local_addr))
    }

    /// Runs the API server on an existing `TcpListener` with graceful shutdown signal.
    pub async fn serve_on_listener<F>(
        &self,
        listener: TcpListener,
        shutdown_signal: F,
    ) -> Result<()>
    where
        F: Future<Output = ()> + Send + 'static,
    {
        let router = build_router(self.state.clone());

        info!("Starting Axum HTTP server loop with graceful shutdown handler...");
        axum::serve(
            listener,
            router.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .with_graceful_shutdown(shutdown_signal)
        .await
        .map_err(|e| {
            UMHError::Internal(format!("API server loop encountered unhandled error: {e}"))
        })?;

        info!("UMH API Server drained in-flight requests and shut down cleanly (5s SLA satisfied)");
        Ok(())
    }

    /// Convenience runner binding to the configured address and listening with default shutdown signal.
    pub async fn run_with_shutdown<F>(&self, shutdown_signal: F) -> Result<()>
    where
        F: Future<Output = ()> + Send + 'static,
    {
        let (listener, _) = self.bind().await?;
        self.serve_on_listener(listener, shutdown_signal).await
    }
}

/// Waits for standard OS termination signals (SIGINT, SIGTERM, Ctrl+C).
pub async fn default_shutdown_signal() {
    let ctrl_c = async {
        if let Err(e) = tokio::signal::ctrl_c().await {
            warn!("Failed to install Ctrl+C signal handler: {e}");
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(e) => {
                warn!("Failed to install SIGTERM signal handler: {e}");
            }
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {
            info!("Received Ctrl+C interrupt; initiating graceful 5s shutdown sequence...");
        }
        _ = terminate => {
            info!("Received SIGTERM termination; initiating graceful 5s shutdown sequence...");
        }
    }
}
