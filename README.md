# Iron Thread (iron-thread)

An app written in Rust and TypeScript, built with [Tauri](https://tauri.app) and [Quasar](https://quasar.dev), to manage your fabrics.

The primary target platforms are **Android and iOS** (mobile-first). Desktop builds are possible, but the app is optimized for mobile devices.

## Platforms

| Platform | Status |
| -------- | ------ |
| Android  | ✅ Primary target – development and builds via `cargo tauri android …` |
| iOS      | ✅ Primary target – development and builds via `cargo tauri ios …` (macOS + Xcode required) |
| Desktop  | Secondary – possible, but not the main focus |

## Features

- Manage your fabric collection – name, length, width, price, producer and date of purchase
- Categorize fabrics with a built-in, **multilingual** catalog of fabric kinds (e.g. cotton, linen, denim, silk, …) and add your own categories
- Attach photos to fabrics **and** projects, captured with the device camera or picked from the gallery. Photo quality is configurable; supported JPEGs can be reduced when saving, and a separate preview is generated for fast display
- Patterns: attach **several PDFs** per pattern, each with its own display name and an automatic first-page thumbnail. Import a PDF from a link or hand one over from another app; record the **available sizes** per pattern and pick one size per project
- **Knowledge library**: collect sewing references and personal notes separately from patterns, with multiple PDF/JPEG/PNG attachments whose originals stay unchanged. Group entries in optional folders and search titles, notes and file names; import several files into one entry or create an entry per file. Knowledge entries and attachments participate in device sync and backups
- Prices: enter the **total amount paid** and derive the **price per length unit** (or the other way round); each project shows the cost per used fabric and its total costs
- Plan sewing projects and assign fabrics to them, including the fabric length consumed per project. Add **multi-line notes** to patterns and projects
- **Backup and restore**: export all entries, attachments and settings into a single archive and restore it later, replacing the local app data after confirmation
- **Trash for fabrics**: fabrics that are still used by a project are only hidden and can be restored; unused hidden fabrics are removed automatically (optional)
- Settings: theme (light/dark/system), language (German/English), length/width units (m/cm/in), currency and **screen orientation**
- About page with the app version and a **log export** for support, plus an in-app list of every dependency with its license
- Local SQLite database via SeaORM – core features work offline without an app account or an app backend. Importing a PDF from a link and creating a manual backup are deliberate network or file actions you start yourself; Android system backups and user-initiated sharing/opening can also transfer data outside the app
- TypeScript types generated automatically from the Rust entities (single source of truth)

## Website, privacy and support

The static website is maintained in [`docs/`](docs/) in this repository. After
GitHub Pages is enabled, its public URLs are:

- Website: <https://crimsen.github.io/iron_thread/>
- Privacy notice (German/English): <https://crimsen.github.io/iron_thread/privacy.html>
- Support: <https://github.com/crimsen/iron_thread/issues>

GitHub Issues are public: do not post personal data, private photos or documents.
A public support email is still required for the Play Console before submission.
The website and the app's privacy link are not live until Pages has been deployed.

## Project structure

```
iron-thread/
├── src/                 # Frontend (Vue 3, Quasar, Pinia, TypeScript)
├── src-tauri/           # Backend (Rust, Tauri 2, SeaORM, SQLite)
│   ├── src/commands/    #   Tauri commands (get/save/delete …)
│   ├── src/dtos/        #   Data transfer objects + business logic
│   ├── src/entities/    #   SeaORM entities (hand-maintained)
│   └── migration/       #   Database migrations
└── quasar.config.ts     # Quasar/Vite configuration
```

## Install the dependencies

| dependencies | version                                   |
| ------------ | ----------------------------------------- |
| rustc        | 1.94.1 (minimum: 1.77.2, see Cargo.toml) |
| cargo        | 1.94.1                                    |
| node         | 22.22.0 or a newer supported version (see `package.json`) |
| yarn         | 1.22.19                                   |

```bash
cargo install tauri-cli --version "^2.1.0" --locked
```

Optionally, install the SeaORM CLI to apply migrations to a local reference database:

```bash
cargo install sea-orm-cli --version "^2" --locked
```

> The SeaORM entities in `src-tauri/src/entities/` are **hand-maintained** — the
> migrations are the source of truth. Do not regenerate them with
> `sea-orm-cli generate entity`; when the schema changes, add a migration and edit
> the entity by hand in the same change.

### Platform-specific prerequisites

**Android**

- [Android Studio](https://developer.android.com/studio) (or the Android SDK command-line tools) with the Android SDK installed
- Java Development Kit (JDK) 17 or newer – make sure `JAVA_HOME` is set accordingly

**iOS** (macOS only)

- macOS with the latest [Xcode](https://developer.apple.com/xcode/), including the iOS SDK and Command Line Tools
- The local mobile plugins use Swift Package Manager; CocoaPods is not required

> On the first run, `cargo tauri …` generates the platform projects under `src-tauri/gen/` (`android/` and `apple/`).

### Start the app in development mode (hot-code reloading, error reporting, etc.)

Run the frontend alone (Vite dev server on port **9090**, used by Tauri's `devUrl`):

```bash
yarn dev
```

Run the app on the primary mobile platforms:

```bash
cargo tauri android dev
# and for iOS (requires macOS with Xcode):
cargo tauri ios dev
```

> Use `cargo tauri android dev` (not plain `cargo tauri dev`) to launch on an emulator/device.

### Run the tests

```bash
yarn test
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

### Publish on Google Play

The source is being prepared for publication; this is not a Google approval.
Store text and artwork live in [`store-listing/`](store-listing/). Real device
screenshots and a public support email are still required.

**Public information**

- In GitHub **Settings → Pages → Deploy from a branch**, select the branch
  containing `docs/` and the `/docs` folder. No custom domain is needed. Verify
  the website and privacy URL without signing in, including on a phone.
- Confirm the developer/contact details and keep the README, privacy notice,
  store description and Data safety answers consistent with the final app.
- Local-only processing is not automatically "collection" in Google's Data
  safety terminology. Verify real transfers and third-party code before
  declaring no collection. OS backups are distinct from an app backend.

**Release signing**

The Android project targets API 36. Install Android SDK Platform 36 and the
NDK/Rust Android targets required by Tauri; use JDK 17 or newer. Preserve the
checked-in Android project instead of rerunning `android init`.

Create and securely back up a dedicated upload keystore. Never commit keystores
or passwords. To create one interactively, run:

```bash
keytool -genkeypair -v -keystore src-tauri/gen/android/upload-keystore.jks \
  -alias upload -keyalg RSA -keysize 4096 -validity 10000
```

Keep the keystore and its passwords backed up securely outside the checkout.
Configure the ignored local file
`src-tauri/gen/android/keystore.properties`:

```properties
storeFile=upload-keystore.jks
storePassword=YOUR_LOCAL_STORE_PASSWORD
keyAlias=upload
keyPassword=YOUR_LOCAL_KEY_PASSWORD
```

`storeFile` is relative to `src-tauri/gen/android/` or an absolute local path.
Replace the example passwords locally. Missing/incomplete signing must block
release packaging; debug builds do not need this file.

Increment `src-tauri/tauri.conf.json`'s version for each new upload, then run:

```bash
yarn test
yarn lint
yarn build
(cd src-tauri && cargo test)
cargo tauri android build --aab
```

The usual bundle path is
`src-tauri/gen/android/app/build/outputs/bundle/universalRelease/app-universal-release.aab`.
Verify its signature, application ID `de.ironthread.app`, effective target SDK,
version code and merged permissions. Enable Play App Signing and upload the
signed AAB to the internal test track first.

**Windows desktop updates**

The Windows build ships the Tauri updater. Updates use their own Tauri signing
key (separate from the Android upload key) and are offered through a static
manifest served by GitHub Pages — there is no update server and no CI.

Generate the key pair once and keep it backed up outside the checkout:

```bash
cargo tauri signer generate -w ~/.tauri/iron_thread.key   # prompts for a password
```

Put the printed public key into `plugins.updater.pubkey` in
`src-tauri/tauri.windows.conf.json`. Never commit the private key. If it is lost,
no further updates reach already installed clients.

For each stable Windows release:

```bash
export TAURI_SIGNING_PRIVATE_KEY=~/.tauri/iron_thread.key
export TAURI_SIGNING_PRIVATE_KEY_PASSWORD='…'          # empty if you set no password
cargo tauri build --target x86_64-pc-windows-msvc --bundles nsis
```

This writes the NSIS setup plus its `.sig` to
`src-tauri/target/x86_64-pc-windows-msvc/release/bundle/nsis/`. Upload the
versioned setup to a GitHub release, then write the manifest from its URL and the
signature:

```bash
node scripts/generate-updater-manifest.mjs \
  --version 1.3.0 \
  --sig  src-tauri/target/x86_64-pc-windows-msvc/release/bundle/nsis/Iron*_x64-setup.exe.sig \
  --url  https://github.com/crimsen/iron_thread/releases/download/<tag>/<setup.exe> \
  --notes "…"
```

Commit and push `docs/updates/windows/latest.json`; Pages then serves it at
`https://crimsen.github.io/iron_thread/updates/windows/latest.json`. The manifest
is deliberately a file of its own and not `releases/latest`, so Android-only
releases never change the stable Windows offering. Publish it only once the
release artifacts are downloadable.

The first public Windows version must already ship the updater and the public
key; earlier builds require one manual installation. The update check is a plain
HTTPS request to that manifest, so desktop privacy wording must not claim that
the app never contacts the network.

**Unsigned installer (deliberate)**

The installer is not Authenticode-signed, and that is a conscious decision for
now: Windows SmartScreen shows "Unknown publisher" on a fresh publisher until it
has accumulated reputation, and we accept that warning. Only the Tauri updater
key above is used — it signs the update package for the in-app updater and does
not give Windows a publisher identity. Public code signing (an OV certificate or
a managed signing service) is not set up.

**Release acceptance**

- Verify 16-KB compatibility of every shipped 64-bit native library and APKs
  generated from the AAB, then run in a 16-KB Android environment. Compilation
  alone is not proof; see [Android's page-size guidance](https://developer.android.com/guide/practices/page-sizes).
- Test camera/gallery selection, PDFs, denied permissions, offline operation,
  soft deletion and stock consumption on real devices using the release build.
- Test an update between signed test releases without losing existing data.
  Do not uninstall a populated installation to bypass a signing mismatch.
- Standard Android OS backup stays enabled and depends on device/account
  settings. Test backup/restore. Uninstalling does not necessarily remove OS
  backups or copies shared with other apps.
- Routine saved-record dumps are removed. Local technical error logs can still
  contain file paths. Historical logs may remain until rotation or app-data
  clearing; they are not retroactively removed by updating the app.
- Complete Play Console declarations: privacy, Data safety, ads, app access,
  target audience and content rating. Use only artwork and sample documents
  you have permission to publish.
- For personal accounts subject to Google's test requirement, run a closed
  test with at least 12 testers continuously opted in for 14 days, collect
  meaningful feedback, and apply for production access.
- Resolve blocking pre-launch reports and policy notices before submission;
  recheck Google's current requirements at that point.

Account verification, upload-key custody, live Pages deployment, final contact
details, device evidence and Google's approval remain release prerequisites.

## Working with the Android database

While developing on Android, you can copy the SQLite database between a connected device and your machine:

```bash
# Pull the database from a connected Android device
./pull_database_from_adb.sh

# Push the local database back to the Android device
./push_database_to_adb.sh
```

> Both scripts use `adb` and rely on the app identifier `de.ironthread.app`.

## Dependencies & licenses

The About page shows the app version, author and license, and lets you export logs for
support; a separate page lists every
used dependency (npm + Rust) with its license. The list is generated into
`src/data/dependencies.ts`:

```bash
yarn licenses:generate
```

## License

MIT © 2026 Tim Gröger – see [LICENSE](./LICENSE).
