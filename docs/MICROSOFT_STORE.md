# Lummo in the Microsoft Store

Lummo goes to the Store as an **MSIX package**. Microsoft signs it, so no code-signing certificate is needed. The GitHub installer (`Lummo_x.y.z_x64-setup.exe`) carries on as before; both are the same `lummo.exe`.

The Store's copy notices it runs from a package (`platform::from_store`) and behaves accordingly:

| | GitHub installer | Microsoft Store |
|---|---|---|
| Updates | Lummo updates itself from GitHub releases | The Store updates it. Lummo never checks, and About says so |
| Open at login | `HKCU\…\Run` | the package's startup task (`LummoStartup`), also shown in Task Manager › Startup apps |
| Windows switches (dark mode, taskbar, File Explorer…) | write the user's registry | on Windows 11, write the user's registry through the four keys the package lists; on Windows 10, and always for camera, microphone, location and File Explorer's Home, open the page of Settings (or File Explorer Options) that has the switch (see *Restricted capabilities*) |
| Restore Windows Settings | puts back what each switch changed | the same |
| Download Any | in Addons, Spotlight and Settings | left out (`LEFT_OUT_OF_STORE` in `src-tauri/src/search/inbuilt.rs`): it downloads yt-dlp and FFmpeg after install and mostly downloads from YouTube, which Store policies 10.2.2, 11.2 and 11.8 put at risk |

The package is described by [`src-tauri/msix/AppxManifest.xml`](../src-tauri/msix/AppxManifest.xml) and built by [`scripts/build-msix.ps1`](../scripts/build-msix.ps1).

---
  
## One-time setup

### 1. Reserve the name and copy the package identity

