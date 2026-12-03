import java.util.Properties

// Companion phone app: sends the player's own ROM to the watch over Wi-Fi or Bluetooth.
// applicationId MUST match the watch app's (:wear) and both must be signed with the same key,
// otherwise the Wear OS Data Layer will not deliver messages between them.
plugins {
    alias(libs.plugins.android.application)
}

// Release signing. Point -PfftaSigning=<file> (or FFTA_SIGNING_PROPERTIES=<file>) at a properties file
// with storeFile/storePassword/keyAlias/keyPassword. :wear and :companion share one application id,
// so they must use the SAME key. Without the file, release builds fall back to the debug key.
val fftaSigning = ((findProperty("fftaSigning") as String?) ?: System.getenv("FFTA_SIGNING_PROPERTIES"))
    ?.let { file(it) }?.takeIf { it.isFile }
    ?.let { f -> Properties().apply { f.inputStream().use { load(it) } } }

android {
    namespace = "com.fftarecomp.port.wear.companion"
    compileSdk = 35

    defaultConfig {
        applicationId = "com.fftarecomp.port.wear"
        minSdk = 26
        targetSdk = 35
        versionCode = 42
        versionName = "3.1-wear.5"
    }

    signingConfigs {
        if (fftaSigning != null) create("release") {
            storeFile = file(fftaSigning.getProperty("storeFile"))
            storePassword = fftaSigning.getProperty("storePassword")
            keyAlias = fftaSigning.getProperty("keyAlias")
            keyPassword = fftaSigning.getProperty("keyPassword")
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            // Same key as :wear (see fftaSigning above).
            signingConfig = signingConfigs.findByName("release") ?: signingConfigs.getByName("debug")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_11
        targetCompatibility = JavaVersion.VERSION_11
    }
}

dependencies {
    // Atualização automática e avisos (apps.gustavolara.pro)
    implementation(project(":gl-updater"))
    implementation("com.google.android.gms:play-services-wearable:19.0.0")
}
