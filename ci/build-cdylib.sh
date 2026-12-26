#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
#
# Build the nameparser-ffi cdylib and stage it for the Java module's per-platform classifier JARs.
#
#   ci/build-cdylib.sh               the host, plus every other platform the tools at hand can build
#   ci/build-cdylib.sh --host-only   the host only: all `mvn test` loads
#   ci/build-cdylib.sh --all         every platform or fail: a release must not miss a classifier JAR
#
#  - Always builds the HOST platform (plain cargo) into target/release/, which the Java tests load
#    via -Dnameparser.ffi.lib, and stages it as the host's classifier.
#  - When zig + cargo-zigbuild are available, ALSO cross-builds the other supported platforms
#    (incl. Apple Silicon) and stages each. Missing tools -> host-only (still a working classifier
#    JAR for the build platform, which on CI is the linux-x86_64 deploy target).
# Bootstraps rustup (and, best-effort, zig + cargo-zigbuild) so the pipeline runs on a plain agent.
# Each native is staged to bindings/java/native-staging/<classifier>/native/<classifier>/<lib>,
# which the pom packages as name-parser-rust-<version>-<classifier>.jar (see bindings/java/pom.xml).
set -euo pipefail

mode=best-effort
case "${1:-}" in
  '') ;;
  --host-only) mode=host-only ;;
  --all) mode=all ;;
  *) echo "usage: $0 [--host-only | --all]" >&2; exit 2 ;;
esac

STAGE="bindings/java/native-staging"
# rust-target-triple : os-maven-plugin classifier : cdylib filename
TARGETS=(
  "x86_64-unknown-linux-gnu:linux-x86_64:libnameparser_ffi.so"
  "aarch64-unknown-linux-gnu:linux-aarch_64:libnameparser_ffi.so"
  "x86_64-apple-darwin:osx-x86_64:libnameparser_ffi.dylib"
  "aarch64-apple-darwin:osx-aarch_64:libnameparser_ffi.dylib"
  "x86_64-pc-windows-gnu:windows-x86_64:nameparser_ffi.dll"
)

# ---- rustup ----
if ! command -v cargo >/dev/null 2>&1 && [ ! -x "$HOME/.cargo/bin/cargo" ]; then
  echo "[build-cdylib] installing rustup (stable, minimal profile)…"
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
    | sh -s -- -y --default-toolchain stable --profile minimal --no-modify-path
fi
# shellcheck disable=SC1091
. "$HOME/.cargo/env"
cargo --version

# ---- host build: for the Java tests (-Dnameparser.ffi.lib -> target/release) and always staged ----
cargo build --locked --release -p nameparser-ffi
HOST_TRIPLE="$(rustc -vV | awk '/^host:/{print $2}')"

# ---- zig + cargo-zigbuild for cross-compilation (best-effort; host-only if unavailable) ----
# Both come as prebuilt wheels from PyPI, a matter of seconds, where `cargo install cargo-zigbuild`
# compiles for a minute or two. Without a usable python3: zig as the self-contained tarball it ships
# as, which works on a plain Linux CI agent that has neither brew nor a system zig, and
# cargo-zigbuild from source. Override the pinned zig version with ZIG_VERSION if needed.
zig_from_pypi() {
  local ver="${ZIG_VERSION:-0.13.0}"
  local dir="$HOME/.local/nameparser-zigbuild-$ver"
  if [ ! -x "$dir/bin/cargo-zigbuild" ]; then
    echo "[build-cdylib] installing zig $ver and cargo-zigbuild from PyPI…"
    { python3 -m venv --clear "$dir" && "$dir/bin/pip" install -q --disable-pip-version-check \
        "ziglang==$ver" cargo-zigbuild; } >/dev/null 2>&1 || { rm -rf "$dir"; return 1; }
  fi
  # cargo-zigbuild finds the `ziglang` module through the python3 on the PATH
  export PATH="$dir/bin:$PATH"
}
ensure_zig() {
  command -v zig >/dev/null 2>&1 && return 0
  local os arch ver="${ZIG_VERSION:-0.13.0}"
  case "$(uname -s)" in Linux) os=linux ;; Darwin) os=macos ;; *) return 1 ;; esac
  case "$(uname -m)" in x86_64|amd64) arch=x86_64 ;; arm64|aarch64) arch=aarch64 ;; *) return 1 ;; esac
  if [ "$os" = macos ] && command -v brew >/dev/null 2>&1 && brew install zig >/dev/null 2>&1; then return 0; fi
  local dir="$HOME/.local/zig-$ver"
  if [ ! -x "$dir/zig" ]; then
    echo "[build-cdylib] downloading zig $ver ($os-$arch)…"
    mkdir -p "$dir"
    curl -fsSL "https://ziglang.org/download/$ver/zig-$os-$arch-$ver.tar.xz" | tar -xJ -C "$dir" --strip-components=1 || return 1
  fi
  export PATH="$dir:$PATH"
  command -v zig >/dev/null 2>&1
}
have_zigbuild() { cargo zigbuild --help >/dev/null 2>&1; }
HAVE_ZIG=0
if [ "$mode" != host-only ]; then
  if { command -v zig >/dev/null 2>&1 && have_zigbuild; } || zig_from_pypi \
     || { ensure_zig && { have_zigbuild || cargo install cargo-zigbuild; }; }; then HAVE_ZIG=1; fi
  [ "$HAVE_ZIG" = 1 ] && echo "[build-cdylib] zig cross-compilation available" \
                      || echo "[build-cdylib] no zig/cargo-zigbuild — building host platform only"
fi

# ---- cross-build: all platforms in one cargo call, which runs them in parallel ----
if [ "$HAVE_ZIG" = 1 ]; then
  cross=()
  for entry in "${TARGETS[@]}"; do
    triple="${entry%%:*}"
    [ "$triple" = "$HOST_TRIPLE" ] && continue
    cross+=("$triple")
    rm -f "target/$triple/release/${entry##*:}"   # never stage what an earlier run left behind
  done
  rustup target add "${cross[@]}" >/dev/null 2>&1 || true
  echo "[build-cdylib] cross-building ${cross[*]}…"
  # --keep-going: one platform that fails must not take the others down with it
  cargo zigbuild --locked --release --keep-going -p nameparser-ffi "${cross[@]/#/--target=}" \
    || echo "[build-cdylib] WARN: not every platform was built, see above"
fi

# ---- stage each platform ----
rm -rf "$STAGE"
missing=()
for entry in "${TARGETS[@]}"; do
  triple="${entry%%:*}"; rest="${entry#*:}"; cls="${rest%%:*}"; lib="${rest##*:}"
  if [ "$triple" = "$HOST_TRIPLE" ]; then
    src="target/release/$lib"
  else
    src="target/$triple/release/$lib"
  fi
  if [ -f "$src" ] && { [ "$triple" = "$HOST_TRIPLE" ] || [ "$HAVE_ZIG" = 1 ]; }; then
    dest="$STAGE/$cls/native/$cls"
    mkdir -p "$dest"
    cp "$src" "$dest/$lib"
  else
    missing+=("$cls")
  fi
done
echo "[build-cdylib] staged platforms:"; ls -1 "$STAGE" 2>/dev/null | sed 's/^/  /' || echo "  (none)"
if [ "$mode" = all ] && [ "${#missing[@]}" -gt 0 ]; then
  echo "[build-cdylib] ERROR: --all, but these platforms are missing: ${missing[*]}" >&2
  exit 1
fi
