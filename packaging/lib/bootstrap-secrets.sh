#!/bin/sh
# Copyright 2026 Zyvor AI Labs · https://zyvor.dev
# SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

#
# Idempotent first-install secrets for Machina. Sourced by the package scripts (and the offline bundle installer).
# Creates /etc/default/machina-platform (0600) with the controller's JWT secret, the controller↔agent token and a
# bootstrap admin password, and records the daemon's controller-proxy credential there too. Existing values are never changed, so
# upgrades and reinstalls keep every credential. POSIX sh only (dash-safe); needs no openssl.

PLATFORM_ENV="${MACHINA_PLATFORM_ENV:-/etc/default/machina-platform}"
INITIAL_PW_FILE="${MACHINA_INITIAL_PW_FILE:-/etc/machina/INITIAL_ADMIN_PASSWORD}"

_rand_hex() { # $1 = bytes
    head -c "$1" /dev/urandom | od -An -tx1 | tr -d ' \n'
}

_rand_pw() { # 24 URL-safe characters
    head -c 64 /dev/urandom | od -An -tx1 | tr -d ' \n' | head -c 24
}

# Appends KEY=VALUE only when KEY is not already set in FILE.
_ensure() { # file key value
    grep -q "^$2=" "$1" 2>/dev/null || printf '%s=%s\n' "$2" "$3" >>"$1"
}

machina_bootstrap_platform_env() {
    mkdir -p /etc/machina /etc/default
    [ -f "$PLATFORM_ENV" ] || (umask 077 && : >"$PLATFORM_ENV")
    chmod 600 "$PLATFORM_ENV"
    # Only on a first install: an existing site may share its database with other controllers,
    # which would not be able to read secrets encrypted with a key made here.
    grep -q '^MACHINA_JWT_SECRET=' "$PLATFORM_ENV" 2>/dev/null || _ensure "$PLATFORM_ENV" MACHINA_API_KEY_MASTER_KEY "$(_rand_hex 32)"
    _ensure "$PLATFORM_ENV" MACHINA_JWT_SECRET "$(_rand_hex 48)"
    _ensure "$PLATFORM_ENV" MACHINA_AGENT_TOKEN "$(_rand_hex 32)"
    _ensure "$PLATFORM_ENV" MACHINA_CONTROLLER_ID "ctrl-$(hostname -s 2>/dev/null || echo primary)"
    if ! grep -q '^MACHINA_ADMIN_PASSWORD=' "$PLATFORM_ENV"; then
        pw="$(_rand_pw)"
        printf 'MACHINA_ADMIN_PASSWORD=%s\n' "$pw" >>"$PLATFORM_ENV"
        # Keep a root-only copy so the password is not lost if the install output scrolls away.
        (umask 077 && printf 'username: admin\npassword: %s\n' "$pw" >"$INITIAL_PW_FILE")
        echo "machina: first sign-in: run 'sudo machinactl show-login' (or read $INITIAL_PW_FILE, root only) — change the password after first login" >&2
    fi
    machina_sync_daemon_env
}

# The daemon proxies platform calls to the controller as 'admin'. Its unit reads /etc/default/machina-platform as well as its own
# file, so the credential is kept in the platform file, which belongs to no package (a package must not edit another package's
# conffile). Existing values are left alone; call this after the admin password exists.
machina_sync_daemon_env() {
    pw="$(sed -n 's/^MACHINA_ADMIN_PASSWORD=//p' "$PLATFORM_ENV" 2>/dev/null | head -1)"
    [ -n "$pw" ] || return 0
    _ensure "$PLATFORM_ENV" MACHINA_PLATFORM_AUTH "admin:$pw"
    _ensure "$PLATFORM_ENV" MACHINA_PLATFORM_CONTROLLER_URL "http://127.0.0.1:5093"
}

# The packaged daemon config serves HTTPS from these two files. Make a self-signed pair when there is
# none; existing files (your own certificate) are never touched.
machina_tls_cert() {
    dir="${MACHINA_SSL_DIR:-/etc/machina/ssl}"
    [ -f "$dir/cert.pem" ] && [ -f "$dir/key.pem" ] && return 0
    if ! command -v openssl >/dev/null 2>&1; then
        echo "machina: openssl is missing, so no TLS certificate was made: put cert.pem and key.pem in $dir" >&2
        return 0
    fi
    mkdir -p "$dir"
    # `hostname` is not installed in minimal images (Fedora containers); a missing command must not abort the install.
    name="$(hostname -f 2>/dev/null || hostname 2>/dev/null || uname -n)"
    ip="$({ hostname -I 2>/dev/null || true; } | cut -d' ' -f1)"
    san="DNS:$name,DNS:localhost,IP:127.0.0.1"
    [ -z "$ip" ] || san="$san,IP:$ip"
    if (umask 077 && openssl req -x509 -newkey rsa:3072 -sha256 -days 3650 -nodes -keyout "$dir/key.pem" -out "$dir/cert.pem" \
            -subj "/CN=$name/O=machina" -addext "subjectAltName=$san") >/dev/null 2>&1; then
        chmod 600 "$dir/key.pem"
        chmod 644 "$dir/cert.pem"
        echo "machina: made a self-signed TLS certificate in $dir (replace it with your own)" >&2
    else
        rm -f "$dir/key.pem" "$dir/cert.pem"
        echo "machina: could not make a TLS certificate: put cert.pem and key.pem in $dir" >&2
    fi
}
