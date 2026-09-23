# Iron Thread (iron-thread)

An app written in Rust and TypeScript, built with [Tauri](https://tauri.app) and [Quasar](https://quasar.dev), to manage your fabrics.

The primary target platforms are **Android and iOS** (mobile-first). Desktop builds are possible, but the app is optimized for mobile devices.

## Platforms

| Platform | Status |
| -------- | ------ |
| Android  | ✅ Primary target – development and builds via `cargo tauri android …` |
| iOS      | ✅ Primary target – development and builds via `cargo tauri ios …` (macOS + Xcode required) |
| Desktop  | Secondary – possible, but not the main focus |

## Install the dependencies

| dependencies | version                                   |
| ------------ | ----------------------------------------- |
| rustc        | 1.94.1 (minimum: 1.77.2, see Cargo.toml) |
| cargo        | 1.94.1                                    |
| node         | 22.15.1                                   |
| yarn         | 1.22.19                                   |

```bash
cargo install tauri-cli --version "^2.1.0" --locked
```

Optionally, install the SeaORM CLI to create migration files:

```bash
cargo install sea-orm-cli --version "^1.1.19" --locked
```

### Platform-specific prerequisites

**Android**

- [Android Studio](https://developer.android.com/studio) (or the Android SDK command-line tools) with the Android SDK installed
- Java Development Kit (JDK) 17 or newer – make sure `JAVA_HOME` is set accordingly

**iOS** (macOS only)

- macOS with the latest [Xcode](https://developer.apple.com/xcode/), including the iOS SDK and Command Line Tools
- [CocoaPods](https://cocoapods.org), e.g. via `sudo gem install cocoapods`

> On the first run, `cargo tauri …` generates the platform projects under `src-tauri/gen/` (`android/` and `apple/`).

### Start the app in development mode (hot-code reloading, error reporting, etc.)

Run the app on the primary mobile platforms:

```bash
cargo tauri android dev
# and for iOS (requires macOS with Xcode):
cargo tauri ios dev
```

### Lint the files

To lint and check the frontend:

```bash
yarn lint
```

For backend:

```bash
cd src-tauri && cargo check
```

### Format the files

To format files in the frontend (JavaScript, TypeScript, Vue, SCSS, HTML, Markdown, JSON):

```bash
yarn format
```

To format files in the backend use rustfmt:

```bash
cd src-tauri && cargo fmt
```

### Build the app for production

Create production builds for the primary mobile platforms:

```bash
cargo tauri android build
# and for iOS (requires macOS with Xcode):
cargo tauri ios build
```
