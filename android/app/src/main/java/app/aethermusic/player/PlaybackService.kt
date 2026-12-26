package app.aethermusic.player

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.media.AudioManager
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import android.os.SystemClock
import android.support.v4.media.MediaMetadataCompat
import android.support.v4.media.session.MediaSessionCompat
import android.support.v4.media.session.PlaybackStateCompat
import android.util.LruCache
import android.webkit.CookieManager
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import androidx.media.app.NotificationCompat.MediaStyle
import androidx.media.session.MediaButtonReceiver
import java.io.ByteArrayOutputStream
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors

/**
 * Foreground media playback service owning MediaSessionCompat, media-style notification,
 * lock-screen controls, audio focus, becoming-noisy receiver, and WakeLock/WifiLock
 * so WebView audio continues uninterrupted when backgrounded or with screen off (§7.3).
 */
class PlaybackService : Service() {

    private lateinit var mediaSession: MediaSessionCompat
    private lateinit var notificationManager: NotificationManager

    private val mainHandler = Handler(Looper.getMainLooper())
    private val artworkExecutor: ExecutorService = Executors.newSingleThreadExecutor()
    private val artworkCache = object : LruCache<String, Bitmap>(MAX_ARTWORK_CACHE_ITEMS) {}

    private var wakeLock: PowerManager.WakeLock? = null
    private var wifiLock: WifiManager.WifiLock? = null
    private var noisyReceiverRegistered = false
    private var isInForeground = false
    private var pauseGraceRunnable: Runnable? = null

    @Volatile
    private var currentArtworkUrl: String? = null
    private var currentArtworkBitmap: Bitmap? = null

