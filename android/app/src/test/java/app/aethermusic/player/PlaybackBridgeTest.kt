package app.aethermusic.player

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

class PlaybackBridgeTest {
    @Before
    fun reset() {
        PlaybackBridge.latestPlaybackState = PlaybackSnapshot()
        PlaybackBridge.isInPauseGracePeriod = false
    }

    @Test
    fun webViewStaysAwakeWhilePlayingTransitioningOrInGracePeriod() {
        assertFalse(PlaybackBridge.shouldKeepWebViewAwake())
        PlaybackBridge.latestPlaybackState = PlaybackSnapshot(isPlaying = true)
        assertTrue(PlaybackBridge.shouldKeepWebViewAwake())
        PlaybackBridge.latestPlaybackState = PlaybackSnapshot(isTransitioning = true)
        assertTrue(PlaybackBridge.shouldKeepWebViewAwake())
        PlaybackBridge.latestPlaybackState = PlaybackSnapshot()
        PlaybackBridge.isInPauseGracePeriod = true
        assertTrue(PlaybackBridge.shouldKeepWebViewAwake())
    }
}
