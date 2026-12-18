# EUTERPE virtual audio device - Windows installer.
#
# Installs the EUTERPE virtual audio device (a root-enumerated PortCls/WaveRT
# driver) on the local machine. The EUTERPE desktop application downloads the
# surrounding package from the GitHub release, extracts it into its
# application-support directory and runs exactly this script with administrator
# rights (see euterpe-core::virtual_device::platform::install).
#
# The script never reports success it did not achieve: any failing step throws
# and therefore terminates with a non-zero exit code, which the application
# surfaces verbatim to the user.
#
# The device is installed for the whole machine; there is no per-user scope for
# a Windows audio driver.

#Requires -RunAsAdministrator
[CmdletBinding()]
param()

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

# Everything the installer needs lives next to this script: the INF, the driver
# binary, the catalog and (when the build staged it) devcon.exe.
$packageDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$infPath = Join-Path $packageDir 'EUTERPEVirtualAudioDevice.inf'
$devconPath = Join-Path $packageDir 'devcon.exe'

# Hardware id declared by the INF (root-enumerated device).
$hardwareId = 'root\EUTERPEVirtualAudioDevice'
# Instance ids of an already installed device (used to detect a re-install).
$instancePattern = 'ROOT\EUTERPEVIRTUALAUDIODEVICE*'

if (-not (Test-Path -LiteralPath $infPath)) {
    throw "Driver INF not found: $infPath"
}

Write-Output "==> Staging driver package: $infPath"
# Stage the package into the Windows driver store so the files are owned by the
# system and pick up the signed catalog.
& pnputil.exe /add-driver "$infPath"
if ($LASTEXITCODE -ne 0) {
    throw "pnputil /add-driver failed with exit code $LASTEXITCODE."
}

$existing = @(Get-PnpDevice -InstanceId $instancePattern -ErrorAction SilentlyContinue)
if ($existing.Count -gt 0) {
    # The device node already exists: the staged package above is the update.
    # Ask the Plug and Play manager to rebind the device to the new driver.
    Write-Output "==> Refreshing existing device node"
    & pnputil.exe /add-driver "$infPath" /install
    if ($LASTEXITCODE -ne 0) {
        throw "pnputil /install failed with exit code $LASTEXITCODE."
    }
} else {
    # No device node yet: create the root-enumerated device. devcon ships inside
    # the package because PnP offers no built-in way to create a root device
    # node from a script.
    if (-not (Test-Path -LiteralPath $devconPath)) {
        throw "devcon.exe is missing from the driver package; cannot create the virtual device node."
    }
    Write-Output "==> Creating virtual device node ($hardwareId)"
    & "$devconPath" install "$infPath" "$hardwareId"
    if ($LASTEXITCODE -ne 0) {
        throw "devcon install failed with exit code $LASTEXITCODE."
    }
}

# Confirm the operating system actually enumerated the device; a driver that
# did not bind must never be reported as installed.
$installed = @(Get-PnpDevice -InstanceId $instancePattern -Status OK -ErrorAction SilentlyContinue)
if ($installed.Count -eq 0) {
    throw "The EUTERPE virtual audio device was copied but not enumerated by the operating system."
}

Write-Output "EUTERPE virtual audio device installed."
foreach ($device in $installed) {
    Write-Output ("  {0}  [{1}]" -f $device.FriendlyName, $device.Status)
}
