# Copyright 2026 Zyvor AI Labs · https://zyvor.dev
# SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0
# shellcheck shell=bash
#
# Source-build prerequisites for machinactl: the pinned Rust toolchain, Node.js and the sibling guestkit checkout.
# Sourced by machinactl (which provides info/ok/warn/err and SCRIPT_DIR). Every download is pinned to a version and
# verified against a SHA-256 recorded here before it is run or unpacked.

# ── Pins ────────────────────────────────────────────────────────────────
# guestkit: controller/Cargo.toml depends on ../../guestkit. Keep equal to the `ref:` in .github/workflows/ci.yml and
# release.yml and to the version in Cargo.lock (scripts/ci/check-build-pins.sh enforces the first part).
GUESTKIT_REPO="${MACHINA_GUESTKIT_REPO:-https://github.com/zyvorai/zyvor-guestkit.git}"
GUESTKIT_PIN="c96f87dd1794df41796b9d02a71680ee5fcdbebe" # guestkit 1.3.1

RUST_PIN="${MACHINA_RUST_TOOLCHAIN:-1.100.1}"
RUSTUP_PIN="1.29.3"
RUSTUP_SHA256_X86_64="b1c8cb14e30889e7e2999e6b69e62d9e9b9ffc0f4df8180564d306d9680e6c55"
RUSTUP_SHA256_AARCH64="9f608c142e0e38a78957d0661ba1dfaf0b6fb37184cfaa4b9a0aa57af6184282"

# The web UI needs Node >= 22.22 (react-router 8); CI builds with Node 22.
NODE_PIN="22.23.5"
NODE_SHA256_X86_64="cdeb8670a0c81f51b4dc4ac61919f9b1ad917b304bf8221eb939570663d240f8"
NODE_SHA256_AARCH64="2babb9eb5264860d540849f4b064a6fbdebcdc323657d9d382ce23d313fd5e09"
NODE_PREFIX="${MACHINA_NODE_PREFIX:-/usr/local/lib/machina-node}"

# Settings that must survive the sudo escalation and the switch to the building user.
BUILD_ENV_VARS=(CARGO_BUILD_JOBS MACHINA_RUST_TOOLCHAIN MACHINA_GUESTKIT_REPO MACHINA_GUESTKIT_ANY
    MACHINA_NODE_PREFIX MACHINA_NODE_DIST_URL MACHINA_RUSTUP_DIST_URL MACHINA_BPF_SKIP MACHINA_BPF_REQUIRED
    http_proxy https_proxy no_proxy HTTP_PROXY HTTPS_PROXY NO_PROXY)

# NAME=value words for every BUILD_ENV_VARS entry that is set.
build_env_assignments() {
    local v
    BUILD_ENV=()
    for v in "${BUILD_ENV_VARS[@]}"; do
        if [[ -n "${!v:-}" ]]; then BUILD_ENV+=("$v=${!v}"); fi
    done
}

guestkit_dir() { echo "$(dirname "$SCRIPT_DIR")/guestkit"; }

# ── Who builds ──────────────────────────────────────────────────────────
# Under sudo the build belongs to the invoking user; otherwise to whoever runs the script.
build_user() {
    if [[ $EUID -eq 0 && -n "${SUDO_USER:-}" && "${SUDO_USER}" != root ]]; then
        echo "$SUDO_USER"
    else
        id -un
    fi
}

is_other_build_user() { [[ "$(build_user)" != "$(id -un)" ]]; }

# Run a command with the build user's identity (no login shell; for file checks).
# sudo, not runuser/su: it is there whenever SUDO_USER is set, and some minimal installs lack util-linux's tools.
as_build_user() {
    if is_other_build_user; then
        sudo -u "$(build_user)" -H -- "$@"
    else
        "$@"
    fi
}

# Run `./machinactl ARGS...` as the build user in a login shell, keeping BUILD_ENV_VARS.
run_machinactl_as_build_user() {
    if ! is_other_build_user; then
        "$SCRIPT_DIR/machinactl" "$@"
        return
    fi
    build_env_assignments
    local cmd
    cmd="cd $(printf '%q' "$SCRIPT_DIR") && env"
    local w
    for w in ${BUILD_ENV[@]+"${BUILD_ENV[@]}"} ./machinactl "$@"; do cmd+=" $(printf '%q' "$w")"; done
    sudo -u "$(build_user)" -H -- bash -lc "$cmd"
}

# ── guestkit ────────────────────────────────────────────────────────────
guestkit_clone_hint() {
    local d; d="$(guestkit_dir)"
    echo "    git clone $GUESTKIT_REPO $(printf '%q' "$d") && git -C $(printf '%q' "$d") checkout $GUESTKIT_PIN"
}

