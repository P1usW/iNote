# iNote

English · [Русский](README.ru.md)

iNote is a local workspace with twelve document types and twenty personal tools. Organize files in folders, transfer projects through ZIP archives and keep personal information in separate profiles.

### Search, tabs and quick notes

Open **Search** in the sidebar or press `Ctrl+K` (`⌘K` on macOS). An empty search shows recent documents. Enter a phrase to find documents, tasks, diary entries, contacts and events. Disable personal sources under **Settings → General**. Use the arrow keys to select a result, Enter to open it, Shift+Enter to open a document beside the current one and Esc to dismiss. Type `>` to browse commands.

Use the tab menu to pin, move or detach a document, or split the window into two panes. Drag the divider to resize the panes. `Ctrl+Shift+T` (`⌘⇧T` on Mac) restores a closed tab. Each profile keeps its own layout on this device. When Today opens at sign-in, your tabs remain available above the summary.

Press `Ctrl+Alt+N` (`⌘⌥N` on Mac) while iNote is running to open **Quick note**. You can change or disable the shortcut in General settings. Wayland requires desktop portal support. You can also use Today or the search commands. Press `Ctrl+Enter` or `⌘Enter` to save to **Inbox**. Later, transfer the entry to a new or existing Markdown note, board task or calendar event.

Deleted files and folders stay in **Trash** for 30 days by default. Change the retention period in General settings. Restore items to their original location or a different folder and keep both copies if names collide. **Delete all my files** permanently empties Trash as well. Inbox entries survive this action and travel with GitHub profile snapshots. Trash stays on the device.

### Today and personal tools

Open **Today** settings to add a seven-day overview, world clocks and individual boards. Give each board its own title and due date filter. Drag the move and resize handles or focus a handle and use the arrow keys. Save the layout or cancel your changes. The layout and sign-in option belong to the current profile.

In **Calendar**, set reminders and recurrence in the event form. Change a single meeting, this and future meetings or the entire series. Restore moved or cancelled occurrences from the exceptions list.

In **Finance**, your original opening balance and transactions belong to the main account. Transfers between accounts are excluded from income and expenses. Set monthly budgets and confirm scheduled payments as they occur. To import a statement, select an account, map the CSV columns and review possible duplicates.

In **Diary**, add a mood, comment, tags and photos. Filter by date range and tag, then select a mood in the statistics to narrow the results. You can hide memories from previous years.

Link a **Time tracking** activity to a board task or use just the project. Open the task report to see the individual intervals. Enable the in-app and desktop widgets independently. Hiding a widget keeps the activity running.

In **Typing practice**, choose a programming language and try a built-in snippet or your own code. Tab enters indentation. Review errors and keystroke times on the keyboard heatmap, then practice the characters and pairs you find difficult.

**Time tracking** supports one running activity, manual intervals, project reports and CSV. Pausing closes the interval. Resuming starts another. After restarting, continue tracking or adjust the finish time. **My library** keeps a local catalog of books, games, movies and TV shows with covers, progress, ratings and reviews. **Typing practice** supports English and Russian, timed tests, word counts, custom text and personal statistics. Use **Add text** to practice once or save a passage for the selected language. You can select and delete saved passages. The built-in text stays available.

### Documents

In a note, diary entry or card description, select **Markdown guide** next to the mode switch. Search by name or symbol, compare the Markdown with the result and copy an example into **Source**. Choose **Back** to return to where you were editing.

Markdown notes highlight code offline in both **Document** and **Source** modes. Type a language such as `rust`, `py` or `ts` after the opening triple backticks, or select it above the block in Document mode. Use **Copy** to copy just the code. Blocks without a language stay in plain text.

Use **Create** in a folder to add any of these documents.

| Document | Getting started |
|---|---|
| PDF `.pdf.json` | Choose **Import PDF** to copy an unprotected PDF into the folder. Search with Ctrl+F or ⌘F. Select text and click the highlighter, or draw a rectangle over a scan. Add a comment in the sidebar. Bookmarks and annotations travel with the copy in ZIP archives and profile snapshots. |
| Calculation notebook `.notebook.json` | Enter `s := 150 m`, `t := 12 s` and `s / t =` in separate blocks. Set the last block’s units to `km/h` to see 45 km/h. Enter adds a formula. Alt+1 through Alt+4 insert a formula, text, table or graph. Try plotting `f(x)` after defining `f(x) := 2 × x² + 3`. |
| Table `.table.json` | Open column headers to select types and configure formulas such as `=A*B` or `SUM([Price])`. Drag or Shift-click to select ranges. Right-click a cell or header for clipboard, clear, sort, row and column actions. You can also import CSV. |
| Mind map `.mind.json` | Select a branch, then use Tab for a child or Enter for a sibling. Export to Markdown, SVG or PNG. |
| Whiteboard `.canvas.json` | Draw, paste images and link documents. Drag to select or Shift-click several objects. Scroll, middle-drag or use the arrow keys to pan. Shift-scroll pans horizontally and Ctrl-scroll zooms at the pointer. Use Ctrl+A/C/X/V/Z and Ctrl+Shift+Z to select all, copy, cut, paste, undo and redo. |
| Gantt chart `.gantt.json` | Plan tasks, milestones and dependencies. Drag a bar or its end to change dates. Export to PDF or PNG. |
| Database diagram `.erd.json` | Design tables and fields. Drag a foreign key field to the referenced field or choose the reference in the side panel. Import CREATE TABLE definitions from PostgreSQL, MySQL or SQLite and review the report before replacing the diagram. SQL is never executed. |
| Presentation `.slides.json` | Choose a layout and add a slide. Use the arrow keys to navigate and Esc to exit the show. PDF includes every slide. PNG exports the current slide. |

