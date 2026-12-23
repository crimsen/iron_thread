/**
 * build.gradle.kts (Root)
 *
 * Root-Build-Konfiguration für das Android-Projekt der Tauri-App.
 * Definiert die globalen Build-Tool-Abhängigkeiten:
 * - Android Gradle Plugin (AGP) 8.10.1
 * - Kotlin Gradle Plugin 1.9.25
 *
 * Wichtig: Die Kotlin-Version (1.9.25) MUSS identisch sein mit der Version
 * in buildSrc/build.gradle.kts, da es sonst zu Versionskonflikten kommt,
 * die zu fehlerhaften Auflösungen wie "25.0.4.1" führen können.
 */

buildscript {
    repositories {
        google()          // Android- und Google-Maven-Repository
        mavenCentral()    // Zentrale Maven-Repository für Bibliotheken
    }
    dependencies {
        classpath("com.android.tools.build:gradle:8.10.1")                   // Android Gradle Plugin
        classpath("org.jetbrains.kotlin:kotlin-gradle-plugin:1.9.25")       // Kotlin Gradle Plugin
    }
}

allprojects {
    repositories {
        google()
        mavenCentral()
    }
}

tasks.register("clean").configure {
    delete("build")
}

