import groovy.json.JsonSlurper
import java.util.Properties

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

// The Tauri CLI does not always write tauri.properties, which would leave the
// APK at the placeholder version. Derive it from tauri.conf.json as fallback.
@Suppress("UNCHECKED_CAST")
val tauriConfig = JsonSlurper().parse(file("../../../tauri.conf.json")) as Map<*, *>
val appVersion = tauriConfig["version"] as String
val (versionMajor, versionMinor, versionPatch) = appVersion.split(".").map { it.toInt() }
val appVersionCode = tauriProperties.getProperty("tauri.android.versionCode")?.toInt()
    ?: (versionMajor * 1_000_000 + versionMinor * 1_000 + versionPatch)
val appVersionName = tauriProperties.getProperty("tauri.android.versionName") ?: appVersion

val keystoreProperties = Properties().apply {
    val propFile = rootProject.file("keystore.properties")
    if (propFile.exists()) {
        propFile.inputStream().use { load(it) }
    }
}
val signingKeys = listOf("storeFile", "storePassword", "keyAlias", "keyPassword")
val missingSigningKeys = signingKeys.filter { keystoreProperties.getProperty(it).isNullOrBlank() }

// Fail before native compilation, including dry runs; debug/help need no signing secrets.
gradle.taskGraph.whenReady {
    if (allTasks.any {
        it.project == project && it.name.contains("Release") &&
            listOf("package", "bundle", "assemble").any { prefix -> it.name.startsWith(prefix) }
    } && missingSigningKeys.isNotEmpty()) {
        throw GradleException(
            "Release signing requires ${rootProject.file("keystore.properties")}: " +
                "set ${missingSigningKeys.joinToString(", ")}. " +
                "storeFile is relative to the Android project directory."
        )
    }
}

android {
    compileSdk = 36
    namespace = "de.ironthread.app"
    defaultConfig {
        manifestPlaceholders["usesCleartextTraffic"] = "false"
        applicationId = "de.ironthread.app"
        minSdk = 24
        targetSdk = 36
        versionCode = appVersionCode
        versionName = appVersionName
    }
    signingConfigs {
        create("release") {
            if (missingSigningKeys.isEmpty()) {
                storeFile = rootProject.file(keystoreProperties.getProperty("storeFile"))
                storePassword = keystoreProperties.getProperty("storePassword")
                keyAlias = keystoreProperties.getProperty("keyAlias")
                keyPassword = keystoreProperties.getProperty("keyPassword")
            }
        }
    }
    buildTypes {
        getByName("debug") {
            // Locally sign debug with the same key as release (only when keystore.properties
            // is complete), so debug <-> release can be swapped with `adb install -r`
            // without an uninstall — a different key would force one, wiping the app data.
            // Without the keystore, the default Android debug key is used as before.
            if (missingSigningKeys.isEmpty()) {
                signingConfig = signingConfigs.getByName("release")
            }
            manifestPlaceholders["usesCleartextTraffic"] = "true"
            isDebuggable = true
            isJniDebuggable = true
            isMinifyEnabled = false
            packaging {                jniLibs.keepDebugSymbols.add("*/arm64-v8a/*.so")
                jniLibs.keepDebugSymbols.add("*/armeabi-v7a/*.so")
                jniLibs.keepDebugSymbols.add("*/x86/*.so")
                jniLibs.keepDebugSymbols.add("*/x86_64/*.so")
            }
        }
        getByName("release") {
            signingConfig = signingConfigs.getByName("release")
            isMinifyEnabled = true
            proguardFiles(
                *fileTree(".") { include("**/*.pro") }
                    .plus(getDefaultProguardFile("proguard-android-optimize.txt"))
                    .toList().toTypedArray()
            )
        }
    }
    kotlinOptions {
        jvmTarget = "1.8"
    }
    buildFeatures {
        buildConfig = true
    }
}

rust {
    rootDirRel = "../../../"
}

// rustls-platform-verifier's Android/JNI component is published only to this GitHub-hosted
// Maven repo, not Maven Central.
repositories {
    maven {
        url = uri("https://github.com/rustls/rustls-platform-verifier/raw/maven-archive/android-release-support/maven/")
    }
}

dependencies {
    implementation("androidx.webkit:webkit:1.6.1")
    implementation("androidx.appcompat:appcompat:1.6.1")
    implementation("com.google.android.material:material:1.8.0")
    // Android component of the Rust crate; the version is the `rustls-platform-verifier-android`
    // version in Cargo.lock (matches the Rust crate 0.7.x) and must stay identical to it.
    implementation("org.rustls:rustls-platform-verifier:0.2.0")
    testImplementation("junit:junit:4.13.2")
    androidTestImplementation("androidx.test.ext:junit:1.1.4")
    androidTestImplementation("androidx.test.espresso:espresso-core:3.5.0")
}

apply(from = "tauri.build.gradle.kts")
