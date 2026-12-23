use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;

use aether_server::{build_router, detect_lan_ip, AppState, ServerConfig};
use clap::Parser;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[derive(Debug, Parser)]
#[command(name = "aether-server", version, about = "Aether Music Player HTTP Backend")]
struct Cli {
    /// Host/IP address to bind (default 127.0.0.1; pass 0.0.0.0 for LAN access).
    #[arg(long = "bind", alias = "host", env = "AETHER_HOST", default_value = "127.0.0.1")]
    host: IpAddr,

    /// TCP port to listen on (default 8787).
    #[arg(short = 'p', long = "port", env = "AETHER_PORT", default_value_t = 8787)]
    port: u16,

    /// Persistent data directory for SQLite database & local audio uploads.
    #[arg(long = "data-dir", env = "AETHER_DATA_DIR", default_value = "data")]
    data_dir: PathBuf,

    /// Compiled static Web UI directory (`web/dist`).
    #[arg(long = "web-dir", env = "AETHER_WEB_DIR", default_value = "web/dist")]
    web_dir: PathBuf,

    /// Directory containing compiled Android APKs (`dist/apk`).
    #[arg(long = "apk-dir", env = "AETHER_APK_DIR", default_value = "dist/apk")]
    apk_dir: PathBuf,

    /// Require this password for the library and streams (recommended with `--bind 0.0.0.0`).
    #[arg(long, env = "AETHER_PASSWORD", hide_env_values = true)]
    password: Option<String>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("aether_server=info,aether_core=info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let cli = Cli::parse();
    let config = ServerConfig {
        data_dir: cli.data_dir,
        web_dir: Some(cli.web_dir),
        apk_dir: Some(cli.apk_dir),
        is_android: false,
        password: cli.password,
    };

    let state = AppState::new(config)?;
    let addr = SocketAddr::new(cli.host, cli.port);
    let listener = TcpListener::bind(addr).await?;
    let local_addr = listener.local_addr()?;
    state.set_bound_port(local_addr.port());

    if !local_addr.ip().is_loopback() && !state.auth.is_enabled() {
        tracing::warn!(
            "Listening on {local_addr} without a password: anyone who can reach this port can \
             change your library. Set AETHER_PASSWORD to require a login."
        );
    }

    let router = build_router(state).await;

    tracing::info!("Aether Music Server v{} listening on http://{}", env!("CARGO_PKG_VERSION"), local_addr);
    if local_addr.ip().is_unspecified() {
        if let Some(lan_ip) = detect_lan_ip() {
            tracing::info!("LAN access URL: http://{}:{}", lan_ip, local_addr.port());
        }
    }

    axum::serve(listener, router)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    tracing::info!("Aether server shut down cleanly");
    Ok(())
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("Shutdown signal received");
}
