// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

//! Cloud detection and readiness: which public cloud (if any) this machine is, what the provider's metadata service says
//! about it, and whether it can run KVM guests.
//!
//! Detection is two steps. The provider comes from DMI strings in sysfs (`sys_vendor`, `product_name`, `board_asset_tag`,
//! `chassis_asset_tag`), which needs no network. Only then is that provider's metadata service asked, once, with short
//! timeouts and the headers it requires (AWS IMDSv2 token, Azure `Metadata: true`, GCP `Metadata-Flavor: Google`). A machine
//! whose DMI says "not a cloud" never makes a metadata request.
//!
//! The host filesystem root and the metadata base URL are parameters so tests run against fixture trees and a local mock
//! server; production passes `/` and [`Provider::default_base`]. Shell twin: `scripts/lib/cloud-ctl.sh` (the installer runs
//! before any Machina binary exists); both are exercised by the same fixtures under `core/tests/fixtures/cloud`.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Aws,
    Gcp,
    Azure,
    #[serde(rename = "digitalocean")]
    DigitalOcean,
    Oci,
    /// Not recognised as a public cloud (bare metal, on-prem hypervisor, or a cloud we do not detect).
    #[default]
    Other,
}

impl Provider {
    pub fn as_str(&self) -> &'static str {
        match self {
            Provider::Aws => "aws",
            Provider::Gcp => "gcp",
            Provider::Azure => "azure",
            Provider::DigitalOcean => "digitalocean",
            Provider::Oci => "oci",
            Provider::Other => "other",
        }
    }

    /// Metadata service address. All of AWS, Azure, DigitalOcean and OCI answer on 169.254.169.254; GCP also resolves
    /// `metadata.google.internal` to it, and the address works too, so one literal is used.
    pub fn default_base(&self) -> &'static str {
        "http://169.254.169.254"
    }

    /// Where the provider documents nested virtualization (retrieved 2026-12-20).
    pub fn doc_url(&self) -> &'static str {
        match self {
            Provider::Aws => "https://docs.aws.amazon.com/AWSEC2/latest/UserGuide/amazon-ec2-nested-virtualization.html",
            Provider::Gcp => "https://docs.cloud.google.com/compute/docs/instances/nested-virtualization/overview",
            Provider::Azure => "https://learn.microsoft.com/en-us/azure/virtual-machines/sizes/overview",
            Provider::DigitalOcean | Provider::Oci | Provider::Other => "",
        }
    }
}

/// DMI strings, trimmed. Missing files read as empty.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Dmi {
    pub sys_vendor: String,
    pub product_name: String,
    pub board_asset_tag: String,
    pub chassis_asset_tag: String,
}

pub fn read_dmi(dir: &Path) -> Dmi {
    let rd = |n: &str| std::fs::read_to_string(dir.join(n)).map(|s| s.trim().to_string()).unwrap_or_default();
    Dmi {
        sys_vendor: rd("sys_vendor"),
        product_name: rd("product_name"),
        board_asset_tag: rd("board_asset_tag"),
        chassis_asset_tag: rd("chassis_asset_tag"),
    }
}

/// Provider from DMI alone.
pub fn detect_provider(d: &Dmi) -> Provider {
    let v = d.sys_vendor.to_ascii_lowercase();
    let p = d.product_name.to_ascii_lowercase();
    if d.chassis_asset_tag == "7783-7084-3265-9085-8269-3286-77" {
        return Provider::Azure;
    }
    if d.chassis_asset_tag.contains("OracleCloud.com") || d.board_asset_tag.contains("OracleCloud.com") {
        return Provider::Oci;
    }
    if v.contains("amazon ec2") || (v == "xen" && d.board_asset_tag.starts_with("i-")) {
        return Provider::Aws;
    }
    if p == "google compute engine" || v == "google" {
        return Provider::Gcp;
    }
    if v.contains("digitalocean") {
        return Provider::DigitalOcean;
    }
    Provider::Other
}

/// What the provider's metadata service says. Empty strings mean "not reported".
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloudInfo {
    pub provider: Provider,
    pub instance_id: String,
    pub instance_type: String,
    pub region: String,
    pub zone: String,
    pub public_ip: String,
    pub private_ip: String,
    /// Spot / preemptible / low-priority capacity that the provider may reclaim.
    pub spot: bool,
    /// Why the metadata is empty when it is (timeout, HTTP status); empty on success.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub metadata_error: String,
}

const IMDS_TIMEOUT: Duration = Duration::from_millis(1500);

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(IMDS_TIMEOUT)
        .connect_timeout(IMDS_TIMEOUT)
        .no_proxy() // metadata endpoints are link-local; a proxy must never see the token
        .build()
        .unwrap_or_default()
}

