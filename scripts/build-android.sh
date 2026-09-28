#!/usr/bin/env bash
# ==============================================================
# build-android.sh
# ==============================================================
# Build-Skript für das Tauri-Android-Projekt.
#
# Dieses Skript setzt JAVA_HOME auf JDK 21, bevor der Build
# gestartet wird. Dies ist notwendig, da das Standard-JDK auf
# diesem System Java 25 ist, welches NICHT mit Gradle 8.9,
# AGP 8.5.1 und Kotlin 1.9.25 kompatibel ist.
#
# Fehler bei Java 25:
#   "A problem occurred configuring project ':buildSrc'. > 25.0.4.1"
#
# Verwendung:
#   ./scripts/build-android.sh              # Nur Gradle-Build
#   ./scripts/build-android.sh dev          # cargo tauri android dev
#   ./scripts/build-android.sh apk          # Nur APK (assembleDebug)
# ==============================================================

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

# JAVA_HOME auf JDK 21 setzen (erforderlich für Gradle-Kompatibilität)
export JAVA_HOME="/usr/lib/jvm/java-21-openjdk"
export PATH="$JAVA_HOME/bin:$PATH"

echo "========================================="
echo "  Android Build-Skript"
echo "========================================="
echo "  JAVA_HOME: $JAVA_HOME"
echo "  Java-Version: $("$JAVA_HOME/bin/java" -version 2>&1 | head -1)"
echo "========================================="

cd "$PROJECT_ROOT/src-tauri/gen/android"

case "${1:-gradle}" in
    dev)
        echo "Starte: cargo tauri android dev"
        cd "$PROJECT_ROOT"
        cargo tauri android dev
        ;;
    apk)
        echo "Starte: ./gradlew assembleDebug"
        ./gradlew assembleDebug
        ;;
    release)
        echo "Starte: ./gradlew assembleRelease"
        ./gradlew assembleRelease
        ;;
    *)
        echo "Starte: ./gradlew assembleDebug"
        ./gradlew assembleDebug
        ;;
esac

echo ""
echo "========================================="
echo "  Build abgeschlossen!"
echo "========================================="