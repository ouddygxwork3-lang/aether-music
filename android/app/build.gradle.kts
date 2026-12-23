import java.io.File

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

val defaultKeystoreFile = rootProject.file("keystore/aether-release.jks")
val keystorePath = System.getenv("AETHER_KEYSTORE_PATH")
    ?.takeIf { it.isNotBlank() }
    ?: (findProperty("aether.keystore.path") as String?)?.takeIf { it.isNotBlank() }
    ?: defaultKeystoreFile.absolutePath

val keystorePassword = System.getenv("AETHER_KEYSTORE_PASSWORD")
    ?.takeIf { it.isNotBlank() }
    ?: (findProperty("aether.keystore.password") as String?)?.takeIf { it.isNotBlank() }
    ?: "aether-dev-release-keystore"

val keyAliasName = System.getenv("AETHER_KEY_ALIAS")
    ?.takeIf { it.isNotBlank() }
    ?: (findProperty("aether.key.alias") as String?)?.takeIf { it.isNotBlank() }
    ?: "aether-release"

val keyPasswordValue = System.getenv("AETHER_KEY_PASSWORD")
    ?.takeIf { it.isNotBlank() }
    ?: (findProperty("aether.key.password") as String?)?.takeIf { it.isNotBlank() }
    ?: keystorePassword

// Cargo.toml holds the only copy of the app version.
val (versionMajor, versionMinor, versionPatch) =
    Regex("""(?m)^version\s*=\s*"(\d+)\.(\d+)\.(\d+)"""")
        .find(rootProject.file("../Cargo.toml").readText())
        ?.destructured
        ?: error("No workspace version found in ../Cargo.toml")

android {
    namespace = "app.aethermusic.player"
    compileSdk = 35
    buildToolsVersion = "35.0.0"

    defaultConfig {
        applicationId = "app.aethermusic.player"
        minSdk = 26
        targetSdk = 35
        versionCode = versionMajor.toInt() * 10_000 + versionMinor.toInt() * 100 + versionPatch.toInt()
        versionName = "$versionMajor.$versionMinor.$versionPatch"

        ndk {
            abiFilters += listOf("arm64-v8a", "x86_64")
        }
    }

    signingConfigs {
        create("release") {
            val ksFile = File(keystorePath)
            if (ksFile.exists()) {
                storeFile = ksFile
                storePassword = keystorePassword
                keyAlias = keyAliasName
                keyPassword = keyPasswordValue
            }
            enableV1Signing = true
            enableV2Signing = true
            enableV3Signing = true
        }
    }

    buildTypes {
        debug {
            isMinifyEnabled = false
            isDebuggable = true
        }
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            isDebuggable = false
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
            if (File(keystorePath).exists()) {
                signingConfig = signingConfigs.getByName("release")
            }
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlinOptions {
        jvmTarget = "17"
    }

    buildFeatures {
        buildConfig = true
    }

    testOptions {
        unitTests.isIncludeAndroidResources = true
        unitTests.all { it.testLogging.events("passed", "failed") }
    }

    packaging {
        jniLibs {
            useLegacyPackaging = false
            // Cargo already strips symbols in [profile.release]; keep as-is
            keepDebugSymbols += listOf("**/libaether_android.so")
        }
        resources {
            excludes += listOf(
                "META-INF/DEPENDENCIES",
                "META-INF/LICENSE*",
                "META-INF/NOTICE*",
                "META-INF/*.kotlin_module"
            )
        }
    }
}

dependencies {
    implementation("androidx.core:core-ktx:1.15.0")
    implementation("androidx.appcompat:appcompat:1.7.0")
    implementation("androidx.activity:activity-ktx:1.9.3")
    implementation("androidx.media:media:1.7.0")

    testImplementation("junit:junit:4.13.2")
    testImplementation("org.robolectric:robolectric:4.14.1")
}