    private val becomingNoisyReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context?, intent: Intent?) {
            if (intent?.action == AudioManager.ACTION_AUDIO_BECOMING_NOISY) {
                PlaybackBridge.dispatchMediaAction("pause")
            }
        }
    }

    override fun onCreate() {
        super.onCreate()
        isServiceRunning = true
        notificationManager = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        ensureNotificationChannel()
        initLocks()
        initMediaSession()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent != null) {
            MediaButtonReceiver.handleIntent(mediaSession, intent)
        }

        when (intent?.action) {
            ACTION_PREV -> {
                cancelPauseGrace()
                PlaybackBridge.latestPlaybackState =
                    PlaybackBridge.latestPlaybackState.copy(isTransitioning = true)
                registerBecomingNoisy()
                acquireLocks()
                mediaSession.isActive = true
                PlaybackBridge.notifyKeepAwakeChanged()
                if (!isInForeground) {
                    promoteToForegroundForUserAction()
                }
                PlaybackBridge.dispatchMediaAction("previous")
            }
            ACTION_NEXT -> {
                cancelPauseGrace()
                PlaybackBridge.latestPlaybackState =
                    PlaybackBridge.latestPlaybackState.copy(isTransitioning = true)
                registerBecomingNoisy()
                acquireLocks()
                mediaSession.isActive = true
                PlaybackBridge.notifyKeepAwakeChanged()
                if (!isInForeground) {
                    promoteToForegroundForUserAction()
                }
                PlaybackBridge.dispatchMediaAction("next")
            }
            ACTION_PLAY -> {
                cancelPauseGrace()
                if (!PlaybackBridge.latestPlaybackState.isPlaying) {
                    PlaybackBridge.isInPauseGracePeriod = false
                    registerBecomingNoisy()
                    acquireLocks()
                    PlaybackBridge.notifyKeepAwakeChanged()
                    if (!isInForeground) {
                        promoteToForegroundForUserAction()
                    }
                }
                PlaybackBridge.dispatchMediaAction("play")
            }
            ACTION_PLAY_PAUSE -> {
                cancelPauseGrace()
                if (!PlaybackBridge.latestPlaybackState.isPlaying) {
                    PlaybackBridge.isInPauseGracePeriod = false
                    registerBecomingNoisy()
                    acquireLocks()
                    PlaybackBridge.notifyKeepAwakeChanged()
                    if (!isInForeground) {
                        promoteToForegroundForUserAction()
                    }
                }
                PlaybackBridge.dispatchMediaAction("toggle")
            }
            ACTION_PAUSE -> PlaybackBridge.dispatchMediaAction("pause")
            ACTION_TOGGLE_LIKE -> PlaybackBridge.dispatchMediaAction("toggleLike")
            ACTION_STOP -> {
                cancelPauseGrace()
                PlaybackBridge.latestPlaybackState =
                    PlaybackBridge.latestPlaybackState.copy(isPlaying = false, isTransitioning = false)
                PlaybackBridge.notifyKeepAwakeChanged()
                PlaybackBridge.dispatchMediaAction("stop")
                unregisterBecomingNoisy()
                releaseLocks()
                mediaSession.isActive = false
                stopForegroundCompat(removeNotification = true)
                stopSelf()
                return START_NOT_STICKY
            }
            ACTION_SYNC_STATE, null -> {
                syncFromBridge()
            }
        }

        return START_NOT_STICKY
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onDestroy() {
        cancelPauseGrace()
        isServiceRunning = false
        isForegroundActive = false
        PlaybackBridge.notifyKeepAwakeChanged()
        unregisterBecomingNoisy()
        releaseLocks()
        artworkExecutor.shutdownNow()
        if (::mediaSession.isInitialized) {
            mediaSession.isActive = false
            mediaSession.release()
        }
        super.onDestroy()
    }

    private fun initLocks() {
        try {
            val pm = getSystemService(Context.POWER_SERVICE) as PowerManager
            wakeLock = pm.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "Aether::PlaybackWakeLock").apply {
                setReferenceCounted(false)
            }
        } catch (_: Exception) {
            wakeLock = null
        }

        try {
            val wm = applicationContext.getSystemService(Context.WIFI_SERVICE) as WifiManager
            val mode = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                WifiManager.WIFI_MODE_FULL_LOW_LATENCY
            } else {
                @Suppress("DEPRECATION")
                WifiManager.WIFI_MODE_FULL_HIGH_PERF
            }
            wifiLock = wm.createWifiLock(mode, "Aether::PlaybackWifiLock").apply {
                setReferenceCounted(false)
            }
        } catch (_: Exception) {
            wifiLock = null
        }
    }

    private fun acquireLocks() {
        try {
            // 4-hour safety timeout, refreshed on every playback sync (non-reference-counted)
            wakeLock?.acquire(4L * 60L * 60L * 1000L)
        } catch (_: Exception) {
        }
        try {
            if (wifiLock?.isHeld == false) {
                wifiLock?.acquire()
            }
        } catch (_: Exception) {
        }
    }

    private fun releaseLocks() {
        try {
            if (wakeLock?.isHeld == true) {
                wakeLock?.release()
            }
        } catch (_: Exception) {
        }
        try {
            if (wifiLock?.isHeld == true) {
                wifiLock?.release()
            }
        } catch (_: Exception) {
        }
    }

    private fun cancelPauseGrace() {
        pauseGraceRunnable?.let { mainHandler.removeCallbacks(it) }
        pauseGraceRunnable = null
        PlaybackBridge.isInPauseGracePeriod = false
    }

    private fun schedulePauseGrace() {
        if (pauseGraceRunnable != null) return
        PlaybackBridge.isInPauseGracePeriod = true
        PlaybackBridge.notifyKeepAwakeChanged()
        val runnable = Runnable {
            pauseGraceRunnable = null
            PlaybackBridge.isInPauseGracePeriod = false
            val state = PlaybackBridge.latestPlaybackState
            if (state.isPlaying || state.isTransitioning) return@Runnable
            unregisterBecomingNoisy()
            releaseLocks()
            if (isInForeground) {
                stopForegroundCompat(removeNotification = false)
            }
            publishSessionAndNotification(PlaybackBridge.latestMetadata, state)
            PlaybackBridge.notifyKeepAwakeChanged()
        }
        pauseGraceRunnable = runnable
        mainHandler.postDelayed(runnable, PAUSE_GRACE_MS)
    }

    private fun promoteToForegroundForUserAction() {
        val meta = PlaybackBridge.latestMetadata
        val title = meta?.title?.takeIf { it.isNotBlank() } ?: getString(R.string.app_name)
        val artist = meta?.artist.orEmpty()
        val album = meta?.album.orEmpty()
        val isLiked = meta?.isLiked ?: false
        val notification = buildNotification(title, artist, album, isActive = true, isLiked = isLiked)
        try {
            ServiceCompat.startForeground(
                this,
                NOTIFICATION_ID,
                notification,
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK
                } else {
                    0
                },
            )
            isInForeground = true
            isForegroundActive = true
        } catch (_: Exception) {
            try {
                notificationManager.notify(NOTIFICATION_ID, notification)
            } catch (_: Exception) {
            }
        }
    }

    private fun initMediaSession() {
        val openAppIntent = Intent(this, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
        }
        val sessionActivityPi = PendingIntent.getActivity(
            this,
            REQ_OPEN_APP,
            openAppIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

        mediaSession = MediaSessionCompat(this, "AetherMediaSession").apply {
            setSessionActivity(sessionActivityPi)
            setCallback(object : MediaSessionCompat.Callback() {
                override fun onPlay() {
                    PlaybackBridge.dispatchMediaAction("play")
                }

                override fun onPause() {
                    PlaybackBridge.dispatchMediaAction("pause")
                }

                override fun onSkipToNext() {
                    PlaybackBridge.dispatchMediaAction("next")
                }

                override fun onSkipToPrevious() {
                    PlaybackBridge.dispatchMediaAction("previous")
                }

                override fun onStop() {
                    cancelPauseGrace()
                    PlaybackBridge.latestPlaybackState =
                        PlaybackBridge.latestPlaybackState.copy(isPlaying = false, isTransitioning = false)
                    PlaybackBridge.notifyKeepAwakeChanged()
                    PlaybackBridge.dispatchMediaAction("stop")
                    unregisterBecomingNoisy()
                    releaseLocks()
                    isActive = false
                    stopForegroundCompat(removeNotification = true)
                    stopSelf()
                }

                override fun onSeekTo(pos: Long) {
                    PlaybackBridge.dispatchMediaAction("seek", pos.coerceAtLeast(0L))
                }

                override fun onCustomAction(action: String?, extras: Bundle?) {
                    if (action == ACTION_TOGGLE_LIKE) {
                        PlaybackBridge.dispatchMediaAction("toggleLike")
                    }
                }
            })
        }
    }

    private fun syncFromBridge() {
        val meta = PlaybackBridge.latestMetadata
        val state = PlaybackBridge.latestPlaybackState
        val keepActive = state.isPlaying || state.isTransitioning

        if (keepActive) {
            // Do NOT request a competing AudioFocusRequest here: Chromium WebView
            // already acquires and manages AudioFocus for HTML5 <audio>/WebAudio;
            // requesting a second focus handle here steals focus from our own WebView
            // and immediately triggers AUDIOFOCUS_LOSS -> auto-pause at ~0:01.
            cancelPauseGrace()
            registerBecomingNoisy()
            acquireLocks()
            mediaSession.isActive = true
            PlaybackBridge.notifyKeepAwakeChanged()
        } else if (isInForeground) {
            // Keep FGS + locks + WebView alive during the 60s pause grace window
            // so brief pauses and notification resumes do not tear down audio.
            schedulePauseGrace()
        } else {
            PlaybackBridge.notifyKeepAwakeChanged()
        }

        // Trigger async artwork download if URL changed
        val desiredArtworkUrl = meta?.artworkUrl
        if (desiredArtworkUrl != currentArtworkUrl) {
            currentArtworkUrl = desiredArtworkUrl
            if (desiredArtworkUrl.isNullOrBlank()) {
                currentArtworkBitmap = null
            } else {
                val cached = artworkCache.get(desiredArtworkUrl)
                if (cached != null) {
                    currentArtworkBitmap = cached
                } else {
                    currentArtworkBitmap = null
                    fetchArtworkAsync(desiredArtworkUrl)
                }
            }
        }

        publishSessionAndNotification(meta, state)
    }

    private fun publishSessionAndNotification(
        meta: NowPlayingMetadata?,
        state: PlaybackSnapshot,
    ) {
        val durationMs = maxOf(state.durationMs, meta?.durationMs ?: 0L)
        val title = meta?.title?.takeIf { it.isNotBlank() } ?: getString(R.string.app_name)
        val artist = meta?.artist.orEmpty()
        val album = meta?.album.orEmpty()
        val isLiked = meta?.isLiked ?: false
        val canSkipPrev = meta?.canSkipPrev ?: true
        val canSkipNext = meta?.canSkipNext ?: true
        val effectiveActive = state.isPlaying || state.isTransitioning

        val metadataBuilder = MediaMetadataCompat.Builder()
            .putString(MediaMetadataCompat.METADATA_KEY_MEDIA_ID, meta?.videoId.orEmpty())
            .putString(MediaMetadataCompat.METADATA_KEY_TITLE, title)
            .putString(MediaMetadataCompat.METADATA_KEY_ARTIST, artist)
            .putString(MediaMetadataCompat.METADATA_KEY_ALBUM, album)
            .putLong(MediaMetadataCompat.METADATA_KEY_DURATION, durationMs)

        currentArtworkBitmap?.let { bmp ->
            metadataBuilder.putBitmap(MediaMetadataCompat.METADATA_KEY_ALBUM_ART, bmp)
            metadataBuilder.putBitmap(MediaMetadataCompat.METADATA_KEY_DISPLAY_ICON, bmp)
        }
        mediaSession.setMetadata(metadataBuilder.build())

        var actions = PlaybackStateCompat.ACTION_PLAY or
            PlaybackStateCompat.ACTION_PAUSE or
            PlaybackStateCompat.ACTION_PLAY_PAUSE or
            PlaybackStateCompat.ACTION_STOP or
            PlaybackStateCompat.ACTION_SEEK_TO
        if (canSkipPrev) actions = actions or PlaybackStateCompat.ACTION_SKIP_TO_PREVIOUS
        if (canSkipNext) actions = actions or PlaybackStateCompat.ACTION_SKIP_TO_NEXT

        val likeIcon = if (isLiked) R.drawable.ic_media_heart_filled else R.drawable.ic_media_heart_outline
        val likeLabel = getString(if (isLiked) R.string.action_unlike else R.string.action_like)

        val compatState = when {
            state.isPlaying -> PlaybackStateCompat.STATE_PLAYING
            state.isTransitioning -> PlaybackStateCompat.STATE_BUFFERING
            else -> PlaybackStateCompat.STATE_PAUSED
        }

        val playbackState = PlaybackStateCompat.Builder()
            .setActions(actions)
            .addCustomAction(
                PlaybackStateCompat.CustomAction.Builder(ACTION_TOGGLE_LIKE, likeLabel, likeIcon).build()
            )
            .setState(
                compatState,
                state.positionMs,
                if (state.isPlaying) state.playbackSpeed else 0f,
                SystemClock.elapsedRealtime(),
            )
            .build()
        mediaSession.setPlaybackState(playbackState)

        val notification = buildNotification(title, artist, album, effectiveActive, isLiked)

        if (effectiveActive) {
            try {
                ServiceCompat.startForeground(
                    this,
                    NOTIFICATION_ID,
                    notification,
                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                        ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK
                    } else {
                        0
                    },
                )
                isInForeground = true
                isForegroundActive = true
            } catch (_: Exception) {
                try {
                    notificationManager.notify(NOTIFICATION_ID, notification)
                } catch (_: Exception) {
                }
            }
        } else if (PlaybackBridge.isInPauseGracePeriod && isInForeground) {
            // Remain in foreground during the grace period; just update notification text/controls.
            try {
                notificationManager.notify(NOTIFICATION_ID, notification)
            } catch (_: Exception) {
            }
        } else {
            if (isInForeground) {
                stopForegroundCompat(removeNotification = false)
            }
            try {
                notificationManager.notify(NOTIFICATION_ID, notification)
            } catch (_: Exception) {
            }
        }
    }

    private fun buildNotification(
        title: String,
        artist: String,
        album: String,
        isActive: Boolean,
        isLiked: Boolean,
    ): Notification {
        val openAppIntent = Intent(this, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
        }
        val contentPi = PendingIntent.getActivity(
            this,
            REQ_OPEN_APP,
            openAppIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

        val prevPi = serviceActionPendingIntent(ACTION_PREV, REQ_PREV, useForegroundService = true)
        val playPausePi = serviceActionPendingIntent(ACTION_PLAY_PAUSE, REQ_PLAY_PAUSE, useForegroundService = true)
        val nextPi = serviceActionPendingIntent(ACTION_NEXT, REQ_NEXT, useForegroundService = true)
        val likePi = serviceActionPendingIntent(ACTION_TOGGLE_LIKE, REQ_LIKE, useForegroundService = false)
        val stopPi = serviceActionPendingIntent(ACTION_STOP, REQ_STOP, useForegroundService = false)

        val playPauseIcon = if (isActive) R.drawable.ic_media_pause else R.drawable.ic_media_play
        val playPauseLabel = getString(if (isActive) R.string.action_pause else R.string.action_play)
        val likeIcon = if (isLiked) R.drawable.ic_media_heart_filled else R.drawable.ic_media_heart_outline
        val likeLabel = getString(if (isLiked) R.string.action_unlike else R.string.action_like)

        val builder = NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_stat_aether)
            .setContentTitle(title)
            .setContentText(artist)
            .setSubText(album.takeIf { it.isNotBlank() })
            .setContentIntent(contentPi)
            .setDeleteIntent(stopPi)
            .setOngoing(isActive)
            .setShowWhen(false)
            .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
            .setCategory(NotificationCompat.CATEGORY_TRANSPORT)
            .setPriority(NotificationCompat.PRIORITY_LOW)
            .setColorized(true)
            .setColor(ContextCompat.getColor(this, R.color.aether_accent))
            .addAction(R.drawable.ic_media_prev, getString(R.string.action_previous), prevPi)
            .addAction(playPauseIcon, playPauseLabel, playPausePi)
            .addAction(R.drawable.ic_media_next, getString(R.string.action_next), nextPi)
            .addAction(likeIcon, likeLabel, likePi)
            .setStyle(
                MediaStyle()
                    .setMediaSession(mediaSession.sessionToken)
                    .setShowActionsInCompactView(0, 1, 2)
            )

        currentArtworkBitmap?.let { builder.setLargeIcon(it) }
        return builder.build()
    }

    private fun serviceActionPendingIntent(
        action: String,
        requestCode: Int,
        useForegroundService: Boolean = false,
    ): PendingIntent {
        val intent = Intent(this, PlaybackService::class.java).setAction(action)
        val flags = PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        return if (useForegroundService) {
            PendingIntent.getForegroundService(this, requestCode, intent, flags)
        } else {
            PendingIntent.getService(this, requestCode, intent, flags)
        }
    }

    private fun fetchArtworkAsync(rawUrl: String) {
        if (!isAllowedArtworkUrl(rawUrl)) return

        artworkExecutor.execute {
            val bitmap = downloadArtworkBitmap(rawUrl) ?: return@execute
            artworkCache.put(rawUrl, bitmap)
            mainHandler.post {
                if (currentArtworkUrl == rawUrl && isServiceRunning) {
                    currentArtworkBitmap = bitmap
                    publishSessionAndNotification(
                        PlaybackBridge.latestMetadata,
                        PlaybackBridge.latestPlaybackState,
                    )
                }
            }
        }
    }

    private fun downloadArtworkBitmap(rawUrl: String): Bitmap? {
        var conn: HttpURLConnection? = null
        return try {
            val url = URL(rawUrl)
            conn = (url.openConnection() as HttpURLConnection).apply {
                connectTimeout = 6_000
                readTimeout = 8_000
                instanceFollowRedirects = false
                setRequestProperty("Accept", "image/*")
                // A password-protected remote server expects the WebView's login session.
                val origin = ServerPrefs.extractOrigin(rawUrl)
                if (origin != null && origin == PlaybackBridge.activeRemoteOrigin) {
                    CookieManager.getInstance().getCookie(rawUrl)?.let { setRequestProperty("Cookie", it) }
                }
            }
            if (conn.responseCode !in 200..299) return null

            val bytes = conn.inputStream.use { input ->
                val out = ByteArrayOutputStream()
                val buf = ByteArray(16 * 1024)
                var total = 0
                while (true) {
                    val n = input.read(buf)
                    if (n <= 0) break
                    total += n
                    if (total > MAX_ARTWORK_BYTES) return null
                    out.write(buf, 0, n)
                }
                out.toByteArray()
            }

            val boundsOpts = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeByteArray(bytes, 0, bytes.size, boundsOpts)
            if (boundsOpts.outWidth <= 0 || boundsOpts.outHeight <= 0) return null

            var sampleSize = 1
            while ((boundsOpts.outWidth / sampleSize) > MAX_ARTWORK_DIM ||
                (boundsOpts.outHeight / sampleSize) > MAX_ARTWORK_DIM
            ) {
                sampleSize *= 2
            }

            val decodeOpts = BitmapFactory.Options().apply { inSampleSize = sampleSize }
            BitmapFactory.decodeByteArray(bytes, 0, bytes.size, decodeOpts)
        } catch (_: Exception) {
            null
        } finally {
            conn?.disconnect()
        }
    }

    private fun registerBecomingNoisy() {
        if (noisyReceiverRegistered) return
        val filter = IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY)
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                registerReceiver(becomingNoisyReceiver, filter, Context.RECEIVER_NOT_EXPORTED)
            } else {
                @Suppress("UnspecifiedRegisterReceiverFlag")
                registerReceiver(becomingNoisyReceiver, filter)
            }
            noisyReceiverRegistered = true
        } catch (_: Exception) {
        }
    }

    private fun unregisterBecomingNoisy() {
        if (!noisyReceiverRegistered) return
        try {
            unregisterReceiver(becomingNoisyReceiver)
        } catch (_: Exception) {
        }
        noisyReceiverRegistered = false
    }

    private fun stopForegroundCompat(removeNotification: Boolean) {
        isInForeground = false
        isForegroundActive = false
        val flag = if (removeNotification) {
            ServiceCompat.STOP_FOREGROUND_REMOVE
        } else {
            ServiceCompat.STOP_FOREGROUND_DETACH
        }
        ServiceCompat.stopForeground(this, flag)
    }

    private fun ensureNotificationChannel() {
        val channel = NotificationChannel(
            CHANNEL_ID,
            getString(R.string.notification_channel_playback),
            NotificationManager.IMPORTANCE_LOW,
        ).apply {
            description = getString(R.string.notification_channel_playback_desc)
            setShowBadge(false)
            lockscreenVisibility = Notification.VISIBILITY_PUBLIC
        }
        notificationManager.createNotificationChannel(channel)
    }

    companion object {
        private const val CHANNEL_ID = "aether_playback"
        private const val NOTIFICATION_ID = 1001
        private const val PAUSE_GRACE_MS = 60_000L
        private const val MAX_ARTWORK_CACHE_ITEMS = 8
        private const val MAX_ARTWORK_BYTES = 5 * 1024 * 1024
        private const val MAX_ARTWORK_DIM = 512

        // Keep in step with is_allowed_artwork_host in crates/aether-core/src/security.rs.
        private val ARTWORK_HOSTS = setOf("img.youtube.com", "music.youtube.com") +
            (1..5).map { "is$it-ssl.mzstatic.com" }
        private val ARTWORK_HOST_SUFFIXES = listOf(".googleusercontent.com", ".ytimg.com", ".ggpht.com")

        private const val REQ_OPEN_APP = 10
        private const val REQ_PREV = 11
        private const val REQ_PLAY_PAUSE = 12
        private const val REQ_NEXT = 13
        private const val REQ_LIKE = 14
        private const val REQ_STOP = 15

        private const val ACTION_SYNC_STATE = "app.aethermusic.player.action.SYNC_STATE"
        private const val ACTION_PREV = "app.aethermusic.player.action.PREV"
        private const val ACTION_PLAY_PAUSE = "app.aethermusic.player.action.PLAY_PAUSE"
        private const val ACTION_PLAY = "app.aethermusic.player.action.PLAY"
        private const val ACTION_PAUSE = "app.aethermusic.player.action.PAUSE"
        private const val ACTION_NEXT = "app.aethermusic.player.action.NEXT"
        private const val ACTION_TOGGLE_LIKE = "app.aethermusic.player.action.TOGGLE_LIKE"
        private const val ACTION_STOP = "app.aethermusic.player.action.STOP"

        @Volatile
        var isServiceRunning: Boolean = false
            private set

        @Volatile
        var isForegroundActive: Boolean = false
            private set

        internal fun isAllowedArtworkUrl(rawUrl: String): Boolean {
            val origin = ServerPrefs.extractOrigin(rawUrl) ?: return false
            val localPort = PlaybackBridge.localServerPort
            if (localPort in 1..65535 && origin == "http://127.0.0.1:$localPort") {
                return true
            }
            if (origin == PlaybackBridge.activeRemoteOrigin) {
                return true
            }
            if (!origin.startsWith("https://") || !origin.endsWith(":443")) return false
            val host = origin.removePrefix("https://").removeSuffix(":443")
            return host in ARTWORK_HOSTS || ARTWORK_HOST_SUFFIXES.any { host.endsWith(it) }
        }

        fun isCurrentlyPlaying(): Boolean = PlaybackBridge.latestPlaybackState.isPlaying

        fun isActiveOrTransitioning(): Boolean =
            PlaybackBridge.latestPlaybackState.isPlaying ||
                PlaybackBridge.latestPlaybackState.isTransitioning

        fun syncPlayback(context: Context, shouldPromoteForeground: Boolean) {
            if (!shouldPromoteForeground && !isServiceRunning) {
                return
            }
            val intent = Intent(context, PlaybackService::class.java).setAction(ACTION_SYNC_STATE)
            try {
                if (shouldPromoteForeground && (!isServiceRunning || !isForegroundActive)) {
                    ContextCompat.startForegroundService(context, intent)
                } else {
                    context.startService(intent)
                }
            } catch (_: Exception) {
                try {
                    context.startService(intent)
                } catch (_: Exception) {
                    // Guard against BackgroundServiceStartNotAllowedException on API 31+
                }
            }
        }

        fun stop(context: Context) {
            if (!isServiceRunning) return
            try {
                val intent = Intent(context, PlaybackService::class.java).setAction(ACTION_STOP)
                context.startService(intent)
            } catch (_: Exception) {
            }
        }
    }
}
