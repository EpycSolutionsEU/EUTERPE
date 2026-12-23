# EUTERPE virtual audio device - Windows build and packaging.
#
# Builds the WDM/PortCls driver with MSBuild, creates the driver catalog with
# Inf2Cat, signs it when a certificate is supplied, stages the package together
# with the installer and packages it into the zip the release pipeline attaches
# to the GitHub release. The application downloads that zip, stores it in its
# application-support directory and runs `install.ps1` from the extracted
# `EUTERPEVirtualAudioDevice` folder with administrator rights (see
# euterpe-core::virtual_device::platform::install).
#
# Usage:
#   pwsh drivers/windows/build.ps1 [-Out <dir>] [-Configuration Release]
#                                 [-Certificate <pfx>] [-CertificatePassword <pwd>]
#
#   -Out                  Output directory (default: <repo>\target\drivers\windows).
#   -Configuration        Build configuration, Debug or Release (default: Release).
#   -Certificate          Path to a PFX used to sign the catalog. Without it the
#                         package is left unsigned and only loadable on a machine
#                         with test signing enabled.
#   -CertificatePassword  Password of the PFX.
#
# The script never fakes success: a failing compile, catalog creation or signing
# throws and terminates with a non-zero exit code.

[CmdletBinding()]
param(
    [string] $Out = '',
    [ValidateSet('Debug', 'Release')]
    [string] $Configuration = 'Release',
    [string] $Certificate = '',
    [string] $CertificatePassword = ''
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$repoRoot = (Resolve-Path (Join-Path $scriptDir '..\..')).Path

if (-not $Out) {
    $Out = Join-Path $repoRoot 'target\drivers\windows'
}
$Out = [System.IO.Path]::GetFullPath($Out)

$srcDir = Join-Path $scriptDir 'src'
$project = Join-Path $srcDir 'EUTERPEVirtualAudioDevice.vcxproj'

$packageName = 'EUTERPEVirtualAudioDevice'
$infName = 'EUTERPEVirtualAudioDevice.inf'
$sysName = 'EUTERPEVirtualAudioDevice.sys'
$catName = 'EUTERPEVirtualAudioDevice.cat'
$zipName = 'EUTERPEVirtualAudioDevice-windows.zip'
$installScript = Join-Path $scriptDir (Join-Path $packageName 'install.ps1')

$kitsRoot = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10'

function Write-Step([string] $Message) {
    Write-Host "==> $Message"
}

# Find the newest file named $Name anywhere below $Root.
function Find-UnderRoot([string] $Root, [string] $Name) {
    if (-not $Root -or -not (Test-Path -LiteralPath $Root)) {
        return $null
    }
    $hit = Get-ChildItem -LiteralPath $Root -Filter $Name -Recurse -File -ErrorAction SilentlyContinue |
        Sort-Object -Property FullName -Descending |
        Select-Object -First 1
    if ($hit) {
        return $hit.FullName
    }
    return $null
}

function Find-MSBuild {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (Test-Path -LiteralPath $vswhere) {
        $found = & $vswhere -latest -products * -requires Microsoft.Component.MSBuild `
            -find 'MSBuild\**\Bin\MSBuild.exe' 2>$null | Select-Object -First 1
        if ($found -and (Test-Path -LiteralPath $found)) {
            return $found
        }
    }
    $command = Get-Command msbuild.exe -ErrorAction SilentlyContinue
    if ($command) {
        return $command.Source
    }
    return $null
}

# -----------------------------------------------------------------------------
# 1. Compile
# -----------------------------------------------------------------------------
Write-Step "Building $packageName ($Configuration|x64)"

$msbuild = Find-MSBuild
if (-not $msbuild) {
    throw 'MSBuild was not found. Install Visual Studio with the "Desktop development with C++" workload and the Windows Driver Kit.'
}
Write-Step "MSBuild: $msbuild"

& $msbuild $project "/p:Configuration=$Configuration" '/p:Platform=x64' /m /nologo /v:minimal
if ($LASTEXITCODE -ne 0) {
    throw "MSBuild failed with exit code $LASTEXITCODE."
}

$sysPath = Join-Path $srcDir (Join-Path 'build\x64' (Join-Path $Configuration $sysName))
if (-not (Test-Path -LiteralPath $sysPath)) {
    $sysPath = Find-UnderRoot (Join-Path $srcDir 'build') $sysName
}
if (-not $sysPath) {
    throw "The driver binary $sysName was not produced by the build."
}
Write-Step "Driver binary: $sysPath"

# -----------------------------------------------------------------------------
# 2. Stage the driver package
# -----------------------------------------------------------------------------
if (-not (Test-Path -LiteralPath $Out)) {
    New-Item -ItemType Directory -Path $Out -Force | Out-Null
}
$stage = Join-Path $Out $packageName
if (Test-Path -LiteralPath $stage) {
    Remove-Item -LiteralPath $stage -Recurse -Force
}
New-Item -ItemType Directory -Path $stage -Force | Out-Null

Copy-Item -LiteralPath $sysPath -Destination (Join-Path $stage $sysName) -Force
Copy-Item -LiteralPath (Join-Path $srcDir $infName) -Destination (Join-Path $stage $infName) -Force

if (-not (Test-Path -LiteralPath $installScript)) {
    throw "The installer script is missing: $installScript"
}
Copy-Item -LiteralPath $installScript -Destination (Join-Path $stage 'install.ps1') -Force

# devcon.exe creates the root-enumerated device node; the installer cannot do it
# with pnputil alone, so it must travel inside the package.
$devcon = Find-UnderRoot (Join-Path $kitsRoot 'Tools') 'devcon.exe'
if (-not $devcon) {
    throw 'devcon.exe was not found in the Windows Driver Kit (Windows Kits\10\Tools); the installer needs it to create the device node.'
}
Copy-Item -LiteralPath $devcon -Destination (Join-Path $stage 'devcon.exe') -Force
Write-Step "Staged driver package: $stage"

# -----------------------------------------------------------------------------
# 3. Create and sign the catalog
# -----------------------------------------------------------------------------
$inf2cat = Find-UnderRoot (Join-Path $kitsRoot 'bin') 'Inf2Cat.exe'
if (-not $inf2cat) {
    throw 'Inf2Cat.exe was not found in the Windows Driver Kit (Windows Kits\10\bin).'
}
Write-Step "Inf2Cat: $inf2cat"
& $inf2cat "/driver:$stage" '/os:10_X64' /verbose
if ($LASTEXITCODE -ne 0) {
    throw "Inf2Cat failed with exit code $LASTEXITCODE."
}

$catPath = Join-Path $stage $catName
if (-not (Test-Path -LiteralPath $catPath)) {
    throw "Inf2Cat did not produce $catName."
}

if ($Certificate) {
    $signTool = Find-UnderRoot (Join-Path $kitsRoot 'bin') 'signtool.exe'
    if (-not $signTool) {
        throw 'signtool.exe was not found in the Windows Driver Kit (Windows Kits\10\bin).'
    }
    $signArgs = @('sign', '/fd', 'sha256', '/f', $Certificate,
        '/tr', 'http://timestamp.digicert.com', '/td', 'sha256')
    if ($CertificatePassword) {
        $signArgs += @('/p', $CertificatePassword)
    }
    $signArgs += $catPath
    Write-Step "Signing $catName"
    & $signTool @signArgs
    if ($LASTEXITCODE -ne 0) {
        throw "signtool failed with exit code $LASTEXITCODE."
    }
}
else {
    Write-Warning "No -Certificate supplied: $catName is unsigned. Windows loads such a package only with test signing enabled or after it has been trusted-signed by Microsoft."
}

# -----------------------------------------------------------------------------
# 4. Package
# -----------------------------------------------------------------------------
$zip = Join-Path $Out $zipName
if (Test-Path -LiteralPath $zip) {
    Remove-Item -LiteralPath $zip -Force
}
Compress-Archive -Path $stage -DestinationPath $zip -Force
Write-Step "Wrote $zip"

# The application resolves `EUTERPEVirtualAudioDevice/install.ps1` inside the
# extracted archive; a package that does not contain it is unusable.
Add-Type -AssemblyName System.IO.Compression.FileSystem
$archive = [System.IO.Compression.ZipFile]::OpenRead($zip)
try {
    $entry = $archive.GetEntry("$packageName/install.ps1")
    if (-not $entry) {
        throw "The archive does not contain $packageName/install.ps1; the application could not install it."
    }
}
finally {
    $archive.Dispose()
}

Write-Step "Done: $zip"
