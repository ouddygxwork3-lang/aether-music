package app.aethermusic.player

import android.content.ContentResolver
import android.content.Intent
import android.net.Uri
import android.provider.DocumentsContract
import android.provider.OpenableColumns
import android.webkit.MimeTypeMap
import java.util.Locale

/** A file the page asked to save, kept in memory while the user picks where it goes. */
internal class PendingFileSave(
    val requestId: String,
    val fileName: String,
    val mimeType: String,
    val bytes: ByteArray,
)

/** Saves and opens files through the system picker, which needs no storage permission. */
internal object DocumentFiles {
    private const val ANY_TYPE = "*/*"
    private val MIME_TYPE = Regex("""[\w.+-]+/[\w.+-]+""")
    private val UNSAFE_NAME_CHARS = Regex("""[\\/:*?"<>|\x00-\x1F\x7F]""")

    fun safeName(raw: String?): String =
        raw.orEmpty().replace(UNSAFE_NAME_CHARS, "_").trimStart('.').trim().take(120).ifEmpty { "aether-file" }

    fun safeMimeType(raw: String?): String =
        raw.orEmpty().substringBefore(';').trim().takeIf(MIME_TYPE::matches) ?: "application/octet-stream"

    fun createIntent(file: PendingFileSave): Intent = Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
        addCategory(Intent.CATEGORY_OPENABLE)
        // The picker adds an extension ("list.m3u8.m3u") when the type is not the one that this device
        // has for the name's own extension.
        val extension = file.fileName.substringAfterLast('.', "").lowercase(Locale.ROOT)
        type = MimeTypeMap.getSingleton().getMimeTypeFromExtension(extension) ?: file.mimeType
        putExtra(Intent.EXTRA_TITLE, file.fileName)
    }

    /**
     * Picker for `<input type="file" accept="...">`. `FileChooserParams.createIntent()` can pass an
     * extension such as ".json" on as the MIME type, which matches no file. An input that names no
     * MIME type shows every file instead: providers often label a .json file as something else, and
     * the page checks the content anyway.
     */
    fun openIntent(acceptTypes: Array<String>?, allowMultiple: Boolean): Intent {
        val mimeTypes = acceptTypes.orEmpty().flatMap { it.split(',') }.map { it.trim() }.filter { '/' in it }
        return Intent(Intent.ACTION_GET_CONTENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = mimeTypes.singleOrNull() ?: ANY_TYPE
            if (mimeTypes.size > 1) putExtra(Intent.EXTRA_MIME_TYPES, mimeTypes.toTypedArray())
            if (allowMultiple) putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
        }
    }

    /** Returns true once every byte is written and the file is closed. */
    fun write(resolver: ContentResolver, uri: Uri, bytes: ByteArray): Boolean = try {
        // "wt" truncates: the user may have picked an existing, longer file.
        resolver.openOutputStream(uri, "wt")?.use { it.write(bytes) } != null
    } catch (_: Exception) {
        false
    }

    /**
     * The picker creates the file before anything is written. Removes it if it is still empty, so it
     * cannot pass for a backup. A file with content may be the user's own, so it stays.
     */
    fun deleteIfEmpty(resolver: ContentResolver, uri: Uri) {
        try {
            val size = resolver.query(uri, arrayOf(OpenableColumns.SIZE), null, null, null)?.use {
                if (it.moveToFirst() && !it.isNull(0)) it.getLong(0) else null
            }
            if (size == 0L) DocumentsContract.deleteDocument(resolver, uri)
        } catch (_: Exception) {
            // The provider does not support it; the page has not been told that the file was saved.
        }
    }
}
