#!/bin/bash
# What the cloud box has installed (tools/cloud-box). Every tool the box needs
# is one step here; to add one, add a line and run `tools/cloud-box provision`.
#
# Runs as root on the box from /work/provision, which holds a copy of this
# file, mise.toml and web-tests/{package.json,pnpm-lock.yaml}. Every step can
# run again on a box that already has it.
#
# The versions beside the compiler come from mise.toml (trunk, node, pnpm,
# cargo-deny, wgsl-analyzer). trunk fetches wasm-bindgen at the version of
# Cargo.lock and wasm-opt into its own cache on the first web build.
set -euo pipefail

RUST_VERSION=1.95.0     # the local toolchain; a newer clippy lints differently
SCCACHE_VERSION=0.19.0
JULIA_VERSION=1.13.4    # the flow simulation (tools/flow-sim)
U=admin                 # the login of the Debian image
P=/work/provision
as_user() { sudo -iu "$U" bash -c "$1"; }

step() { echo "=== $*"; }

step "system packages"
export DEBIAN_FRONTEND=noninteractive
apt-get update -q
apt-get install -yq build-essential pkg-config git rsync curl ca-certificates zstd unzip xz-utils \
  libssl-dev libudev-dev libxkbcommon-dev libwayland-dev libx11-dev libfontconfig1-dev

step "Rust $RUST_VERSION with clippy, rustfmt and the wasm target"
as_user "command -v rustup >/dev/null 2>&1 || [ -x ~/.cargo/bin/rustup ] || \
  curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain none"
as_user "~/.cargo/bin/rustup toolchain install $RUST_VERSION --profile minimal \
  -c clippy,rustfmt -t wasm32-unknown-unknown && ~/.cargo/bin/rustup default $RUST_VERSION"

step "sccache $SCCACHE_VERSION"
if ! sccache --version 2>/dev/null | grep -q "$SCCACHE_VERSION"; then
  curl -sSfL "https://github.com/mozilla/sccache/releases/download/v$SCCACHE_VERSION/sccache-v$SCCACHE_VERSION-x86_64-unknown-linux-musl.tar.gz" \
    | tar -xz -C /usr/local/bin --strip-components=1 --wildcards '*/sccache'
  chmod 755 /usr/local/bin/sccache
fi

step "mise and the tools of mise.toml"
as_user "[ -x ~/.local/bin/mise ] || curl -sSf https://mise.run | sh"
as_user "~/.local/bin/mise settings set trusted_config_paths /work && cd $P && ~/.local/bin/mise install"

step "uv"
as_user "[ -x ~/.local/bin/uv ] || curl -LsSf https://astral.sh/uv/install.sh | sh"

step "Julia $JULIA_VERSION"
if ! /opt/julia/bin/julia --version 2>/dev/null | grep -q "$JULIA_VERSION"; then
  rm -rf /opt/julia && mkdir -p /opt/julia
  curl -sSfL "https://julialang-s3.julialang.org/bin/linux/x64/${JULIA_VERSION%.*}/julia-$JULIA_VERSION-linux-x86_64.tar.gz" \
    | tar -xz -C /opt/julia --strip-components=1
  ln -sf /opt/julia/bin/julia /usr/local/bin/julia
fi

step "Playwright's Chromium and its system libraries (the browser tests' software project)"
as_user "cd $P/web-tests && ~/.local/bin/mise exec -C $P -- pnpm install --frozen-lockfile \
  && ~/.local/bin/mise exec -C $P -- pnpm exec playwright install chromium"
# install-deps needs root: it runs apt-get for the libraries Chromium needs.
PATH="/home/$U/.local/share/mise/shims:$PATH" MISE_DATA_DIR="/home/$U/.local/share/mise" \
  MISE_TRUSTED_CONFIG_PATHS=/work bash -c "cd $P/web-tests && pnpm exec playwright install-deps chromium"

step "done"