1. [Partner Center](https://partner.microsoft.com/dashboard/apps-and-games/overview) → **Apps and games** → **New product** → **MSIX or PWA app**, and reserve **Lummo**. If it is taken, reserve another name (for example *Lummo Search*) and change `DisplayName` in the manifest to match.
2. Open the product → **Product management** → **Product identity**. Copy its three values into [`src-tauri/msix/identity.json`](../src-tauri/msix/identity.json) (done: Lummo is reserved as `NebkernTechnology.Lummo`, published by Nebkern Technology):

   ```json
   {
     "name": "<Package/Identity/Name>",
     "publisher": "<Package/Identity/Publisher, starts with CN=>",
     "publisherDisplayName": "<Package/Properties/PublisherDisplayName>"  
   }
   ```

   These are not secrets; commit the file.

### 2. Windows SDK

`makeappx` and `makepri` come with the Windows SDK, already installed on the Windows laptop. On another PC:

```powershell
winget install Microsoft.WindowsSDK.10.0.26100
```

---

## Every Store release

Release on GitHub first (`npm run release -- patch --notes "…" --push`). That way the version in `Cargo.toml` is the one the Store gets, and Store versions only ever go up. Then:

```powershell
npm run build:msix
```

This builds Lummo and writes `src-tauri\target\msix\Lummo_<version>.0_x64.msix`. The Store requires the fourth part of the version to be 0.

When the Store needs a fix after the GitHub release, build from a branch of the release tag (as `store-0.1.37` from `v0.1.37`), so the Store gets the released code plus the fix and nothing that is not released yet.

Then in Partner Center → Lummo → **Start your submission** (or **Update** for later releases):

| Page | What to enter |
|---|---|
| **Pricing and availability** | Free; all markets, or the ones you want |
| **Properties** | Category **Productivity** (subcategory none). Privacy policy URL: `https://lummo.space/privacy-policy`. Website: `https://lummo.space`. Support contact: your support email or `https://github.com/sanjitsingha/lumio/issues`. Under **Product declarations**, leave *This app depends on non-Microsoft drivers or NT services* off. |
| **Age ratings** | Answer the questionnaire: no violence, no user-generated content shared with others, no purchases, no location shared. That gives the lowest rating (3+ / Everyone). |
| **Packages** | Upload the `.msix`. Device family: Desktop only. |
| **Store listings** | English (United States): the text below, plus screenshots |
| **Submission options** | **Notes for certification**: paste the text under *Notes for certification* below |

Certification usually takes 1 to 3 business days.

### Restricted capabilities

The package declares two restricted capabilities. Partner Center asks why when you upload it; paste each text in its box.

> **runFullTrust**: Lummo is a desktop app (Tauri/Win32). It registers global keyboard shortcuts (by default the Windows key on its own opens Lummo instead of Start; the user can choose another in Settings, and Start's button and Ctrl+Esc still open Start), shows a search window over other apps, indexes the user's files, opens apps and files the user picks, and reads the text cursor position (UI Automation) to show a Caps Lock indicator next to it. While the user has Super Snippet on and a snippet with a keyword, a low-level keyboard hook notices that keyword in other apps and types the snippet in its place; it keeps only the last few characters in memory and never stores or sends what is typed. Auto Quit closes the apps the user chose, when the user chose; the window manager snaps, moves and centers the window in use when the user asks.

`unvirtualizedResources` has a history. Until 0.1.36 the package declared it with `desktop6:RegistryWriteVirtualization` and `FileSystemWriteVirtualization` set to `disabled`, which turned virtualization off for the whole app. Certification refused that on 2026-12-04 (policy 10.6.3; report in Partner Center › Lummo › Certification reports). Lummo went live with 0.1.37, which dropped the capability, and its switches opened their Settings page instead. Raycast, a similar launcher in the Store (9PFXXSHC64H3), declares the same capability with virtualization turned off globally. So the capability can be granted, but the report asked Lummo for more. This package asks again, in a narrower way:

- Windows 11 *flexible virtualization*: `ExcludedKeys` lets four exact keys through, and file system virtualization stays on everywhere. Each listed key lets its subkeys through too; a probe package confirmed that on 2026-12-05. Lummo writes no subkey of them.
- Camera, microphone and location, and the two File Explorer Home switches (whose values sit in the wide `Explorer` key), are left out on purpose and keep opening their page.
- Windows 10 ignores `ExcludedKeys`, so on Windows 10 every switch keeps opening its page (`opens_its_page` in `src-tauri/src/platform/windows/system_commands.rs`).
- Lummo records each value's existence, type and bytes before its first change (`src-tauri/src/platform/windows/restore.rs`), and **Restore Windows Settings** puts them all back.

A test (`the_store_package_lets_through_exactly_what_its_switches_write`) fails if the manifest's keys and the commands' keys ever differ.

Paste this in the **unvirtualizedResources** box. If the box is too short for it, paste a short version there and the whole text in *Notes for certification*:

> **unvirtualizedResources**: request for reconsideration with new and expanded information, answering every point of the certification report of December 4, 2026 (Product ID 9PKXC6GHCH74).
>
> Lummo is a keyboard launcher. A few of its commands are Windows switches that the user runs by name, one at a time, such as "Use Dark Mode" or "Toggle Hidden Files". This package no longer turns virtualization off for the whole app.
>
> **Complete manifest fragment** (inside `<Properties>`; the namespace is `virtualization="http://schemas.microsoft.com/appx/manifest/virtualization/windows10"`). The package does not declare `desktop6:RegistryWriteVirtualization` or `desktop6:FileSystemWriteVirtualization`, so file system virtualization stays on everywhere, and registry virtualization stays on outside these four keys:
> ```xml
> <virtualization:RegistryWriteVirtualization>
>   <virtualization:ExcludedKeys>
>     <virtualization:ExcludedKey>HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize</virtualization:ExcludedKey>
>     <virtualization:ExcludedKey>HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced</virtualization:ExcludedKey>
>     <virtualization:ExcludedKey>HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Search</virtualization:ExcludedKey>
>     <virtualization:ExcludedKey>HKEY_CURRENT_USER\Software\Microsoft\GameBar</virtualization:ExcludedKey>
>   </virtualization:ExcludedKeys>
> </virtualization:RegistryWriteVirtualization>
> ```
>
> **Exact registry resources.** Every value is REG_DWORD. `…` stands for `HKCU\Software\Microsoft\Windows\CurrentVersion`.
>
> | Command | Full HKCU path | Value | Data Lummo writes | Windows default |
> |---|---|---|---|---|
> | Toggle Dark Mode, Use Dark Mode, Use Light Mode, Toggle Dark Mode for Apps | `…\Themes\Personalize` | AppsUseLightTheme | 0 dark, 1 light | 1 |
> | Toggle Dark Mode, Use Dark Mode, Use Light Mode, Toggle Dark Mode for Windows | `…\Themes\Personalize` | SystemUsesLightTheme | 0 dark, 1 light | 1 (Windows 11) |
> | Toggle Transparency Effects | `…\Themes\Personalize` | EnableTransparency | 0, 1 | 1 |
> | Toggle Accent Color on Start and Taskbar | `…\Themes\Personalize` | ColorPrevalence | 0, 1 | 0 |
> | Align Taskbar Left, Center Taskbar | `…\Explorer\Advanced` | TaskbarAl | 0 left, 1 center | no value (center) |
> | Toggle Task View Button | `…\Explorer\Advanced` | ShowTaskViewButton | 0, 1 | 1 |
> | Toggle Seconds in Clock | `…\Explorer\Advanced` | ShowSecondsInSystemClock | 0, 1 | no value (off) |
> | Toggle Remember Recent Files | `…\Explorer\Advanced` | Start_TrackDocs | 0, 1 | 1 |
> | Toggle Compact View | `…\Explorer\Advanced` | UseCompactMode | 0, 1 | 0 |
> | File Explorer Opens to This PC, File Explorer Opens to Home | `…\Explorer\Advanced` | LaunchTo | 1 This PC, 2 Home | no value (Home) |
> | Toggle Hidden Files | `…\Explorer\Advanced` | Hidden | 1 show, 2 hide | 2 |
> | Toggle File Name Extensions | `…\Explorer\Advanced` | HideFileExt | 0 show, 1 hide | 1 |
> | Toggle Protected System Files (asks first, with File Explorer's own warning) | `…\Explorer\Advanced` | ShowSuperHidden | 0, 1 | 0 |
> | Toggle Item Check Boxes | `…\Explorer\Advanced` | AutoCheckSelect | 0, 1 | 0 |
> | Hide Search on Taskbar, Search Icon on Taskbar, Search Box on Taskbar | `…\Search` | SearchboxTaskbarMode | 0 hidden, 1 icon, 2 box | differs by Windows 11 release |
> | Toggle Game Mode | `HKCU\Software\Microsoft\GameBar` | AutoGameModeEnabled | 0, 1 | no value (on) |
>
> The four File Explorer view switches go through `SHGetSetSettings`, the documented shell function that also tells open File Explorer windows. It stores them as the four values listed under `Explorer\Advanced`, and any other write it makes stays virtualized. Theme and taskbar switches broadcast `WM_SETTINGCHANGE` after writing.
>
> **Windows versions tested:** Windows 11, build 26340.
>
> **Flexible virtualization:** confirmed. Only these targeted Windows 11 `ExcludedKeys` are declared; HKCU virtualization is not disabled globally.
>
> **Windows 10 behavior:** Lummo supports Windows 10 (MinVersion 10.0.19041.0) and does not fall back to `desktop6:RegistryWriteVirtualization=disabled`, which the package does not declare. Windows 10 ignores `ExcludedKeys`, so registry writes stay virtualized there, and Lummo writes none: on Windows 10 every one of these commands opens its page of Settings or File Explorer Options instead.
>
> **HKLM assurance:** confirmed. Lummo writes nothing under HKLM; it only reads it (the Windows build number, installed browsers, the list of power plans). Its power commands use the documented power APIs (`PowerSetActiveScheme`, `powercfg`), which the power service carries out, and they do not depend on this capability.
>
> **Policy assurance:** confirmed. Lummo writes no Group Policy, MDM, enterprise-policy or machine-wide privacy location: nothing under HKLM and nothing under `HKCU\Software\Policies`.
>
> **Camera and microphone details:** in this package, the camera, microphone and location commands change no one's access. They open `ms-settings:privacy-webcam`, `ms-settings:privacy-microphone` and `ms-settings:privacy-location`, where the user decides. Their key (`CapabilityAccessManager\ConsentStore`) is not excluded, so even a write would stay private to the package.
>
> **Consent protection:** confirmed. Lummo cannot override an enterprise-enforced denial, and it cannot grant camera, microphone or location access to any app: it writes nothing in the consent store, and Settings enforces policy itself.
>
> **Taskbar implementation:** no switch restarts Explorer. A taskbar switch writes its value and broadcasts `WM_SETTINGCHANGE` ("TraySettings"), and the taskbar applies it in place, so open windows, file operations and taskbar state are not disrupted. Lummo has a separate command, "Restart File Explorer", for a stuck taskbar. The user has to pick it by name and confirm a dialog warning that folder windows will close. No switch uses it, and it does not depend on this capability.
>
> **Original-value backup:** confirmed. Before the first change to each value, Lummo records whether the value existed and, if it did, its registry type and its exact data (`RegGetValueW` with `RRF_RT_ANY | RRF_NOEXPAND`). The record is kept in a file in Lummo's data folder. Later changes keep that first record.
>
> **Undo:** the user-visible command "Restore Windows Settings" (type "restore windows settings" in Lummo) asks for confirmation. It then writes back every recorded value with its original type and data, and deletes each value that did not exist before. It restores the recorded original values, never assumed defaults. If nothing was changed, it says so.
>
> **Persistence:** after Lummo closes, the settings the user chose stay, as they would after a change in Settings, and so does the record of the originals: Restore Windows Settings still puts them back later. Uninstalling removes Lummo's package data, including the record, and leaves Windows settings as the user last set them. The Store description tells users to run Restore Windows Settings before uninstalling, and each of these settings is also an ordinary switch in Settings or File Explorer Options.
>
> **Formal assurance:** confirmed. unvirtualizedResources is used only for the values enumerated above. It is not used for unrelated HKCU areas, HKLM, system files, services, scheduled tasks or other applications' data. File system virtualization stays on.

#### Answer to the report of December 15, 2026

The second request (the text above, with 0.1.38) was denied too. The report asked for exactly two things: the DWORD values inside the four keys, and why standard APIs or less privileged ways cannot do it. The text above had the values but never answered the second question.

**Partner Center allows 500 characters** in each capability box and in *Notes for certification*, and cuts off the rest without saying so. So the long text above never reached the reviewer whole. On 2026-12-15 the same 0.1.38 package was resubmitted with these two texts, each under 500 characters:

- **unvirtualizedResources** box:
  > Dec 15, 2026 report. 1) Exact values (why no API: see Notes). Only these HKCU REG_DWORD values: Personalize: AppsUseLightTheme, SystemUsesLightTheme, EnableTransparency, ColorPrevalence (0/1). Explorer\Advanced: TaskbarAl, ShowTaskViewButton, ShowSecondsInSystemClock, Start_TrackDocs, UseCompactMode, HideFileExt, ShowSuperHidden, AutoCheckSelect (0/1); LaunchTo, Hidden (1/2). Search: SearchboxTaskbarMode (0/1/2). GameBar: AutoGameModeEnabled (0/1).
- **Notes for certification**:
  > 2) Why no standard API: none sets these. UISettings only reads them; Settings itself writes these same values. SHGetSetSettings (hidden files, extensions, check boxes) writes them from our process, so virtualization redirects it. Opening Settings, .theme files and Group Policy can't make a one-step switch. No HKLM or Policies writes. Originals are saved; "Restore Windows Settings" undoes all. Test on Win 11: Windows key, type "use dark mode", Enter; then "restore windows settings".

If this is denied as well, drop `unvirtualizedResources` from the Store package: its switches then open their Settings page, as in 0.1.37.

The full answer, for reference (too long for Partner Center):

> **unvirtualizedResources: reconsideration, answering the two questions of the certification report of December 15, 2026 (Product ID 9PKXC6GHCH74).**
>
> **1. The exact registry DWORD values.** Lummo writes only these 16 REG_DWORD values, all under HKEY_CURRENT_USER. It writes no other value and no subkey of the four excluded keys, and only the data shown:
>
> `Software\Microsoft\Windows\CurrentVersion\Themes\Personalize`
> - AppsUseLightTheme: 0 or 1
> - SystemUsesLightTheme: 0 or 1
> - EnableTransparency: 0 or 1
> - ColorPrevalence: 0 or 1
>
> `Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced`
> - TaskbarAl: 0 or 1
> - ShowTaskViewButton: 0 or 1
> - ShowSecondsInSystemClock: 0 or 1
> - Start_TrackDocs: 0 or 1
> - UseCompactMode: 0 or 1
> - LaunchTo: 1 or 2
> - Hidden: 1 or 2 (written by SHGetSetSettings)
> - HideFileExt: 0 or 1 (written by SHGetSetSettings)
> - ShowSuperHidden: 0 or 1 (written by SHGetSetSettings)
> - AutoCheckSelect: 0 or 1 (written by SHGetSetSettings)
>
> `Software\Microsoft\Windows\CurrentVersion\Search`
> - SearchboxTaskbarMode: 0, 1 or 2
>
> `Software\Microsoft\GameBar`
> - AutoGameModeEnabled: 0 or 1
>
> A value is written only when the user runs its command by name (for example "Use Dark Mode"), one setting per command. Lummo records each original value before its first change, and the "Restore Windows Settings" command puts all of them back.
>
> **2. Why standard Windows APIs or less privileged alternatives cannot do this.**
> - **There is no public API that changes these settings.** `Windows.UI.ViewManagement.UISettings` and the theme APIs only read light or dark mode, transparency and accent color. No API sets taskbar alignment, the Task View button, clock seconds, the taskbar search mode, recent files, File Explorer's compact view or start folder, or Game Mode. Windows' own Settings app changes them by writing these same per-user values and broadcasting `WM_SETTINGCHANGE`, which is what Lummo does.
> - **Where a documented API exists, Lummo uses it, and it still needs the exclusion.** Hidden files, file name extensions, protected system files and item check boxes go through `SHGetSetSettings`. That function runs inside Lummo's own process and saves the setting into the `Explorer\Advanced` values above. In a packaged app, registry virtualization redirects that write to the package's private copy, so File Explorer never sees the change.
> - **The less privileged alternatives do not do the job:**
>   - Opening the Settings page (`ms-settings:colors`, `ms-settings:taskbar`, `ms-settings:gaming-gamemode` and others) turns a one-step command into a manual search through Settings, which is the work Lummo exists to save. Lummo already falls back to it on Windows 10, and always for camera, microphone and location.
>   - A `.theme` file replaces the wallpaper, sounds, cursors and colors together and opens Settings. It cannot switch only light or dark mode, and it does not cover the taskbar, File Explorer or Game Mode.
>   - Group Policy and MDM need administrator rights or a managed device, and Lummo writes neither.
> - **So four ExcludedKeys on Windows 11 are the narrowest way.** File system virtualization stays on. Nothing is written under HKLM or `HKCU\Software\Policies`. Every value is one the user can also change in Settings or File Explorer Options.

### Notes for certification

Paste this in **Submission options › Notes for certification**. It is for 0.1.38 and later, where the Windows key opens Lummo; 0.1.37 and earlier use Alt+Space:

> Lummo is a desktop app (Tauri/Win32): Spotlight-style search for apps, files and Settings pages, and system commands. This submission asks again for unvirtualizedResources with the new information the report of December 4, 2026 asked for: four targeted Windows 11 ExcludedKeys instead of the global switch, a record of every original value, and a Restore Windows Settings command (details in the capability justification). To test on Windows 11: open Lummo with the Windows key, type "use dark mode" and press Enter; Windows switches to dark mode. Then type "restore windows settings", press Enter and confirm; Windows goes back to the mode it had. On Windows 10 the same commands open the matching Settings page. "Toggle camera for apps" opens Settings › Privacy › Camera on every version.

### Screenshots

At least one, up to ten: PNG, 1366×768 or larger (1920×1080 is best). Good ones:

1. Spotlight with results for an app (for example "photo"), showing the sections.
2. Spotlight showing a system command ("toggle dark mode" or "volume 50").
3. Quick files: clipboard history and screenshots (Tab in an empty Spotlight).
4. Settings → Shortcut with the category dropdown open.
5. The Caps Lock indicator next to a text cursor.

---

## Store listing (English)

**Product name**: Lummo

**Short description** (shown in search results)

> Spotlight-style search for Windows: apps, files, settings and 300 system commands, one shortcut away.

**Description**

> Lummo brings a fast, keyboard-first search to Windows. Press one shortcut and type: open apps, find files and folders, jump to the right page of Settings, or run a system command, without reaching for the mouse.
>
> Search that understands you
> • Finds apps, files, folders and Settings pages however you type them: "darkmode", "dark mode", "wifi" or "wi-fi"
> • Learns what you open most and puts it first
> • A calculator, currency and unit answers as you type
> • Every search can also go to the web, in the browser you choose
>
> More than 300 system commands
> • Turn Wi-Fi and Bluetooth on or off, set the volume, mute the microphone
> • Keep your PC awake, change the power mode, the screen and sleep timeouts
> • Dark mode, taskbar alignment, hidden files and file extensions in a keystroke (Windows 11; on Windows 10 Lummo opens their settings), and auto-hide the taskbar
> • Restore Windows Settings puts back every setting Lummo changed; run it before uninstalling to undo them all
> • Snap, center or pin windows on top, switch virtual desktops, take screenshots
> • Give any command, app or Settings page its own alias or keyboard shortcut
>
> Apps inside Lummo, which you add or remove in Addons
> • Super Snippet: type a keyword in any app and it becomes your snippet, with the date, the clipboard or values you type filled in
> • Auto Quit: closes the apps you choose when you are done with them
>
> Quick AI and a window manager
> • Type a question and press Tab for an answer from the AI service you connect (Groq, Google Gemini, OpenRouter or Cohere, with your own key)
> • Snap, move and center the window you are using
>
> Quick files
> • Press Tab for your clipboard history and recent screenshots, and copy any of them again
>
> Caps Lock indicator
> • A small badge right at your text cursor when Caps Lock is on, as on a Mac
>
> Private by design
> • Your searches, files, clipboard and snippets stay on your PC. Quick AI sends a question only when you ask it, to the AI service you connected
> • Super Snippet reads keys only to spot your keywords, and never saves or sends what you type
> • Optional anonymous usage statistics that never include what you search or open

**What's new in 0.1.38** (the release notes without Download Any, which the Store's copy leaves out):

