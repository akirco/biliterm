#!/usr/bin/env bash
set -euo pipefail

version="0.9.17"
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
  *)
    echo "unsupported OS: $(uname -s). Download the archive manually from:" >&2
    echo "https://github.com/anomalyco/opentui/releases/tag/v${version}" >&2
    exit 1
    ;;
esac

archive="opentui-native-v${version}-${target}.zip"
mkdir -p vendor/opentui-native
echo "Downloading ${archive}..."
curl -L --fail "https://github.com/anomalyco/opentui/releases/download/v${version}/${archive}" -o /tmp/${archive}
unzip -o /tmp/${archive} -d vendor/opentui-native >/dev/null
echo "OpenTUI native library extracted to vendor/opentui-native"
