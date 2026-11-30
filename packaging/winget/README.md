# winget

The manifests that list Lummo in [winget](https://learn.microsoft.com/windows/package-manager/), so people can install it with `winget install lummo`. They live in Microsoft's public repository `microsoft/winget-pkgs`; this folder keeps our copy.

## Status

**Version 0.1.37 is ready but not submitted yet.** Submitting needs a Windows PC.

Submitting to winget does not publish a new Lummo version: it only lists the installer that is already on GitHub. It is still public, so do it only when the user says so.

## Submit (on Windows)

From the repository folder, in a terminal opened as administrator:

```
winget settings --enable LocalManifestFiles
winget validate --manifest packaging\winget\manifests\n\NebkernTechnology\Lummo\0.1.37
winget install --manifest packaging\winget\manifests\n\NebkernTechnology\Lummo\0.1.37
```

If Lummo installs, the manifests work (uninstall it again if you like). Then:

```
winget install wingetcreate
wingetcreate submit packaging\winget\manifests\n\NebkernTechnology\Lummo\0.1.37
```

It asks you to sign in to GitHub in the browser, forks `microsoft/winget-pkgs` and opens the pull request. Microsoft's bots test the installer; once a moderator approves, it is live. Afterwards, change **Status** above.

## A new version

```
wingetcreate update NebkernTechnology.Lummo --version 0.1.38 --urls https://github.com/sanjitsingha/lumio/releases/download/v0.1.38/Lummo_0.1.38_x64-setup.exe --submit
```

It downloads the installer, works out its SHA256 and opens the pull request. This can later be automated in the release workflow.

## The manifests

| File | Holds |
|---|---|
| `NebkernTechnology.Lummo.yaml` | The package ID and version |
| `NebkernTechnology.Lummo.installer.yaml` | The installer's link and SHA256, silent per-user install (NSIS), `ProductCode: Lummo` |
| `NebkernTechnology.Lummo.locale.en-US.yaml` | Name, publisher (Nebkern Technology), description, licence, links, tags |

Keep "spotlight" out of the tags and text: it is Apple's product name, and the Microsoft Store already rejected it as a keyword.
