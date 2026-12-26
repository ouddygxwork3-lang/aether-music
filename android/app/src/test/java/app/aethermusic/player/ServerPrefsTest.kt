package app.aethermusic.player

import android.content.Context
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34]) // Robolectric needs Java 21 for SDK 35; the build uses 17.
class ServerPrefsTest {
    @Test
    fun normalizesRemoteUrls() {
        assertEquals(
            "https://music.example.com",
            ServerPrefs.normalizeAndValidateUrl(" HTTPS://Music.Example.com:443/ "),
        )
        assertEquals("http://127.0.0.1:8765", ServerPrefs.normalizeAndValidateUrl("http://127.0.0.1:8765/"))
        assertEquals("http://localhost:8765", ServerPrefs.normalizeAndValidateUrl("http://localhost:8765"))
    }

    /** `network_security_config.xml` blocks these, so the app could never open them. */
    @Test
    fun rejectsPlainHttpOutsideThePhone() {
        for (bad in listOf("http://192.168.1.5:8765", "http://music.example.com", "http://127.0.0.1.example.com")) {
            assertNull(bad, ServerPrefs.normalizeAndValidateUrl(bad))
        }
    }

    @Test
    fun ignoresAPlainHttpAddressSavedByAnOlderVersion() {
        val app = RuntimeEnvironment.getApplication()
        app.getSharedPreferences("aether_native_prefs", Context.MODE_PRIVATE)
            .edit().putString("remote_server_url", "http://192.168.1.5:8765").commit()
        assertEquals("", ServerPrefs.getRemoteServerUrl(app))
    }

    @Test
    fun rejectsUnsafeRemoteUrls() {
        for (bad in listOf("", "ftp://x", "javascript:alert(1)", "https://user:pw@host", "https://a b", "https://")) {
            assertNull(bad, ServerPrefs.normalizeAndValidateUrl(bad))
        }
    }

    @Test
    fun originIncludesTheEffectivePort() {
        assertEquals("https://music.example.com:443", ServerPrefs.extractOrigin("https://music.example.com/a?b"))
        assertEquals("http://127.0.0.1:4000", ServerPrefs.extractOrigin("http://127.0.0.1:4000/"))
        assertNotEquals(ServerPrefs.extractOrigin("https://a.com"), ServerPrefs.extractOrigin("https://a.com.evil.com"))
    }
}