# 0 = usable, 1 = absent, 2 = present but wrong (explained on stderr). Never modifies an existing directory.
guestkit_check() {
    local d head; d="$(guestkit_dir)"
    [[ -e "$d" ]] || return 1
    if [[ -d "$d" && -z "$(ls -A "$d" 2>/dev/null)" ]]; then return 1; fi
    if [[ ! -f "$d/Cargo.toml" ]]; then
        err "$d exists but is not a guestkit checkout (no Cargo.toml). Move it aside and re-run, or:"
        guestkit_clone_hint >&2
        return 2
    fi
    if [[ ! -e "$d/.git" ]]; then
        warn "$d is not a git checkout; cannot verify it is commit ${GUESTKIT_PIN:0:12} (using it as is)"
        return 0
    fi
    command -v git >/dev/null 2>&1 || { err "git is not installed; cannot verify $d (run ./machinactl deps)"; return 2; }
    head="$(as_build_user git -C "$d" rev-parse HEAD 2>/dev/null || true)"
    if [[ "$head" == "$GUESTKIT_PIN" ]]; then return 0; fi
    if [[ "${MACHINA_GUESTKIT_ANY:-0}" == 1 ]]; then
        warn "MACHINA_GUESTKIT_ANY=1: building against guestkit ${head:-unknown} instead of the pinned $GUESTKIT_PIN"
        return 0
    fi
    err "$d is at ${head:-an unreadable commit}, but this Machina source needs guestkit $GUESTKIT_PIN. Run:"
    echo "    git -C $(printf '%q' "$d") fetch origin && git -C $(printf '%q' "$d") checkout $GUESTKIT_PIN" >&2
    if [[ -z "$head" ]]; then echo "  If git reports dubious ownership: sudo chown -R $(build_user): $(printf '%q' "$d")" >&2; fi
    echo "  (or set MACHINA_GUESTKIT_ANY=1 to build against the current checkout)" >&2
    return 2
}

# Clone the pinned commit next to the Machina source when absent. Run as the build user.
ensure_guestkit() {
    local d tmp rc=0; d="$(guestkit_dir)"
    guestkit_check || rc=$?
    case $rc in
        0) ok "guestkit present: $d"; return 0 ;;
        2) return 1 ;;
    esac
    if [[ ! -w "$(dirname "$d")" ]]; then
        err "cannot create $d: $(dirname "$d") is not writable by $(id -un). Create the checkout with:"
        guestkit_clone_hint >&2
        echo "  then: sudo chown -R $(id -un): $(printf '%q' "$d")" >&2
        return 1
    fi
    info "Cloning guestkit ${GUESTKIT_PIN:0:12} into $d"
    # Clone aside and move into place, so an interrupted run leaves nothing half-made behind.
    tmp="$(mktemp -d "$(dirname "$d")/.guestkit.XXXXXX")"
    if git clone --quiet --no-checkout "$GUESTKIT_REPO" "$tmp" \
        && git -C "$tmp" -c advice.detachedHead=false checkout --quiet "$GUESTKIT_PIN"; then
        chmod 755 "$tmp"
        [[ -d "$d" ]] && rmdir "$d"
        mv "$tmp" "$d"
        ok "guestkit checked out: $d"
    else
        rm -rf "$tmp"
        err "could not fetch guestkit (network or proxy?). Fix that and re-run, or run:"
        guestkit_clone_hint >&2
        return 1
    fi
}

# ── downloads ───────────────────────────────────────────────────────────
fetch_verified() { # URL SHA256 DEST
    local url="$1" sum="$2" dest="$3" got
    curl --proto '=https' --tlsv1.2 -fsSL --retry 3 --retry-delay 5 --connect-timeout 30 -o "$dest" "$url" \
        || { err "download failed: $url (network or proxy?)"; return 1; }
    got="$(sha256sum "$dest" | awk '{print $1}')"
    if [[ "$got" != "$sum" ]]; then
        err "checksum mismatch for $url: expected $sum, got $got. Refusing to use it."
        rm -f "$dest"
        return 1
    fi
}

# ── Rust ────────────────────────────────────────────────────────────────
cargo_home_bin() { echo "${CARGO_HOME:-$HOME/.cargo}/bin"; }

find_rustup() {
    local p; p="$(cargo_home_bin)/rustup"
    if [[ -x "$p" ]]; then echo "$p"; else command -v rustup 2>/dev/null; fi
}

rust_pin_installed() {
    local r; r="$(find_rustup)" || return 1
    "$r" run "$RUST_PIN" cargo --version >/dev/null 2>&1
}

