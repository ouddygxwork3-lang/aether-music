package app.aethermusic.player

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import android.view.HapticFeedbackConstants
import android.view.View
import android.webkit.JavascriptInterface
import org.json.JSONObject
import java.util.Base64
import java.util.Locale

internal interface NativeBridgeHost {
    fun getLocalServerPort(): Int
    fun getCurrentWebViewOrigin(): String?
    fun getAnchorView(): View?
    fun onSystemBarStyleChanged(darkIcons: Boolean)
    fun onRemoteServerUrlChanged(newRemoteUrl: String)
    fun onMetadataUpdated(metadata: NowPlayingMetadata)
    fun onPlaybackStateUpdated(
        isPlaying: Boolean,
        positionMs: Long,
        durationMs: Long,
        playbackSpeed: Float,
    )
    fun onTransitioningChanged(transitioning: Boolean)
    fun onOpenBatteryOptimizationSettings()
    fun onSaveFile(file: PendingFileSave)
}

/**
 * Exposed as `window.AetherNative` inside MainActivity's WebView.
 * Strictly implements ARCHITECTURE_SPEC.md §7.3 and verifies the current WebView origin
 * on every call (§9 row 10).
 */
class AetherJsBridge internal constructor(
    private val appContext: Context,
    private val host: NativeBridgeHost,
) {
    private companion object {
        /** About 48 MB of content, so that a runaway page cannot exhaust the heap. */
        const val MAX_SAVE_BASE64_LENGTH = 64 * 1024 * 1024
    }

    private val mainHandler = Handler(Looper.getMainLooper())

    private fun isTrustedOrigin(): Boolean {
        val currentOrigin = host.getCurrentWebViewOrigin() ?: return false
        val localPort = host.getLocalServerPort()
        if (localPort in 1..65535 && currentOrigin == "http://127.0.0.1:$localPort") {
            return true
        }
        val remoteUrl = ServerPrefs.getRemoteServerUrl(appContext)
        if (remoteUrl.isNotEmpty()) {
            val remoteOrigin = ServerPrefs.extractOrigin(remoteUrl)
            if (remoteOrigin != null && currentOrigin == remoteOrigin) {
                return true
            }
        }
        return false
    }

    @JavascriptInterface
    fun updateMetadata(metadataJson: String?) {
        if (!isTrustedOrigin() || metadataJson.isNullOrBlank()) return
        try {
            val obj = JSONObject(metadataJson)
            val artworkRaw = if (obj.isNull("artworkUrl")) null else obj.optString("artworkUrl", "").trim().ifEmpty { null }
            val metadata = NowPlayingMetadata(
                videoId = obj.optString("videoId", "").take(64),
                title = obj.optString("title", "Aether").take(256),
                artist = obj.optString("artist", "").take(256),
                album = obj.optString("album", "").take(256),
                artworkUrl = artworkRaw?.take(2048),
                durationMs = obj.optLong("durationMs", 0L).coerceAtLeast(0L),
                positionMs = obj.optLong("positionMs", 0L).coerceAtLeast(0L),
                isPlaying = obj.optBoolean("isPlaying", false),
                isLiked = obj.optBoolean("isLiked", false),
                canSkipPrev = obj.optBoolean("canSkipPrev", true),
                canSkipNext = obj.optBoolean("canSkipNext", true),
            )
            host.onMetadataUpdated(metadata)
        } catch (_: Exception) {
            // Ignore malformed JSON payloads
        }
    }

    @JavascriptInterface
    fun updatePlaybackState(
        isPlaying: Boolean,
        positionMs: Double,
        durationMs: Double,
        playbackSpeed: Double,
    ) {
        if (!isTrustedOrigin()) return
        val safePos = if (positionMs.isFinite()) positionMs.toLong().coerceAtLeast(0L) else 0L
        val safeDur = if (durationMs.isFinite()) durationMs.toLong().coerceAtLeast(0L) else 0L
        val safeSpeed = if (playbackSpeed.isFinite() && playbackSpeed > 0.0) {
            playbackSpeed.toFloat().coerceIn(0.25f, 4.0f)
        } else {
            1.0f
        }
        host.onPlaybackStateUpdated(isPlaying, safePos, safeDur, safeSpeed)
    }

    @JavascriptInterface
    fun setTransitioning(transitioning: Boolean) {
        if (!isTrustedOrigin()) return
        host.onTransitioningChanged(transitioning)
    }

    @JavascriptInterface
    fun openBatteryOptimizationSettings() {
        if (!isTrustedOrigin()) return
        mainHandler.post {
            host.onOpenBatteryOptimizationSettings()
        }
    }

    @JavascriptInterface
    fun isIgnoringBatteryOptimizations(): Boolean {
        if (!isTrustedOrigin()) return false
        return try {
            val pm = appContext.getSystemService(Context.POWER_SERVICE) as? PowerManager
            pm?.isIgnoringBatteryOptimizations(appContext.packageName) == true
        } catch (_: Exception) {
            false
        }
    }

    @JavascriptInterface
    fun getServerBaseUrl(): String {
        if (!isTrustedOrigin()) return ""
        val remote = ServerPrefs.getRemoteServerUrl(appContext)
        return if (remote.isNotEmpty()) remote else ""
    }

    @JavascriptInterface
    fun getRemoteServerUrl(): String {
        if (!isTrustedOrigin()) return ""
        return ServerPrefs.getRemoteServerUrl(appContext)
    }

    @JavascriptInterface
    fun setRemoteServerUrl(url: String?): Boolean {
        if (!isTrustedOrigin()) return false
        val candidate = url ?: ""
        val saved = ServerPrefs.setRemoteServerUrl(appContext, candidate)
        if (saved) {
            val normalized = ServerPrefs.getRemoteServerUrl(appContext)
            mainHandler.post {
                host.onRemoteServerUrlChanged(normalized)
            }
        }
        return saved
    }

    @JavascriptInterface
    fun haptic(kind: String?) {
        if (!isTrustedOrigin()) return
        val feedbackConstant = when (kind?.lowercase(Locale.ROOT)) {
            "heavy" -> HapticFeedbackConstants.LONG_PRESS
            "toggle" -> HapticFeedbackConstants.KEYBOARD_TAP
            "select" -> HapticFeedbackConstants.CONTEXT_CLICK
            else -> HapticFeedbackConstants.CLOCK_TICK
        }
        mainHandler.post {
            host.getAnchorView()?.performHapticFeedback(feedbackConstant)
        }
    }

    @JavascriptInterface
    fun setSystemBarStyle(darkIcons: Boolean) {
        if (!isTrustedOrigin()) return
        mainHandler.post {
            host.onSystemBarStyleChanged(darkIcons)
        }
    }

    @JavascriptInterface
    fun shareTrack(title: String?, artist: String?, url: String?) {
        if (!isTrustedOrigin()) return
        val cleanTitle = title?.trim().orEmpty().take(256)
        val cleanArtist = artist?.trim().orEmpty().take(256)
        val cleanUrl = url?.trim().orEmpty().take(2048)

        val header = when {
            cleanTitle.isNotEmpty() && cleanArtist.isNotEmpty() -> "$cleanTitle — $cleanArtist"
            cleanTitle.isNotEmpty() -> cleanTitle
            else -> "Aether"
        }
        val body = if (cleanUrl.isNotEmpty()) "$header\n$cleanUrl" else header

        mainHandler.post {
            try {
                val sendIntent = Intent(Intent.ACTION_SEND).apply {
                    type = "text/plain"
                    putExtra(Intent.EXTRA_SUBJECT, header)
                    putExtra(Intent.EXTRA_TEXT, body)
                }
                val chooser = Intent.createChooser(
                    sendIntent,
                    appContext.getString(R.string.share_chooser_title),
                ).apply {
                    addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                }
                appContext.startActivity(chooser)
            } catch (_: Exception) {
                // Ignore if no share target exists
            }
        }
    }

    /**
     * Lets the user choose where to save a file and writes it there. The outcome goes to
     * `window.__aetherFileSaveResult({ requestId, status })`, with status "saved", "cancelled" or
     * "failed". Returns false if the request was refused; no outcome follows then.
     */
    @JavascriptInterface
    fun saveFile(requestId: String?, fileName: String?, mimeType: String?, base64Data: String?): Boolean {
        if (!isTrustedOrigin()) return false
        if (requestId.isNullOrEmpty() || requestId.length > 64) return false
        if (base64Data == null || base64Data.length > MAX_SAVE_BASE64_LENGTH) return false
        val bytes = try {
            Base64.getDecoder().decode(base64Data)
        } catch (_: IllegalArgumentException) {
            return false
        }
        val file = PendingFileSave(
            requestId = requestId,
            fileName = DocumentFiles.safeName(fileName),
            mimeType = DocumentFiles.safeMimeType(mimeType),
            bytes = bytes,
        )
        mainHandler.post {
            host.onSaveFile(file)
        }
        return true
    }

    @JavascriptInterface
    fun openExternalUrl(url: String?) {
        if (!isTrustedOrigin()) return
        val validated = ServerPrefs.normalizeAndValidateUrl(url ?: "") ?: return
        mainHandler.post {
            try {
                val intent = Intent(Intent.ACTION_VIEW, Uri.parse(validated)).apply {
                    addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                }
                appContext.startActivity(intent)
            } catch (_: Exception) {
                // Ignore if no browser available
            }
        }
    }

    @JavascriptInterface
    fun getAppInfo(): String {
        if (!isTrustedOrigin()) return "{}"
        val json = JSONObject().apply {
            put("platform", "android")
            put("versionName", BuildConfig.VERSION_NAME)
            put("versionCode", BuildConfig.VERSION_CODE)
            put("localPort", host.getLocalServerPort())
            put("remoteServerUrl", ServerPrefs.getRemoteServerUrl(appContext))
        }
        return json.toString()
    }
}
