package app.aethermusic.player

import java.lang.ref.WeakReference

internal data class NowPlayingMetadata(
    val videoId: String,
    val title: String,
    val artist: String,
    val album: String,
    val artworkUrl: String?,
    val durationMs: Long,
    val positionMs: Long,
    val isPlaying: Boolean,
    val isLiked: Boolean,
    val canSkipPrev: Boolean,
    val canSkipNext: Boolean,
)

internal data class PlaybackSnapshot(
    val isPlaying: Boolean = false,
    val positionMs: Long = 0L,
    val durationMs: Long = 0L,
    val playbackSpeed: Float = 1.0f,
    val isTransitioning: Boolean = false,
)

internal fun interface MediaActionDispatcher {
    fun dispatch(type: String, positionMs: Long?)
}

internal fun interface KeepAwakeListener {
    fun onKeepAwakeChanged(keepAwake: Boolean)
}

/**
 * Process-local bridge connecting PlaybackService (MediaSession/notification controls)
 * with MainActivity's WebView (`window.__aetherMediaAction`).
 * It keeps only weak references, so callers must hold on to the listeners they set.
 */
internal object PlaybackBridge {
    @Volatile
    private var dispatcherRef: WeakReference<MediaActionDispatcher>? = null

    @Volatile
    private var keepAwakeListenerRef: WeakReference<KeepAwakeListener>? = null

    @Volatile
    var latestMetadata: NowPlayingMetadata? = null

    @Volatile
    var latestPlaybackState: PlaybackSnapshot = PlaybackSnapshot()

    @Volatile
    var isInPauseGracePeriod: Boolean = false

    @Volatile
    var localServerPort: Int = 0

    @Volatile
    var activeRemoteOrigin: String? = null

    fun setDispatcher(dispatcher: MediaActionDispatcher?) {
        dispatcherRef = if (dispatcher != null) WeakReference(dispatcher) else null
    }

    fun setKeepAwakeListener(listener: KeepAwakeListener?) {
        keepAwakeListenerRef = if (listener != null) WeakReference(listener) else null
    }

    fun shouldKeepWebViewAwake(): Boolean =
        latestPlaybackState.isPlaying || latestPlaybackState.isTransitioning || isInPauseGracePeriod

    fun notifyKeepAwakeChanged() {
        keepAwakeListenerRef?.get()?.onKeepAwakeChanged(shouldKeepWebViewAwake())
    }

    fun dispatchMediaAction(type: String, positionMs: Long? = null) {
        dispatcherRef?.get()?.dispatch(type, positionMs)
    }
}
