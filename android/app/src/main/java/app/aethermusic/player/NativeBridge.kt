package app.aethermusic.player

/**
 * JNI bridge to the embedded Rust Axum engine (`libaether_android.so`).
 * Exact contract defined in ARCHITECTURE_SPEC.md §7.2.
 */
object NativeBridge {
    init {
        System.loadLibrary("aether_android")
    }

    /**
     * Starts the embedded Axum server bound strictly to 127.0.0.1:0 (ephemeral loopback port).
     * Idempotent: if already running, returns the existing bound port.
     *
     * @param dataDir Absolute path to app-private data dir (Context.filesDir/data) for SQLite + local audio.
     * @param webDir  Absolute path to extracted static SPA directory (Context.filesDir/web).
     * @return Bound TCP port (1024..65535) on success, or negative error code on failure:
     *         -1 = invalid JNI strings, -2 = runtime init failed, -3 = bind/start failed.
     */
    @JvmStatic
    external fun startServer(dataDir: String, webDir: String): Int

    /** Gracefully shuts down the embedded server (no-op if not running). */
    @JvmStatic
    external fun stopServer()

    /** Returns the currently bound loopback port, or 0 if not running. */
    @JvmStatic
    external fun getServerPort(): Int
}
