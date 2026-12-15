#!/usr/bin/env bash
set -euo pipefail

TARGET="${1:-}"
APP_NAME="MomoLand.app"
BIN_NAME="neko-island"

if [[ -n "$TARGET" ]]; then
  cargo build --release --target "$TARGET"
  OUT_DIR="target/${TARGET}/release"
else
  cargo build --release
  OUT_DIR="target/release"
fi

BIN_PATH="${OUT_DIR}/${BIN_NAME}"
APP_DIR="${OUT_DIR}/${APP_NAME}"

rm -rf "${APP_DIR}"
mkdir -p "${APP_DIR}/Contents/MacOS" "${APP_DIR}/Contents/Resources"

cp "${BIN_PATH}" "${APP_DIR}/Contents/MacOS/${BIN_NAME}"
chmod +x "${APP_DIR}/Contents/MacOS/${BIN_NAME}"

cat > "${APP_DIR}/Contents/Info.plist" <<'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleDisplayName</key>
    <string>MomoLand</string>
    <key>CFBundleExecutable</key>
    <string>neko-island</string>
    <key>CFBundleIdentifier</key>
    <string>dev.momoland.app</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>MomoLand</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>0.1.0</string>
    <key>CFBundleVersion</key>
    <string>1</string>
    <key>LSMinimumSystemVersion</key>
    <string>12.0</string>
    <key>LSUIElement</key>
    <true/>
    <key>NSHighResolutionCapable</key>
    <true/>
</dict>
</plist>
EOF

# Ad-hoc sign so macOS allows local launch without Gatekeeper corruption warnings
if command -v codesign >/dev/null 2>&1; then
  codesign --force --deep --sign - "${APP_DIR}" || true
fi

echo "Bundled: ${APP_DIR}"
