import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "de.ironthread.app.qrscan"
    compileSdk = 36

    defaultConfig {
        minSdk = 24
        consumerProguardFiles("consumer-rules.pro")
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_1_8
        targetCompatibility = JavaVersion.VERSION_1_8
    }
}

kotlin {
    compilerOptions {
        jvmTarget = JvmTarget.JVM_1_8
    }
}

dependencies {
    implementation("androidx.core:core-ktx:1.9.0")
    // Provides androidx.activity (ActivityResult) for @ActivityCallback (mirrors tauri-plugin-dialog).
    implementation("androidx.appcompat:appcompat:1.7.1")
    // ComponentActivity: LifecycleOwner for CameraX (and no AppCompat theme requirement).
    implementation("androidx.activity:activity:1.9.3")
    implementation("androidx.camera:camera-core:1.4.0")
    implementation("androidx.camera:camera-camera2:1.4.0")
    implementation("androidx.camera:camera-lifecycle:1.4.0")
    implementation("androidx.camera:camera-view:1.4.0")
    // Bundled barcode model: no Play Services needed on the device.
    implementation("com.google.mlkit:barcode-scanning:17.3.0")
    implementation(project(":tauri-android"))
}
