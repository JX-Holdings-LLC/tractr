#!/usr/bin/env bash
# Regenerates THIRD-PARTY.txt and THIRD-PARTY-web.txt: the license notices for the Rust crates in farm-player, the fonts
# and the plugin sandbox guest it embeds, and farm-player's own licenses.
# Every player template ships the matching notice file, and Export Game copies it to
# licenses/THIRD-PARTY.txt in each exported game (docs/dev/EXPORT-INTERNALS.md). The editor ships it too, as
# licenses/THIRD-PARTY-rust.txt: farm-ffi is built from crates inside farm-player's graph.
#
# Needs cargo-about (cargo install cargo-about --locked --features cli).
# Run it after changing farm-player or farm-wasm dependencies and commit both files.
#
#   tools/player-licenses/generate.sh           # rewrite both notice files
#   tools/player-licenses/generate.sh --check   # fail if either notice file is out of date (CI)
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../.." && pwd)"

if ! command -v cargo-about >/dev/null 2>&1; then
  echo "cargo-about is not installed: cargo install cargo-about --locked --features cli" >&2
  exit 1
fi

generated="$(mktemp)"
trap 'rm -f "$generated"' EXIT

for target in desktop web; do
  output="$here/THIRD-PARTY.txt"
  manifest="$root/crates/farm-player/Cargo.toml"
  config="$here/about.toml"
  if [[ "$target" == web ]]; then
    output="$here/THIRD-PARTY-web.txt"
    manifest="$root/crates/farm-wasm/Cargo.toml"
    config="$here/about-web.toml"
  fi

  cargo about generate \
    --locked \
    --fail \
    --manifest-path "$manifest" \
    --config "$config" \
    --output-file "$generated" \
    "$here/about.hbs"

  # Fonts embedded by farm-render and farm-ui (not crates, so cargo-about doesn't see them).
  {
    printf '%s\n' "--------------------------------------------------------------------------------"
    printf '%s\n\n' "SIL Open Font License 1.1 (OFL-1.1)"
    printf '%s\n' "Used by:"
    printf '%s\n\n' "- Inter 3.19 (Regular, Bold), embedded by farm-render"
    cat "$root/assets/fonts/OFL.txt"
    printf '\n%s\n' "--------------------------------------------------------------------------------"
    printf '%s\n\n' "SIL Open Font License 1.1 (OFL-1.1)"
    printf '%s\n' "Used by:"
    printf '%s\n\n' "- Atkinson Hyperlegible (Regular, Bold), embedded by farm-render (the Readable font setting)"
    cat "$root/assets/fonts/OFL-AtkinsonHyperlegible.txt"
    printf '\n%s\n' "--------------------------------------------------------------------------------"
    printf '%s\n\n' "SIL Open Font License 1.1 (OFL-1.1)"
    printf '%s\n' "Used by:"
    printf '%s\n\n' "- Lilita One (Regular), embedded by farm-ui (the built-in game look's headings)"
    cat "$root/assets/fonts/OFL-LilitaOne.txt"
    printf '\n%s\n' "--------------------------------------------------------------------------------"
    printf '%s\n\n' "SIL Open Font License 1.1 (OFL-1.1)"
    printf '%s\n' "Used by:"
    printf '%s\n\n' "- Sniglet (Regular), embedded by farm-ui (the built-in game look's body text)"
    cat "$root/assets/fonts/OFL-Sniglet.txt"
  } >> "$generated"

  # The plugin sandbox guest (crates/farm-plugins/guest/farm_plugin_guest.wasm), which farm-plugins
  # embeds with include_bytes!. Its crate is outside the workspace and its C code is not a crate, so
  # cargo-about doesn't see it. Keep these files in step with crates/farm-plugin-guest/Cargo.lock
  # (rquickjs-sys = quickjs-ng) and the wasi-sdk version in tools/plugin-guest/build.sh.
  guest_notice() {
    printf '\n%s\n' "--------------------------------------------------------------------------------"
    printf '%s\n\n' "$1"
    printf '%s\n' "Used by:"
    printf '%s\n\n' "- $2"
    cat "$here/plugin-guest/$3"
  }
  {
    guest_notice "MIT License (MIT)" "quickjs-ng 0.16.2 (QuickJS), compiled into the plugin sandbox" quickjs-ng.txt
    guest_notice "MIT License (MIT)" "rquickjs-sys 0.14.0, compiled into the plugin sandbox" rquickjs.txt
    guest_notice "MIT License (MIT)" "wasi-libc (wasi-sdk 24.0), linked into the plugin sandbox" wasi-libc.txt
    guest_notice "MIT License (MIT)" "musl, through wasi-libc" musl.txt
    guest_notice "BSD 2-Clause \"Simplified\" License (BSD-2-Clause)" "cloudlibc, through wasi-libc" cloudlibc.txt
  } >> "$generated"

  # The player itself: Tractr's own crates (the workspace license, ../../LICENSE; the plugin guest is MIT, ../../LICENSE-MIT).
  {
    printf '\n%s\n' "--------------------------------------------------------------------------------"
    printf '%s\n\n' "Business Source License 1.1 (BUSL-1.1)"
    printf '%s\n' "Used by:"
    printf '%s\n\n' "- farm-player and the Tractr engine crates"
    cat "$root/LICENSE"
    printf '\n%s\n' "--------------------------------------------------------------------------------"
    printf '%s\n\n' "MIT License (MIT)"
    printf '%s\n' "Used by:"
    printf '%s\n\n' "- the plugin sandbox guest (farm-plugin-guest and its metering), compiled into farm-plugins"
    cat "$root/LICENSE-MIT"
  } >> "$generated"

  # Stable line endings and no trailing spaces, whatever the crates packaged.
  sed -e 's/\r$//' -e 's/[[:space:]]*$//' "$generated" | cat -s > "$generated.clean"
  mv "$generated.clean" "$generated"

  if [[ "${1:-}" == "--check" ]]; then
    if ! diff -u "$output" "$generated"; then
      echo "$output is out of date; run tools/player-licenses/generate.sh" >&2
      exit 1
    fi
    echo "$output is up to date."
  else
    cp "$generated" "$output"
    echo "Wrote $output"
  fi
done
