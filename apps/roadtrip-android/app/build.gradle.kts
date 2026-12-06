// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//
// tools/android-build.sh puts before this build the page (apps/roadtrip, dx bundle) into
// src/main/assets/b2-page, and the node (apps/roadtrip-android/node) into src/main/jniLibs.
plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "org.nodusretis.roadtrip"
    compileSdk = 34
    defaultConfig {
        applicationId = "org.nodusretis.roadtrip"
        minSdk = 26
        targetSdk = 34
        versionCode = (System.getenv("ROADTRIP_VERSION_CODE") ?: "1").toInt()
        versionName = System.getenv("ROADTRIP_VERSION_NAME") ?: "0.1.0"
        // A test build lets the test drive the page (Chrome DevTools protocol, over adb).
        buildConfigField("boolean", "WEB_DEBUG", (System.getenv("ROADTRIP_WEB_DEBUG") == "1").toString())
    }
    buildFeatures {
        buildConfig = true
    }
    buildTypes {
        getByName("release") {
            isMinifyEnabled = false
        }
    }
    kotlinOptions {
        jvmTarget = "17"
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    sourceSets {
        getByName("main") {
            java.srcDirs("src/main/kotlin")
        }
    }
}

dependencies {
    implementation("androidx.webkit:webkit:1.13.0")
    implementation("androidx.appcompat:appcompat:1.7.1")
    implementation("androidx.media:media:1.7.0")
}
