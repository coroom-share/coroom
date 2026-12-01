plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
    alias(libs.plugins.kotlin.serialization)
}

val coroomVersion: String = Regex("""(?ms)^\[workspace\.package\].*?^version\s*=\s*"([^"]+)"""")
    .find(providers.fileContents(rootProject.layout.projectDirectory.file("../../Cargo.toml")).asText.get())
    ?.groupValues?.get(1)
    ?: error("the root Cargo.toml has no version in [workspace.package]")
val coroomVersionCode: Int = run {
    val parts = coroomVersion.substringBefore('-').split('.').map { it.toIntOrNull() }
    require(parts.size == 3 && parts.all { it != null && it in 0..999 }) {
        "the workspace version must be X.Y.Z with each part from 0 to 999: $coroomVersion"
    }
    val (major, minor, patch) = parts.map { it!! }
    major * 1_000_000 + minor * 1_000 + patch
}

val releaseKeystore = providers.environmentVariable("COROOM_ANDROID_KEYSTORE").orNull
val releaseKeystorePassword = providers.environmentVariable("COROOM_ANDROID_KEYSTORE_PASSWORD").orNull
val releaseKeyAlias = providers.environmentVariable("COROOM_ANDROID_KEY_ALIAS").orNull
val releaseKeyPassword = providers.environmentVariable("COROOM_ANDROID_KEY_PASSWORD").orNull
val strictWarnings = providers.gradleProperty("coroom.strict").map { it.toBoolean() }.getOrElse(false)
val hasReleaseKey = listOf(releaseKeystore, releaseKeystorePassword, releaseKeyAlias, releaseKeyPassword)
    .all { !it.isNullOrBlank() }

android {
    namespace = "coroom.android"
    compileSdk {
        version = release(37) {
            minorApiLevel = 1
        }
    }

    defaultConfig {
        applicationId = "coroom.android"
        minSdk = 28
        targetSdk = 37
        versionCode = coroomVersionCode
        versionName = coroomVersion
        ndk {
            abiFilters += listOf("arm64-v8a", "x86_64")
        }
    }

    signingConfigs {
        if (hasReleaseKey) {
            create("release") {
                storeFile = file(releaseKeystore!!)
                storePassword = releaseKeystorePassword
                keyAlias = releaseKeyAlias
                keyPassword = releaseKeyPassword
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
            signingConfig = signingConfigs.getByName(if (hasReleaseKey) "release" else "debug")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    packaging {
        jniLibs {
            useLegacyPackaging = false
        }
    }

    lint {
        warningsAsErrors = strictWarnings
        abortOnError = true
        checkReleaseBuilds = strictWarnings
    }
}

kotlin {
    compilerOptions {
        allWarningsAsErrors = strictWarnings
    }
}

val repoRoot = rootProject.layout.projectDirectory.dir("../..")
val cargoBuild = tasks.register<Exec>("cargoBuild") {
    group = "build"
    description = "Builds libcoroom_android.so with cargo-ndk for arm64-v8a and x86_64."
    workingDir(repoRoot)
    commandLine(
        "cargo", "ndk",
        "-t", "arm64-v8a",
        "-t", "x86_64",
        "-P", "28",
        "--link-libcxx-shared",
        "-o", "packaging/android/app/src/main/jniLibs",
        "build", "--release", "-p", "coroom-android",
    )
}
if (providers.gradleProperty("coroom.cargo").map { it.toBoolean() }.getOrElse(false)) {
    tasks.named("preBuild") { dependsOn(cargoBuild) }
}

dependencies {
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.ui)
    implementation(libs.compose.foundation)
    implementation(libs.compose.material3)
    implementation(libs.compose.ui.tooling.preview)
    debugImplementation(libs.compose.ui.tooling)

    implementation(libs.androidx.core)
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.lifecycle.runtime.compose)
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    implementation(libs.androidx.lifecycle.process)
    implementation(libs.androidx.navigation.compose)
    implementation(libs.androidx.datastore.preferences)
    implementation(libs.kotlinx.serialization.json)
}
