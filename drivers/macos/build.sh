#!/bin/bash
#
# Build the EUTERPE virtual audio device bundle for macOS.
#
# Produces a real `EUTERPEVirtualAudioDevice.driver` bundle (a CoreAudio
# AudioServerPlugIn) and, unless --no-zip is given, a zip next to it that the
# release pipeline attaches to the GitHub release. The app downloads that zip,
# stores it in its application-support directory and installs the bundle into
# the HAL plug-in directory the user chose.
#
# Usage:
#   ./build.sh [--out <dir>] [--sign <identity>] [--no-zip]
#
#   --out <dir>    Output directory (default: <repo>/target/drivers/macos).
#   --sign <id>    Codesign identity. Defaults to "-" (ad-hoc). A shipping
#                  build MUST pass a Developer ID Application identity so
#                  CoreAudio loads the plug-in on a normal system.
#   --no-zip       Build the bundle only; skip the release zip.
#
# The script never fakes success: a failed compile or codesign stops it.

set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd "${script_dir}/../.." && pwd)"

bundle_name="EUTERPEVirtualAudioDevice.driver"
source_file="${script_dir}/EUTERPEVirtualAudioDevice.c"
plist_file="${script_dir}/Info.plist"

out_dir="${repo_root}/target/drivers/macos"
sign_identity="-"
make_zip=1

while [[ $# -gt 0 ]]; do
	case "$1" in
		--out) out_dir="$2"; shift 2 ;;
		--sign) sign_identity="$2"; shift 2 ;;
		--no-zip) make_zip=0; shift ;;
		*) echo "unknown argument: $1" >&2; exit 2 ;;
	esac
done

bundle_path="${out_dir}/${bundle_name}"
macos_dir="${bundle_path}/Contents/MacOS"
binary_path="${macos_dir}/EUTERPEVirtualAudioDevice"

echo "==> Building ${bundle_name}"
rm -rf "${bundle_path}"
mkdir -p "${macos_dir}"

# Compile the plug-in as a dynamic library. `-install_name` gives the load path
# the HAL uses; the visibility flag keeps the factory exported and everything
# else private.
clang -std=c11 -O2 -Wall -Wextra -Wno-unused-parameter \
	-fvisibility=hidden -install_name "@rpath/EUTERPEVirtualAudioDevice" \
	-dynamiclib \
	-framework CoreFoundation -framework CoreAudio \
	-o "${binary_path}" "${source_file}"

cp "${plist_file}" "${bundle_path}/Contents/Info.plist"

# Codesign the bundle. Ad-hoc (`-`) is enough for local development; a shipping
# build needs a Developer ID and notarisation, which the release pipeline does.
echo "==> Codesigning with identity: ${sign_identity}"
codesign --force --deep --sign "${sign_identity}" \
	--options runtime \
	"${bundle_path}"

echo "==> Verifying signature"
codesign --verify --verbose=2 "${bundle_path}"

if [[ "${make_zip}" -eq 1 ]]; then
	# The zip name is the release asset name the application looks for; the
	# bundle inside keeps its own name.
	zip_path="${out_dir}/EUTERPEVirtualAudioDevice-macos.driver.zip"
	rm -f "${zip_path}"
	(cd "${out_dir}" && zip -q -r -X "EUTERPEVirtualAudioDevice-macos.driver.zip" "${bundle_name}")
	echo "==> Wrote ${zip_path}"
fi

echo "==> Done: ${bundle_path}"