async fn get(c: &reqwest::Client, url: String, hdr: &[(&str, &str)]) -> Result<String, String> {
    let mut r = c.get(&url);
    for (k, v) in hdr {
        r = r.header(*k, *v);
    }
    let resp = r.send().await.map_err(|e| format!("{url}: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("{url}: HTTP {}", resp.status().as_u16()));
    }
    resp.text().await.map(|t| t.trim().to_string()).map_err(|e| e.to_string())
}

/// Ask the provider's metadata service. `base` is `http://169.254.169.254` in production. Never fails: problems land in
/// `metadata_error` and the fields stay empty, so a locked-down instance (IMDS disabled) still reports its provider.
pub async fn query_metadata(provider: Provider, base: &str, dmi: &Dmi) -> CloudInfo {
    let mut info = CloudInfo { provider, ..Default::default() };
    let c = client();
    let base = base.trim_end_matches('/');
    let r = match provider {
        Provider::Aws => query_aws(&c, base, &mut info).await,
        Provider::Gcp => query_gcp(&c, base, &mut info).await,
        Provider::Azure => query_azure(&c, base, &mut info).await,
        _ => Ok(()),
    };
    if let Err(e) = r {
        info.metadata_error = e;
    }
    // Facts DMI already gives us when the metadata service is closed.
    if info.provider == Provider::Aws {
        if info.instance_type.is_empty() {
            info.instance_type = dmi.product_name.clone();
        }
        if info.instance_id.is_empty() && dmi.board_asset_tag.starts_with("i-") {
            info.instance_id = dmi.board_asset_tag.clone();
        }
    }
    info
}

async fn query_aws(c: &reqwest::Client, base: &str, i: &mut CloudInfo) -> Result<(), String> {
    // IMDSv2 only: a session token first. IMDSv1 is deliberately not used (it is the SSRF-prone mode).
    let tok = c
        .put(format!("{base}/latest/api/token"))
        .header("X-aws-ec2-metadata-token-ttl-seconds", "60")
        .send()
        .await
        .map_err(|e| format!("imds token: {e}"))?;
    if !tok.status().is_success() {
        return Err(format!("imds token: HTTP {}", tok.status().as_u16()));
    }
    let token = tok.text().await.map_err(|e| e.to_string())?;
    let h = [("X-aws-ec2-metadata-token", token.trim())];
    let m = |p: &str| format!("{base}/latest/meta-data/{p}");
    i.instance_id = get(c, m("instance-id"), &h).await?;
    i.instance_type = get(c, m("instance-type"), &h).await.unwrap_or_default();
    i.region = get(c, m("placement/region"), &h).await.unwrap_or_default();
    i.zone = get(c, m("placement/availability-zone"), &h).await.unwrap_or_default();
    // 404 when the instance has no public address
    i.public_ip = get(c, m("public-ipv4"), &h).await.unwrap_or_default();
    i.private_ip = get(c, m("local-ipv4"), &h).await.unwrap_or_default();
    i.spot = get(c, m("instance-life-cycle"), &h).await.map(|s| s == "spot").unwrap_or(false);
    Ok(())
}

async fn query_gcp(c: &reqwest::Client, base: &str, i: &mut CloudInfo) -> Result<(), String> {
    let h = [("Metadata-Flavor", "Google")];
    let m = |p: &str| format!("{base}/computeMetadata/v1/instance/{p}");
    i.instance_id = get(c, m("id"), &h).await?;
    i.instance_type = last_segment(&get(c, m("machine-type"), &h).await.unwrap_or_default());
    i.zone = last_segment(&get(c, m("zone"), &h).await.unwrap_or_default());
    i.region = gcp_region(&i.zone);
    i.public_ip = get(c, m("network-interfaces/0/access-configs/0/external-ip"), &h).await.unwrap_or_default();
    i.private_ip = get(c, m("network-interfaces/0/ip"), &h).await.unwrap_or_default();
    let pre = get(c, m("scheduling/preemptible"), &h).await.unwrap_or_default().eq_ignore_ascii_case("true");
    let model = get(c, m("scheduling/provisioning-model"), &h).await.unwrap_or_default();
    i.spot = pre || model.eq_ignore_ascii_case("spot") || model.eq_ignore_ascii_case("preemptible");
    Ok(())
}

async fn query_azure(c: &reqwest::Client, base: &str, i: &mut CloudInfo) -> Result<(), String> {
    let body = get(c, format!("{base}/metadata/instance?api-version=2021-02-01"), &[("Metadata", "true")]).await?;
    parse_azure(&body, i)
}

/// Fill `i` from an Azure `/metadata/instance` document.
pub fn parse_azure(body: &str, i: &mut CloudInfo) -> Result<(), String> {
    let v: serde_json::Value = serde_json::from_str(body).map_err(|e| format!("azure imds json: {e}"))?;
    let s = |p: &str| v.pointer(p).and_then(|x| x.as_str()).unwrap_or("").to_string();
    i.instance_id = s("/compute/vmId");
    i.instance_type = s("/compute/vmSize");
    i.region = s("/compute/location");
    let z = s("/compute/zone");
    // Azure reports the zone as a bare number ("2"); the label carries the region so it is unique across regions.
    i.zone = if z.is_empty() { String::new() } else { format!("{}-{z}", i.region) };
    i.private_ip = s("/network/interface/0/ipv4/ipAddress/0/privateIpAddress");
    i.public_ip = s("/network/interface/0/ipv4/ipAddress/0/publicIpAddress");
    i.spot = s("/compute/priority").eq_ignore_ascii_case("spot") || s("/compute/priority").eq_ignore_ascii_case("low");
    if i.instance_id.is_empty() {
        return Err("azure imds: no compute.vmId in response".into());
    }
    Ok(())
}

fn last_segment(s: &str) -> String {
    s.rsplit('/').next().unwrap_or("").to_string()
}

/// `europe-west1-b` -> `europe-west1`.
pub fn gcp_region(zone: &str) -> String {
    match zone.rsplit_once('-') {
        Some((r, _)) => r.to_string(),
        None => String::new(),
    }
}

// ---------------------------------------------------------------- readiness

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Pass,
    Warn,
    Fail,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Check {
    pub name: String,
    pub status: Status,
    pub detail: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub fix: String,
}

fn chk(name: &str, status: Status, detail: impl Into<String>, fix: impl Into<String>) -> Check {
    Check { name: name.into(), status, detail: detail.into(), fix: fix.into() }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Report {
    pub provider: Provider,
    pub info: CloudInfo,
    /// Running on someone else's hypervisor (CPU `hypervisor` flag), so KVM is nested.
    pub virtualized: bool,
    /// Bare-metal instance (cloud instance without the `hypervisor` flag, or an AWS `.metal` type).
    pub bare_metal: bool,
    /// Whether this host can run KVM guests: `/dev/kvm` present.
    pub kvm_ready: bool,
    pub checks: Vec<Check>,
}

impl Report {
    pub fn ok(&self) -> bool {
        !self.checks.iter().any(|c| c.status == Status::Fail)
    }
}

fn cpu_flags(root: &Path) -> Vec<String> {
    let t = std::fs::read_to_string(root.join("proc/cpuinfo")).unwrap_or_default();
    t.lines()
        .find(|l| l.starts_with("flags"))
        .and_then(|l| l.split_once(':'))
        .map(|(_, f)| f.split_whitespace().map(str::to_string).collect())
        .unwrap_or_default()
}

fn param(root: &Path, module: &str, name: &str) -> Option<String> {
    std::fs::read_to_string(root.join(format!("sys/module/{module}/parameters/{name}"))).ok().map(|s| s.trim().to_string())
}

fn module_loaded(root: &Path, m: &str) -> bool {
    root.join("sys/module").join(m).exists()
}

/// Free space (GiB) of the filesystem holding `path` (nearest existing parent). `None` when it cannot be read.
pub fn free_gib(path: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let mut p = path.to_path_buf();
    while !p.exists() {
        if !p.pop() {
            return None;
        }
    }
    let c = std::ffi::CString::new(p.as_os_str().as_bytes()).ok()?;
    // SAFETY: statvfs writes into a zeroed struct of the right type; `c` is NUL-terminated and outlives the call.
    unsafe {
        let mut s: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(c.as_ptr(), &mut s) != 0 {
            return None;
        }
        Some((s.f_bavail as u64).saturating_mul(s.f_frsize as u64) >> 30)
    }
}

/// Provider-specific remediation for "no usable KVM". The facts come from the providers' own documentation, retrieved
/// 2026-12-20 (URLs in docs/cloud/); sizes are never listed here, only how to look them up.
pub fn kvm_remediation(p: Provider, info: &CloudInfo) -> String {
    match p {
        Provider::Aws => format!(
            "AWS: use a bare-metal (.metal) instance type, or a virtual type that supports nested virtualization and enable it \
             (`aws ec2 run-instances --cpu-options NestedVirtualization=enabled`, or `modify-instance-cpu-options --nested-virtualization enabled` on a \
             stopped instance). List supporting types with `aws ec2 describe-instance-types --filters Name=processor-info.supported-features,Values=nested-virtualization`. \
             This instance type is '{}'. Docs: {}",
            info.instance_type,
            p.doc_url()
        ),
        Provider::Gcp => format!(
            "GCP: create the VM with `--enable-nested-virtualization` (Intel needs Haswell or newer). Per Google's page it is not available on E2, \
             most memory-optimized series (M4 and M4N excepted), Arm, or AMD other than N4D. This machine type is '{}'. Docs: {}",
            info.instance_type,
            p.doc_url()
        ),
        Provider::Azure => format!(
            "Azure: pick a size whose series page lists 'Nested Virtualization: Supported' in its Feature support table (for example the Dsv5 page \
             does). This size is '{}'. Docs: {}",
            info.instance_type,
            p.doc_url()
        ),
        Provider::DigitalOcean => "DigitalOcean: Droplets do not document nested virtualization; use a different provider or bare metal, or test with the qualify script.".into(),
        Provider::Oci => "OCI: use a bare-metal shape (BM.*) for KVM guests; check Oracle's documentation for nested virtualization on virtual shapes.".into(),
        Provider::Other => "Enable hardware virtualization in the BIOS/hypervisor and load kvm_intel or kvm_amd (`sudo modprobe kvm_intel`).".into(),
    }
}

/// Interface carrying the default route, from `/proc/net/route`.
fn default_iface(root: &Path) -> Option<String> {
    let t = std::fs::read_to_string(root.join("proc/net/route")).ok()?;
    t.lines().skip(1).find_map(|l| {
        let f: Vec<&str> = l.split_whitespace().collect();
        (f.len() > 2 && f[1] == "00000000").then(|| f[0].to_string())
    })
}

/// Tunnel MTU for `machina-wg` over an underlay of `mtu`: same rule as `bpf/machina-bpf/src/netpol/overlay.rs::tunnel_mtu`
/// (minus WireGuard's 80 bytes of worst-case overhead, between 1280 and 1420).
pub fn overlay_mtu_for(underlay: u32) -> u32 {
    underlay.saturating_sub(80).clamp(1280, 1420)
}

/// What the provider documents for time (retrieved 2026-12-20): AWS Time Sync Service at 169.254.169.123, Google's
/// internal NTP server `metadata.google.internal`, Azure host time through the PTP clock `/dev/ptp_hyperv`.
pub fn time_hint(p: Provider) -> &'static str {
    match p {
        Provider::Aws => "AWS: point chrony at the Amazon Time Sync Service: `server 169.254.169.123 prefer iburst minpoll 4 maxpoll 4` in chrony.conf (https://docs.aws.amazon.com/AWSEC2/latest/UserGuide/configure-ec2-ntp.html).",
        Provider::Gcp => "GCP: Google recommends its internal NTP server metadata.google.internal as the only time source (https://docs.cloud.google.com/compute/docs/instances/configure-ntp).",
        Provider::Azure => "Azure: use the host clock with chrony: `refclock PHC /dev/ptp_hyperv poll 3 dpoll -2 offset 0 stratum 2` and `makestep 1.0 -1` (https://learn.microsoft.com/en-us/azure/virtual-machines/linux/time-sync).",
        _ => "Install and enable chrony (or systemd-timesyncd) so the clock is disciplined: VM migration, TLS and the join tokens depend on it.",
    }
}

fn time_sync_check(root: &Path, provider: Provider) -> Check {
    let synced = root.join("run/systemd/timesync/synchronized").exists();
    let chrony = ["run/chrony/chronyd.pid", "run/chronyd.pid", "var/run/chrony/chronyd.pid"].iter().any(|p| root.join(p).exists());
    let ntpd = root.join("run/ntpd.pid").exists();
    if synced {
        chk("time_sync", Status::Pass, "systemd-timesyncd reports the clock synchronized", "")
    } else if chrony {
        chk("time_sync", Status::Pass, "chronyd is running (sources: `chronyc sources`)", "")
    } else if ntpd {
        chk("time_sync", Status::Pass, "ntpd is running", "")
    } else {
        chk("time_sync", Status::Warn, "no running time-sync daemon found", time_hint(provider))
    }
}

fn network_checks(root: &Path, provider: Provider) -> Vec<Check> {
    let mut v = Vec::new();
    let Some(dev) = default_iface(root) else { return v };
    let mtu: Option<u32> = std::fs::read_to_string(root.join(format!("sys/class/net/{dev}/mtu"))).ok().and_then(|s| s.trim().parse().ok());
    if let Some(m) = mtu {
        let t = overlay_mtu_for(m);
        let note = match provider {
            Provider::Gcp if m <= 1460 => " (Google's default VPC MTU is 1460; the overlay shrinks to fit)",
            _ => "",
        };
        v.push(chk("network_mtu", Status::Pass, format!("{dev} MTU {m}: machina-wg will use {t}{note}"), ""));
    }
    if provider != Provider::Other && root.join(format!("sys/class/net/{dev}/bridge")).exists() {
        v.push(chk(
            "network_bridge",
            Status::Warn,
            format!("the default route is on a bridge ({dev})"),
            "Cloud networks forward only the instance's own MAC and IP, so guests bridged onto the VPC get no connectivity. Use libvirt's NAT or routed networks (docs/cloud/networking.md).",
        ));
    }
    v
}

/// Run the readiness checks against the filesystem rooted at `root` (`/` in production).
pub fn readiness(root: &Path, info: CloudInfo, disk_free_gib: Option<u64>) -> Report {
    let provider = info.provider;
    let flags = cpu_flags(root);
    let has = |f: &str| flags.iter().any(|x| x == f);
    let virtualized = has("hypervisor");
    let aws_metal = provider == Provider::Aws && info.instance_type.ends_with(".metal");
    let bare_metal = !virtualized || aws_metal;
    let cloud = provider != Provider::Other;
    let mut checks = Vec::new();

    checks.push(if cloud {
        chk("provider", Status::Pass, format!("{} {}", provider.as_str(), if bare_metal { "(bare metal)" } else { "(virtual machine)" }), "")
    } else {
        chk("provider", Status::Pass, "not a recognised public cloud", "")
    });
    if !info.metadata_error.is_empty() {
        checks.push(chk(
            "metadata",
            Status::Warn,
            format!("provider detected from DMI but the metadata service did not answer: {}", info.metadata_error),
            "Region, zone and instance id will be empty. If the metadata service is disabled or blocked by a firewall this is expected.",
        ));
    } else if cloud {
        checks.push(chk(
            "metadata",
            Status::Pass,
            format!("{} {} {} in {}", info.instance_id, info.instance_type, info.zone, info.region).replace("  ", " "),
            "",
        ));
    }

    let vt = has("vmx") || has("svm");
    checks.push(if vt {
        chk("cpu_virt_flags", Status::Pass, if has("vmx") { "vmx (Intel VT-x) exposed" } else { "svm (AMD-V) exposed" }, "")
    } else {
        chk("cpu_virt_flags", Status::Fail, "neither vmx nor svm in /proc/cpuinfo: the CPU virtualization extensions are not visible", kvm_remediation(provider, &info))
    });

    let kvm_dev = root.join("dev/kvm").exists();
    checks.push(if kvm_dev {
        chk("dev_kvm", Status::Pass, "/dev/kvm present", "")
    } else if vt {
        chk("dev_kvm", Status::Fail, "/dev/kvm missing although the CPU exposes virtualization", "Load the module: `sudo modprobe kvm_intel` (or kvm_amd), and check `dmesg | grep -i kvm`.")
    } else {
        chk("dev_kvm", Status::Fail, "/dev/kvm missing", kvm_remediation(provider, &info))
    });

    let kmod = if has("svm") { "kvm_amd" } else { "kvm_intel" };
    checks.push(if module_loaded(root, "kvm") && module_loaded(root, kmod) {
        chk("kernel_modules", Status::Pass, format!("kvm and {kmod} loaded"), "")
    } else if vt {
        chk("kernel_modules", Status::Warn, format!("kvm or {kmod} not loaded"), format!("sudo modprobe {kmod}"))
    } else {
        chk("kernel_modules", Status::Warn, "kvm modules not loaded (no virtualization flags)", "")
    });
    let missing: Vec<&str> = ["vhost_net", "tun", "bridge"].into_iter().filter(|m| !module_loaded(root, m)).collect();
    if !missing.is_empty() && kvm_dev {
        checks.push(chk("net_modules", Status::Warn, format!("not loaded: {}", missing.join(", ")), "They load on demand when libvirt starts a network; only a problem if modprobe is blocked."));
    }

    // The L1 host's own nested parameter says whether guests of this host may themselves run hypervisors.
    let nested = param(root, "kvm_intel", "nested").or_else(|| param(root, "kvm_amd", "nested"));
    if let Some(n) = nested {
        let on = n == "Y" || n == "1";
        checks.push(chk(
            "nested_for_guests",
            Status::Pass,
            format!("kvm nested={n}: guests of this host {} run hypervisors of their own", if on { "can" } else { "cannot" }),
            "",
        ));
    }

    if info.spot {
        checks.push(chk(
            "spot",
            Status::Warn,
            "spot / preemptible capacity: the provider can reclaim this machine at short notice",
            "Do not run the controller or single-copy VMs here; keep HA policies and backups off-instance.",
        ));
    }

    checks.push(time_sync_check(root, provider));
    if cloud {
        checks.extend(network_checks(root, provider));
    }

    checks.push(match disk_free_gib {
        Some(g) if g >= 20 => chk("disk", Status::Pass, format!("{g} GiB free for VM images"), ""),
        Some(g) if g >= 5 => chk("disk", Status::Warn, format!("{g} GiB free for VM images"), "Attach a larger data disk and point the storage pool at it."),
        Some(g) => chk("disk", Status::Fail, format!("{g} GiB free for VM images"), "Attach a data disk (cloud network disks are fine for a single node) and mount it on /var/lib/libvirt/images."),
        None => chk("disk", Status::Warn, "could not read free space", ""),
    });

    let kvm_ready = kvm_dev;
    Report { provider, info, virtualized, bare_metal, kvm_ready, checks }
}

/// Detect against the real machine.
pub async fn detect_and_check() -> Report {
    detect_and_check_at(Path::new("/"), Provider::Other.default_base()).await
}

pub async fn detect_and_check_at(root: &Path, imds_base: &str) -> Report {
    let dmi = read_dmi(&root.join("sys/class/dmi/id"));
    let provider = detect_provider(&dmi);
    let info = if provider == Provider::Other {
        CloudInfo::default()
    } else {
        query_metadata(provider, imds_base, &dmi).await
    };
    let disk = free_gib(&root.join("var/lib/libvirt/images"));
    readiness(root, info, disk)
}

static CACHE: Mutex<Option<(Instant, CloudInfo)>> = Mutex::new(None);
const CACHE_TTL: Duration = Duration::from_secs(600);

/// Cloud facts for heartbeats and inventory: cached for ten minutes so a missing or slow metadata service costs one
/// request per interval at most. Non-cloud hosts return the default (provider `other`) without any network call.
pub async fn cached_info() -> CloudInfo {
    if let Some((t, i)) = CACHE.lock().ok().and_then(|g| g.clone()) {
        if t.elapsed() < CACHE_TTL {
            return i;
        }
    }
    let dmi = read_dmi(Path::new("/sys/class/dmi/id"));
    let provider = detect_provider(&dmi);
    let info = if provider == Provider::Other {
        CloudInfo::default()
    } else {
        query_metadata(provider, Provider::Other.default_base(), &dmi).await
    };
    // A transient metadata failure must not blank a host's known zone: keep the last good answer for the same provider.
    let info = match CACHE.lock().ok().and_then(|g| g.clone()) {
        Some((_, prev)) if !info.metadata_error.is_empty() && prev.provider == info.provider && !prev.instance_id.is_empty() => prev,
        _ => info,
    };
    if let Ok(mut g) = CACHE.lock() {
        *g = Some((Instant::now(), info.clone()));
    }
    info
}

/// Placement labels derived from cloud facts (`cloud/provider=aws`, `cloud/zone=us-east-1b`, …). Empty values are skipped.
pub fn labels(i: &CloudInfo) -> Vec<(String, String)> {
    let mut v = Vec::new();
    let mut add = |k: &str, val: &str| {
        if !val.is_empty() {
            v.push((format!("cloud/{k}"), val.to_string()));
        }
    };
    if i.provider != Provider::Other {
        add("provider", i.provider.as_str());
    }
    add("region", &i.region);
    add("zone", &i.zone);
    add("instance-type", &i.instance_type);
    v
}

pub fn fixture_root(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cloud").join(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn fx(p: &str, f: &str) -> String {
        std::fs::read_to_string(fixture_root(p).join(f)).unwrap().trim().to_string()
    }
    fn dmi_of(p: &str) -> Dmi {
        read_dmi(&fixture_root(p).join("dmi"))
    }

    #[test]
    fn provider_comes_from_dmi() {
        for (name, want) in [
            ("aws", Provider::Aws),
            ("gcp", Provider::Gcp),
            ("azure", Provider::Azure),
            ("digitalocean", Provider::DigitalOcean),
            ("oci", Provider::Oci),
            ("other", Provider::Other),
        ] {
            assert_eq!(detect_provider(&dmi_of(name)), want, "{name}");
        }
    }

    #[test]
    fn xen_based_aws_is_recognised_by_instance_tag() {
        let d = Dmi { sys_vendor: "Xen".into(), product_name: "HVM domU".into(), board_asset_tag: "i-0abc".into(), ..Default::default() };
        assert_eq!(detect_provider(&d), Provider::Aws);
        let d = Dmi { sys_vendor: "Xen".into(), product_name: "HVM domU".into(), ..Default::default() };
        assert_eq!(detect_provider(&d), Provider::Other);
    }

    #[test]
    fn missing_dmi_is_other() {
        assert_eq!(detect_provider(&read_dmi(Path::new("/nonexistent"))), Provider::Other);
    }

    #[tokio::test]
    async fn aws_uses_imdsv2_and_reads_the_fields() {
        let s = MockServer::start().await;
        Mock::given(method("PUT")).and(path("/latest/api/token"))
            .and(header("X-aws-ec2-metadata-token-ttl-seconds", "60"))
            .respond_with(ResponseTemplate::new(200).set_body_string(fx("aws/imds", "token")))
            .expect(1).mount(&s).await;
        let tok = fx("aws/imds", "token");
        for (p, f) in [
            ("instance-id", "instance-id"), ("instance-type", "instance-type"), ("placement/region", "region"),
            ("placement/availability-zone", "az"), ("public-ipv4", "public-ipv4"), ("local-ipv4", "local-ipv4"),
            ("instance-life-cycle", "life-cycle"),
        ] {
            Mock::given(method("GET")).and(path(format!("/latest/meta-data/{p}")))
                .and(header("X-aws-ec2-metadata-token", tok.as_str()))
                .respond_with(ResponseTemplate::new(200).set_body_string(fx("aws/imds", f))).mount(&s).await;
        }
        let i = query_metadata(Provider::Aws, &s.uri(), &dmi_of("aws")).await;
        assert_eq!(i.instance_id, "i-0123456789abcdef0");
        assert_eq!(i.instance_type, "m8i.xlarge");
        assert_eq!((i.region.as_str(), i.zone.as_str()), ("us-east-1", "us-east-1b"));
        assert_eq!((i.public_ip.as_str(), i.private_ip.as_str()), ("203.0.113.10", "10.0.1.25"));
        assert!(i.spot);
        assert!(i.metadata_error.is_empty());
    }

    #[tokio::test]
    async fn aws_without_a_token_does_not_fall_back_to_v1_and_keeps_dmi_facts() {
        let s = MockServer::start().await;
        Mock::given(method("PUT")).respond_with(ResponseTemplate::new(403)).mount(&s).await;
        // any GET would be a v1 fallback: must never happen
        Mock::given(method("GET")).respond_with(ResponseTemplate::new(200)).expect(0).mount(&s).await;
        let i = query_metadata(Provider::Aws, &s.uri(), &dmi_of("aws")).await;
        assert!(i.metadata_error.contains("403"), "{}", i.metadata_error);
        assert_eq!(i.instance_type, "m8i.xlarge"); // from DMI product_name
        assert_eq!(i.instance_id, "i-0123456789abcdef0"); // from DMI board_asset_tag
        assert_eq!(i.region, "");
    }

    #[tokio::test]
    async fn gcp_sends_the_flavor_header_and_derives_region() {
        let s = MockServer::start().await;
        for (p, f) in [
            ("id", "id"), ("machine-type", "machine-type"), ("zone", "zone"),
            ("network-interfaces/0/access-configs/0/external-ip", "external-ip"),
            ("network-interfaces/0/ip", "ip"), ("scheduling/preemptible", "preemptible"),
            ("scheduling/provisioning-model", "provisioning-model"),
        ] {
            Mock::given(method("GET")).and(path(format!("/computeMetadata/v1/instance/{p}")))
                .and(header("Metadata-Flavor", "Google"))
                .respond_with(ResponseTemplate::new(200).set_body_string(fx("gcp/imds", f))).mount(&s).await;
        }
        let i = query_metadata(Provider::Gcp, &s.uri(), &dmi_of("gcp")).await;
        assert_eq!(i.instance_type, "n2-standard-4");
        assert_eq!((i.zone.as_str(), i.region.as_str()), ("europe-west1-b", "europe-west1"));
        assert_eq!(i.public_ip, "198.51.100.7");
        assert!(i.spot);
    }

    #[tokio::test]
    async fn azure_sends_metadata_true() {
        let s = MockServer::start().await;
        Mock::given(method("GET")).and(path("/metadata/instance")).and(header("Metadata", "true"))
            .respond_with(ResponseTemplate::new(200).set_body_string(fx("azure/imds", "instance.json"))).mount(&s).await;
        let i = query_metadata(Provider::Azure, &s.uri(), &dmi_of("azure")).await;
        assert_eq!(i.instance_id, "02aab8a4-74ef-476e-8182-f6d2ba4166a6");
        assert_eq!(i.instance_type, "Standard_D4s_v5");
        assert_eq!((i.region.as_str(), i.zone.as_str()), ("westeurope", "westeurope-2"));
        assert_eq!((i.private_ip.as_str(), i.public_ip.as_str()), ("10.1.0.4", "203.0.113.44"));
        assert!(i.spot);
    }

    #[tokio::test]
    async fn an_unreachable_metadata_service_is_a_warning_not_a_crash() {
        let i = query_metadata(Provider::Gcp, "http://127.0.0.1:9", &dmi_of("gcp")).await;
        assert!(!i.metadata_error.is_empty());
        assert_eq!(i.provider, Provider::Gcp);
    }

    #[test]
    fn azure_document_without_vmid_is_an_error() {
        let mut i = CloudInfo::default();
        assert!(parse_azure("{}", &mut i).is_err());
        assert!(parse_azure("not json", &mut i).is_err());
    }

    fn tree(flags: &str, kvm: bool, mods: &[&str], nested: Option<&str>) -> tempfile_lite::Dir {
        let d = tempfile_lite::Dir::new();
        std::fs::create_dir_all(d.path().join("proc")).unwrap();
        std::fs::write(d.path().join("proc/cpuinfo"), format!("processor\t: 0\nflags\t\t: {flags}\n")).unwrap();
        if kvm {
            std::fs::create_dir_all(d.path().join("dev")).unwrap();
            std::fs::write(d.path().join("dev/kvm"), "").unwrap();
        }
        for m in mods {
            std::fs::create_dir_all(d.path().join("sys/module").join(m)).unwrap();
        }
        if let Some(n) = nested {
            std::fs::create_dir_all(d.path().join("sys/module/kvm_intel/parameters")).unwrap();
            std::fs::write(d.path().join("sys/module/kvm_intel/parameters/nested"), format!("{n}\n")).unwrap();
        }
        d
    }

    fn info(p: Provider, t: &str) -> CloudInfo {
        CloudInfo { provider: p, instance_type: t.into(), instance_id: "i-1".into(), region: "r".into(), zone: "z".into(), ..Default::default() }
    }
    fn st(r: &Report, n: &str) -> Status {
        r.checks.iter().find(|c| c.name == n).unwrap_or_else(|| panic!("no check {n}")).status
    }

    #[test]
    fn nested_capable_instance_passes() {
        let d = tree("fpu hypervisor vmx", true, &["kvm", "kvm_intel", "vhost_net", "tun", "bridge"], Some("Y"));
        let r = readiness(d.path(), info(Provider::Aws, "m8i.xlarge"), Some(100));
        assert!(r.ok(), "{:?}", r.checks);
        assert!(r.virtualized && !r.bare_metal && r.kvm_ready);
        assert_eq!(st(&r, "nested_for_guests"), Status::Pass);
    }

    #[test]
    fn instance_without_vmx_fails_with_provider_specific_remediation() {
        let d = tree("fpu hypervisor", false, &[], None);
        for (p, needle) in [
            (Provider::Aws, "NestedVirtualization=enabled"),
            (Provider::Gcp, "--enable-nested-virtualization"),
            (Provider::Azure, "Nested Virtualization: Supported"),
        ] {
            let r = readiness(d.path(), info(p, "t1.micro"), Some(100));
            assert!(!r.ok());
            let c = r.checks.iter().find(|c| c.name == "dev_kvm").unwrap();
            assert_eq!(c.status, Status::Fail);
            assert!(c.fix.contains(needle), "{p:?}: {}", c.fix);
            assert!(c.fix.contains("t1.micro"));
        }
    }

    #[test]
    fn bare_metal_has_no_hypervisor_flag() {
        let d = tree("fpu vmx", true, &["kvm", "kvm_intel"], None);
        let r = readiness(d.path(), info(Provider::Aws, "m7i.metal-24xl"), Some(500));
        assert!(r.bare_metal && !r.virtualized);
        let r = readiness(tree("fpu hypervisor vmx", true, &["kvm", "kvm_intel"], None).path(), info(Provider::Aws, "c7i.metal"), Some(500));
        assert!(r.bare_metal, ".metal type counts even if a flag is shown");
    }

    #[test]
    fn module_and_disk_thresholds() {
        let d = tree("hypervisor svm", true, &["kvm"], None);
        let r = readiness(d.path(), info(Provider::Other, ""), Some(3));
        assert_eq!(st(&r, "kernel_modules"), Status::Warn);
        assert!(r.checks.iter().find(|c| c.name == "kernel_modules").unwrap().fix.contains("kvm_amd"));
        assert_eq!(st(&r, "disk"), Status::Fail);
        assert_eq!(st(&readiness(d.path(), info(Provider::Other, ""), Some(10)), "disk"), Status::Warn);
        assert_eq!(st(&readiness(d.path(), info(Provider::Other, ""), None), "disk"), Status::Warn);
    }

    #[test]
    fn spot_is_a_warning_and_missing_metadata_is_a_warning() {
        let d = tree("hypervisor vmx", true, &["kvm", "kvm_intel"], None);
        let mut i = info(Provider::Gcp, "n2-standard-4");
        i.spot = true;
        i.metadata_error = "timeout".into();
        let r = readiness(d.path(), i, Some(100));
        assert!(r.ok());
        assert_eq!(st(&r, "spot"), Status::Warn);
        assert_eq!(st(&r, "metadata"), Status::Warn);
    }

    fn write(d: &tempfile_lite::Dir, rel: &str, body: &str) {
        let p = d.path().join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    }

    #[test]
    fn time_sync_is_found_or_the_provider_hint_is_shown() {
        let d = tree("hypervisor vmx", true, &["kvm", "kvm_intel"], None);
        let r = readiness(d.path(), info(Provider::Aws, "m8i.xlarge"), Some(100));
        let c = r.checks.iter().find(|c| c.name == "time_sync").unwrap();
        assert_eq!(c.status, Status::Warn);
        assert!(c.fix.contains("169.254.169.123"));
        for (p, needle) in [(Provider::Gcp, "metadata.google.internal"), (Provider::Azure, "/dev/ptp_hyperv")] {
            let r = readiness(d.path(), info(p, "x"), Some(100));
            assert!(r.checks.iter().find(|c| c.name == "time_sync").unwrap().fix.contains(needle));
        }
        write(&d, "run/chrony/chronyd.pid", "1\n");
        assert_eq!(st(&readiness(d.path(), info(Provider::Aws, "x"), Some(100)), "time_sync"), Status::Pass);
        let d2 = tree("hypervisor vmx", true, &["kvm", "kvm_intel"], None);
        write(&d2, "run/systemd/timesync/synchronized", "");
        assert_eq!(st(&readiness(d2.path(), info(Provider::Gcp, "x"), Some(100)), "time_sync"), Status::Pass);
    }

    #[test]
    fn mtu_and_bridge_checks_use_the_default_route_interface() {
        let d = tree("hypervisor vmx", true, &["kvm", "kvm_intel"], None);
        write(&d, "proc/net/route", "Iface\tDestination\tGateway\tFlags\nbr0\t00000000\t0101A8C0\t0003\nbr0\t0001A8C0\t00000000\t0001\n");
        write(&d, "sys/class/net/br0/mtu", "1460\n");
        std::fs::create_dir_all(d.path().join("sys/class/net/br0/bridge")).unwrap();
        let r = readiness(d.path(), info(Provider::Gcp, "n2-standard-4"), Some(100));
        let m = r.checks.iter().find(|c| c.name == "network_mtu").unwrap();
        assert!(m.detail.contains("1460") && m.detail.contains("1380"), "{}", m.detail);
        assert_eq!(st(&r, "network_bridge"), Status::Warn);
        // not a cloud: no network advice at all
        let r = readiness(d.path(), info(Provider::Other, ""), Some(100));
        assert!(r.checks.iter().all(|c| c.name != "network_mtu" && c.name != "network_bridge"));
    }

    #[test]
    fn overlay_mtu_rule() {
        assert_eq!((overlay_mtu_for(1500), overlay_mtu_for(1460), overlay_mtu_for(9001), overlay_mtu_for(1000)), (1420, 1380, 1420, 1280));
    }

    #[test]
    fn labels_skip_empty_and_non_cloud() {
        assert!(labels(&CloudInfo::default()).is_empty());
        let l = labels(&CloudInfo { provider: Provider::Aws, region: "us-east-1".into(), zone: "us-east-1b".into(), ..Default::default() });
        assert_eq!(l, vec![("cloud/provider".into(), "aws".into()), ("cloud/region".into(), "us-east-1".into()), ("cloud/zone".into(), "us-east-1b".into())]);
    }

    #[test]
    fn free_gib_reads_an_existing_parent() {
        assert!(free_gib(Path::new("/tmp/does/not/exist/yet")).is_some());
    }

    /// Minimal temp dir so the crate needs no new dev-dependency.
    mod tempfile_lite {
        use std::path::{Path, PathBuf};
        pub struct Dir(PathBuf);
        impl Dir {
            pub fn new() -> Self {
                use std::sync::atomic::{AtomicU32, Ordering};
                static N: AtomicU32 = AtomicU32::new(0);
                let p = std::env::temp_dir().join(format!("machina-cloud-test-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
                std::fs::create_dir_all(&p).unwrap();
                Dir(p)
            }
            pub fn path(&self) -> &Path {
                &self.0
            }
        }
        impl Drop for Dir {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
    }
}
