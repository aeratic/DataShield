# DataShield on iOS and Android: stack comparison and plan

Date: 2026-12-12. Scope: the DataShield monorepo (`DataShield-Core`, `DataShield-GUI` Tauri 2 + React 18, `extension/`). Goal: a phone app that reuses the Rust core with no crypto rewrite. Notes on sources: Tauri facts come from the Tauri v2 docs (fetched via Context7). Facts about other projects are cited by URL and should be rechecked against the docs at spike time.

## 1. Facts about this codebase that decide the choice

- **The core is plain Rust with RustCrypto crates**: aes, aes-gcm(-siv), chacha20poly1305, argon2, scrypt, pbkdf2, blake3, totp-rs, zeroize, getrandom. They are pure Rust and build for `aarch64-apple-ios`, `aarch64-linux-android` and the other mobile triples without changes. The `keepass` crate (feature `kdbx`) is pure Rust too. Importing can still stay desktop-only, because it is a one-off task.
- **`sync.rs` shells out to the system `ssh`/`sftp`** (`std::process::Command::new("ssh")`, `Command::new("sftp")`). iOS has no `ssh` binary and does not allow spawning processes. On Android, apps cannot rely on finding an `ssh` binary either. **Sync must get a second transport on mobile**: a pure-Rust SSH/SFTP client (`russh` + `russh-sftp`, https://github.com/Eugeny/russh) behind a `SyncTransport` trait, or an HTTPS endpoint on the owner's server. The system-ssh transport stays on desktop.
- **`fastembed` (feature `rag`) uses ONNX Runtime with `ort-download-binaries`**. ONNX Runtime does ship iOS and Android builds (https://onnxruntime.ai/docs/install/#install-on-ios, https://onnxruntime.ai/docs/build/android.html). The `ort` crate's prebuilt-binary download does not cover the mobile targets, though, so it would need a custom build and linking (https://ort.pyke.io/setup/linking). The multilingual-e5-small model also adds about 120 MB. **Recommendation: build the mobile core with `default-features = false` (no `rag`, no `api`).** On the phone, use plain fuzzy search over titles, URLs and tags. Semantic search stays a desktop feature, or comes later through ONNX Runtime Mobile or Core ML once the rest is done.
- **`api` (tiny_http on 127.0.0.1:7737) does not belong on a phone.** Its job is done by the OS autofill APIs.
- **The GUI is already Tauri 2** (tauri-plugin-dialog, deep-link, single-instance, opener). So Tauri mobile is "add targets to the same project", not a new app.

## 2. How autofill works (needed for every option)

The autofill extension is **native code on every stack**. Each OS runs it as a separate process with its own small memory budget (on iOS the extension limit is in the tens of MB). It cannot host a React Native, Flutter or Tauri runtime in any useful way. It has to open and decrypt the vault itself. **So whatever the stack, the Rust core must be callable from Swift and Kotlin. UniFFI (https://mozilla.github.io/uniffi-rs/) is the standard tool for that.**

**iOS.** AuthenticationServices, Credential Provider Extension:
- Add an app-extension target whose principal class subclasses `ASCredentialProviderViewController`. https://developer.apple.com/documentation/authenticationservices/ascredentialproviderviewcontroller
- Entitlement `com.apple.developer.authentication-services.autofill-credential-provider`, plus an App Group (or a shared Keychain access group) so the app and the extension see the same vault file and key material. https://developer.apple.com/documentation/authenticationservices/implementing-a-credential-provider-extension (shared containers: https://developer.apple.com/documentation/xcode/configuring-app-groups)
- The app publishes `ASPasswordCredentialIdentity` entries (service URL/domain plus username, **never** the password) to `ASCredentialIdentityStore`, so QuickType can suggest them. Then `provideCredentialWithoutUserInteraction(for:)` or `prepareInterfaceToProvideCredential(for:)` unlock the vault (biometrics through LocalAuthentication, with the key in the Keychain under `.biometryCurrentSet`) and return an `ASPasswordCredential`.
- iOS 17+: passkeys (`ASPasskeyCredentialIdentity`, `prepareInterface(forPasskeyRegistration:)`), and one-time codes from iOS 18 (`ASOneTimeCodeCredentialIdentity`, which fits the TOTP the core already has). https://developer.apple.com/videos/play/wwdc2023/10180/ and https://developer.apple.com/documentation/authenticationservices/asonetimecodecredentialidentity
- The user turns it on in Settings > General > AutoFill & Passwords. A paid Apple Developer Program membership is needed for the entitlement, App Groups on device and TestFlight.

**Android.**
- `AutofillService` (API 26+): a `<service>` with `BIND_AUTOFILL_SERVICE` and `onFillRequest`/`onSaveRequest`. It parses `AssistStructure` (web domain, package name, autofill hints) and returns `Dataset`s. When the vault is locked, it returns an authentication `IntentSender` that opens a small unlock Activity (BiometricPrompt). https://developer.android.com/identity/autofill/autofill-services
- Credential Manager provider (`CredentialProviderService`, Android 14+) for passkeys and passwords in the unified sheet. https://developer.android.com/identity/credential-manager/credential-provider
- Same process as the app (a service in the same APK), so the Rust `.so` loaded through UniFFI/JNA is shared. There are no special store entitlements, but Play reviews the autofill declaration under the accessibility/credential policies.

## 3. Options

### 3.1 Tauri 2 mobile (same project, `tauri ios init|dev|build`, `tauri android init|dev|build`)
- **What carries over:** the whole React/TS/Vite UI, the CSS tokens, `motion`, the Rust `#[tauri::command]`s (the core is linked directly, with no FFI layer for the app itself), and plugins with mobile support: biometric (`tauri-plugin-biometric`, iOS/Android only, https://v2.tauri.app/plugin/biometric/), deep-link, dialog, fs, barcode-scanner (QR pairing), clipboard-manager, haptics, os.
- **Minimum OS:** Android 7.0 / SDK 24 (https://v2.tauri.app/distribute/google-play/). iOS 14 is the default deployment target for projects created with CLI 2.8+ (Tauri docs, NFC plugin page). For autofill, raise the targets to iOS 17 and Android API 26/34 anyway.
- **Maturity:** stable since Tauri 2.0 (Oct 2024, https://v2.tauri.app/blog/tauri-20/). There are real apps on both stores, but the ecosystem is thinner than RN or Flutter. Known pain points: the generated Xcode/Gradle projects in `src-tauri/gen/` must be committed and patched by hand to add extension targets; iOS dev on device needs signing set up; Android needs NDK env vars; some plugins are desktop-only. Writing your own Swift/Kotlin plugin is supported (https://v2.tauri.app/develop/plugins/develop-mobile/).
- **Webview:** WKWebView and Android System WebView. Canvas pixel art (Wave, Lightning, Embrace, WaveBar) runs fine on modern phones if it is capped at 30-60 fps and paused when hidden. Safe areas come from `env(safe-area-inset-*)` with `viewport-fit=cover`. Keyboard resize differs between platforms and needs CSS/visualViewport handling. Mid-range Android WebViews are the risk for canvas performance.
- **Secure storage:** do not use Stronghold (its maintainers deprecated it in favour of OS stores). Use the Keychain on iOS and Android Keystore, through a small custom plugin or the `keyring`/`security-framework` crates on iOS. The Keychain item must sit in the shared access group so the autofill extension can read it.
- **Background/lock:** listen to the app lifecycle (resume/pause events) to wipe the key and re-lock after N seconds. Mark the window secure (`FLAG_SECURE` on Android, a blur snapshot on iOS) through a small native hook.
- **Autofill:** Tauri does not provide it. You add a native extension target (Swift) or a service (Kotlin) to the generated projects and link the same Rust core through UniFFI. This is doable: the Rust lib is already built per target.

### 3.2 React Native (Expo) plus Rust through UniFFI
- **uniffi-bindgen-react-native** (Mozilla and Filament, https://github.com/jhugman/uniffi-bindgen-react-native, docs https://jhugman.github.io/uniffi-bindgen-react-native/) generates TurboModules/JSI bindings plus C++ for the new architecture and Hermes. It works and is used in production (Matrix rust-sdk bindings, among others), but it is still 0.x. Builds go through `ubrn` and a create-react-native-library template.
- **Expo:** it works with dev builds and prebuild (not Expo Go). The Credential Provider extension needs a config plugin or `@bacons/apple-targets` (https://github.com/EvanBacon/expo-apple-targets) for iOS extension targets. The Android AutofillService is plain Kotlin added through a config plugin. Biometrics: `expo-local-authentication`. Secure storage: `expo-secure-store` (Keychain/Keystore, with access-group support).
- **Answer to "React Native?":** it is a solid stack, but for DataShield it means **rewriting the whole UI** (React DOM + CSS + canvas → RN primitives + Skia for the pixel effects through `@shopify/react-native-skia`), adding a second FFI layer (JSI) that Tauri does not need, and the native autofill work is **the same** as with Tauri. You get a more native feel and a bigger ecosystem. You do not get any shortcut for the hard part.

### 3.3 Flutter plus flutter_rust_bridge
flutter_rust_bridge v2 is mature (https://cjycode.com/flutter_rust_bridge/) and gives smooth custom-painted UI. But it means a full UI rewrite in Dart, a third language, and the autofill extensions are still native plus UniFFI (or a C ABI). No advantage for this codebase.

### 3.4 Fully native SwiftUI + Jetpack Compose plus UniFFI
This gives the best platform feel, the lowest memory use, and the extension shares code with the app directly. The cost is two UIs to build and maintain alongside the React desktop one, which is too much for a one-person project. It is a fallback only if the webview UX turns out to be unacceptable.

## 4. Comparison table

| Criterion | Tauri 2 mobile + UniFFI ext. | RN (Expo) + ubrn | Flutter + FRB | Native SwiftUI/Compose + UniFFI |
|---|---|---|---|---|
| UI reuse from desktop | ~80-90% (same React) | ~0-30% (logic/types only) | 0% | 0% |
| Core reuse | direct (Rust commands) | via JSI bindings | via FRB | via UniFFI |
| Extra FFI layers | UniFFI for extensions only | JSI + UniFFI (Swift/Kotlin) | FRB + UniFFI/C | UniFFI only |
| Autofill (iOS/Android) | native targets, manual Xcode/Gradle edits | native targets via config plugins | native, manual | native, first-class |
| Biometrics | tauri-plugin-biometric | expo-local-authentication | local_auth | LocalAuthentication/BiometricPrompt |
| Secure storage | custom Keychain/Keystore plugin | expo-secure-store | flutter_secure_storage | native |
| Canvas effects | as-is in webview (perf to check) | rewrite in Skia | rewrite in CustomPainter | rewrite |
| Ecosystem maturity (mobile) | medium | high | high | highest |
| Effort for one developer | lowest | high | high | highest |
| Min OS (practical) | iOS 17 / API 26 for autofill | same | same | same |

## 5. Recommendation

**Tauri 2 mobile for the app shell, plus a `datashield-ffi` UniFFI crate for the native autofill extensions.** Reasons, specific to this repo:
1. The GUI is already Tauri 2 + React, so the mobile app is new targets plus responsive layouts, not a new app.
2. The autofill extensions must be native Swift/Kotlin on every stack, so the "native" advantage of RN or Flutter does not cover the feature that matters most.
3. The core is pure Rust apart from `rag` and the ssh shell-out, and both are isolated behind features or modules.
4. Only one FFI surface (UniFFI) has to be designed, and it is reused by the extensions and, later, by any native app.

So the honest answer to "React Native?" is: not for this codebase. Pick it only if the phase 0 spike shows the webview UX is unacceptable, and in that case consider native SwiftUI/Compose too, since the UniFFI crate is already built by then.

## 6. Architecture sketch

```
DataShield-Core/            datashield-core (features: rag, api, import, kdbx, NEW: ssh-native, ssh-russh)
  src/sync.rs  -> trait SyncTransport { pull, push, probe }
                  SystemSsh (desktop, Command)   RusshSftp (mobile, russh + russh-sftp)
DataShield-FFI/  NEW        datashield-ffi: crate-type = ["staticlib","cdylib","lib"], uniffi
                  narrow API: open_vault(path, key) -> VaultHandle; list_identities();
                  get_credential(id); totp(id); lock(); derive_key(password, header)
DataShield-GUI/
  src-tauri/   lib.rs with #[cfg_attr(mobile, tauri::mobile_entry_point)]; core with
               default-features=false on mobile targets
  src-tauri/gen/apple/      + target "DataShieldAutofill" (Swift, ASCredentialProviderViewController)
                             links libdatashield_ffi.a + generated datashield_ffi.swift
  src-tauri/gen/android/    + AutofillService + CredentialProviderService (Kotlin),
                             jniLibs/<abi>/libdatashield_ffi.so + generated Kotlin (JNA)
Shared storage: iOS App Group container `group.<team>.datashield/UsersVaultData`;
                Android app-private filesDir/UsersVaultData. Master-key-wrapped key
                in Keychain (shared access group, biometryCurrentSet) / Keystore (setUserAuthenticationRequired).
```
The vault directory moves from `<data dir>/DataShield/UsersVaultData` to the App Group container on iOS. Make the path injectable in the core instead of computing it with `dirs`. For desktop/phone sharing, keep the owner's server as the source of truth through the RusshSftp transport. Optionally expose "Open in Files" (`UIFileSharingEnabled`/`LSSupportsOpeningDocumentsInPlace`) for manual import and export. Do not use iCloud Drive for the live vault: the extension and the conflict handling get messy.

## 7. Phased plan

- **Phase 0, spike (1-2 weeks):** `rustup target add` for the mobile targets; `cargo build -p datashield-core --no-default-features --target aarch64-apple-ios` and `cargo ndk -t arm64-v8a build`; `tauri ios init`, `tauri android init`; run the existing UI on a device; measure Wave/Lightning fps on a mid-range Android; prove a minimal UniFFI call from a stub iOS Credential Provider extension. Go/no-go on Tauri.
- **Phase 1, read-only vault plus biometrics:** a responsive mobile layout; unlock with the master password, then store the wrapped key behind biometrics; list, search (fuzzy), copy with clipboard auto-clear, TOTP; auto-lock on pause; screenshot protection; import the vault from the server (RusshSftp) or the Files app.
- **Phase 2, editing and sync:** create and edit entries, conflict handling through the existing sync semantics, an SSH key generated on the phone (ed25519, kept in Keychain/Keystore, public key shown as a QR code for the server's `authorized_keys`), pairing by QR code from the desktop.
- **Phase 3, autofill:** iOS Credential Provider (passwords, then one-time codes, then passkeys), the identity store refreshed on every vault change; Android AutofillService, then the Credential Manager provider; TestFlight and Play internal testing.

## 8. Risks

- Hand edits in `src-tauri/gen/` getting lost when the projects are regenerated: commit them and script the extension targets (XcodeGen or a patch).
- The iOS extension memory limit: scrypt/argon2 with large memory parameters can exceed it. Unlock in the extension by using the Keychain-wrapped key, not by re-running the KDF, or measure first.
- Android WebView canvas performance and keyboard handling.
- russh is a new, security-sensitive dependency: pin it, check host-key verification (TOFU with the fingerprint shown), audit it.
- App Store review for password managers (privacy labels, encryption export declaration: the app uses standard encryption, so set `ITSAppUsesNonExemptEncryption` appropriately).
- uniffi version skew between the Swift and Kotlin bindings and the Rust crate: pin one version across the workspace.

## 9. Toolchain prerequisites

- macOS with **Xcode 16+** (the current version that App Store submission requires) and its command-line tools; CocoaPods is not needed for Tauri 2 iOS, but `xcodegen` is optional.
- **Rust targets:** `rustup target add aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android`.
- **Android Studio** with SDK Platform (API 35), Build-Tools, Command-line Tools, **NDK (r26+)**; set `JAVA_HOME` (Android Studio JBR), `ANDROID_HOME`, `NDK_HOME` (https://v2.tauri.app/start/prerequisites/#configure-for-mobile-targets).
- `cargo install cargo-ndk` (for building datashield-ffi .so files outside Tauri), `uniffi-bindgen` from the pinned uniffi version (run as a workspace bin).
- Tauri CLI 2.x (`npm i -D @tauri-apps/cli@latest`), Node 20+.
- **Apple Developer Program (USD 99/year)**: needed for the AutoFill credential-provider entitlement, App Groups and shared Keychain groups on real devices, TestFlight and App Store. **Google Play Console** (USD 25 one-off) for internal testing; new personal accounts must run a closed test with testers before going to production (https://support.google.com/googleplay/android-developer/answer/14151465).

## 10. State of the development Mac (checked 2026-12-12)

- Apple M4 Pro, macOS 26.5, 180 GB free: enough for Xcode (~15 GB) and Android Studio + SDK/NDK (~15 GB).
- Only the Command Line Tools are installed, not Xcode: `xcodebuild` is missing, so `tauri ios` cannot run yet.
- No Android Studio, no Android SDK/NDK, `ANDROID_HOME` unset, `cargo-ndk` not installed.
- Rust targets installed: only `aarch64-apple-darwin` (and `x86_64-pc-windows-msvc`); none of the mobile triples.
- Phase 0 therefore starts with: install Xcode from the App Store and run `sudo xcode-select -s /Applications/Xcode.app`;
  install Android Studio and, from its SDK Manager, the SDK Platform, Build-Tools, Command-line Tools and NDK;
  `rustup target add` the seven mobile triples; `cargo install cargo-ndk`.
