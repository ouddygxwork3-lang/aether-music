//! Android JNI cdylib (`libaether_android.so`) embedding `aether-server` on `127.0.0.1:0`.
//!
//! Exports exact §7.2 symbols for `app.aethermusic.player.NativeBridge`:
//! - `Java_app_aethermusic_player_NativeBridge_startServer(env, class, data_dir, web_dir) -> jint`
//! - `Java_app_aethermusic_player_NativeBridge_stopServer(env, class)`
//! - `Java_app_aethermusic_player_NativeBridge_getServerPort(env, class) -> jint`

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use aether_server::{start_server_with_shutdown, ServerConfig};
use jni::objects::{JClass, JString};
use jni::sys::jint;
use jni::JNIEnv;
use once_cell::sync::Lazy;
use tokio::runtime::{Builder, Runtime};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

struct RunningServer {
    port: u16,
    shutdown_tx: Option<oneshot::Sender<()>>,
    _task: JoinHandle<()>,
    runtime: Runtime,
}

static SERVER_STATE: Lazy<Mutex<Option<RunningServer>>> = Lazy::new(|| Mutex::new(None));

/// Starts the embedded Axum server strictly on `127.0.0.1:0` (ephemeral loopback port).
/// Idempotent: if already running, returns the existing bound port.
///
/// Error codes (§7.2):
/// - `-1`: invalid JNI strings
/// - `-2`: Tokio runtime initialization failed
/// - `-3`: server bind/start failed
#[no_mangle]
pub extern "system" fn Java_app_aethermusic_player_NativeBridge_startServer(
    mut env: JNIEnv,
    _class: JClass,
    data_dir: JString,
    web_dir: JString,
) -> jint {
    let result = catch_unwind(AssertUnwindSafe(|| {
        let mut guard = match SERVER_STATE.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };

        // Idempotent: return existing bound port if already running
        if let Some(running) = guard.as_ref() {
            return running.port as jint;
        }

        let data_dir_str: String = match env.get_string(&data_dir) {
            Ok(s) => s.into(),
            Err(_) => return -1,
        };
        let web_dir_str: String = match env.get_string(&web_dir) {
            Ok(s) => s.into(),
            Err(_) => return -1,
        };

        if data_dir_str.trim().is_empty() {
            return -1;
        }

        let runtime = match Builder::new_multi_thread()
            .worker_threads(4)
            .thread_name("aether-android-rt")
            .enable_all()
            .build()
        {
            Ok(rt) => rt,
            Err(_) => return -2,
        };

        let web_opt = if web_dir_str.trim().is_empty() {
            None
        } else {
            Some(PathBuf::from(web_dir_str))
        };

        let config = ServerConfig {
            data_dir: PathBuf::from(data_dir_str),
            web_dir: web_opt,
            apk_dir: None,
            is_android: true,
            password: None,
        };

        let loopback = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0);
        let started = runtime.block_on(start_server_with_shutdown(loopback, config));
        match started {
            Ok((port, shutdown_tx, task)) => {
                *guard = Some(RunningServer {
                    port,
                    shutdown_tx: Some(shutdown_tx),
                    _task: task,
                    runtime,
                });
                port as jint
            }
            Err(_) => {
                runtime.shutdown_timeout(Duration::from_millis(500));
                -3
            }
        }
    }));

    result.unwrap_or(-3)
}

/// Gracefully shuts down the embedded loopback server (no-op if not running).
#[no_mangle]
pub extern "system" fn Java_app_aethermusic_player_NativeBridge_stopServer(
    _env: JNIEnv,
    _class: JClass,
) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let taken = {
            let mut guard = match SERVER_STATE.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            guard.take()
        };

        if let Some(mut running) = taken {
            if let Some(tx) = running.shutdown_tx.take() {
                let _ = tx.send(());
            }
            running.runtime.shutdown_timeout(Duration::from_secs(2));
        }
    }));
}

/// Returns the currently bound loopback TCP port, or 0 if not running.
#[no_mangle]
pub extern "system" fn Java_app_aethermusic_player_NativeBridge_getServerPort(
    _env: JNIEnv,
    _class: JClass,
) -> jint {
    let result = catch_unwind(AssertUnwindSafe(|| {
        let guard = match SERVER_STATE.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.as_ref().map(|r| r.port as jint).unwrap_or(0)
    }));

    result.unwrap_or(0)
}
