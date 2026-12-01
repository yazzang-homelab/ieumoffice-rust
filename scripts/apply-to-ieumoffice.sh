#!/usr/bin/env bash
set -euo pipefail

if [[ $# -lt 1 ]]; then
  echo "Usage: $0 <path-to-ieumoffice>"
  exit 1
fi

IEUM_DIR="$(cd "$1" && pwd)"
REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

if [[ ! -d "$IEUM_DIR/packages/docx-engine/src" ]]; then
  echo "Error: $IEUM_DIR does not look like an ieumoffice checkout."
  exit 1
fi

mkdir -p "$IEUM_DIR/.fast/lib"

build_and_install() {
  local crate_dir="$1"
  local lib_name="$2"
  echo "==> Building $crate_dir"
  cargo build --release --manifest-path "$REPO_DIR/ports/$crate_dir/Cargo.toml"

  local target_dir="$REPO_DIR/ports/$crate_dir/target/release"
  local src_bin=""
  if [[ -f "$target_dir/lib${lib_name}.so" ]]; then
    src_bin="$target_dir/lib${lib_name}.so"
  elif [[ -f "$target_dir/lib${lib_name}.dylib" ]]; then
    src_bin="$target_dir/lib${lib_name}.dylib"
  elif [[ -f "$target_dir/${lib_name}.dll" ]]; then
    src_bin="$target_dir/${lib_name}.dll"
  else
    echo "Error: compiled binary for $lib_name not found in $target_dir"
    exit 1
  fi

  cp -f "$src_bin" "$IEUM_DIR/.fast/lib/${lib_name}.node"
  echo "    Installed $IEUM_DIR/.fast/lib/${lib_name}.node"
}

build_and_install "align-units" "fa_packages_docx_engine_src_compare_alignunits"
build_and_install "paragraph-chunks" "fa_packages_docx_engine_src_compare_paragraphchunks"
build_and_install "bind-unbound-prefixes" "fa_packages_docx_engine_src_xml_namespaces_bindunboundprefixes"

if [[ -d "$IEUM_DIR/apps" && ! -e "$IEUM_DIR/apps/.fast" ]]; then
  ln -sfn ../.fast "$IEUM_DIR/apps/.fast"
  echo "==> Linked $IEUM_DIR/apps/.fast -> ../.fast for Electron bundles"
fi

echo ""
echo "Done! Compiled .node addons are in $IEUM_DIR/.fast/lib/."
echo "If fast-anything shims are not yet appended to compare.ts / xml-namespaces.ts,"
echo "enable them via fast-anything (with NODE_OPTIONS pointing to scripts/ts-resolve-register.mjs):"
echo "  fast-anything enable packages.docx-engine.src.compare.alignUnits"
echo "  fast-anything enable packages.docx-engine.src.compare.paragraphChunks"
echo "  fast-anything enable packages.docx-engine.src.xml-namespaces.bindUnboundPrefixes"
