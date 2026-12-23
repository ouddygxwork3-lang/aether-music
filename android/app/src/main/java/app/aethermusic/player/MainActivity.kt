package app.aethermusic.player

import android.Manifest
import android.annotation.SuppressLint
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.Color
import android.net.Uri
import android.net.http.SslError
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import android.view.View
import android.webkit.SslErrorHandler
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.Button
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView
import android.widget.Toast
import androidx.activity.OnBackPressedCallback
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity
import androidx.core.content.ContextCompat
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import org.json.JSONObject
import java.io.File
import java.util.concurrent.Executors
import kotlin.concurrent.thread

/**
 * Full-screen edge-to-edge WebView host for Aether.
 * Extracts bundled `assets/web/` to `filesDir/web`, boots the embedded Rust loopback engine via
 * `NativeBridge.startServer`, and bridges MediaSession controls + `window.AetherNative`.
 */
class MainActivity : AppCompatActivity() {

    private lateinit var rootContainer: FrameLayout
    private lateinit var webView: AetherWebView
    private lateinit var splashOverlay: LinearLayout
    private lateinit var splashStatus: TextView
    private lateinit var errorOverlay: LinearLayout
    private lateinit var errorTitle: TextView
    private lateinit var errorMessage: TextView
    private lateinit var retryButton: Button
    private lateinit var revertLocalButton: Button

    private val mainHandler = Handler(Looper.getMainLooper())
    private val startupExecutor = Executors.newSingleThreadExecutor()

    @Volatile
    private var localPort: Int = 0

    @Volatile
    private var currentWebViewOrigin: String? = null

    @Volatile
    private var isActivityForeground: Boolean = false

    private val bridgeHost = object : NativeBridgeHost {
        override fun getLocalServerPort(): Int = localPort
        override fun getCurrentWebViewOrigin(): String? = currentWebViewOrigin
        override fun getAnchorView(): View? = if (::webView.isInitialized) webView else null
        override fun onSystemBarStyleChanged(darkIcons: Boolean) = applySystemBarAppearance(darkIcons)
        override fun onRemoteServerUrlChanged(newRemoteUrl: String) = handleRemoteServerUrlChanged(newRemoteUrl)
        override fun onMetadataUpdated(metadata: NowPlayingMetadata) = handleMetadataUpdated(metadata)
        override fun onPlaybackStateUpdated(
            isPlaying: Boolean,
            positionMs: Long,
            durationMs: Long,
            playbackSpeed: Float,
        ) = handlePlaybackStateUpdated(isPlaying, positionMs, durationMs, playbackSpeed)
        override fun onTransitioningChanged(transitioning: Boolean) = handleTransitioningChanged(transitioning)
        override fun onOpenBatteryOptimizationSettings() = openBatteryOptimizationSettings()
        override fun onSaveFile(file: PendingFileSave) = startFileSave(file)
    }

    // PlaybackBridge holds these weakly. Without a field here, the garbage collector takes them and
    // every lock screen, notification and headset button goes dead.
    private val mediaActionDispatcher = MediaActionDispatcher { type, positionMs ->
        dispatchMediaActionToJs(type, positionMs)
    }
    private val keepAwakeListener = KeepAwakeListener { keepAwake ->
        mainHandler.post {
            if (!isDestroyed && ::webView.isInitialized) {
                webView.setKeepAwakeInBackground(keepAwake)
            }
        }
    }

    private var mainFrameLoadFailed = false
    private var activeTargetIsRemote = false
    private var pendingRemoteReloadRunnable: Runnable? = null
    private var filePathCallback: ValueCallback<Array<Uri>>? = null
    private var pendingFileSave: PendingFileSave? = null

