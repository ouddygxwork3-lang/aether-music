package app.aethermusic.player

import android.content.Context
import android.util.AttributeSet
import android.view.View
import android.webkit.WebView

/**
 * Custom WebView that keeps Chromium's internal visibility as VISIBLE while audio playback,
 * track transitions, or the pause grace period are active so background track changes do not
 * tear down the WebView audio pipeline. Real GPU/Canvas drawing is paused separately via
 * `window.__aetherAppVisibility(false)` when MainActivity stops.
 */
class AetherWebView @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null,
    defStyleAttr: Int = android.R.attr.webViewStyle,
) : WebView(context, attrs, defStyleAttr) {

    private var actualWindowVisibility: Int = View.VISIBLE
    private var keepAwakeInBackground: Boolean = false

    override fun onWindowVisibilityChanged(visibility: Int) {
        actualWindowVisibility = visibility
        val effectiveVisibility = if (visibility != View.VISIBLE && keepAwakeInBackground) {
            View.VISIBLE
        } else {
            visibility
        }
        super.onWindowVisibilityChanged(effectiveVisibility)
    }

    fun setKeepAwakeInBackground(keepAwake: Boolean) {
        if (keepAwakeInBackground == keepAwake) return
        keepAwakeInBackground = keepAwake
        if (actualWindowVisibility != View.VISIBLE) {
            super.onWindowVisibilityChanged(if (keepAwake) View.VISIBLE else actualWindowVisibility)
        }
    }
}