# Install rustup (if the user has none) and the pinned toolchain, for the current user.
ensure_rust() {
    if rust_pin_installed; then
        ok "Rust $RUST_PIN present for $(id -un)"
        return 0
    fi
    local r
    if r="$(find_rustup)"; then
        info "Installing Rust $RUST_PIN with the existing rustup ($r)..."
        "$r" toolchain install "$RUST_PIN" --profile minimal --no-self-update \
            || { err "rustup could not install $RUST_PIN. Retry: $r toolchain install $RUST_PIN --profile minimal"; return 1; }
    else
        local triple sum tmp rc=0
        case "$(uname -m)" in
            x86_64) triple=x86_64-unknown-linux-gnu; sum=$RUSTUP_SHA256_X86_64 ;;
            aarch64|arm64) triple=aarch64-unknown-linux-gnu; sum=$RUSTUP_SHA256_AARCH64 ;;
            *) err "no pinned rustup for $(uname -m); install Rust $RUST_PIN with rustup yourself (https://rustup.rs)"; return 1 ;;
        esac
        info "Installing rustup $RUSTUP_PIN and Rust $RUST_PIN for $(id -un)..."
        tmp="$(mktemp -d "${TMPDIR:-/tmp}/machina-rustup.XXXXXX")"
        fetch_verified "${MACHINA_RUSTUP_DIST_URL:-https://static.rust-lang.org/rustup}/archive/$RUSTUP_PIN/$triple/rustup-init" \
            "$sum" "$tmp/rustup-init" || rc=1
        if [[ $rc -eq 0 ]]; then
            chmod 700 "$tmp/rustup-init"
            # A distro cargo may already be on PATH; rustup then lives beside it in ~/.cargo.
            RUSTUP_INIT_SKIP_PATH_CHECK=yes "$tmp/rustup-init" -y --profile minimal --default-toolchain "$RUST_PIN" || rc=1
        fi
        rm -rf "$tmp"
        [[ $rc -eq 0 ]] || { err "rustup installation failed (see above)"; return 1; }
    fi
    rust_pin_installed || { err "Rust $RUST_PIN is still not usable after installation"; return 1; }
    ok "Rust $RUST_PIN ready for $(id -un)"
}

# Put the pinned toolchain first on PATH and select it for this process.
use_rust_toolchain() {
    local bin; bin="$(cargo_home_bin)"
    if [[ -d "$bin" ]]; then
        case ":$PATH:" in *":$bin:"*) ;; *) export PATH="$bin:$PATH" ;; esac
    fi
    if find_rustup >/dev/null; then export RUSTUP_TOOLCHAIN="$RUST_PIN"; fi
}

# ── Node.js ─────────────────────────────────────────────────────────────
node_version_ok() { # NODE_BINARY: true for 22.22+ or 24+
    local v major minor
    v="$("$1" --version 2>/dev/null)" || return 1
    v="${v#v}"; major="${v%%.*}"; v="${v#*.}"; minor="${v%%.*}"
    [[ "$major" =~ ^[0-9]+$ && "$minor" =~ ^[0-9]+$ ]] || return 1
    (( (major == 22 && minor >= 22) || major >= 24 ))
}

# Print the directory of the first suitable node that has npm beside it.
find_node_dir() {
    local n d
    for n in "$(command -v node 2>/dev/null || true)" "$NODE_PREFIX/current/bin/node" /usr/local/bin/node /usr/bin/node; do
        [[ -n "$n" && -x "$n" ]] || continue
        d="$(dirname "$n")"
        if [[ -x "$d/npm" ]] && node_version_ok "$n"; then echo "$d"; return 0; fi
    done
    return 1
}

use_node() {
    local d; d="$(find_node_dir)" || return 1
    export PATH="$d:$PATH"
}

# Install the pinned Node.js under NODE_PREFIX (root). The distribution's own node, if any, is left alone.
ensure_node() {
    local d
    if d="$(find_node_dir)"; then
        ok "Node.js $("$d/node" --version) is suitable ($d)"
        return 0
    fi
    local arch sum
    case "$(uname -m)" in
        x86_64) arch=x64; sum=$NODE_SHA256_X86_64 ;;
        aarch64|arm64) arch=arm64; sum=$NODE_SHA256_AARCH64 ;;
        *) err "no pinned Node.js for $(uname -m); install Node.js >= 22.22 with npm yourself"; return 1 ;;
    esac
    local name="node-v$NODE_PIN-linux-$arch" tmp rc=0
    if command -v node >/dev/null 2>&1; then
        info "Node.js $(node --version) is too old for the web build (needs >= 22.22)"
    fi
    info "Installing Node.js $NODE_PIN into $NODE_PREFIX..."
    tmp="$(mktemp -d "${TMPDIR:-/tmp}/machina-node.XXXXXX")"
    fetch_verified "${MACHINA_NODE_DIST_URL:-https://nodejs.org/dist}/v$NODE_PIN/$name.tar.xz" "$sum" "$tmp/node.tar.xz" || rc=1
    if [[ $rc -eq 0 ]]; then
        install -d -m 755 "$NODE_PREFIX"
        rm -rf "${NODE_PREFIX:?}/$name"
        # The build user must be able to read it whatever root's umask is.
        ( umask 022 && tar -xJf "$tmp/node.tar.xz" -C "$NODE_PREFIX" --no-same-owner ) || rc=1
    fi
    rm -rf "$tmp"
    [[ $rc -eq 0 ]] || { err "Node.js installation failed"; return 1; }
    ln -sfn "$name" "$NODE_PREFIX/current"
    node_version_ok "$NODE_PREFIX/current/bin/node" \
        || { err "$NODE_PREFIX/current/bin/node does not run on this system"; return 1; }
    ok "Node.js $NODE_PIN installed ($NODE_PREFIX/current)"
}

