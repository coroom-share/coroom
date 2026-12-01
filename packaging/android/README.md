# Coroom for Android (guest)

The Android app only **joins** rooms: it does not share its screen. The interface is Kotlin with
Jetpack Compose (Material 3, with the system's dynamic color). All the logic (account, friends,
room, video with MediaCodec, audio with AAudio, encryption) is Rust in `apps/android`, built as
`libcoroom_android.so` and loaded over JNI (`Native.kt`).

```
packaging/android/
├── settings.gradle.kts, build.gradle.kts, gradle.properties
├── gradle/libs.versions.toml          pinned versions
├── gradle/wrapper/gradle-wrapper.properties   Gradle with its sha256 (no .jar)
└── app/
    ├── build.gradle.kts               versionCode, signing, cargoBuild task
    └── src/main/
        ├── AndroidManifest.xml
        ├── kotlin/coroom/android/
        │   ├── Native.kt              the JNI bridge
        │   ├── bridge/                JSON calls and events from Rust
        │   ├── platform/              Keystore, network, controllers, rumble, decoders, notifications
        │   ├── settings/              settings (DataStore)
        │   └── ui/                    screens (main/ and room/), components and theme
        ├── jniLibs/                   written by cargo-ndk (not in the repository)
        └── res/                       strings (English in values/, Spanish in values-es/), icons, themes
```

## Requirements

- **JDK 17** or newer (the one bundled with Android Studio works).
- **Android SDK** with platform **API 37.1** and the build-tools the Android plugin asks for
  (`sdkmanager "platforms;android-37.1"` without Android Studio). Point `ANDROID_HOME` or
  `packaging/android/local.properties` (`sdk.dir=…`, not committed) at it.
- A recent stable **Android NDK**, with `ANDROID_NDK_HOME` pointing at it.
- **Rust** with the Android targets and **cargo-ndk**:

  ```bash
  rustup target add aarch64-linux-android x86_64-linux-android
  cargo install cargo-ndk --locked
  ```

- **Gradle 9.8.1**: the repository has `gradle-wrapper.properties` with the distribution's sha256,
  but not the `.jar` or the `gradlew` scripts. Create them once with an installed Gradle:

  ```bash
  cd packaging/android
  gradle wrapper --gradle-version 9.8.1 \
    --gradle-distribution-sha256-sum dce76f55f8e251a3a1f130eb120f30b3d271de2b76c9b0729d316b5a1b6dc01f
  ```

  Then use `./gradlew` (an installed `gradle` works too).

## Build

First the Rust library, from the repository root:

```bash
cargo ndk -t arm64-v8a -t x86_64 -P 28 --link-libcxx-shared \
  -o packaging/android/app/src/main/jniLibs build --release -p coroom-android
```

`arm64-v8a` is for phones, `x86_64` for the emulator. Then the APK:

```bash
cd packaging/android
./gradlew assembleDebug          # app/build/outputs/apk/debug/app-debug.apk
./gradlew assembleRelease        # app/build/outputs/apk/release/app-release.apk
```

With `-Pcoroom.cargo=true`, Gradle runs the `cargo ndk` above before each build (task
`cargoBuild`):

```bash
./gradlew -Pcoroom.cargo=true assembleDebug
```

`minSdk` is 28: the Rust side uses asynchronous MediaCodec with `ANativeWindow` and AAudio.

### Warnings

The build has no warnings. With `-Pcoroom.strict=true` any new one fails it: lint
(`warningsAsErrors`) and the Kotlin compiler (`allWarningsAsErrors`); pull request checks also build
the Rust library with `RUSTFLAGS=-D warnings`. The release build runs neither lint nor these
checks. `app/lint.xml` turns off `GradleDependency`, `NewerVersionAvailable` and
`AndroidGradlePluginVersion`: they compare `gradle/libs.versions.toml` with the newest published
versions, so they would fail an unchanged tree whenever a library ships a release; dependencies are
updated on purpose, by changing that file.

### Version

The version comes from `[workspace.package]` in the root `Cargo.toml`, the only place it changes;
Gradle reads it from there. `versionCode` is `X × 1 000 000 + Y × 1 000 + Z`, so each part goes
from 0 to 999.

### Release signing

The release is signed with a keystore that is **not** in the repository, passed through
environment variables (CI secrets):

| Variable                           | Meaning                      |
|------------------------------------|------------------------------|
| `COROOM_ANDROID_KEYSTORE`          | path to the `.jks` or `.p12` |
| `COROOM_ANDROID_KEYSTORE_PASSWORD` | keystore password            |
| `COROOM_ANDROID_KEY_ALIAS`         | key alias                    |
| `COROOM_ANDROID_KEY_PASSWORD`      | key password                 |

Without them, `assembleRelease` signs with the debug key (fine for testing, not for publishing).
To create a keystore:

```bash
keytool -genkeypair -v -keystore coroom-release.jks -alias coroom \
  -keyalg EC -groupname secp256r1 -validity 10000
```

The JNI class `coroom.android.Native` is kept by `proguard-rules.pro`: Rust looks up its functions
by name (`Java_coroom_android_Native_*`).

## Install and test

With developer mode and USB (or wireless) debugging on:

```bash
adb devices
adb install -r app/build/outputs/apk/debug/app-debug.apk
adb logcat -s coroom            # the Rust log
```

The same log (`warn,coroom=info`, timestamped) is kept in the app's private directory
(`files/logs/coroom.log`, the previous run in `coroom.1.log`, rotated at 10 MB). Without a cable:
Settings → Help → "Share log" (or the button in the room's "Connection and quality" panel) sends
both files through the system share sheet.

On first launch, enter the server address (for example `https://coroom.example.com:4433`). With a
private CA, either install it on the phone (Settings → Security → Encryption and credentials →
Install certificate → CA certificate) or accept the SHA-256 fingerprint the app shows, after
comparing it with the one from the server operator.

With the development server (`cargo run -p coroom-server`) on the same machine, the emulator
reaches it at `https://10.0.2.2:4433`. A phone must reach the machine over the LAN: `adb reverse`
only forwards TCP and the room uses QUIC (UDP).

## Translations

`res/values/strings*.xml` is the English source and `res/values-es/` the Spanish translation, with
the same files and names. `scripts/translations.sh` checks that they match.

## Licenses

The code is Apache-2.0, like the rest of the client. The interface icons are from
[Lucide](https://lucide.dev) (ISC; the notice is in the app under Settings → Licenses and in
`app/src/main/res/raw/lucide_license.txt`). The app icon is `packaging/icons/coroom.svg`, the
project's own drawing.
