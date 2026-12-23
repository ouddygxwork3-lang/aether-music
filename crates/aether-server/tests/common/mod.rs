use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;

use aether_server::{start_server_with_shutdown, ServerConfig};
use tokio::sync::oneshot;
use uuid::Uuid;

/// A real server on an ephemeral loopback port. Dropping it stops the server and removes its data.
pub struct TestServer {
    pub base: String,
    root: PathBuf,
    _shutdown: oneshot::Sender<()>,
}

impl Drop for TestServer {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[allow(dead_code)] // each test binary uses only one of the two
pub async fn spawn() -> TestServer {
    spawn_with(None).await
}

pub async fn spawn_with(password: Option<&str>) -> TestServer {
    let root = std::env::temp_dir().join(format!("aether_srv_{}", Uuid::new_v4()));
    let web_dir = root.join("web");
    std::fs::create_dir_all(&web_dir).unwrap();
    std::fs::write(
        web_dir.join("index.html"),
        "<html><body>Aether SPA</body></html>",
    )
    .unwrap();

    let config = ServerConfig {
        data_dir: root.join("data"),
        web_dir: Some(web_dir),
        apk_dir: None,
        is_android: false,
        password: password.map(str::to_string),
    };
    let loopback = SocketAddr::from((Ipv4Addr::LOCALHOST, 0));
    let (port, shutdown, _task) = start_server_with_shutdown(loopback, config).await.unwrap();
    TestServer {
        base: format!("http://127.0.0.1:{port}"),
        root,
        _shutdown: shutdown,
    }
}
