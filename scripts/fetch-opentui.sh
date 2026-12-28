#!/usr/bin/env bash
set -euo pipefail

version="0.9.19"
if [ -n "${OPENTUI_TARGET:-}" ]; then
  target="$OPENTUI_TARGET"
else
  case "$(uname -s)" in
    Linux)
      case "$(uname -m)" in
        x86_64) target="linux-x64" ;;
        aarch64 | arm64) target="linux-arm64" ;;
        *) echo "unsupported Linux architecture: $(uname -m)" >&2; exit 1 ;;
      esac
      ;;
    Darwin)
      case "$(uname -m)" in
        x86_64) target="darwin-x64" ;;
        arm64) target="darwin-arm64" ;;
        *) echo "unsupported macOS architecture: $(uname -m)" >&2; exit 1 ;;
      esac
      ;;
    MINGW* | MSYS* | CYGWIN*)
      case "$(uname -m)" in
        x86_64 | amd64) target="windows-x64" ;;
        aarch64 | arm64) target="windows-arm64" ;;
        *) echo "unsupported Windows architecture: $(uname -m)" >&2; exit 1 ;;
      esac
      ;;
    *)
      echo "unsupported OS: $(uname -s). Download the archive manually from:" >&2
      echo "https://github.com/anomalyco/opentui/releases/tag/v${version}" >&2
      exit 1
      ;;
  esac
fi

archive="opentui-native-v${version}-${target}.zip"
mkdir -p vendor/opentui-native
tmpbase="${TMPDIR:-/tmp}"
tmpbase="${tmpbase%/}"
tmpdir="$(mktemp -d "${tmpbase}/biliterm-opentui.XXXXXX")"
trap 'rm -rf "$tmpdir"' EXIT
archive_path="${tmpdir}/${archive}"
echo "Downloading ${archive}..."
curl -L --fail "https://github.com/anomalyco/opentui/releases/download/v${version}/${archive}" -o "${archive_path}"

if command -v unzip >/dev/null 2>&1; then
  unzip -o "${archive_path}" -d vendor/opentui-native >/dev/null
elif command -v powershell.exe >/dev/null 2>&1 || command -v pwsh >/dev/null 2>&1; then
  shell="$(command -v powershell.exe || command -v pwsh)"
  archive_win="${archive_path}"
  dest_win="$PWD/vendor/opentui-native"
  if command -v cygpath >/dev/null 2>&1; then
    archive_win="$(cygpath -w "${archive_path}")"
    dest_win="$(cygpath -w "${dest_win}")"
  fi
  ARCHIVE="${archive_win}" DEST="${dest_win}" "${shell}" -NoProfile -NonInteractive -Command \
    'Expand-Archive -LiteralPath $env:ARCHIVE -DestinationPath $env:DEST -Force'
elif command -v python3 >/dev/null 2>&1; then
  python3 -c 'import sys, zipfile; zipfile.ZipFile(sys.argv[1]).extractall(sys.argv[2])' \
    "${archive_path}" vendor/opentui-native
elif command -v python >/dev/null 2>&1; then
  python -c 'import sys, zipfile; zipfile.ZipFile(sys.argv[1]).extractall(sys.argv[2])' \
    "${archive_path}" vendor/opentui-native
else
  echo "need unzip, PowerShell, or Python to extract ${archive}" >&2
  exit 1
fi
echo "OpenTUI native library extracted to vendor/opentui-native"