# ── Preflight ───────────────────────────────────────────────────────────
# Everything that must be true of the source tree before installing anything.
preflight_source_tree() {
    local bad=0 p rc=0 user; user="$(build_user)"
    case "$(uname -m)" in
        x86_64|aarch64) ;;
        *) err "$(uname -m) is not supported (x86_64 or aarch64)"; bad=1 ;;
    esac
    for p in "$SCRIPT_DIR" "$SCRIPT_DIR/target" "$SCRIPT_DIR/web" "$SCRIPT_DIR/web/node_modules" "$SCRIPT_DIR/web/dist"; do
        [[ -e "$p" ]] || continue
        if ! as_build_user test -w "$p"; then
            err "$p is not writable by $user, who runs the build. Fix with:"
            echo "    sudo chown -R $user: $(printf '%q' "$p")" >&2
            bad=1
        fi
    done
    # An existing guestkit that is wrong fails now, before any package is installed.
    if command -v git >/dev/null 2>&1 || [[ ! -e "$(guestkit_dir)/.git" ]]; then
        guestkit_check >/dev/null || rc=$?
        if [[ $rc -eq 2 ]]; then bad=1; fi
        if [[ $rc -eq 1 ]] && ! as_build_user test -w "$(dirname "$SCRIPT_DIR")"; then
            err "$(dirname "$SCRIPT_DIR") is not writable by $user, so guestkit cannot be cloned there. Run:"
            guestkit_clone_hint >&2
            bad=1
        fi
    fi
    local free_kb
    free_kb="$(df -Pk "$SCRIPT_DIR" 2>/dev/null | awk 'NR==2 {print $4}')"
    if [[ "$free_kb" =~ ^[0-9]+$ ]] && (( free_kb < 15 * 1024 * 1024 )) && [[ ! -d "$SCRIPT_DIR/target/release" ]]; then
        warn "only $((free_kb / 1024 / 1024)) GB free at $SCRIPT_DIR; a first release build needs about 15 GB"
    fi
    return $bad
}

# Check what `cargo build` (and the web build when $1 = 1) needs; report every problem at once.
preflight_build() {
    local need_web="$1" bad=0 rc=0
    if ! command -v cargo >/dev/null 2>&1; then
        err "cargo not found for $(id -un). Run: ./machinactl toolchain"; bad=1
    elif find_rustup >/dev/null && ! rust_pin_installed; then
        err "Rust $RUST_PIN is not installed for $(id -un). Run: ./machinactl toolchain"; bad=1
    fi
    local missing=()
    command -v cc >/dev/null 2>&1 || missing+=("a C compiler")
    command -v protoc >/dev/null 2>&1 || [[ -x "${PROTOC:-}" ]] || missing+=("protoc")
    if ! command -v pkg-config >/dev/null 2>&1; then
        missing+=("pkg-config")
    else
        pkg-config --exists libvirt || missing+=("libvirt headers")
        pkg-config --exists openssl || missing+=("OpenSSL headers")
    fi
    [[ -e /usr/include/security/pam_appl.h ]] || missing+=("PAM headers")
    if [[ ${#missing[@]} -gt 0 ]]; then
        local list; list="$(printf '%s, ' "${missing[@]}")"
        err "missing build dependencies: ${list%, }. Run: sudo ./machinactl deps"; bad=1
    fi
    guestkit_check || rc=$?
    if [[ $rc -eq 1 ]]; then
        err "guestkit checkout missing at $(guestkit_dir). Run: ./machinactl toolchain   (or:)"
        guestkit_clone_hint >&2
        bad=1
    elif [[ $rc -eq 2 ]]; then
        bad=1
    fi
    if [[ $need_web -eq 1 ]] && ! find_node_dir >/dev/null; then
        err "the web UI needs Node.js >= 22.22 with npm (found: $(node --version 2>/dev/null || echo none)). Run: sudo ./machinactl deps"
        echo "    or deploy the API only: ./machinactl deploy --no-web" >&2
        bad=1
    fi
    return $bad
}
