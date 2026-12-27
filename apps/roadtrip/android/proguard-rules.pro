# SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
# SPDX-License-Identifier: GPL-3.0-or-later
#
# The release build shrinks the Kotlin code: what is reached by name stays.
# RoadtripDevice: its methods are called by the Rust code (JNI).
-keep class dev.dioxus.main.RoadtripDevice { *; }
-keep class dev.dioxus.main.RideService { *; }
# Vosk calls its native library through JNA, which finds classes and fields by name.
-keep class com.sun.jna.** { *; }
-keep class * implements com.sun.jna.** { *; }
-keep class org.vosk.** { *; }
-dontwarn java.awt.**
