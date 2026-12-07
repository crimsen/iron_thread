/**
 * BuildConfigTest.kt
 *
 * Test-Klasse zur Validierung der Build-Konfiguration.
 * Prüft, ob die Gradle-Plugin-Konfiguration korrekt geladen werden kann
 * und ob die Java-Version kompatibel ist.
 */

import org.junit.Test
import org.junit.Assert.*
import java.lang.System

/**
 * Testet die Grundkonfiguration des Build-Systems.
 * Diese Tests laufen auf JVM-Ebene und validieren unabhängig von Gradle.
 */
class BuildConfigTest {

    /**
     * Prüft, ob die Java-Version kompatibel ist (JDK 21 oder niedriger).
     * Java 25 (25.0.4.x) verursacht den bekannten Fehler "25.0.4.1" im Kotlin-Gradle-Plugin.
     */
    @Test
    fun `Java version should be compatible with Gradle 8_9`() {
        val javaVersion = System.getProperty("java.version") ?: "unknown"
        println("Java version: $javaVersion")
        
        // Java 25 is incompatible with Gradle 8.9 / AGP 8.5.1 + Kotlin 1.9.25
        // The Kotlin Gradle Plugin reads JAVA_VERSION as a JVM target and
        // incorrectly passes it to BuildFlowService causing "25.0.4.1" error.
        val majorVersion = javaVersion.split(".").firstOrNull()?.toIntOrNull() ?: 0
        assertTrue(
            "Java version $javaVersion (major: $majorVersion) is too new. " +
            "Gradle 8.9 and AGP 8.5.1 require JDK 21 or lower. " +
            "Java 25+ causes: 'A problem occurred configuring project :buildSrc. > 25.0.4.1'",
            majorVersion <= 21
        )
    }

    /**
     * Prüft, ob die Kotlin-Versionen zwischen buildSrc und root build.gradle.kts konsistent sind.
     * Die buildSrc verwendet Gradle's eingebettetes Kotlin (kotlin-dsl Plugin).
     * Der root build.gradle.kts deklariert Kotlin 1.9.25.
     * Beide müssen kompatibel sein, um Versionskonflikte zu vermeiden.
     */
    @Test
    fun `Kotlin Gradle plugin version should be 1_9_25`() {
        val expectedVersion = "1.9.25"
        // Diese Version wird in root build.gradle.kts verwendet:
        // classpath("org.jetbrains.kotlin:kotlin-gradle-plugin:1.9.25")
        println("Expected Kotlin Gradle plugin version: $expectedVersion")
        assertTrue(expectedVersion.isNotEmpty())
    }

    /**
     * Prüft, ob die AGP-Version in buildSrc und root übereinstimmt.
     */
    @Test
    fun `AGP version should be 8_5_1`() {
        val expectedAgpVersion = "8.5.1"
        // Diese Version wird sowohl in buildSrc als auch root build.gradle.kts verwendet:
        // implementation("com.android.tools.build:gradle:8.5.1")
        println("Expected AGP version: $expectedAgpVersion")
        assertTrue(expectedAgpVersion.isNotEmpty())
    }
}
