import java.util.Properties

plugins {
    alias(libs.plugins.android.application)
    id("org.jetbrains.kotlin.android")
}

// Wear OS front end for the same recompiled core as :app. The engine sources and the native
// libraries (libgba_android.so + libtcc.so from scripts/build_android.py) are shared with
// :app, never copied into this module: the watch runs the exact code the phone runs.
val shared = listOf(
    "NativeBridge.kt", "GameSurface.kt", "FrameMailbox.kt", "VideoPass.kt", "VideoOptions.kt",
    "NormalAudioOutput.kt", "GameBenchmark.kt", "TouchSelection.kt", "PersonalBuild.kt",
)
val sharedEngine = layout.buildDirectory.dir("generated/shared-engine")
val syncSharedEngine = tasks.register<Sync>("syncSharedEngine") {
    from(file("../app/src/main/java/com/fftarecomp/port")) { include(shared) }
    into(sharedEngine.map { it.dir("com/fftarecomp/port") })
}

// Release signing. Point -PfftaSigning=<file> (or FFTA_SIGNING_PROPERTIES=<file>) at a properties file
// with storeFile/storePassword/keyAlias/keyPassword. :wear and :companion share one application id,
// so they must use the SAME key. Without the file, release builds fall back to the debug key.
val fftaSigning = ((findProperty("fftaSigning") as String?) ?: System.getenv("FFTA_SIGNING_PROPERTIES"))
    ?.let { file(it) }?.takeIf { it.isFile }
    ?.let { f -> Properties().apply { f.inputStream().use { load(it) } } }

// -PfftaPersonal=DIR (build-with-rom.sh only): DIR/jniLibs has the game already compiled from the
// owner's ROM and DIR/assets has the ROM. Such a build is for its owner alone: never publish it.
val personal = (findProperty("fftaPersonal") as String?)?.let { file(it).absoluteFile }
val abis = ((findProperty("fftaAbi") as String?) ?: "arm64-v8a,armeabi-v7a").split(",")

android {
    // Same namespace as :app so the JNI symbols (Java_com_fftarecomp_port_NativeBridge_*)
    // and BuildConfig resolve; the installed package is a separate application id.
    namespace = "com.fftarecomp.port"
    compileSdk = 35

    defaultConfig {
        applicationId = "com.fftarecomp.port.wear"
        minSdk = 30
        targetSdk = 35
        versionCode = 44
        versionName = "3.1-wear.7"
        // TinyCC emits code for the ABI it was built for, so both are packaged. Most Galaxy Watches
        // run a 32-bit userspace.
        ndk { abiFilters += abis }
        // The public update must not replace a personal build.
        manifestPlaceholders["updaterEnabled"] = personal == null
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
            signingConfig = signingConfigs.findByName("release") ?: signingConfigs.getByName("debug")
        }
    }
    sourceSets {
        getByName("main") {
            java.srcDir(sharedEngine)
            jniLibs.srcDir("../app/src/main/jniLibs")
            assets.srcDir("../app/src/main/assets")
            personal?.let { jniLibs.srcDir(File(it, "jniLibs")); assets.srcDir(File(it, "assets")) }
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_11
        targetCompatibility = JavaVersion.VERSION_11
    }
    buildFeatures { buildConfig = true }
    packaging {
        jniLibs { useLegacyPackaging = true }
    }
}

tasks.named("preBuild") { dependsOn(syncSharedEngine) }

tasks.withType<org.jetbrains.kotlin.gradle.tasks.KotlinCompile>().configureEach {
    dependsOn(syncSharedEngine)
    compilerOptions {
        jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_11)
    }
}

// No build carries a ROM (debug or release): the watch always asks the player for their own copy
// (Wi-Fi QR, the watch's own network, or the companion phone app over Bluetooth).

dependencies {
    // Atualização automática e avisos (apps.gustavolara.pro)
    implementation(project(":gl-updater"))
    implementation("androidx.core:core-ktx:1.15.0")
    implementation("com.google.zxing:core:3.5.3")
    // Bluetooth ROM transfer from the companion phone app (:companion) over the Wear Data Layer.
    implementation("com.google.android.gms:play-services-wearable:19.0.0")
}
