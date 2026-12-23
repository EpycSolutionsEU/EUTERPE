#!/bin/bash
#
# Build the EUTERPE virtual audio device package for Linux.
#
# The Linux virtual device is a PipeWire configuration fragment (no compiled
# kernel module is required): it declares two null-audio nodes the sound server
# creates on the next restart. This script simply packages that fragment into
# the zip the release pipeline attaches to the GitHub release; the application
# downloads the zip, stores it in its application-support directory and copies
# the fragment into the PipeWire drop-in directory the user chose.
#
# Usage:
#   ./build.sh [--out <dir>]
#
#   --out <dir>    Output directory (default: <repo>/target/drivers/linux).
#
# The zip must contain the fragment at its root, because the installer resolves
# exactly `euterpe-virtual-audio.conf` inside the extracted directory.

set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd "${script_dir}/../.." && pwd)"

fragment="euterpe-virtual-audio.conf"
archive_name="euterpe-virtual-audio-linux.zip"
source_file="${script_dir}/${fragment}"

out_dir="${repo_root}/target/drivers/linux"

while [[ $# -gt 0 ]]; do
	case "$1" in
		--out) out_dir="$2"; shift 2 ;;
		*) echo "unknown argument: $1" >&2; exit 2 ;;
	esac
done

if [[ ! -f "${source_file}" ]]; then
	echo "missing fragment: ${source_file}" >&2
	exit 1
fi

mkdir -p "${out_dir}"
archive_path="${out_dir}/${archive_name}"
rm -f "${archive_path}"

# Store the fragment at the archive root; `-X` keeps the zip free of extra
# platform metadata so it is reproducible across machines.
(cd "${script_dir}" && zip -q -X "${archive_path}" "${fragment}")

echo "==> Wrote ${archive_path}"
