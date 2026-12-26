#!/bin/bash
set -euo pipefail

cd "$(dirname "$0")/.."
root="$PWD"
lang="${1:-zh}"
case "$lang" in
    zh) features=(); display_name='像素重排'; identifier='com.pixelweave.app.zh' ;;
    en) features=(--features english); display_name='Pixel Weave'; identifier='com.pixelweave.app.en' ;;
    *) echo 'Usage: package-macos.sh [zh|en] [Rust macOS target]' >&2; exit 2 ;;
esac
host=$(rustc -vV | sed -n 's/^host: //p')
target="${2:-$host}"
case "$target" in
    aarch64-apple-darwin) arch=arm64 ;;
    x86_64-apple-darwin) arch=x86_64 ;;
    *) echo "Unsupported macOS target: $target" >&2; exit 2 ;;
esac
version=$(sed -n 's/^version = "\([^"]*\)"/\1/p' "$root/源码/Cargo.toml" | head -n 1)
export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-12.0}"
export CARGO_TARGET_DIR="$root/源码/target"
if [[ "$target" == "$host" ]]; then
    binary="$CARGO_TARGET_DIR/release/pixel-weave"
    cargo build --manifest-path "$root/源码/Cargo.toml" --release --locked ${features[@]+"${features[@]}"}
else
    binary="$CARGO_TARGET_DIR/$target/release/pixel-weave"
    cargo build --manifest-path "$root/源码/Cargo.toml" --release --locked --target "$target" ${features[@]+"${features[@]}"}
fi

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
app="$stage/$display_name.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$stage/icon.iconset" "$root/dist"
cp "$binary" "$app/Contents/MacOS/pixel-weave"
sips -s format png "$root/源码/assets/pixel-weave.ico" --out "$stage/icon.png" >/dev/null
for size in 16 32 128 256 512; do
    sips -z "$size" "$size" "$stage/icon.png" --out "$stage/icon.iconset/icon_${size}x${size}.png" >/dev/null
    double=$((size * 2))
    sips -z "$double" "$double" "$stage/icon.png" --out "$stage/icon.iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$stage/icon.iconset" -o "$app/Contents/Resources/pixel-weave.icns"
if [[ -n "${PIXEL_WEAVE_MISANS_FONT:-}" ]]; then
    cp "$root/源码/assets/MiSans-NOTICE.txt" "$app/Contents/Resources/MiSans-NOTICE.txt"
fi
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
    <key>CFBundleExecutable</key><string>pixel-weave</string>
    <key>CFBundleIdentifier</key><string>$identifier</string>
    <key>CFBundleName</key><string>$display_name</string>
    <key>CFBundleDisplayName</key><string>$display_name</string>
    <key>CFBundleIconFile</key><string>pixel-weave.icns</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$version</string>
    <key>CFBundleVersion</key><string>$version</string>
    <key>LSMinimumSystemVersion</key><string>$MACOSX_DEPLOYMENT_TARGET</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSHumanReadableCopyright</key><string>Uses MiSans by Xiaomi.</string>
</dict></plist>
PLIST
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
archive="$root/dist/pixel-weave-$version-macos-$arch-$lang.zip"
ditto -c -k --keepParent "$app" "$archive"
echo "$archive"
