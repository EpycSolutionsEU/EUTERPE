# 0002. The virtual audio device ships as a per-platform GitHub release asset

- **Status:** Accepted
- **Date:** 2026-12-19
- **Deciders:** EpycSolutions Group
- **Related:** [ADR-0001](0001-mandatory-central-backend.md); `drivers/`;
  `packages/euterpe-core/src/virtual_device.rs`.

## Context

EUTERPE offers an optional virtual audio device so the mixer can route audio
that the operating system would otherwise not expose directly. Installing a
device driver requires elevated privileges, kernel- or audio-stack-level code
and platform signing, none of which can be done from an ordinary user-space
application bundle:

- **macOS** needs a system-wide `AudioServerPlugIn` (CoreAudio HAL plug-in)
  under `/Library/Audio/Plug-Ins/HAL`, signed with a Developer ID.
- **Linux** needs ALSA/PipeWire configuration that the audio stack picks up
  system-wide.
- **Windows** needs a kernel-mode WDM audio driver that is installed as a driver
  package into the driver store and bound to a root-enumerated device node.

The device is **optional**: local audio (mixing, source discovery, volume,
metering, local device management, local profiles) and direct device-to-device
audio must keep working without it, and it is never installed without an
explicit user action.

Three boundaries are fixed by the project standard (`AGENTS.md` §8.1):

- Releases, updates and their download assets stay on GitHub; release management
  must not move into the central backend.
- The central backend stays mandatory for its scoped account/sync/billing
  features only.
- Nothing may be bundled or installed that the user did not ask for.

## Decision

We will build one driver package **per platform** in the release pipeline and
publish every package as an ordinary **GitHub release asset**. The desktop
application downloads the package on request, stores it together with its
install status in its local application-data directory, and only then runs the
platform installer with the privileges that platform requires.

Concretely:

- **Artifacts (release assets):**
  - `EUTERPEVirtualAudioDevice-macos.driver.zip` – signed `AudioServerPlugIn`.
  - `euterpe-virtual-audio-linux.zip` – ALSA/PipeWire configuration package.
  - `EUTERPEVirtualAudioDevice-windows.zip` – `EUTERPEVirtualAudioDevice/`
    containing `EUTERPEVirtualAudioDevice.sys`, `EUTERPEVirtualAudioDevice.inf`,
    the catalog, `devcon.exe` and `install.ps1`.
- **Build:** the `drivers` job in `.github/workflows/release.yml` builds each
  package on its native runner (`macos-latest`, `ubuntu-22.04`,
  `windows-latest`), uploads it as a workflow artifact and attaches it to the
  GitHub Release. There is no cross-compilation of drivers.
- **Windows driver model:** a **pure WDM/PortCls** kernel-mode driver
  (`WaveRT` render/capture miniports plus a topology miniport) with a
  root-enumerated device (`root\EUTERPEVirtualAudioDevice`). No KMDF/UMDF
  framework is used, so the package has no `[*.Wdf]` section and no framework
  dependency.
- **Installation contract:** the app resolves `EUTERPEVirtualAudioDevice/`
  `install.ps1` inside the extracted archive and starts it with administrator
  rights (`install.ps1` carries `#Requires -RunAsAdministrator`); the installer
  creates the device node with `devcon` after staging the driver with
  `pnputil`. macOS installs system-wide (admin only there); Linux needs no
  elevation.
- **Elevation:** administrator rights are requested **only** on the platforms
  that install system-wide (macOS, Windows), and only for the installation step.

## Alternatives considered

| Alternative | Reason for rejection |
| --- | --- |
| Bundle the driver in the app package and install silently | Violates "never install without an explicit user action", needs elevation during first run, and mixes a signed kernel component into the app bundle's own signature. |
| Serve the driver packages from the central backend | Contradicts `AGENTS.md` §8.1: releases, updates and their download assets stay on GitHub. |
| Build all drivers on one runner via cross-compilation | Kernel/audio drivers require the native SDK, the target toolchain and platform signing; cross-builds are not verifiable. |
| Use KMDF/UMDF for the Windows driver | Adds a framework dependency that a root-enumerated virtual audio device does not need; PortCls alone is the documented model for this device type. |
| Make the device mandatory / always present | The device is optional by design; local audio must work without it and no fake device may be created. |

## Consequences

### Positive

- Consistent with the standard: GitHub stays the only driver distribution
  channel, the backend is untouched.
- One uniform mechanism for all three platforms: download → store in app data →
  install on explicit request.
- Each package is built and verified on its own platform in CI, which is the
  only place the Windows WDK build can run.

### Negative

- The Windows package cannot be compiled, loaded or functionally tested on a
  macOS/linux developer machine; its verification is limited to CI and a
  Windows system.
- Without a signing certificate the Windows catalog is unsigned and only loads
  with test signing enabled; production distribution needs the package to be
  Trusted-Signed by Microsoft (WHQL).

### Neutral

- Each release asset keeps its own platform-specific layout; the app maps the
  platform to the asset name and the in-archive installer path.

## Compliance and security impact

- No deviation from the standard: GitHub remains the release platform and no
  backend feature is replaced by a local equivalent.
- Drivers run at OS level; least privilege is respected by requesting
  administrator rights only where a system-wide install is actually required,
  and only on explicit user action.
- Downloads are ordinary GitHub release assets; no secrets are stored in the
  repository. The signing certificate is supplied to CI/`build.ps1` as a
  parameter and never committed.

## Follow-up actions

- [ ] Provide a code-signing certificate to CI so the Windows catalog is signed
      (Trusted Signing / WHQL for production).
- [ ] Add a Windows end-to-end install/load test on a Windows runner or lab
      machine.
- [ ] Verify the Linux package against the supported ALSA/PipeWire targets.
