import java.util.Properties

plugins {
    alias(libs.plugins.android.application)
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

// Release signing. Point -PfftaSigning=<file> (or FFTA_SIGNING_PROPERTIES=<file>) at a properties file
// with storeFile/storePassword/keyAlias/keyPassword. The phone app, :wear and :companion use the same key. Without the file, release builds fall back to the debug key.
val fftaSigning = ((findProperty("fftaSigning") as String?) ?: System.getenv("FFTA_SIGNING_PROPERTIES"))
    ?.let { file(it) }?.takeIf { it.isFile }
    ?.let { f -> Properties().apply { f.inputStream().use { load(it) } } }

// -PfftaPersonal=DIR (build-with-rom.sh only): DIR/jniLibs has the game already compiled from the
// owner's ROM and DIR/assets has the ROM. Such a build is for its owner alone: never publish it.
val personal = (findProperty("fftaPersonal") as String?)?.let { file(it).absoluteFile }
val abis = ((findProperty("fftaAbi") as String?) ?: "arm64-v8a,armeabi-v7a").split(",")

android {
    namespace = "com.fftarecomp.port"
    compileSdk = 35

    defaultConfig {
        // Not upstream's id (com.fftarecomp.port): both apps can be installed side by side.
        applicationId = "com.gusdslara.fftarecomp"
        minSdk = 24
        targetSdk = 35
        versionCode = 44
        versionName = "3.1.7"
        // TinyCC emits code for the ABI it was built for, so both are packaged.
        ndk { abiFilters += abis }
        // The public update must not replace a personal build.
        manifestPlaceholders["updaterEnabled"] = personal == null

        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        multiDexEnabled = true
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
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
        }
        debug {
            isDebuggable = true
        }
    }
    sourceSets {
        getByName("main") {
            personal?.let { jniLibs.srcDir(File(it, "jniLibs")); assets.srcDir(File(it, "assets")) }
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_11
        targetCompatibility = JavaVersion.VERSION_11
    }
    buildFeatures {
        compose = true
        buildConfig = true
    }
    packaging {
        jniLibs {
            useLegacyPackaging = true
            if (providers.gradleProperty("fftaProfileSymbols").isPresent) {
                keepDebugSymbols += "**/libgba_android.so"
            }
        }
        resources {
            excludes += "/META-INF/{AL2.0,LGPL2.1}"
        }
    }
}

tasks.withType<org.jetbrains.kotlin.gradle.tasks.KotlinCompile>().configureEach {
    compilerOptions {
        jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_11)
    }
}

dependencies {
    // Atualização automática e avisos (apps.gustavolara.pro)
    implementation(project(":gl-updater"))
    implementation("androidx.core:core-ktx:1.15.0")
    implementation("androidx.appcompat:appcompat:1.7.0")
    implementation("com.google.android.material:material:1.12.0")
    implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.8.7")
    implementation("androidx.activity:activity-compose:1.10.0")
    implementation(platform("androidx.compose:compose-bom:2025.02.00"))
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.ui:ui-graphics")
    implementation("androidx.compose.ui:ui-tooling-preview")
    implementation("androidx.compose.material3:material3")

    testImplementation("junit:junit:4.13.2")
    androidTestImplementation("androidx.test.ext:junit:1.2.1")
    androidTestImplementation("androidx.test.espresso:espresso-core:3.6.1")
    androidTestImplementation(platform("androidx.compose:compose-bom:2025.02.00"))
    androidTestImplementation("androidx.compose.ui:ui-test-junit4")
}