Boards support labels, subtasks, dates, progress, filters, a calendar and a Gantt view of the same tasks. Diagrams support more shapes, local images, document links and SVG or PNG export. Include linked files in the exported folder to keep links working after import. Editing a legacy board or diagram upgrades it to version 3, which older builds may not support.

### Profile

Click your name in the sidebar to change your photo or search the tool catalog. Star a tool to move it to **Favorites** and show it in the sidebar. Remove the star to return the tool to its original category.

Drag cards within their category or between that category and Favorites. Press Esc to cancel. To reorder with the keyboard, tab to a card’s drag handle and use the arrow keys. Clear the search field to enable reordering. Each profile keeps its own order.

- **Universal** includes a unit converter, timer and stopwatch, password generator and QR code generator. Each clock has an optional widget in the lower right corner. Click the widget to reopen that clock. Signing out or closing iNote resets both clocks. The timer melody has its own sound control.
- **Development and engineering** includes the JSON viewer, regex tester, encoder and decoder, JWT viewer, HTTP client, test data generator and function plotter. For plots, use explicit multiplication such as `2*sin(x)`. Drag to pan and scroll to zoom. The JWT viewer decodes tokens without verifying signatures.
- **Life and work** includes the calendar, diary, finances, contacts and language flashcards. In the calendar, switch between week and month views and click a date or time to add an event. Click a birthday to open its contact. The diary automatically saves one Markdown entry per day. Set your currency before entering your first transaction. Create a flashcard set with two languages, add word pairs and choose a direction. Press Space to reveal the translation, Left to repeat or Right to mark a word as known.

In the **HTTP client**, create a collection to save request templates. Set up an environment and reference variables such as `{{baseUrl}}/users`. Click Send or press Enter in the URL field to send a request. Responses are limited to 10 MiB. Use authentication inputs or variables marked Secret for credentials. Their values stay in memory until you leave the tool or sign out. Saved templates include literal URLs and request bodies. Ordinary variables are also saved.

**Personal profile data** stays on this device and is excluded from document ZIP exports. Clearing files keeps this data. Deleting the profile permanently removes it.

Use **+** in the sidebar for a top-level folder or **Create → Folder** inside any folder. Navigate with the sidebar tree or the path at the top. Choose **Move to…** from a file or folder menu to select a destination.

Right-click empty space in a folder to change its view or sort order, create an item, or open folder properties. Press **Ctrl+Shift+1…8** to switch views. Each folder remembers its view and sort order. ZIP archives preserve nested folders, including empty ones.

Choose **Create → Board** inside a folder to create a `.todo.json` file. Drag cards between columns or open a card to edit its Markdown description, link tasks and add comments. **Insert from note** copies text from a Markdown file in the board’s folder.

Use the **Backlog** tab to create tasks and move them into columns. To return a task to the backlog, open its card and change **Location**. In **Board settings**, you can reorder or delete columns. Deleting a column moves its cards to the end of the backlog in their original order.

Choose **Create → Sequence diagram** in a folder to create a `.mmd` file. Type `User->>API: Request` below the `sequenceDiagram` line to see the diagram on the right. In a narrow window, switch between **Code** and **Diagram**. Click the diagram to toggle between its actual size and a view that fits the panel width.