```
New apps in Lummo, which you add or remove in Addons: Super Snippet expands a keyword you type anywhere into your snippet, and Auto Quit closes the apps you choose when you are done with them. Quick AI answers questions in Spotlight, and the window manager snaps, moves and centers the window you are using. The Windows key opens Lummo (change it in Settings → Shortcut), and Restore Windows Settings puts back every Windows setting Lummo changed. Quick files is now a list with a preview, and folders show their own icon.
```

**What's new in other versions**: the release notes of that version. They are the text at the top of its GitHub release (`https://github.com/sanjitsingha/lumio/releases/tag/v<version>`), or run `git tag -l v<version> -n99`. For the first Store release, whose GitHub notes only matter to existing users, use this instead:

```
First release on the Microsoft Store.
• Spotlight-style search for apps, files, folders and Settings pages
• More than 300 system commands: Wi-Fi, Bluetooth, volume and microphone, keep awake, power mode, window snapping and more, and one keystroke to the settings for dark mode, the taskbar and File Explorer
• An alias and a keyboard shortcut for any command or app
• Quick files: clipboard history and recent screenshots
• A Caps Lock indicator right at your text cursor
• A fresh look with the new Lummo logo
```

**Product features** (one per line, up to 20)

```
Spotlight-style search behind one keyboard shortcut
Apps, files, folders and Settings pages in one search
More than 300 system commands
Wi-Fi, Bluetooth, volume and microphone controls
Keep awake, power mode and sleep timeouts
Dark mode, taskbar and File Explorer settings in a keystroke
Window snapping, centering and always on top
An alias and a hotkey for any command or app
Clipboard history and recent screenshots
Super Snippet: text expansion in any app
Auto Quit: close apps you are done with
Quick AI answers with your own AI key
Calculator, currency and unit answers
Caps Lock indicator at the text cursor
Light and dark, follows Windows
```

