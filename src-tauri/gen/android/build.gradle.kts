/**
 * build.gradle.kts (Root)
 *
 * Root-Build-Konfiguration für das Android-Projekt der Tauri-App.
 * Definiert die globalen Build-Tool-Abhängigkeiten:
 * - Android Gradle Plugin (AGP) 8.5.1
 * - Kotlin Gradle Plugin 1.9.25
 *
 * Wichtig: Die Kotlin-Version (1.9.25) MUSS identisch sein mit der Version
 * in buildSrc/build.gradle.kts, da es sonst zu Versionskonflikten kommt,
 * die zu fehlerhaften Auflösungen wie "25.0.4.1" führen können.
 *
 * Java-Kompatibilität:
 * Diese Konfiguration (Gradle 8.9, AGP 8.5.1, Kotlin 1.9.25) erfordert JDK 21.
 * Java 25 wird NICHT unterstützt. Der Java-Pfad wird in gradle.properties
 * über org.gradle.java.home auf Java 21 festgelegt.
 * Siehe: src-tauri/gen/android/gradle.properties
 */

buildscript {
    repositories {
        google()          // Android- und Google-Maven-Repository
        mavenCentral()    // Zentrale Maven-Repository für Bibliotheken
    }
    dependencies {
        classpath("com.android.tools.build:gradle:8.5.1")                    // Android Gradle Plugin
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

