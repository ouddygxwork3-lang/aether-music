package app.aethermusic.player

import android.os.Looper
import android.webkit.WebView
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.util.ReflectionHelpers
import java.lang.ref.WeakReference

/** The lock screen and notification buttons must reach the page for as long as the activity lives. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34]) // Robolectric needs Java 21 for SDK 35; the build uses 17.
class MediaControlsTest {
    private lateinit var activity: MainActivity
    private lateinit var webView: WebView

    @Before
    fun openTrustedPage() {
        ServerPrefs.setRemoteServerUrl(RuntimeEnvironment.getApplication(), "https://music.example.com")
        activity = Robolectric.buildActivity(MainActivity::class.java).setup().get()
        webView = activity.findViewById(R.id.webView)
        PlaybackBridge.activeRemoteOrigin = "https://music.example.com:443"
        shadowOf(webView).webViewClient!!.onPageStarted(webView, "https://music.example.com/", null)
    }

    @After
    fun reset() {
        PlaybackBridge.activeRemoteOrigin = null
        PlaybackBridge.latestPlaybackState = PlaybackSnapshot()
    }

    @Test
    fun buttonsStillReachThePageAfterGarbageCollection() {
        assertEquals("""{"type":"play"}""", press("play"))
        collectGarbage()
        for (action in listOf("next", "previous", "pause", "toggle")) {
            assertEquals("""{"type":"$action"}""", press(action))
        }
    }

    @Test
    fun webViewIsStillToldToStayAwakeAfterGarbageCollection() {
        collectGarbage()
        PlaybackBridge.latestPlaybackState = PlaybackSnapshot(isPlaying = true)
        PlaybackBridge.notifyKeepAwakeChanged()
        shadowOf(Looper.getMainLooper()).idle()
        assertTrue(ReflectionHelpers.getField(webView, "keepAwakeInBackground"))
    }

    /** Returns the last action that the page got. */
    private fun press(action: String): String? {
        PlaybackBridge.dispatchMediaAction(action)
        shadowOf(Looper.getMainLooper()).idle()
        return shadowOf(webView).lastEvaluatedJavascript
            ?.let { Regex("""__aetherMediaAction\((.*)\)""").find(it)?.groupValues?.get(1) }
    }

    /** Returns once an object that nothing holds on to is gone, so weak references were cleared too. */
    private fun collectGarbage() {
        val canary = WeakReference(Any())
        repeat(100) {
            System.gc()
            if (canary.get() == null) return
            Thread.sleep(10)
        }
        assertNull("the garbage collector did not run", canary.get())
    }
}
