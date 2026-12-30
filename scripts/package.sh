#!/usr/bin/env bash
# Builds a package for others to download into dist/.
#   scripts/package.sh NAME TARGET...
# NAME is the end of the package's name, TARGET a Rust target. Two targets make one Mac program
# for both kinds of Mac. Needs cargo-about for the libraries' licences.
set -euo pipefail
cd "$(dirname "$0")/.."

name=$1
shift
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
package="cabindesign-$version-$name"
built=${CARGO_TARGET_DIR:-target}
out="dist/$package"
rm -rf "$out"
mkdir -p "$out"

export MACOSX_DEPLOYMENT_TARGET=11.0
# Keeps the folders of the computer that builds it out of the programs.
export RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$PWD=/cabindesign"
for target in "$@"; do
    cargo build --release --locked --target "$target" -p cabin-app -p cabin-tools
done
cargo about generate --locked --workspace --fail -c packaging/about.toml \
    packaging/about.hbs -o "$out/THIRD-PARTY-LICENSES.txt"
cp LICENSE README.md "$out/"

case $name in
macos*)
    app="$out/Cabindesign.app/Contents"
    mkdir -p "$app/MacOS"
    sed "s/VERSION/$version/" packaging/Info.plist > "$app/Info.plist"
    programs=() tools=()
    for target in "$@"; do
        programs+=("$built/$target/release/cabindesign")
        tools+=("$built/$target/release/cabin")
    done
    lipo -create -output "$app/MacOS/cabindesign" "${programs[@]}"
    lipo -create -output "$out/cabin" "${tools[@]}"
    # Signed by nobody in particular: a Mac with an Apple chip runs nothing unsigned.
    codesign --force --sign - "$out/cabin"
    codesign --force --sign - "$out/Cabindesign.app"
    (cd dist && ditto -c -k --keepParent "$package" "$package.zip")
    ;;
windows*)
    cp "$built/$1/release/cabindesign.exe" "$built/$1/release/cabin.exe" "$out/"
    (cd dist && 7z a -bso0 "$package.zip" "$package")
    ;;
*)
    cp "$built/$1/release/cabindesign" "$built/$1/release/cabin" "$out/"
    tar -C dist -czf "dist/$package.tar.gz" "$package"
    ;;
esac
rm -rf "$out"
ls -l dist
