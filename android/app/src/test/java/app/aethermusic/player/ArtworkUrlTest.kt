package app.aethermusic.player

import org.junit.After
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** The notification loads covers only from the app's own servers and the hosts that `security.rs` allows. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34]) // Robolectric needs Java 21 for SDK 35; the build uses 17.
class ArtworkUrlTest {
    @Before
    fun connect() {
        PlaybackBridge.localServerPort = 4000
        PlaybackBridge.activeRemoteOrigin = "https://music.example.com:443"
    }

    @After
    fun reset() {
        PlaybackBridge.localServerPort = 0
        PlaybackBridge.activeRemoteOrigin = null
    }

    @Test
    fun allowsOwnServersAndCoverHosts() {
        for (url in listOf(
            "http://127.0.0.1:4000/api/artwork?url=x",
            "https://music.example.com/api/local/1/art",
            "https://lh3.googleusercontent.com/a",
            "https://i.ytimg.com/vi/a/hqdefault.jpg",
            "https://yt3.ggpht.com/a",
            "https://img.youtube.com/vi/a/0.jpg",
        )) {
            assertTrue(url, PlaybackService.isAllowedArtworkUrl(url))
        }
    }

    @Test
    fun refusesEverythingElse() {
        for (url in listOf(
            "https://evil.example.com/a.jpg",
            "https://i.ytimg.com.evil.com/a.jpg",
            "https://evilytimg.com/a.jpg",
            "https://i.ytimg.com:8443/a.jpg",
            "http://i.ytimg.com/a.jpg",
            "http://127.0.0.1:4001/a.jpg",
            "https://user:pw@i.ytimg.com/a.jpg",
        )) {
            assertFalse(url, PlaybackService.isAllowedArtworkUrl(url))
        }
    }
}