**Search terms** (up to 7)

```
spotlight
launcher
search
productivity
shortcuts
clipboard
caps lock
```

**Copyright**: © 2026 Nebkern Technology

**Developed by**: optional, and best left empty. *Published by* already shows Nebkern Technology, the account's publisher name. Enter Nebkern Technology to show the line anyway, or Sanjit Singha for personal credit.

---

## Testing the package before uploading

Optional. It needs **Developer Mode** (Settings → System → For developers):

```powershell
npm run build:msix -- -SkipBuild          # package the last release build
Add-AppxPackage -Register src-tauri\target\msix\layout\AppxManifest.xml
```

Lummo appears in Start as the packaged app. About should say *The Microsoft Store keeps Lummo up to date*, Settings → General → Open at login should show up in Task Manager › Startup apps, and Download Any should be nowhere (Addons, the sidebar, Spotlight). Remove it with `Get-AppxPackage NebkernTechnology.Lummo | Remove-AppxPackage`. That also removes a Lummo installed from the Store, which has the same name: install that one again from the Store afterwards.

To test without touching the Store's copy, build with a test identity: `npm run build:msix -- -Test`, register it as above, and start it from Start (it is listed as Lummo too). Remove it with `Get-AppxPackage Lummo.PackagingTest | Remove-AppxPackage`, never `*Lummo*`, which matches the Store's copy as well. The Store does not accept that package. Quit any other Lummo first: they share one instance.
