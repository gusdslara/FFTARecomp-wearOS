// Companion phone app: sends the player's own ROM to the watch over Wi-Fi or Bluetooth.
// applicationId MUST match the watch app's (:wear) and both must be signed with the same key,
// otherwise the Wear OS Data Layer will not deliver messages between them.
plugins {
    alias(libs.plugins.android.application)
}

android {
    namespace = "com.fftarecomp.port.wear.companion"
    compileSdk = 35

    defaultConfig {
        applicationId = "com.fftarecomp.port.wear"
        minSdk = 26
        targetSdk = 35
        versionCode = 1
        versionName = "1.0"
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            // Same signing config as :wear (release uses the debug key there too).
            signingConfig = signingConfigs.getByName("debug")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_11
        targetCompatibility = JavaVersion.VERSION_11
    }
}

dependencies {
    implementation("com.google.android.gms:play-services-wearable:19.0.0")
}
