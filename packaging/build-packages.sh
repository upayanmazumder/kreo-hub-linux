#!/usr/bin/env bash
# Builds the release files in dist-out/. Usage: build-packages.sh <version>
# The files are the binary tarball, the deb and rpm packages, the source tarball,
# kreo-hub-helper.exe and SHA256SUMS. Only x86_64 is supported.
set -euo pipefail

version=${1:?usage: build-packages.sh <version>}
arch=x86_64

cd "$(dirname "$0")/.."
out=dist-out
rm -rf stage "$out"
mkdir -p "$out"

make install DESTDIR="$PWD/stage" PREFIX=/usr

tarball="kreo-hub-linux-$version-$arch-linux.tar.zst"
tar --sort=name --owner=0 --group=0 --numeric-owner -C stage -cf - . | zstd -19 -T0 -o "$out/$tarball"

git archive --format=tar.gz --prefix="kreo-hub-linux-$version/" -o "$out/kreo-hub-linux-$version.tar.gz" HEAD
cp target/helper/kreo-hub-helper.exe "$out/"

command -v nfpm >/dev/null || { echo "nfpm is missing. Run packaging/install-nfpm.sh." >&2; exit 1; }
export NFPM_VERSION="$version"
nfpm package --config packaging/nfpm.yaml --packager deb --target "$out/"
nfpm package --config packaging/nfpm.yaml --packager rpm --target "$out/"

(cd "$out" && sha256sum -- * > SHA256SUMS)
ls -l "$out"
