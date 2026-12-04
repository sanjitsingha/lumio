# Lummo

A keyboard-first desktop utility for **elementary OS 8** and **Windows 10/11**, inspired by macOS:

- **Spotlight-style search**: apps, files, folders, quick actions and settings pages (“Open dark mode settings”) behind a global shortcut.
- **Caps Lock indicator**: a small ⇪ badge that appears **at the blinking text cursor** of the field you type in and follows it, like on a Mac, including on Wayland.
- **Quick files**: press Tab in an empty Spotlight for your clipboard history and screenshots.
- **Focus**: a timer with a title and a sound alert, found in Spotlight like an application.
- **Auto Quit**: quits the apps you choose when you stop using them, step away, or at a time of day.
- **Download Any**: downloads a YouTube video at any size it has, its sound as an MP3, or its thumbnail.

Built with Tauri 2 (Rust) and React. It is a native desktop app, not Electron or a website.

Lummo was called Lumio before version 0.1.15. Installed copies update to Lummo and keep their settings.

---

## Features

| | |
|---|---|
| **Spotlight** | Fuzzy search (prefix, whole-word, acronym, substring, typo tolerance), Top Hit, sections (Applications, Quick Actions, Settings, Folders, Files), recent items, inline suggestions from history, usage-based ranking. The selected app's own actions are listed below it, with the app's icon: its desktop entry's actions on Linux (*New Window*, *New Private Window*…), its jump-list tasks on Windows (Chrome's *New Incognito window*, Calculator's *Scientific*, Windows Terminal's profiles…). A calculator answers sums such as `3*6+6-45` as you type (Enter copies the answer). Every search ends with *Search Google for “…”*, which opens in the browser chosen in Settings (or the system default). Keyboard: `↑/↓` move, `Enter` open, `Ctrl+Enter` show in folder, `Tab`/`Shift+Tab` jump between sections, `Ctrl+Backspace` delete the previous word or path segment, `→` accept a suggestion, `Esc` close. |
| **Apps** | Linux: XDG desktop entries, including Flatpak and Snap, with icons from your icon theme. Windows: the Start menu's AppsFolder, including Store apps such as Calculator and Settings, with real shell icons. |
| **Files** | A background index of your home folder (or folders you choose). It is cached to disk and kept current with native change notifications (inotify / ReadDirectoryChangesW). Exclusions such as `node_modules`, `.git` or `*.tmp` keep it fast. |
| **Quick actions** | Open Settings, Calculator, File Manager, Browser, Terminal, and Lummo Settings, each with the icon of the app it opens. The list is extensible. |
| **Settings pages** | Tasks such as *Open dark mode settings*, *Connect to Wi-Fi*, *Open Night Light settings*, *Change wallpaper* or *Uninstall apps* open the system's settings app at the right page, each shown with its own white icon: Windows Settings (`ms-settings:`), or System Settings on elementary OS (`settings://`): 89 pages on Windows, 63 on elementary OS. They are found however you type them (`darkmode`, `dark mode`, `night light settings`, `wifi`). |
| **Caps Lock indicator** | Anchored to the text cursor (read from the input method on Linux, where every app that types reports its cursor, and through accessibility; the system caret on Windows, or UI Automation in apps such as Settings, the Start menu's search and Windows Terminal), shown also when you click into a text field while Caps Lock is on: near, below or above the cursor. Where there is no text cursor it is not shown. You can set size, opacity, corner radius, duration ("until you type" as on a Mac, "while on", or a time) and animation speed. As on a Mac it only shows Caps Lock on: turning it off just hides it. It follows the app's light or dark appearance. It is click-through and never takes keyboard focus. |
| **Focus** | A timer that is part of Lummo, with its own page in the Lummo window: search for *Focus* (or *timer*, *pomodoro*) in Spotlight like an application to open it. Give the session a title and a time (5 minutes to 1 hour, or any number of minutes up to 10 hours), turn the sound alert on or off, and start it. It counts down in a ring, with Pause and Stop, and goes on while the window is closed, through sleep and through a restart of Lummo; Spotlight’s result says what is left. When the time is up, a chime plays and a notification appears (on elementary OS also while Do Not Disturb is on), and clicking it opens Focus again (Linux). |
| **Auto Quit** | Settings → Auto Quit quits the apps you choose: when you have not used them for a while, after they have been open for some time, when you are away from the computer, or at a time of day. "Not used for" and "Open for" wait until you leave the app; "When away" and a time of day quit it right then. On Linux, Lummo asks the app to quit, as logging out does; on Windows it closes the app's windows, as their close buttons do, so an app with unsaved work asks first and one that keeps running in the notification area goes there. |
| **Download Any** | An app that is part of Lummo, with its own page in the Lummo window (search for *Download Any*, *YouTube* or *MP3* in Spotlight). Paste a YouTube link and it lists each size the video has (up to 4K and 8K, H.264 where YouTube has it, else VP9 or AV1, saved as MP4), its sound as an MP3, and its largest thumbnail as a JPG, each with its size. Files go to the Downloads folder; downloads go on while the window is closed, show their progress and can be stopped, and Spotlight's result says how they are going. It works with yt-dlp, FFmpeg and QuickJS, free tools it downloads once when you set it up, into Lummo's own folder (none of them is part of Lummo's installer); yt-dlp updates itself once a day. |
| **Quick files** | Press Tab in an empty Spotlight to open your clipboard history and screenshots below it: text, links, images, videos and files, newest first, in a list with a preview beside it and a dropdown for each kind: point at one to see it, and click it, or press Enter, to copy it again. The history is kept on this device for a day by default, so it survives restarts; copies that password managers mark as private are never kept. |
| **Global shortcuts** | Configurable, with a live recorder, validation, duplicate and system-conflict detection (Lummo names the owner, e.g. *"Alt+Space is already used by the system shortcut “Activate window menu”"*), reset, clear, and persistence. |
| **Settings** | A macOS System Settings–style window: General (startup, tray icon, text size, animation, clearing the cache and history, resetting settings), Spotlight (including its keyboard shortcut), Caps Indicator, Shortcut (search every command and give it an alias, a hotkey or turn it off), About (updates and usage statistics). |
| **Background** | Runs in the background, single instance, launch at login, tray menu (where the desktop shows tray icons), clean shutdown that releases its shortcuts. |

## Quick start (development)

```bash
# elementary OS 8 / Ubuntu 24.04 – one-time system packages
sudo apt install build-essential curl libwebkit2gtk-4.1-dev libgtk-3-dev \
                 libayatana-appindicator3-dev librsvg2-dev
# Rust (https://rustup.rs) and Node.js 20+ are also required

npm install
npm run tauri dev        # starts Lummo with hot reload; Settings opens
```

Press the **Windows key** (**Super** on elementary OS) to open Spotlight, or **Ctrl+Space** on other Linux desktops; change it in Settings → Spotlight. Win+E, Win+L and the like work as before, and Start still opens with its button or Ctrl+Esc.

> **Running inside the VS Code Flatpak?** Use the elementary **Terminal** app instead; the VS Code sandbox does not contain WebKitGTK.

## Building installers

```bash
npm run build:app -- --bundles deb        # Linux .deb (recommended for elementary OS)
npm run build:app -- --bundles appimage   # Linux AppImage
npm run build:app -- --bundles nsis       # Windows installer (run on Windows)
```

Outputs are written to `src-tauri/target/release/bundle/`. See [docs/BUILDING.md](docs/BUILDING.md).

## Releases and automatic updates

Publish a release with one command. GitHub Actions builds the signed Windows `.exe`, Linux `.deb` and AppImage, and every installed Lummo updates itself (Settings → About shows the release notes and has **Update Now**; there is also an optional fully automatic mode).

```bash
npm run release -- patch --notes "What changed" --push
```

First-time setup (GitHub repository, signing-key secret) and local update testing are covered in **[docs/RELEASING.md](docs/RELEASING.md)**.

## Privacy

Lummo sends anonymous usage statistics to [PostHog](https://posthog.com) unless **Share usage statistics** is turned off in Settings → About. It sends one event when Lummo starts (how it was started, whether Spotlight and the Caps Lock indicator are on) and one a day with counts: how often Spotlight opened, how many apps, files, folders, actions, settings pages and web searches were opened from it, and how often the Caps Lock indicator appeared or found no text cursor. Each event carries the Lummo version, the OS name and version, the processor architecture and the locale; on Linux also the session type (X11/Wayland) and the desktop. To count users without knowing who they are, each install gets a random ID, made the first time statistics are sent and kept in Lummo's settings folder; it is not derived from you or your PC. Nothing you type, search for or open is ever sent. The code is in [`src-tauri/src/analytics.rs`](src-tauri/src/analytics.rs).

Quick AI is off until you add your own API keys (Settings → AI: up to four of Groq, Google Gemini, OpenRouter and Cohere, which then work as one). What you typed is sent only when you press Tab for an answer, never while typing: to one of them, or also to another when the first is slow or cannot answer. For a question about news, prices and the like Groq may search the web, and the topic of a question is looked up on Wikipedia for a picture and facts; both can be turned off. The keys are kept in the system's password store (the keyring on Linux, Credential Manager on Windows) and each is only ever sent to its own provider. The code is in [`src-tauri/src/ai.rs`](src-tauri/src/ai.rs).

The clipboard history never leaves your device either: it is saved in Lummo's data folder (on Windows, `%APPDATA%\com.lumio.desktop\notch clipboard`) and each copy is deleted once it passes its retention time.

## Credits

The world clock's places (every country, state and city of 15,000 people or more, with its time zone) come from [GeoNames](https://www.geonames.org), licensed [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). `scripts/build-places.py` rebuilds `src/data/places.json` from their files. The times themselves are computed on your computer; nothing goes to the network.

The app's font is [Inter](https://fonts.google.com/specimen/Inter), copyright 2016 The Inter Project Authors, licensed [SIL OFL 1.1](https://openfontlicense.org). Google Fonts' files are bundled with the app (from `@fontsource-variable/inter`); nothing is loaded from Google.

## Tests

```bash
npm test                         # frontend unit tests (vitest)
npm run test:rust                # Rust unit tests
cargo test --manifest-path src-tauri/Cargo.toml -- --ignored --test-threads=1   # real-OS integration tests
npm run lint:rust                # clippy, warnings are errors
```

## Command line

```
lummo               start (or bring up Settings if already running)
lummo --toggle      show/hide Spotlight (bind this to a desktop shortcut if needed)
lummo --settings    open Settings
lummo --quit        quit the running instance
lummo --autostart   used by the login entry; stays in the background
```

## Documentation

- [Architecture](docs/ARCHITECTURE.md)
- [Platform support and limitations](docs/PLATFORM_SUPPORT.md)
- [Building and packaging](docs/BUILDING.md)
- [Releasing and updates](docs/RELEASING.md)
- [Testing and results](docs/TESTING.md)
- [Troubleshooting](docs/TROUBLESHOOTING.md)

## Renaming the app

The product name lives in `src-tauri/tauri.conf.json` (`productName`, `mainBinaryName`, `identifier`). The UI reads the name at runtime. Author, licence and the repository URL (used by About and the update check) are set in `src-tauri/Cargo.toml`.

## Licence

MIT. Inspired by macOS; not affiliated with Apple Inc. Lummo does not use Apple artwork.
