import java.util.Properties

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.compose.compiler)
    alias(libs.plugins.baselineprofile)
}

android {
    namespace = "live.akidev.manga"
    compileSdk = 37

    defaultConfig {
        applicationId = "live.akidev.manga"
        minSdk = 29
        targetSdk = 36
        versionCode = 17
        versionName = "1.11"
        // The engine is built for 64-bit ARM phones only (and the emulator on an Apple-silicon Mac); JNA's own library comes for each of these.
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        ndk { abiFilters += "arm64-v8a" }
        // Usage reports. The token only lets events in, so it is not a secret: a release build gets it from the environment
        // (POSTHOG_TOKEN), and a build without one never reports. POSTHOG_HOST is only changed to test against a local server.
        buildConfigField("String", "POSTHOG_TOKEN", "\"${System.getenv("POSTHOG_TOKEN") ?: ""}\"")
        buildConfigField("String", "POSTHOG_HOST", "\"${System.getenv("POSTHOG_HOST") ?: "https://us.i.posthog.com"}\"")
    }

    // The upload key lives outside the repository (~/.akidev-keys); without it the release build is only unsigned.
    val keys = Properties().apply { File(System.getProperty("user.home"), ".akidev-keys/keystore.properties").takeIf { it.exists() }?.inputStream()?.use(::load) }
    signingConfigs {
        if (keys.isNotEmpty()) create("upload") {
            storeFile = file(keys.getProperty("storeFile"))
            storePassword = keys.getProperty("storePassword")
            keyAlias = keys.getProperty("keyAlias")
            keyPassword = keys.getProperty("keyPassword")
        }
    }

    buildTypes {
        release {
            signingConfigs.findByName("upload")?.let { signingConfig = it }
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
        }
    }
    buildFeatures {
        compose = true
        buildConfig = true
    }
    // Phones with 32-bit ARM or Intel processors are not supported (the engine is arm64 only). The app keeps nothing in cloud backups (allowBackup is off), so it needs no extraction rules. Target 36 is the release the app was tested on; 37 is only the compile level Haze needs.
    lint { disable += listOf("ChromeOsAbiSupport", "OldTargetApi", "DataExtractionRules") }
}

dependencies {
    implementation(project(":design"))
    implementation(project(":engine"))
    implementation(libs.activity.compose)
    implementation(libs.core.ktx)
    implementation(libs.lifecycle.viewmodel)
    implementation(libs.lifecycle.runtime)
    implementation(libs.work.runtime)
    // The camera that reads a QR code, and the library that makes and reads the codes (see share/Qr.kt).
    implementation(libs.camera.camera2)
    implementation(libs.camera.lifecycle)
    implementation(libs.camera.view)
    implementation(libs.zxing)
    // Reads which add link sent the person to Google Play (see InstallLink).
    implementation(libs.installreferrer)
    // camera-view pulls in an old fragment 1.1.0 that Play flags as outdated
    implementation(libs.fragment)
    // Reads src/main/baseline-prof.txt on install, so the first start does not interpret the whole interface.
    implementation(libs.profileinstaller)
    implementation(libs.posthog)

    baselineProfile(project(":baselineprofile"))

    testImplementation(libs.junit)
    // The phone has org.json built in; a plain JVM test needs the real thing.
    testImplementation(libs.json)
    androidTestImplementation(libs.test.runner)
    androidTestImplementation(libs.test.junit)
}
