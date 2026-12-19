#!/bin/bash
# Machina controller first boot (cloud-init, runs once as root). Rendered by Terraform; contains NO secret: the admin
# password is generated on the machine by the installer and never leaves it.
set -euo pipefail
exec > >(tee -a /var/log/machina-bootstrap.log) 2>&1
# Some clouds (GCP startup scripts) run this on every boot: do the work once.
[ -f /var/lib/machina-bootstrap-done ] && exit 0
VER="${machina_version}"
BASE="${release_base_url}/v$VER"
case "$(uname -m)" in x86_64) ARCH=amd64 ;; aarch64) ARCH=arm64 ;; *) echo "unsupported architecture $(uname -m)" >&2; exit 1 ;; esac
TARBALL="machina-$VER-linux-$ARCH.tar.gz"
W="$(mktemp -d)"; cd "$W"
curl -fsSLO "$BASE/$TARBALL"
curl -fsSLO "$BASE/SHA256SUMS-$ARCH"
grep " $TARBALL\$" "SHA256SUMS-$ARCH" | sha256sum -c -
tar -xzf "$TARBALL"
cd "$(tar -tzf "$TARBALL" | head -1 | cut -d/ -f1)"
./install.sh --all --bind 0.0.0.0
PRIV="$(ip -4 route get 1.1.1.1 | sed -n 's/.* src \([0-9.]*\).*/\1/p' | head -1)"
SANS="$PRIV${controller_public_ip != "" ? ",${controller_public_ip}" : ""}"
set_env() { grep -q "^$1=" /etc/default/machina-platform && sed -i "s|^$1=.*|$1=$2|" /etc/default/machina-platform || echo "$1=$2" >> /etc/default/machina-platform; }
set_env MACHINA_PUBLIC_URL "http://$PRIV:5093"
set_env MACHINA_CONTROLLER_TLS_ADDR "0.0.0.0:5094"
set_env MACHINA_CONTROLLER_TLS_SANS "$SANS"
chmod 600 /etc/default/machina-platform
systemctl restart machina-controller
for i in $(seq 1 40); do curl -fs http://127.0.0.1:5093/api/v1/health >/dev/null && break; sleep 3; done
machinactl dist publish
echo "machina controller ready; sign-in details: sudo machinactl show-login" > /etc/motd.d/machina 2>/dev/null || true
touch /var/lib/machina-bootstrap-done
