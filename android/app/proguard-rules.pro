# ==============================================================================
# Aether Music Player — R8 / ProGuard Keep Rules
# ==============================================================================

# Keep JNI bridge class and native methods verbatim (§7.2)
-keep class app.aethermusic.player.NativeBridge {
    public static final app.aethermusic.player.NativeBridge INSTANCE;
    native <methods>;
    public *** startServer(java.lang.String, java.lang.String);
    public *** stopServer();
    public *** getServerPort();
}

# Keep WebView JavascriptInterface class and all @JavascriptInterface methods (§7.3)
-keep class app.aethermusic.player.AetherJsBridge {
    *;
}
-keepclassmembers class * {
    @android.webkit.JavascriptInterface <methods>;
}
-keepattributes *Annotation*,JavascriptInterface

# Keep Android service, activity & custom WebView entry points
-keep class app.aethermusic.player.MainActivity { *; }
-keep class app.aethermusic.player.PlaybackService { *; }
-keep class app.aethermusic.player.AetherWebView { *; }

# Keep MediaSessionCompat & NotificationCompat.MediaStyle reflection targets
-keep class androidx.media.** { *; }
-keep class android.support.v4.media.** { *; }
-dontwarn androidx.media.**
-dontwarn android.support.v4.media.**
