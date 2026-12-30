# Add project specific ProGuard rules here.
# You can control the set of applied configuration files using the
# proguardFiles setting in build.gradle.
#
# For more details, see
#   http://developer.android.com/guide/developing/tools/proguard.html

# If your project uses WebView with JS, uncomment the following
# and specify the fully qualified class name to the JavaScript interface
# class:
#-keepclassmembers class fqcn.of.javascript.interface.for.webview {
#   public *;
#}

# Uncomment this to preserve the line number information for
# debugging stack traces.
#-keepattributes SourceFile,LineNumberTable

# If you keep the line number information, uncomment this to
# hide the original source file name.
#-renamesourcefileattribute SourceFile

# rustls-platform-verifier's Android component is only reached from Rust via JNI, which
# R8 cannot see, so it would be stripped. Rule from the crate's README.
-keep,includedescriptorclasses class org.rustls.platformverifier.** { *; }

# Our JNI entry point in MainActivity.kt is called from the JVM by name (JNI resolves the
# symbol as Java_de_ironthread_app_MainActivity_initPlatformVerifier), so it must not be
# renamed or removed.
-keep class de.ironthread.app.MainActivity { native <methods>; }