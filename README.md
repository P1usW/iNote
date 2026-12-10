# iNote

English · [Русский](README.ru.md)

iNote is a desktop app for Markdown notes, diagrams and task boards. Organize documents into folders, keep them in local profiles, and use ZIP archives to import or export your work.

Choose **New board** inside a folder to create a `.todo.json` file. Drag cards between columns or open a card to edit its Markdown description, link tasks and add comments. **Insert from note** copies text from a Markdown file in the board’s folder.

Use the **Backlog** tab to create tasks and move them into columns. To return a task to the backlog, open its card and change **Location**. In **Board settings**, you can reorder or delete columns. Deleting a column moves its cards to the end of the backlog in their original order.

## Run the Windows app

If you have the Windows installer (`iNote_0.1.0_x64-setup.exe`), run it and open iNote from the Start menu. The app uses Microsoft Edge WebView2 Runtime to display its interface. Node.js and Rust are only needed when working from source.

## Build prerequisites

The Windows x64 installer was built with the following toolchain. The versions in the table describe that build environment.

| Tool | Version used | Setup |
| --- | --- | --- |
| Node.js | 24.24.0 LTS | Install the 24.x LTS release. A dependency in the lockfile requires at least 24.15.0 on this branch. [Node.js downloads](https://nodejs.org/en/download) |
| npm | 11.21.3 | Included with the Node.js installer. |
| Rust (`rustc`) | 1.100.1 stable | Install the stable MSVC toolchain through rustup. For Windows x64, choose `stable-x86_64-pc-windows-msvc`. [Rust installer](https://rustup.rs/) |
| Cargo | 1.100.1 | Included with the Rust toolchain. |
| MSVC and Windows SDK | MSVC 14.44.35207, SDK 10.0.26100.0 | In Visual Studio 2022 or Build Tools 2022, select **Desktop development with C++** and include the Windows SDK. |
| Microsoft Edge WebView2 Runtime | 158.0.4370.61 | Use the Evergreen Runtime if WebView2 is missing. [Tauri setup for Windows](https://v2.tauri.app/start/prerequisites/#windows) |

`npm ci` installs the project-local Tauri CLI 2.13.0, Vue 3.5.47, Vite 7.3.8, and TypeScript 5.9.3 from [package-lock.json](package-lock.json). Cargo uses [Cargo.lock](src-tauri/Cargo.lock) for the Rust dependencies, including Tauri 2.13.0. SQLite is bundled.

For development on macOS or Linux, install the native dependencies for your platform. The repository's installer target is Windows NSIS. [Tauri platform prerequisites](https://v2.tauri.app/start/prerequisites/)

## Run from source

From the repository root, install the dependencies and start the desktop app with hot reload.

```sh
npm ci
npm run tauri dev
```

Tauri starts Vite on port `1420` and opens the iNote window. Press `Ctrl+C` in the terminal to stop it.

## Build the Windows installer

After `npm ci`, run this command from the repository root.

```sh
npm run tauri build
```

Tauri type-checks and builds the frontend, compiles the Rust executable, and packages the installer. The default Windows x64 build produces:

- Application executable at `src-tauri/target/release/inote.exe`
- NSIS installer at `src-tauri/target/release/bundle/nsis/iNote_0.1.0_x64-setup.exe`

## Development commands

| Command | Purpose |
| --- | --- |
| `npm run tauri info` | Show the detected toolchain, WebView2 runtime, and Tauri package versions. |
| `npm run build` | Check Vue types and build the frontend into `dist/`. |
| `cargo test --locked --manifest-path src-tauri/Cargo.toml` | Run the Rust tests. |
| `npm run lint` | Run ESLint and Clippy. |
| `npm run format:check` | Check formatting with Prettier and rustfmt. |
