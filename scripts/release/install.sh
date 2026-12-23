#!/bin/sh
# Installs Mesa @VERSION@ on a Linux machine, in ~/.local/bin of the person who runs it (ADR-0049):
#
#   curl -fsSL https://github.com/guillezorrilla/mesa/releases/latest/download/install.sh | sh
#
# It never runs sudo. It has the SHA-256 of each file of its own release, written in by
# scripts/release/publish.sh, and puts nothing in place that has another.
set -eu

stop() {
  echo "mesa: $*" >&2
  exit 1
}

main() {
  version='@VERSION@'
  releases=https://github.com/guillezorrilla/mesa/releases
  [ "$(uname -s)" = Linux ] || stop "this installs Mesa on Linux; for a Mac, download it from $releases"
  case $(uname -m) in
    x86_64 | amd64) arch=x86_64 want='@SHA256_X86_64@' ;;
    aarch64 | arm64) arch=aarch64 want='@SHA256_AARCH64@' ;;
    *) stop "there is no Mesa for $(uname -m)" ;;
  esac
  for tool in curl gzip sha256sum mktemp; do
    command -v "$tool" >/dev/null || stop "$tool is needed to install Mesa, and is not on this machine"
  done
  folder=${HOME:?}/.local/bin
  mesa=$folder/mesa
  [ ! -d "$mesa" ] || stop "$mesa is a folder"
  mkdir -p "$folder"
  # Beside its place, so that the last step is one rename.
  new=$(mktemp -d "$folder/.mesa-install.XXXXXX")
  trap 'rm -rf "$new"' EXIT
  trap 'exit 1' HUP INT TERM

  url=$releases/download/v$version/Mesa_${version}_linux_$arch.gz
  echo "mesa: downloading $url" >&2
  curl --proto '=https' --proto-redir '=https' -fsSL --retry 2 -o "$new/mesa.gz" "$url" ||
    stop "could not download $url; nothing was installed"
  got=$(sha256sum <"$new/mesa.gz" | cut -d ' ' -f 1)
  [ "$got" = "$want" ] ||
    stop "the file at $url is not the one this script was published with (SHA-256 $got, not $want); nothing was installed"
  gzip -dc "$new/mesa.gz" >"$new/mesa"
  chmod 755 "$new/mesa"
  said=$("$new/mesa" --version 2>&1) || said="nothing: $said"
  [ "$said" = "$version" ] ||
    stop "Mesa does not run on this machine; it needs glibc 2.35 or newer, as Ubuntu 22.04 has. It said $said"
  mv -f "$new/mesa" "$mesa"

  echo "Mesa $version is at $mesa."
  # A command SSH runs has the system's PATH alone.
  echo "For 'ssh <this machine> mesa' to find it, on a machine that is yours alone, run once:"
  echo "  sudo ln -s $mesa /usr/local/bin/mesa"
  echo "What else this machine needs: $mesa doctor"
}

# On the last line, so that a download cut short runs nothing.
main
