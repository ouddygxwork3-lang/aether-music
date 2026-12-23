package app.aethermusic.player

import android.Manifest
import android.app.Activity
import android.content.ContentProvider
import android.content.ContentValues
import android.content.Intent
import android.database.Cursor
import android.database.MatrixCursor
import android.net.Uri
import android.os.Bundle
import android.os.Looper
import android.provider.OpenableColumns
import android.webkit.MimeTypeMap
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebView
import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.android.controller.ActivityController
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowToast
import java.io.File
import java.util.Base64

/** Drives the real activity: page -> bridge -> system picker -> file on disk -> answer to the page. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34]) // Robolectric needs Java 21 for SDK 35; the build uses 17.
class MainActivityFilesTest {
    @get:Rule
    val folder = TemporaryFolder()

    private lateinit var controller: ActivityController<MainActivity>
    private lateinit var activity: MainActivity
    private lateinit var webView: WebView

    @Before
    fun openTrustedPage() {
        val app = RuntimeEnvironment.getApplication()
        shadowOf(app).grantPermissions(Manifest.permission.POST_NOTIFICATIONS)
        ServerPrefs.setRemoteServerUrl(app, "https://music.example.com")
        controller = Robolectric.buildActivity(MainActivity::class.java).setup()
        activity = controller.get()
        webView = activity.findViewById(R.id.webView)
        PlaybackBridge.activeRemoteOrigin = "https://music.example.com:443"
        showPage("https://music.example.com/settings")
    }

    @After
    fun reset() {
        PlaybackBridge.activeRemoteOrigin = null
    }

    @Test
    fun savesTheExactBytesOverALongerFileAndTellsThePage() {
        val target = folder.newFile("backup.json").apply { writeText("an older and much longer backup") }

        assertTrue(save("r1", "backup.json", "application/json", """{"เพลง":1}"""))
        val picker = nextPicker()
        assertEquals(Intent.ACTION_CREATE_DOCUMENT, picker.action)
        assertEquals("application/json", picker.type)
        assertEquals("backup.json", picker.getStringExtra(Intent.EXTRA_TITLE))
        assertNull("the page must not hear back before the file is written", lastResult())

        finishPicker(picker, Uri.fromFile(target))
        assertEquals("""{"requestId":"r1","status":"saved"}""", awaitResult())
        assertEquals("""{"เพลง":1}""", target.readText())
    }

    @Test
    fun reportsCancelWhenThePickerIsClosed() {
        save("r2", "backup.json", "application/json", "{}")
        finishPicker(nextPicker(), null)
        assertEquals("""{"requestId":"r2","status":"cancelled"}""", awaitResult())
    }

    @Test
    fun reportsFailureWhenTheFileCannotBeWritten() {
        save("r3", "backup.json", "application/json", "{}")
        finishPicker(nextPicker(), Uri.fromFile(File(folder.root, "missing/backup.json")))
        assertEquals("""{"requestId":"r3","status":"failed"}""", awaitResult())
    }

    @Test
    fun saysThatNothingWasSavedWhenAndroidRestartedTheActivityBehindThePicker() {
        save("r9", "backup.json", "application/json", "{}")
        val requestCode = shadowOf(activity).nextStartedActivityForResult.requestCode
        val target = folder.newFile("backup.json")

        controller.recreate()
        assertNull(ShadowToast.getLatestToast())
        val picked = Intent().setData(Uri.fromFile(target))
        controller.get().activityResultRegistry.dispatchResult(requestCode, Activity.RESULT_OK, picked)

        assertEquals(activity.getString(R.string.save_interrupted), ShadowToast.getTextOfLatestToast())
        assertEquals("", target.readText())
    }

    @Test
    fun staysQuietWhenThePickerIsClosedAfterSuchARestart() {
        save("r10", "backup.json", "application/json", "{}")
        val requestCode = shadowOf(activity).nextStartedActivityForResult.requestCode

        controller.recreate()
        controller.get().activityResultRegistry.dispatchResult(requestCode, Activity.RESULT_CANCELED, null)

        assertNull(ShadowToast.getLatestToast())
    }

    @Test
    fun ignoresPagesFromOtherOrigins() {
        showPage("https://evil.example.com/")
        assertFalse(save("r4", "backup.json", "application/json", "{}"))
        assertNull(shadowOf(activity).nextStartedActivityForResult)
    }

    @Test
    fun rejectsContentThatIsNotBase64() {
        assertFalse(bridge().saveFile("r5", "backup.json", "application/json", "***"))
        assertNull(shadowOf(activity).nextStartedActivityForResult)
    }

    @Test
    fun suggestsASafeNameAndType() {
        save("r6", "../a:b/c.png", "not a type", "x")
        val picker = nextPicker()
        assertEquals("_a_b_c.png", picker.getStringExtra(Intent.EXTRA_TITLE))
        assertEquals("application/octet-stream", picker.type)
    }

    @Test
    fun usesTheDevicesOwnTypeForTheExtension() {
        shadowOf(MimeTypeMap.getSingleton()).addExtensionMimeTypeMapping("m3u8", "application/x-device-m3u8")
        save("r7", "เพลงโปรด.M3U8", "audio/x-mpegurl; charset=utf-8", "#EXTM3U")
        val picker = nextPicker()
        assertEquals("เพลงโปรด.M3U8", picker.getStringExtra(Intent.EXTRA_TITLE))
        assertEquals("application/x-device-m3u8", picker.type)
    }

    @Test
    fun dropsParametersFromAnUnmappedType() {
        save("r8", "list.unmapped", "audio/x-mpegurl; charset=utf-8", "#EXTM3U")
        assertEquals("audio/x-mpegurl", nextPicker().type)
    }

    @Test
    fun removesOnlyEmptyLeftovers() {
        val documents = Robolectric.setupContentProvider(FakeDocuments::class.java, "docs.example")
        val uri = Uri.parse("content://docs.example/document/1")

        documents.size = 12
        DocumentFiles.deleteIfEmpty(activity.contentResolver, uri)
        assertEquals(0, documents.deleted)

        documents.size = 0
        DocumentFiles.deleteIfEmpty(activity.contentResolver, uri)
        assertEquals(1, documents.deleted)
    }

    @Test
    fun extensionOnlyInputsLetTheUserPickAnyFile() {
        var picked: Array<Uri>? = null
        val picker = chooseFile(arrayOf(".json"), WebChromeClient.FileChooserParams.MODE_OPEN) { picked = it }
        assertEquals("*/*", picker.type)
        assertTrue(picker.hasCategory(Intent.CATEGORY_OPENABLE))
        assertFalse(picker.getBooleanExtra(Intent.EXTRA_ALLOW_MULTIPLE, false))

        val backup = Uri.parse("content://docs.example/document/backup")
        finishPicker(picker, backup)
        assertArrayEquals(arrayOf(backup), picked)
    }

    @Test
    fun inputsThatNameATypeKeepItAndCanTakeSeveralFiles() {
        val accept = arrayOf(".mp3", ".flac", "audio/*")
        val picker = chooseFile(accept, WebChromeClient.FileChooserParams.MODE_OPEN_MULTIPLE) {}
        assertEquals("audio/*", picker.type)
        assertTrue(picker.getBooleanExtra(Intent.EXTRA_ALLOW_MULTIPLE, false))
    }

    private fun showPage(url: String) = shadowOf(webView).webViewClient.onPageStarted(webView, url, null)

    private fun bridge() = shadowOf(webView).getJavascriptInterface("AetherNative") as AetherJsBridge

    private fun save(id: String, name: String, type: String, content: String): Boolean {
        val accepted = bridge().saveFile(id, name, type, Base64.getEncoder().encodeToString(content.toByteArray()))
        shadowOf(Looper.getMainLooper()).idle()
        return accepted
    }

    private fun chooseFile(accept: Array<String>, mode: Int, onPicked: (Array<Uri>?) -> Unit): Intent {
        val opened = shadowOf(webView).webChromeClient!!
            .onShowFileChooser(webView, ValueCallback { onPicked(it) }, FakeChooserParams(accept, mode))
        assertTrue(opened)
        return nextPicker()
    }

    private fun nextPicker(): Intent = shadowOf(activity).nextStartedActivityForResult.intent

    private fun finishPicker(picker: Intent, uri: Uri?) {
        val code = if (uri == null) Activity.RESULT_CANCELED else Activity.RESULT_OK
        shadowOf(activity).receiveResult(picker, code, uri?.let { Intent().setData(it) })
    }

    private fun lastResult(): String? = shadowOf(webView).lastEvaluatedJavascript
        ?.let { Regex("""__aetherFileSaveResult\((.*)\)""").find(it)?.groupValues?.get(1) }

    private fun awaitResult(): String? {
        repeat(100) {
            shadowOf(Looper.getMainLooper()).idle()
            lastResult()?.let { return it }
            Thread.sleep(20)
        }
        return null
    }

    private class FakeChooserParams(
        private val accept: Array<String>,
        private val chooserMode: Int,
    ) : WebChromeClient.FileChooserParams() {
        override fun getMode() = chooserMode
        override fun getAcceptTypes() = accept
        override fun isCaptureEnabled() = false
        override fun getTitle(): CharSequence? = null
        override fun getFilenameHint(): String? = null

        // What WebView builds from the raw accept list: an extension is not a MIME type.
        override fun createIntent(): Intent = Intent(Intent.ACTION_GET_CONTENT).setType(accept.first())
    }

    class FakeDocuments : ContentProvider() {
        var size = 0L
        var deleted = 0

        override fun onCreate() = true

        override fun query(u: Uri, p: Array<String>?, s: String?, a: Array<String>?, o: String?): Cursor =
            MatrixCursor(arrayOf(OpenableColumns.SIZE)).apply { addRow(arrayOf<Any>(size)) }

        override fun call(method: String, arg: String?, extras: Bundle?): Bundle? {
            if (method == "android:deleteDocument") deleted++
            return null
        }

        override fun getType(uri: Uri): String? = null
        override fun insert(uri: Uri, values: ContentValues?): Uri? = null
        override fun delete(uri: Uri, s: String?, a: Array<String>?) = 0
        override fun update(uri: Uri, v: ContentValues?, s: String?, a: Array<String>?) = 0
    }
}
