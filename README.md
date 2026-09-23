# Iron Thread (iron-thread)

An App written in Rust and TypeScript based on Tauri.app and Quasar.dev to manage your fabrics.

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

### Start the app in development mode (hot-code reloading, error reporting, etc.)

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

```bash
cargo tauri android build
# and for iOS (requires macOS with Xcode):
cargo tauri ios build
```
