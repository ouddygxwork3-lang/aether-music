package app.aethermusic.player

import android.content.Context
import android.content.res.AssetManager
import android.net.Uri
import java.io.File
import java.io.FileOutputStream
import java.security.MessageDigest
import java.util.Locale

internal object ServerPrefs {
    private const val PREFS_NAME = "aether_native_prefs"
    private const val KEY_REMOTE_SERVER_URL = "remote_server_url"
    private const val KEY_EXTRACTED_WEB_MARKER = "extracted_web_marker"
    private const val WEB_ASSET_ROOT = "web"

    fun getRemoteServerUrl(context: Context): String {
        val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        // Older versions saved http:// addresses, which Android then refused to open.
        return normalizeAndValidateUrl(prefs.getString(KEY_REMOTE_SERVER_URL, "").orEmpty()).orEmpty()
    }

    /**
     * Validates and saves the remote server URL override.
     * Passing an empty/blank string clears the override and restores the local embedded engine.
     * Returns true if valid and persisted, false otherwise.
     */
    fun setRemoteServerUrl(context: Context, rawUrl: String): Boolean {
        val trimmed = rawUrl.trim()
        val normalized = if (trimmed.isEmpty()) {
            ""
        } else {
            normalizeAndValidateUrl(trimmed) ?: return false
        }

        context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            .edit()
            .putString(KEY_REMOTE_SERVER_URL, normalized)
            .apply()
        return true
    }

    fun clearRemoteServerUrl(context: Context) {
        context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            .edit()
            .putString(KEY_REMOTE_SERVER_URL, "")
            .apply()
    }

    /**
     * Normalizes an https remote server URL and rejects credentials, other schemes,
     * whitespace/control chars, or invalid ports. Plain http is only for this phone itself:
     * `network_security_config.xml` blocks it everywhere else.
     */
    fun normalizeAndValidateUrl(raw: String): String? {
        val trimmed = raw.trim()
        if (trimmed.isEmpty() || trimmed.length > 2048) return null
        if (trimmed.any { it.isWhitespace() || it.code < 0x20 || it.code == 0x7F }) return null

        val uri = try {
            Uri.parse(trimmed)
        } catch (_: Exception) {
            return null
        }

        val scheme = uri.scheme?.lowercase(Locale.ROOT) ?: return null
        if (scheme != "http" && scheme != "https") return null

        // Reject embedded userinfo (username:password@host)
        if (!uri.userInfo.isNullOrEmpty()) return null

        val host = uri.host?.trim()?.lowercase(Locale.ROOT) ?: return null
        if (host.isEmpty()) return null
        if (scheme == "http" && host != "127.0.0.1" && host != "localhost") return null

        val port = uri.port
        if (port != -1 && (port !in 1..65535)) return null

        val builder = StringBuilder()
        builder.append(scheme).append("://").append(host)
        if (port != -1 && !((scheme == "http" && port == 80) || (scheme == "https" && port == 443))) {
            builder.append(':').append(port)
        }
        val path = uri.encodedPath?.trimEnd('/').orEmpty()
        if (path.isNotEmpty()) {
            builder.append(path)
        }
        return builder.toString()
    }

    /**
     * Extracts canonical origin "scheme://host:effectivePort" for strict WebView origin verification.
     */
    fun extractOrigin(rawUrl: String?): String? {
        if (rawUrl.isNullOrBlank()) return null
        val uri = try {
            Uri.parse(rawUrl)
        } catch (_: Exception) {
            return null
        }
        val scheme = uri.scheme?.lowercase(Locale.ROOT) ?: return null
        if (scheme != "http" && scheme != "https") return null
        if (!uri.userInfo.isNullOrEmpty()) return null

        val host = uri.host?.lowercase(Locale.ROOT)?.takeIf { it.isNotBlank() } ?: return null
        val port = when {
            uri.port in 1..65535 -> uri.port
            scheme == "https" -> 443
            else -> 80
        }
        return "$scheme://$host:$port"
    }

    /**
     * Copies bundled `assets/web/` into `filesDir/web` only when `versionCode` (or bundled
     * `index.html` digest) changed, or when `filesDir/web/index.html` is missing.
     * Extracts atomically via a temporary sibling directory to prevent partial writes.
     */
    fun ensureWebAssetsExtracted(context: Context): File {
        val webDir = File(context.filesDir, "web")
        val indexFile = File(webDir, "index.html")
        val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

        val currentMarker = computeWebBundleMarker(context.assets)
        val savedMarker = prefs.getString(KEY_EXTRACTED_WEB_MARKER, null)

        if (savedMarker == currentMarker && indexFile.isFile && indexFile.length() > 0L) {
            return webDir
        }

        val tempDir = File(context.filesDir, "web_staging")
        if (tempDir.exists()) {
            tempDir.deleteRecursively()
        }
        tempDir.mkdirs()

        copyAssetTree(context.assets, WEB_ASSET_ROOT, tempDir)

        val stagedIndex = File(tempDir, "index.html")
        if (!stagedIndex.isFile || stagedIndex.length() == 0L) {
            tempDir.deleteRecursively()
            throw IllegalStateException("Bundled web assets missing index.html")
        }

        val backupDir = File(context.filesDir, "web_old")
        if (backupDir.exists()) {
            backupDir.deleteRecursively()
        }
        if (webDir.exists() && !webDir.renameTo(backupDir)) {
            webDir.deleteRecursively()
        }
        if (!tempDir.renameTo(webDir)) {
            // Fallback copy if rename fails across filesystem boundaries
            webDir.mkdirs()
            tempDir.copyRecursively(webDir, overwrite = true)
            tempDir.deleteRecursively()
        }
        if (backupDir.exists()) {
            backupDir.deleteRecursively()
        }

        prefs.edit().putString(KEY_EXTRACTED_WEB_MARKER, currentMarker).apply()
        return webDir
    }

    private fun computeWebBundleMarker(assets: AssetManager): String {
        val digest = MessageDigest.getInstance("SHA-256")
        try {
            assets.open("$WEB_ASSET_ROOT/index.html").use { input ->
                val buf = ByteArray(4096)
                while (true) {
                    val n = input.read(buf)
                    if (n <= 0) break
                    digest.update(buf, 0, n)
                }
            }
        } catch (_: Exception) {
            // Fallback to versionCode-only marker
        }
        val hex = digest.digest().joinToString("") { "%02x".format(it) }.take(16)
        return "${BuildConfig.VERSION_CODE}:$hex"
    }

    private fun copyAssetTree(assets: AssetManager, assetPath: String, targetDir: File) {
        val entries = assets.list(assetPath) ?: return
        if (entries.isEmpty()) {
            return
        }
        targetDir.mkdirs()
        for (entry in entries) {
            val childAssetPath = "$assetPath/$entry"
            val childEntries = assets.list(childAssetPath)
            if (childEntries != null && childEntries.isNotEmpty()) {
                copyAssetTree(assets, childAssetPath, File(targetDir, entry))
            } else {
                val outFile = File(targetDir, entry)
                assets.open(childAssetPath).use { input ->
                    FileOutputStream(outFile).use { output ->
                        val buffer = ByteArray(16 * 1024)
                        while (true) {
                            val read = input.read(buffer)
                            if (read <= 0) break
                            output.write(buffer, 0, read)
                        }
                        output.flush()
                    }
                }
            }
        }
    }
}