    private val notificationPermissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestPermission()
    ) { /* optional runtime permission on API 33+; playback continues regardless */ }

    private val fileChooserLauncher = registerForActivityResult(
        ActivityResultContracts.StartActivityForResult()
    ) { result ->
        val callback = filePathCallback
        filePathCallback = null
        if (callback == null) return@registerForActivityResult

        val data = result.data
        val uris: Array<Uri>? = if (result.resultCode == RESULT_OK && data != null) {
            val clip = data.clipData
            when {
                clip != null && clip.itemCount > 0 -> Array(clip.itemCount) { i -> clip.getItemAt(i).uri }
                data.data != null -> arrayOf(data.data!!)
                else -> null
            }
        } else {
            null
        }
        callback.onReceiveValue(uris)
    }

    private val saveFileLauncher = registerForActivityResult(
        ActivityResultContracts.StartActivityForResult()
    ) { result ->
        val file = pendingFileSave
        pendingFileSave = null
        val uri = result.data?.data?.takeIf { result.resultCode == RESULT_OK }
        val resolver = applicationContext.contentResolver
        when {
            uri == null -> file?.let { reportFileSave(it, "cancelled") }
            // Android restarted the activity behind the picker, so the content is gone and the page that
            // asked cannot be told. Without this message the user would think that the file was saved.
            file == null -> {
                Toast.makeText(this, R.string.save_interrupted, Toast.LENGTH_LONG).show()
                thread(name = "aether-save-file") { DocumentFiles.deleteIfEmpty(resolver, uri) }
            }
            else -> thread(name = "aether-save-file") {
                val saved = DocumentFiles.write(resolver, uri, file.bytes)
                if (!saved) DocumentFiles.deleteIfEmpty(resolver, uri)
                reportFileSave(file, if (saved) "saved" else "failed")
            }
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        configureEdgeToEdge()
        setContentView(R.layout.activity_main)

        rootContainer = findViewById(R.id.rootContainer)
        webView = findViewById(R.id.webView)
        splashOverlay = findViewById(R.id.splashOverlay)
        splashStatus = findViewById(R.id.splashStatus)
        errorOverlay = findViewById(R.id.errorOverlay)
        errorTitle = findViewById(R.id.errorTitle)
        errorMessage = findViewById(R.id.errorMessage)
        retryButton = findViewById(R.id.retryButton)
        revertLocalButton = findViewById(R.id.revertLocalButton)

        applySystemBarInsets()
        configureWebView()
        registerBackNavigation()

        retryButton.setOnClickListener {
            bootEngineAndLoad()
        }
        revertLocalButton.setOnClickListener {
            ServerPrefs.clearRemoteServerUrl(applicationContext)
            PlaybackBridge.activeRemoteOrigin = null
            if (localPort in 1..65535) {
                loadActiveTarget()
            } else {
                bootEngineAndLoad()
            }
        }

        PlaybackBridge.setDispatcher(mediaActionDispatcher)
        PlaybackBridge.setKeepAwakeListener(keepAwakeListener)
        webView.setKeepAwakeInBackground(PlaybackBridge.shouldKeepWebViewAwake())

        requestNotificationsIfNeeded()
        bootEngineAndLoad()
    }

    override fun onStart() {
        super.onStart()
        isActivityForeground = true
        dispatchAppVisibilityToJs(true)
    }

    override fun onStop() {
        isActivityForeground = false
        dispatchAppVisibilityToJs(false)
        super.onStop()
    }

    override fun onDestroy() {
        pendingRemoteReloadRunnable?.let { mainHandler.removeCallbacks(it) }
        filePathCallback?.onReceiveValue(null)
        filePathCallback = null
        PlaybackBridge.setDispatcher(null)
        PlaybackBridge.setKeepAwakeListener(null)
        startupExecutor.shutdownNow()

        val shouldShutdownEngine =
            isFinishing && !isChangingConfigurations && !PlaybackService.isActiveOrTransitioning()
        webView.removeJavascriptInterface("AetherNative")
        webView.stopLoading()
        webView.destroy()

        if (shouldShutdownEngine) {
            PlaybackService.stop(applicationContext)
            try {
                NativeBridge.stopServer()
            } catch (_: Throwable) {
            }
        }
        super.onDestroy()
    }

    // Intentionally do NOT call webView.onPause() or webView.pauseTimers() in onPause/onStop
    // so WebView audio playback keeps running in the background with screen off (§7.3).

    private fun configureEdgeToEdge() {
        WindowCompat.setDecorFitsSystemWindows(window, false)
        @Suppress("DEPRECATION")
        window.statusBarColor = Color.TRANSPARENT
        @Suppress("DEPRECATION")
        window.navigationBarColor = Color.TRANSPARENT
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            window.isNavigationBarContrastEnforced = false
        }
        applySystemBarAppearance(darkIcons = false)
    }

    private fun applySystemBarAppearance(darkIcons: Boolean) {
        val controller = WindowCompat.getInsetsController(window, window.decorView)
        controller.isAppearanceLightStatusBars = darkIcons
        controller.isAppearanceLightNavigationBars = darkIcons
        val bgColor = ContextCompat.getColor(
            this,
            if (darkIcons) R.color.aether_bg_light else R.color.aether_bg_dark,
        )
        if (::rootContainer.isInitialized) {
            rootContainer.setBackgroundColor(bgColor)
        }
        if (::webView.isInitialized) {
            webView.setBackgroundColor(bgColor)
        }
    }

    private fun applySystemBarInsets() {
        ViewCompat.setOnApplyWindowInsetsListener(rootContainer) { view, windowInsets ->
            val insets = windowInsets.getInsets(
                WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout()
            )
            view.setPadding(insets.left, insets.top, insets.right, insets.bottom)
            WindowInsetsCompat.CONSUMED
        }
    }

    private fun requestNotificationsIfNeeded() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            val granted = ContextCompat.checkSelfPermission(
                this,
                Manifest.permission.POST_NOTIFICATIONS,
            ) == PackageManager.PERMISSION_GRANTED
            if (!granted) {
                notificationPermissionLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
            }
        }
    }

    private fun registerBackNavigation() {
        onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() {
                if (webView.canGoBack()) {
                    webView.goBack()
                } else if (PlaybackService.isActiveOrTransitioning()) {
                    moveTaskToBack(true)
                } else {
                    isEnabled = false
                    onBackPressedDispatcher.onBackPressed()
                }
            }
        })
    }

    @SuppressLint("SetJavaScriptEnabled")
    private fun configureWebView() {
        if (BuildConfig.DEBUG) {
            WebView.setWebContentsDebuggingEnabled(true)
        }

        webView.settings.apply {
            javaScriptEnabled = true
            domStorageEnabled = true
            mediaPlaybackRequiresUserGesture = false
            allowFileAccess = false
            allowContentAccess = false
            @Suppress("DEPRECATION")
            allowFileAccessFromFileURLs = false
            @Suppress("DEPRECATION")
            allowUniversalAccessFromFileURLs = false
            mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
            setSupportMultipleWindows(false)
            setGeolocationEnabled(false)
            cacheMode = WebSettings.LOAD_DEFAULT
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                safeBrowsingEnabled = true
            }
        }

        webView.addJavascriptInterface(AetherJsBridge(applicationContext, bridgeHost), "AetherNative")

        webView.webViewClient = object : WebViewClient() {
            override fun shouldOverrideUrlLoading(
                view: WebView?,
                request: WebResourceRequest?,
            ): Boolean {
                val uri = request?.url ?: return false
                if (isAllowedWebViewOrigin(uri.toString())) {
                    return false
                }
                // Open external http(s) links in the system browser; never load untrusted origins
                // inside the privileged WebView hosting window.AetherNative.
                val validated = ServerPrefs.normalizeAndValidateUrl(uri.toString())
                if (validated != null) {
                    try {
                        startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(validated)))
                    } catch (_: Exception) {
                    }
                }
                return true
            }

            override fun onPageStarted(view: WebView?, url: String?, favicon: Bitmap?) {
                currentWebViewOrigin = ServerPrefs.extractOrigin(url)
                mainFrameLoadFailed = false
            }

            override fun doUpdateVisitedHistory(view: WebView?, url: String?, isReload: Boolean) {
                currentWebViewOrigin = ServerPrefs.extractOrigin(url)
            }

            override fun onPageFinished(view: WebView?, url: String?) {
                currentWebViewOrigin = ServerPrefs.extractOrigin(url)
                if (!mainFrameLoadFailed) {
                    hideSplashAndError()
                }
                dispatchAppVisibilityToJs(isActivityForeground)
            }

            override fun onReceivedError(
                view: WebView?,
                request: WebResourceRequest?,
                error: WebResourceError?,
            ) {
                if (request?.isForMainFrame != true) return
                val code = error?.errorCode ?: WebViewClient.ERROR_UNKNOWN
                if (code == WebViewClient.ERROR_CONNECT ||
                    code == WebViewClient.ERROR_HOST_LOOKUP ||
                    code == WebViewClient.ERROR_TIMEOUT ||
                    code == WebViewClient.ERROR_FAILED_SSL_HANDSHAKE ||
                    code == WebViewClient.ERROR_UNSAFE_RESOURCE ||
                    code == WebViewClient.ERROR_UNKNOWN ||
                    code == WebViewClient.ERROR_IO
                ) {
                    mainFrameLoadFailed = true
                    val desc = error?.description?.toString()?.takeIf { it.isNotBlank() }
                        ?: "Connection error ($code)"
                    showErrorOverlay(
                        isRemote = activeTargetIsRemote,
                        detail = if (activeTargetIsRemote) {
                            "$desc\n\nMake sure the remote server is reachable (HTTPS is required for non-loopback hosts)."
                        } else {
                            "Local Aether engine failed to respond: $desc"
                        },
                    )
                }
            }

            override fun onReceivedSslError(
                view: WebView?,
                handler: SslErrorHandler?,
                error: SslError?,
            ) {
                // Never bypass TLS certificate errors (§9)
                handler?.cancel()
                mainFrameLoadFailed = true
                showErrorOverlay(
                    isRemote = activeTargetIsRemote,
                    detail = "TLS certificate validation failed for the remote server.",
                )
            }
        }

        webView.webChromeClient = object : WebChromeClient() {
            override fun onShowFileChooser(
                webView: WebView?,
                filePathCallback: ValueCallback<Array<Uri>>?,
                fileChooserParams: FileChooserParams?,
            ): Boolean {
                this@MainActivity.filePathCallback?.onReceiveValue(null)
                this@MainActivity.filePathCallback = filePathCallback
                return try {
                    fileChooserLauncher.launch(
                        DocumentFiles.openIntent(
                            acceptTypes = fileChooserParams?.acceptTypes,
                            allowMultiple = fileChooserParams?.mode == FileChooserParams.MODE_OPEN_MULTIPLE,
                        )
                    )
                    true
                } catch (_: Exception) {
                    this@MainActivity.filePathCallback = null
                    false
                }
            }
        }
    }

    private fun bootEngineAndLoad() {
        showSplash(getString(R.string.splash_extracting))

        startupExecutor.execute {
            try {
                val webDir = ServerPrefs.ensureWebAssetsExtracted(applicationContext)
                val dataDir = File(filesDir, "data").apply { mkdirs() }

                mainHandler.post {
                    splashStatus.text = getString(R.string.splash_starting)
                }

                val port = NativeBridge.startServer(dataDir.absolutePath, webDir.absolutePath)
                if (port !in 1024..65535) {
                    val reason = when (port) {
                        -1 -> "Invalid data/web directory path (-1)"
                        -2 -> "Failed to initialize async runtime (-2)"
                        -3 -> "Failed to bind embedded loopback server (-3)"
                        else -> "Unexpected engine status code ($port)"
                    }
                    mainHandler.post {
                        showErrorOverlay(isRemote = false, detail = reason)
                    }
                    return@execute
                }

                localPort = port
                PlaybackBridge.localServerPort = port

                mainHandler.post {
                    loadActiveTarget()
                }
            } catch (t: Throwable) {
                val msg = t.message ?: t.javaClass.simpleName
                mainHandler.post {
                    showErrorOverlay(
                        isRemote = false,
                        detail = "Embedded engine initialization failed: $msg",
                    )
                }
            }
        }
    }

    private fun loadActiveTarget() {
        val remoteUrl = ServerPrefs.getRemoteServerUrl(applicationContext)
        val targetUrl = if (remoteUrl.isNotEmpty()) {
            activeTargetIsRemote = true
            PlaybackBridge.activeRemoteOrigin = ServerPrefs.extractOrigin(remoteUrl)
            showSplash(getString(R.string.splash_connecting_remote))
            remoteUrl
        } else {
            activeTargetIsRemote = false
            PlaybackBridge.activeRemoteOrigin = null
            showSplash(getString(R.string.splash_starting))
            "http://127.0.0.1:$localPort/"
        }

        currentWebViewOrigin = ServerPrefs.extractOrigin(targetUrl)
        mainFrameLoadFailed = false
        webView.loadUrl(targetUrl)
    }

    private fun isAllowedWebViewOrigin(url: String): Boolean {
        val origin = ServerPrefs.extractOrigin(url) ?: return false
        if (localPort in 1..65535 && origin == "http://127.0.0.1:$localPort") {
            return true
        }
        val remoteUrl = ServerPrefs.getRemoteServerUrl(applicationContext)
        if (remoteUrl.isNotEmpty()) {
            val remoteOrigin = ServerPrefs.extractOrigin(remoteUrl)
            if (remoteOrigin != null && origin == remoteOrigin) {
                return true
            }
        }
        return false
    }

    private fun dispatchMediaActionToJs(type: String, positionMs: Long?) {
        val payload = JSONObject().apply {
            put("type", type)
            if (positionMs != null) {
                put("positionMs", positionMs.coerceAtLeast(0L))
            }
        }
        callTrustedPage("__aetherMediaAction", payload)
    }

    private fun dispatchAppVisibilityToJs(visible: Boolean) = callTrustedPage("__aetherAppVisibility", visible)

    private fun reportFileSave(file: PendingFileSave, status: String) {
        val payload = JSONObject().put("requestId", file.requestId).put("status", status)
        callTrustedPage("__aetherFileSaveResult", payload)
    }

    private fun callTrustedPage(function: String, argument: Any) {
        mainHandler.post {
            if (isDestroyed) return@post
            val currentOrigin = currentWebViewOrigin ?: return@post
            val trusted = (localPort in 1..65535 && currentOrigin == "http://127.0.0.1:$localPort") ||
                (PlaybackBridge.activeRemoteOrigin != null && currentOrigin == PlaybackBridge.activeRemoteOrigin)
            if (!trusted) return@post

            webView.evaluateJavascript("window.$function && window.$function($argument);", null)
        }
    }

    private fun showSplash(statusText: String) {
        errorOverlay.visibility = View.GONE
        splashStatus.text = statusText
        splashOverlay.alpha = 1f
        splashOverlay.visibility = View.VISIBLE
    }

    private fun hideSplashAndError() {
        errorOverlay.visibility = View.GONE
        if (splashOverlay.visibility == View.VISIBLE) {
            splashOverlay.animate()
                .alpha(0f)
                .setDuration(180L)
                .withEndAction {
                    splashOverlay.visibility = View.GONE
                    splashOverlay.alpha = 1f
                }
                .start()
        }
    }

    private fun showErrorOverlay(isRemote: Boolean, detail: String) {
        splashOverlay.visibility = View.GONE
        errorTitle.setText(
            if (isRemote) R.string.error_remote_title else R.string.error_engine_title
        )
        errorMessage.text = detail
        revertLocalButton.visibility = if (isRemote) View.VISIBLE else View.GONE
        errorOverlay.visibility = View.VISIBLE
    }

    private fun handleRemoteServerUrlChanged(newRemoteUrl: String) {
        PlaybackBridge.activeRemoteOrigin =
            if (newRemoteUrl.isNotEmpty()) ServerPrefs.extractOrigin(newRemoteUrl) else null
        pendingRemoteReloadRunnable?.let { mainHandler.removeCallbacks(it) }
        val runnable = Runnable {
            if (!isDestroyed) {
                loadActiveTarget()
            }
        }
        pendingRemoteReloadRunnable = runnable
        // Delay slightly past web UI toast + reload timer so WebView transitions cleanly to the new origin
        mainHandler.postDelayed(runnable, 750L)
    }

    private fun handleTransitioningChanged(transitioning: Boolean) {
        val prev = PlaybackBridge.latestPlaybackState
        val updated = prev.copy(isTransitioning = transitioning)
        PlaybackBridge.latestPlaybackState = updated
        PlaybackBridge.notifyKeepAwakeChanged()
        PlaybackService.syncPlayback(
            applicationContext,
            shouldPromoteForeground = updated.isPlaying || updated.isTransitioning,
        )
    }

    private fun handleMetadataUpdated(metadata: NowPlayingMetadata) {
        PlaybackBridge.latestMetadata = metadata
        val prev = PlaybackBridge.latestPlaybackState
        val nextTransitioning = if (metadata.isPlaying) false else prev.isTransitioning
        val updated = prev.copy(
            isPlaying = metadata.isPlaying,
            positionMs = metadata.positionMs,
            durationMs = metadata.durationMs,
            isTransitioning = nextTransitioning,
        )
        PlaybackBridge.latestPlaybackState = updated
        PlaybackBridge.notifyKeepAwakeChanged()
        PlaybackService.syncPlayback(
            applicationContext,
            shouldPromoteForeground = updated.isPlaying || updated.isTransitioning,
        )
    }

    private fun handlePlaybackStateUpdated(
        isPlaying: Boolean,
        positionMs: Long,
        durationMs: Long,
        playbackSpeed: Float,
    ) {
        val prev = PlaybackBridge.latestPlaybackState
        val nextTransitioning = if (isPlaying) false else prev.isTransitioning
        val updated = PlaybackSnapshot(
            isPlaying = isPlaying,
            positionMs = positionMs,
            durationMs = durationMs,
            playbackSpeed = playbackSpeed,
            isTransitioning = nextTransitioning,
        )
        PlaybackBridge.latestPlaybackState = updated
        PlaybackBridge.notifyKeepAwakeChanged()
        PlaybackService.syncPlayback(
            applicationContext,
            shouldPromoteForeground = updated.isPlaying || updated.isTransitioning,
        )
    }

    private fun startFileSave(file: PendingFileSave) {
        if (pendingFileSave != null) {
            // A double tap: the picker for the first request is already open.
            reportFileSave(file, "cancelled")
            return
        }
        pendingFileSave = file
        try {
            saveFileLauncher.launch(DocumentFiles.createIntent(file))
        } catch (_: Exception) {
            pendingFileSave = null
            reportFileSave(file, "failed")
        }
    }

    private fun openBatteryOptimizationSettings() {
        try {
            startActivity(Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS))
        } catch (_: Exception) {
            try {
                val intent = Intent(
                    Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                    Uri.fromParts("package", packageName, null),
                )
                startActivity(intent)
            } catch (_: Exception) {
            }
        }
    }
}