Expand **Mermaid syntax** below the code for examples. The preview runs offline and supports [sequence diagrams](https://mermaid.ai/open-source/syntax/sequenceDiagram.html) only. You can still edit and save other Mermaid diagrams and drafts with syntax errors as text.

Turn off **Settings → General → Interface animations** to disable transitions, including the theme change effect. iNote also respects the system reduced motion setting. Dragging still works.

Interface sounds are on by default. You can turn them off in **Settings → General → Interface sounds**. All document editors are silent.

### Studios and tournaments

Open **Screenshot studio** from your profile or press Ctrl+Alt+S (⌘+Option+S on Mac). Choose a source and delay. For region capture, drag over the frozen image. Annotate, cover private information with a solid fill and preview the combined frames. Paste the result into a canvas, diagram or presentation. By default, copying, exporting and pinning save finished images to history. Original capture storage is opt-in.

In **Audio studio**, add files, record from a microphone or open a voice recording. Drag on the waveform to select an interval. Select a clip to reorder it or change tempo, gain and fades. Export the combined audio or a selection as WAV or MP3. Enter captions manually, review their timing and export SRT, WebVTT or Markdown.

Screenshot history and audio projects including their sources stay on this device. ZIP archives and GitHub sync exclude them. Export anything you need before deleting the profile.

In **Tournament builder**, paste entries or bring teams from Random choice. Choose the format and enter scores. Review changes to standings and dependent matches before correcting a result. Choose a monitor for the audience display. Tournaments and widget preferences use profile snapshot format 4. Update iNote on the receiving device before importing new snapshots.

### Widget center and startup

Configure the timer, stopwatch, time tracking, recorder, world clocks, calendar and quick notes independently. Show desktop panels continuously or when minimized. Drag a header or focus it and use the arrow keys. Home resets the position. Hide all preserves active sessions and the panel layout.

Linux screen capture builds also need `libclang-dev libxcb1-dev libxrandr-dev libdbus-1-dev libpipewire-0.3-dev libwayland-dev` on Ubuntu. Wayland sessions can use the XDG Desktop Portal chooser.

Each clock has separate controls for the in-app mini widget and the desktop widget. Both clocks appear on the desktop by default when active. On Linux, placement and always-on-top behavior depend on the window manager. In a Wayland session iNote runs through XWayland, without which the widget does not appear on minimize.

Enable **Settings → General → Start iNote when I sign in** to start minimized. This setting defaults to off and applies to all iNote profiles for your OS account. Automatic profile sign-in is independent. Closing the main window quits iNote.

### Connect AI agents

1. Sign in to the intended profile and enable connections in **Settings → AI agents & MCP**.
2. Choose **Connect an agent**, select Codex, Claude Code, Claude Desktop or another local MCP client, and grant access per folder, document format and personal section.
3. Review the permissions and client configuration path. Confirm the change or select manual setup to copy the configuration. Restart the client and check its MCP server list.
4. To test, give the client **Add only** access to Markdown in an Inbox folder. Ask it to create a note, then verify that it cannot read the note through MCP.

Change permissions in iNote without replacing the key. Pause a connection temporarily or revoke its key permanently. **Add only** creates new objects without listing or reading existing data. **Read and edit** allows changing content, including removing rows and cards. Deleting entire objects requires a separate permission.

You can set access expiry times and choose which operations need approval. Review queued proposals and publish drafts from agent workspaces. Session history keeps local copies of changes for up to 30 days. Review the comparison before undoing a change.

An agent can work while iNote is closed. Keep its credentials in private user settings. Your client may send data to a model provider. MCP permissions apply only to this server and cannot restrict independent filesystem access. [MCP guide in Russian](docs/MCP.md).

## Run the Windows app

Download the Windows x64 installer from the [iNote releases page](https://p1usw.github.io/iNote/), run it and open iNote from the Start menu. To upgrade from 0.1.0, close iNote and run the new installer over the existing installation. From 0.2.0 onward, choose **Settings → General → Check for updates**, then confirm the available version to install it. The app uses Microsoft Edge WebView2 Runtime to display its interface. Node.js and Rust are only needed when working from source.

## Run on Linux

Download a Linux x86-64 package from the [release page](https://p1usw.github.io/iNote/). On Debian or Ubuntu, open a terminal in your downloads folder and run `sudo apt install ./filename.deb` with the downloaded filename. For the AppImage, run `chmod +x filename.AppImage` and launch the file. Starting with 0.2.2, both packages support **Settings → General → Check for updates**.

## Run on macOS

1. Download the universal DMG from the [release page](https://p1usw.github.io/iNote/). It runs on Apple Silicon and Intel Macs with macOS 13.3 or later.
2. Open the image, drag iNote to Applications, eject the image and launch iNote from Applications.
3. iNote uses ad-hoc signing without a Developer ID certificate or Apple notarization. If macOS cannot verify the developer, continue only if you trust the download source. After the first launch attempt, choose **System Settings → Privacy & Security → Open Anyway** for iNote and confirm. See [Apple's instructions](https://support.apple.com/en-us/102445).

Under **Settings → General**, select **Check for updates** or enable the optional startup check, which defaults to off. Once you confirm installation, iNote verifies the archive signature and version, replaces the app and restarts. Profile data stays in `~/Library/Application Support/app.inote.desktop/`. macOS may ask you to approve the app or allow Keychain access again after an update.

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

For development on macOS or Linux, install the native dependencies for your platform. On Linux, `npm run tauri build` produces an AppImage and a Debian package under `src-tauri/target/release/bundle/`. Linux x86-64 release builds run on Ubuntu 22.04. The AppImage bundles GStreamer plugins from the build machine, so the GStreamer `base` and `good` plugin packages must be installed there for sound to work, and the build also needs `patchelf`. [Tauri platform prerequisites](https://v2.tauri.app/start/prerequisites/)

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
- NSIS installer at `src-tauri/target/release/bundle/nsis/iNote_0.2.2_x64-setup.exe`

## Build the universal macOS app

On a Mac with Xcode Command Line Tools, Node.js 24 LTS and stable Rust, run the following commands from the repository root.

```sh
npm ci
rustup target add aarch64-apple-darwin x86_64-apple-darwin
npm run tauri build -- --target universal-apple-darwin
```

Both iNote and its `inote-mcp` server include both architectures. Find the app in `macos/` and the installer in `dmg/` under `src-tauri/target/universal-apple-darwin/release/bundle/`. Use `npm run tauri build` for the host architecture alone.

## Publish a signed release

For GitHub sign-in, set the Actions repository variables `INOTE_GITHUB_CLIENT_ID` and `INOTE_GITHUB_APP_SLUG` before building. See the [GitHub App setup guide in Russian](docs/GITHUB_SYNC.md). Builds without these settings keep all local features and disable GitHub sign-in.

1. In the repository settings, open **Pages → Build and deployment → Source** and select **GitHub Actions**. If the `github-pages` environment restricts deployment branches and tags, allow `v*` tags. Users must be able to access the site and installer without signing in.
2. Under **Secrets and variables → Actions**, set the repository secret `TAURI_SIGNING_PRIVATE_KEY` to the contents of `myapp.key`. For a password-protected key, also set `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. The matching public key is embedded in `src-tauri/tauri.conf.json`.
3. Install dependencies with `npm ci` and commit the changes for the release. From the branch you want to publish, run:

   ```sh
   npm run release 0.4.0
   ```

   You can also pass `v0.4.0`. The command updates the npm, Cargo and Tauri versions and both lockfiles, builds the frontend, and runs the Rust tests. It then commits the version changes, tags the commit, and pushes the current branch and the tag to `origin` together. The working tree must be clean when you start.

Windows and Linux builds and signature checks are required. Once GitHub Pages publishes them, the tag workflow requests a separate macOS run. A queued or failed Mac build leaves the release available. A successful run attaches signed files to the same release and refreshes the site. This requires GitHub Releases to allow adding assets after publication. No Apple secrets are required.

Set the Actions repository variable `INOTE_BUILD_MACOS=false` to disable automatic attempts. To build or retry macOS alone, open **Actions → Publish desktop release → Run workflow**, select a ref with the updated workflow, enter the published tag and check **Add macOS packages to an already published release**. A manual run without that option builds Windows and Linux.

GitHub Pages serves [latest.json](https://p1usw.github.io/iNote/latest.json) for Windows and Linux and `latest-macos.json` for Mac. The site uses the newest stable Mac release with a DMG, an `.app.tar.gz` archive and both `.sig` files. The macOS button shows its version when it differs from the main release and stays hidden until the first Mac build. When versions match, the shared manifest also includes `darwin-aarch64` and `darwin-x86_64`.

## Website

The [iNote website](https://p1usw.github.io/iNote/) lives in `landing/`. After `npm ci`, run `npm run preview:landing` and open the local address printed by Vite. Restart the command after editing the sources. The preview uses the version in `package.json` and links to GitHub Releases. Run `npm run test:landing` to check the static assets and package links.

The page uses the first supported language in the browser's preferences and remembers a manual choice. The color scheme follows the system. Keep five matching WebP screenshots in each of the four language and theme folders under `landing/screens/`. Capture the current interface with fictional data.

Every release runs **Publish iNote website**. To publish just the website, merge the workflow into the default branch and use **Actions → Publish iNote website → Run workflow**. If the `github-pages` environment restricts deployments, allow the selected branch as well as release tags. Both paths use the newest stable release and publish its packages, signatures and `latest.json` alongside the page.

## Development commands

| Command | Purpose |
| --- | --- |
| `npm run tauri info` | Show the detected toolchain, WebView2 runtime, and Tauri package versions. |
| `npm run build` | Check Vue types and build the frontend into `dist/`. |
| `npm run test:tools` | Check personal tools, conversions and calculations. |
| `cargo test --locked --manifest-path src-tauri/Cargo.toml` | Run the Rust tests. |
| `npm run lint` | Run ESLint and Clippy. |
| `npm run format:check` | Check formatting with Prettier and rustfmt. |

## License

iNote is distributed under the [MIT License](LICENSE). You can read it in **Settings → General → License**.
