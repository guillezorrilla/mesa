#!/bin/sh
# Writes ~/.local/bin/mesa, a shim that runs this checkout's release build of the Rust mesa
# (cargo build --release --manifest-path rust/mesa-cli/Cargo.toml). Development only (ADR-0035).
set -eu
cd "$(dirname "$0")/.."
mesa="$PWD/rust/target/release/mesa"
[ -x "$mesa" ] || { echo "no $mesa: cargo build --release --manifest-path rust/mesa-cli/Cargo.toml" >&2; exit 1; }
bin="$HOME/.local/bin"
mkdir -p "$bin"
printf '#!/bin/sh\nexec "%s" "$@"\n' "$mesa" >"$bin/mesa"
chmod +x "$bin/mesa"
echo "linked $bin/mesa -> $mesa"
case ":$PATH:" in
*":$bin:"*) ;;
*) echo "warning: $bin is not on PATH; add it in your shell profile" ;;
esac
