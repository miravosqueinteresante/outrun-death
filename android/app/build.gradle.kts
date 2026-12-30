plugins {
    alias(libs.plugins.android.application)
}

// Firma de release por variables de entorno (CI / GitHub Secrets). Si no están
// definidas, `assembleRelease` genera un APK sin firmar (útil para medir tamaño).
val releaseKeystore: String? = System.getenv("OUTRUN_KEYSTORE")?.takeIf { it.isNotBlank() }

android {
    namespace = "com.outrundeath.game"
    compileSdk = 37
    compileSdkMinor = 1

    defaultConfig {
        applicationId = "com.outrundeath.game"
        minSdk = 26
        targetSdk = 36
        versionCode = 1
        versionName = "0.1.0"

        ndk {
            abiFilters += listOf("arm64-v8a", "armeabi-v7a")
        }
    }

    signingConfigs {
        create("release") {
            if (releaseKeystore != null) {
                storeFile = file(releaseKeystore)
                storePassword = System.getenv("OUTRUN_KEYSTORE_PASSWORD")
                keyAlias = System.getenv("OUTRUN_KEY_ALIAS")
                keyPassword = System.getenv("OUTRUN_KEY_PASSWORD")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro",
            )
            if (releaseKeystore != null) {
                signingConfig = signingConfigs.getByName("release")
            }
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures {
        buildConfig = false
        compose = false
    }

    packaging {
        resources {
            excludes += "/META-INF/{AL2.0,LGPL2.1}"
        }
    }

    lint {
        // Decisiones deliberadas (ver docs/specs/2026-12-30-outrun-death-mvp.md):
        // - targetSdk 36 (aprobado; compileSdk 37.1 disponible para APIs nuevas).
        // - Orientación landscape fija: es un FPS de arena horizontal.
        // - Solo ABIs ARM (arm64-v8a + armeabi-v7a); ChromeOS/x86_64 fuera de alcance.
        // - Iconos adaptativos en mipmap-anydpi-v26: AAPT2 exige el calificador -v26
        //   para <adaptive-icon> (lint lo marca obsoleto al ser minSdk 26, pero falla al quitarlo).
        disable += setOf("OldTargetApi", "DiscouragedApi", "ChromeOsAbiSupport", "ObsoleteSdkInt")
        abortOnError = true
        checkReleaseBuilds = true
    }
}

kotlin {
    jvmToolchain(17)
}

dependencies {
    testImplementation(libs.junit)
}
