use std::{path::PathBuf, sync::Arc};

use anyhow::{Context, Result, anyhow};
use tokio::net::TcpListener;
use tracing_subscriber::{EnvFilter, fmt, prelude::*, registry};

mod config;
mod error;
mod parse;
mod routes;
mod sheets;

use crate::{config::Config, routes::AppState, sheets::SheetsClient};

#[tokio::main]
async fn main() -> Result<()> {
    // rustls 0.23 may have multiple CryptoProviders compiled in (ring + aws-lc-rs)
    // through transitive deps. Pin one before any TLS handshake happens.
    // Deprecated only for lacking post-quantum key exchange.
    #[expect(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    provider
        .install_default()
        .map_err(|_| anyhow!("a rustls CryptoProvider was already installed"))?;

    registry()
        .with(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .with(
            fmt::layer()
                .json()
                .flatten_event(true)
                .with_current_span(true)
                .with_span_list(true)
                .with_writer(std::io::stdout),
        )
        .init();

    let tournaments_path = env_path("TOURNAMENTS_PATH", "tournaments.toml");
    let config_path = env_path("CONFIG_PATH", "config.toml");
    let sheet_ids_path = env_path("SHEET_IDS_PATH", "sheet-ids.toml");
    tracing::info!(
        tournaments_path = %tournaments_path.display(),
        config_path = %config_path.display(),
        sheet_ids_path = %sheet_ids_path.display(),
        "loading configuration"
    );
    let config =
        Config::load(&config_path, &tournaments_path, &sheet_ids_path).context("loading config")?;
    tracing::info!(
        tournament_count = config.tournaments.len(),
        "loaded configuration"
    );

    let sheets = SheetsClient::new()
        .await
        .context("constructing Sheets client")?;

    let bind_addr = config.server.bind_addr.clone();
    let port = config.server.port;
    let state = Arc::new(AppState { config, sheets });
    let app = routes::router(state);

    let listener = TcpListener::bind((bind_addr.as_str(), port))
        .await
        .with_context(|| format!("binding to {bind_addr}:{port}"))?;
    tracing::info!(%bind_addr, port, "listening for requests");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("Axum server error")?;
    Ok(())
}

fn env_path(var: &str, default: &str) -> PathBuf {
    std::env::var_os(var).map_or_else(|| PathBuf::from(default), PathBuf::from)
}

async fn shutdown_signal() {
    use tokio::signal::{
        ctrl_c,
        unix::{SignalKind, signal},
    };
    match signal(SignalKind::terminate()) {
        // A failed Ctrl-C listener disables its branch instead of shutting down.
        Ok(mut sigterm) => tokio::select! {
            _ = sigterm.recv() => tracing::info!("received SIGTERM, shutting down"),
            Ok(()) = ctrl_c() => tracing::info!("received SIGINT, shutting down"),
        },
        Err(e) => {
            tracing::warn!(error = %e, "can't listen for SIGTERM; only Ctrl-C shuts down");
            match ctrl_c().await {
                Ok(()) => tracing::info!("received SIGINT, shutting down"),
                Err(e) => {
                    tracing::error!(error = %e, "can't listen for Ctrl-C either; no signal shuts down");
                    std::future::pending::<()>().await;
                }
            }
        }
    }
}
