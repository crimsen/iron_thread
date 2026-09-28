/**
 * buildSrc/build.gradle.kts
 *
 * Konfiguration für das BuildSrc-Projekt, das benutzerdefinierte Gradle-Plugins
 * (insbesondere das `rust`-Plugin für Tauri-Android-Builds) bereitstellt.
 *
 * Hinweis: Das `kotlin-dsl`-Plugin ist ein Built-in-Gradle-Plugin, das die
 * Kotlin-DSL-Unterstützung für Gradle-Skripte aktiviert. Es verwendet die
 * in Gradle eingebettete Kotlin-Version und bietet die `gradlePlugin`-Extension.
 *
 * Java-Kompatibilität:
 * Der Build erfordert JDK 21 oder niedriger (Java 25 wird nicht unterstützt,
 * da Gradle 8.9 und AGP 8.5.1 inkompatibel mit Java 25 sind).
 * Bei Verwendung von Java 25 erscheint der Fehler "25.0.4.1" (die Java-Version),
 * der fälschlicherweise als Kotlin-Version interpretiert wird.
 *
 * Der Java-Pfad wird in gradle.properties über org.gradle.java.home gesteuert.
 * Siehe: src-tauri/gen/android/gradle.properties
 */

plugins {
    `kotlin-dsl`                                   // Built-in Gradle Plugin für Kotlin DSL (stellt `gradlePlugin`-Extension bereit)
}

gradlePlugin {
    plugins {
        create("pluginsForCoolKids") {
            id = "rust"                            // Plugin-ID, verwendet in app/build.gradle.kts: id("rust")
            implementationClass = "RustPlugin"     // Vollqualifizierter Klassenname der Plugin-Implementierung
        }
    }
}

repositories {
    google()                                      // Android-Repository für com.android.tools.build:gradle
    mavenCentral()                                // Zentrale Repository für Abhängigkeiten
}

dependencies {
    compileOnly(gradleApi())                      // Gradle-API nur zur Compile-Zeit (wird zur Laufzeit von Gradle bereitgestellt)
    implementation("com.android.tools.build:gradle:8.5.1") // AGP für Android-Toolchain-Zugriff im Plugin
}

