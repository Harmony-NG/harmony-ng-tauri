import java.util.Properties
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("rust")
}

val tauriProperties = Properties().apply {
    val propFile = file("tauri.properties")
    if (propFile.exists()) {
        propFile.inputStream().use { load(it) }
    }
}

/** The Kotlin half of rustls-platform-verifier has to be the one Cargo.lock names for the Rust half. */
val verifierVersion = providers.fileContents(
    layout.projectDirectory.file("../../../Cargo.lock")
).asText.map { lock ->
    Regex("name = \"rustls-platform-verifier-android\"\\r?\\nversion = \"([^\"]+)\"")
        .find(lock)?.groupValues?.get(1)
        ?: error("rustls-platform-verifier-android is not in Cargo.lock")
}

repositories {
    maven("https://github.com/rustls/rustls-platform-verifier/raw/maven-archive/android-release-support/maven/") {
        content { includeGroup("org.rustls") }
    }
}

android {
    compileSdk = 37
    namespace = "com.harmony.hubcontrol"
    defaultConfig {
        applicationId = "com.harmony.hubcontrol"
        minSdk = 24
        // 37 cuts an app off from the local network until the user grants ACCESS_LOCAL_NETWORK.
        targetSdk = 36
        versionCode = tauriProperties.getProperty("tauri.android.versionCode", "1").toInt()
        versionName = tauriProperties.getProperty("tauri.android.versionName", "1.0")
    }
    buildTypes {
        getByName("debug") {
            applicationIdSuffix = ".debug"
            isDebuggable = true
            isJniDebuggable = true
            isMinifyEnabled = false
            packaging {
                jniLibs.keepDebugSymbols.add("*/arm64-v8a/*.so")
                jniLibs.keepDebugSymbols.add("*/armeabi-v7a/*.so")
                jniLibs.keepDebugSymbols.add("*/x86/*.so")
                jniLibs.keepDebugSymbols.add("*/x86_64/*.so")
            }
        }
        getByName("release") {
            optimization {
               enable = true
            }
            // On top of Android's own rules, which `optimization` adds.
            // By name: Cargo writes the last two during the build, after Gradle would have listed the
            // files there are, and a first build without them crashes at start.
            proguardFiles(
                "proguard-rules.pro",
                "proguard-tauri.pro",
                "src/main/java/com/harmony/hubcontrol/generated/proguard-wry.pro"
            )
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_1_8
        targetCompatibility = JavaVersion.VERSION_1_8
    }
    buildFeatures {
        buildConfig = true
    }
}

kotlin {
    compilerOptions {
        jvmTarget = JvmTarget.JVM_1_8
    }
}

rust {
    rootDirRel = "../../../"
}

dependencies {
    implementation("org.rustls:rustls-platform-verifier:${verifierVersion.get()}")
    implementation("androidx.webkit:webkit:1.14.0")
    implementation("androidx.appcompat:appcompat:1.7.1")
    implementation("androidx.activity:activity-ktx:1.10.1")
    implementation("com.google.android.material:material:1.12.0")
    implementation("androidx.lifecycle:lifecycle-process:2.10.0")
}

apply(from = file("tauri.build.gradle.kts"))
