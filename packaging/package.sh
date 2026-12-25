#!/usr/bin/env bash
# Builds the release and packs it with its licences into dist/.
# On macOS, SIGN_IDENTITY holds the name of a "Developer ID Application" certificate. Without it
# the programs get an ad-hoc signature, and macOS warns when somebody opens a downloaded copy.
set -euo pipefail
cd "$(dirname "$0")/.."

name=$(sed -n 's/^name = "\(.*\)"/\1/p' Cargo.toml | head -1)
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
target=$(rustc -vV | sed -n 's/^host: //p')
folder="$name-$version-$target"
info_plist=packaging/macos/Info.plist
features=()
if [ -f "$info_plist" ]; then
    features=(--features gui)
fi

sign() {
    if [ -n "${SIGN_IDENTITY:-}" ]; then
        codesign --force --options runtime --timestamp --sign "$SIGN_IDENTITY" "$1"
    else
        codesign --force --sign - "$1"
    fi
    codesign --verify --strict --verbose=2 "$1"
}

make_app() {
    local contents="dist/$folder/$name.app/Contents"
    mkdir -p "$contents/MacOS" "$contents/Resources"
    sed "s/@VERSION@/$version/g" "$info_plist" > "$contents/Info.plist"
    cp packaging/macos/icon.icns "$contents/Resources/icon.icns"
    cp THIRD_PARTY_LICENSES.txt LICENSE "$contents/Resources/"
    cp "$binary" "$contents/MacOS/$name"
}

# Paths of this computer must not end up in the program.
cargo_home="${CARGO_HOME:-$HOME/.cargo}"
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$cargo_home=/cargo"$'\x1f'"--remap-path-prefix=$PWD=/source"
c_paths="-ffile-prefix-map=$cargo_home=/cargo -ffile-prefix-map=$PWD=/source"
export CFLAGS="${CFLAGS:-} $c_paths" CXXFLAGS="${CXXFLAGS:-} $c_paths"

cargo build --release --locked ${features[@]+"${features[@]}"}
binary="${CARGO_TARGET_DIR:-target}/release/$name"
fail_if_found() {
    if grep -aq "$1" "$2" "$binary"; then
        echo "error: the program contains a path of this computer: $2" >&2
        exit 1
    fi
}
fail_if_found -F "$cargo_home/"
fail_if_found -F "$PWD/"
# A short home such as /root is also a part of harmless names, so it must stand at the start of a path.
fail_if_found -E "(^|[^[:alnum:]_.-])$(printf %s "$HOME" | sed 's/[.+]/\\&/g')/"

rm -rf "dist/$folder"
mkdir -p "dist/$folder/assets/logo" "dist/$folder/docs"
cp "$binary" LICENSE THIRD_PARTY_LICENSES.txt SECURITY.md README.md README.en.md CHANGELOG.md "dist/$folder/"
# The pictures of the README.
cp assets/logo/logo.svg "dist/$folder/assets/logo/"
cp docs/*.png "dist/$folder/docs/"

if [ "$(uname)" = Darwin ]; then
    sign "dist/$folder/$name"
    if [ -f "$info_plist" ]; then
        make_app
        plutil -lint "dist/$folder/$name.app/Contents/Info.plist"
        sign "dist/$folder/$name.app"
    fi
    archive="$folder.zip"
    rm -f "dist/$archive"
    ditto -c -k --keepParent "dist/$folder" "dist/$archive"
else
    share="dist/$folder/share"
    install -Dm644 "packaging/linux/$name.desktop" "$share/applications/$name.desktop"
    install -Dm644 assets/logo/logo.svg "$share/icons/hicolor/scalable/apps/$name.svg"
    archive="$folder.tar.gz"
    tar -C dist -czf "dist/$archive" "$folder"
fi
"dist/$folder/$name" --version
echo "dist/$archive"
