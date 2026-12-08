// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

/** An invented three-host fleet, used only to draw the documentation screenshots. */

const now = () => new Date().toISOString()

const hosts = [
  { id: 'h1', hostname: 'kvm-01', address: '10.20.0.11', cpu: 42, used: 148, total: 256 },
  { id: 'h2', hostname: 'kvm-02', address: '10.20.0.12', cpu: 31, used: 112, total: 256 },
  { id: 'h3', hostname: 'kvm-03', address: '10.20.0.13', cpu: 57, used: 301, total: 512 },
].map((h, i) => ({
  id: h.id,
  hostname: h.hostname,
  address: h.address,
  state: 'online',
  maintenance_mode: false,
  agent_grpc_addr: `${h.address}:50051`,
  vm_count: 4,
  cpu_percent: h.cpu,
  memory_used_mib: h.used * 1024,
  memory_total_mib: h.total * 1024,
  fenced: false,
  schedulable: true,
  validation_status: 'ok',
  last_heartbeat_at: now(),
  site: 'Pune',
  rack: 'R1',
  rack_u: 10 + i * 2,
  tags: [],
  transport: 'mtls',
}))

// name, host, vCPUs, GiB, project, CPU %, running
const machines: Array<[string, number, number, number, string, number, boolean]> = [
  ['web-01', 0, 4, 8, 'production', 38, true],
  ['web-02', 1, 4, 8, 'production', 41, true],
  ['api-01', 0, 8, 16, 'production', 55, true],
  ['db-01', 2, 16, 64, 'production', 62, true],
  ['db-02', 1, 16, 64, 'production', 24, true],
  ['cache-01', 2, 4, 32, 'production', 18, true],
  ['ci-runner-01', 2, 8, 16, 'tools', 71, true],
  ['ci-runner-02', 2, 8, 16, 'tools', 12, true],
  ['grafana-01', 0, 2, 4, 'tools', 9, true],
  ['vpn-gw', 1, 2, 4, 'tools', 6, true],
  ['win-ad-01', 1, 4, 16, 'corp', 14, true],
  ['staging-web', 0, 2, 4, 'staging', 0, false],
]

const vms = machines.map(([name, host, vcpus, gib, project, , running], i) => ({
  id: `v${i + 1}`,
  name,
  host_id: hosts[host].id,
  desired_state: running ? 'running' : 'stopped',
  observed_state: running ? 'running' : 'stopped',
  lifecycle_phase: 'idle',
  last_error: '',
  managed: true,
  uuid: `00000000-0000-4000-8000-0000000000${String(i + 1).padStart(2, '0')}`,
  vcpus,
  memory_mib: gib * 1024,
  ha_enabled: project === 'production',
  project,
  tags: [project],
  inventory_source: 'libvirt',
  last_seen_at: now(),
  guest_ip: running ? `10.20.4.${21 + i}` : null,
  guest_tools_status: running ? 'connected' : null,
}))

const running = vms.filter((v) => v.observed_state === 'running').length
const memTotal = hosts.reduce((n, h) => n + h.memory_total_mib, 0)
const memUsed = hosts.reduce((n, h) => n + h.memory_used_mib, 0)

function metrics(id: string) {
  const i = Number(id.slice(1)) - 1
  const [name, , vcpus, gib, , cpu, up] = machines[i] ?? machines[0]
  const used = Math.round(gib * 1024 * (0.35 + (cpu % 40) / 100))
  return {
    name,
    state: up ? 'running' : 'stopped',
    running: up,
    cpu_percent: cpu,
    cpu_time_ns: 0,
    vcpus,
    memory_total_mb: gib * 1024,
    memory_used_mb: up ? used : 0,
    memory_pct: up ? Math.round((used / (gib * 1024)) * 100) : 0,
    disk_rd_bytes: 4_200_000_000,
    disk_wr_bytes: 1_900_000_000,
    net_rx_bytes: 820_000_000,
    net_tx_bytes: 640_000_000,
  }
}

const mission = {
  sites: [
    {
      name: 'Pune',
      racks: [{ name: 'R1', hosts }],
    },
  ],
  unassigned_hosts: [],
  summary: { hosts: hosts.length, vms: vms.length, hosts_online: hosts.length, health_pct: 100 },
}

const bpfStatus = {
  available: true,
  programs_compiled: true,
  version: '0.5.0',
  features: { kernel: '6.14.0', btf: true, tcx: true, lsm_bpf: true, cgroup2: true, fentry: true, sched_ext: true, xsk: true },
  mode: { mode: 'observe' },
  policies_total: 6,
  policies_enabled: 5,
  interfaces: ['web-01', 'api-01', 'db-01', 'ci-runner-01'].map((vm, i) => ({
    name: `vnet${i}`,
    ifindex: 20 + i,
    vm,
    scope: 0,
    flags: ['tcx'],
    guest_side: false,
    xdp: false,
    qos_egress_bps: 0,
    qos_ingress_bps: 0,
  })),
  counters: { flows_opened: 18432, drops: 27, anomalies: 2 },
  telemetry: { exec: true, fork: false, connect: true, flows: true, dns: true, l7: true, file_watch: [], iface_patterns: ['vnet*', 'tap*'] },
  cgroups: [],
  tracepoints: [],
  notes: [],
}

export function sampleRoutes(path: string): unknown {
  const metric = /^\/api\/v1\/vms\/(v\d+)\/metrics$/.exec(path)
  if (metric) return metrics(metric[1])
  switch (path) {
    case '/api/v1/hosts':
      return hosts
    case '/api/v1/vms':
      return vms
    case '/api/v1/vms/guest-ips/batch':
      return { ips: Object.fromEntries(vms.map((v) => [v.id, v.guest_ip])) }
    case '/api/v1/cluster':
      return { id: 'c1', name: 'pune-prod', ha_enabled: true, drs_enabled: true }
    case '/api/v1/fleet/mission':
      return mission
    case '/api/v1/fleet/finder':
      return {
        summary: `${vms.length} VM(s) · ${running} running`,
        smart_folders: [
          { id: 'all', label: 'All VMs', count: vms.length, icon: 'all' },
          { id: 'running', label: 'Running', count: running, icon: 'running' },
        ],
        tags: ['production', 'tools', 'staging', 'corp'].map((tag) => ({ tag, count: vms.filter((v) => v.project === tag).length })),
        projects: ['production', 'tools', 'staging', 'corp'].map((project) => ({ project, count: vms.filter((v) => v.project === project).length })),
      }
    case '/api/v1/fleet/desktop':
      return {
        summary: 'All hosts online',
        zyra_status: 'healthy',
        zeus_highlights: [],
        slo_count: 4,
        slo_breach_count: 0,
        p95_latency_ms: 38,
        hosts_online: 3,
        hosts_total: 3,
        vm_count: vms.length,
        active_tasks: 0,
        failed_tasks_24h: 0,
        unread_notifications: 0,
        pressure_hosts: 0,
        linux_summary: 'All hosts healthy',
      }
    case '/api/v1/reports/capacity':
      return {
        hosts_online: 3,
        hosts_offline: 0,
        total_vms: vms.length,
        running_vms: running,
        memory_total_mib: memTotal,
        memory_used_mib: memUsed,
        memory_headroom_mib: memTotal - memUsed,
        avg_cpu_percent: 43,
        storage_used_gib: 6120,
        storage_capacity_gib: 14400,
        estimated_small_vms_addable: 48,
      }
    case '/api/v1/templates/missing-images':
      return { missing: [], total: 0 }
    case '/api/v1/fleet/storage':
      return {
        summary: '2 pools',
        pool_count: 2,
        tier_count: 2,
        total_capacity_gib: 14400,
        total_used_gib: 6120,
        pools_over_85_pct: 0,
        smart_failure_count: 0,
        smart_hosts_affected: 0,
        smart_hosts_sampled: 3,
        pools: [
          { id: 'p1', name: 'nvme', storage_class: 'ssd', used_gib: 2940, capacity_gib: 4800, used_pct: 61, status: 'active' },
          { id: 'p2', name: 'capacity', storage_class: 'hdd', used_gib: 3180, capacity_gib: 9600, used_pct: 33, status: 'active' },
        ],
        smart_disks: [],
      }
    case '/api/v1/fleet/network':
      return {
        summary: '3 networks · 3 hosts online',
        network_count: 3,
        segment_count: 3,
        ipam_pool_count: 2,
        hosts_online: 3,
        deny_east_west_count: 1,
        segments: [],
      }
    case '/api/v1/networks/live':
      return {
        host_id: 'h1',
        networks: ['default', 'apps', 'storage'].map((name, i) => ({ name, active: true, persistent: true, autostart: true, bridge: `virbr${i}` })),
      }
    case '/api/v1/storage/pools/live':
      return {
        host_id: 'h1',
        pools: [
          { name: 'nvme', state: 'active', path: '/var/lib/libvirt/images', capacity_gb: 4800, allocation_gb: 2940, available_gb: 1860, autostart: true },
          { name: 'capacity', state: 'active', path: '/srv/capacity', capacity_gb: 9600, allocation_gb: 3180, available_gb: 6420, autostart: true },
        ],
      }
    case '/api/v1/ai/zyra/summary':
      return {
        status: 'healthy',
        tagline: 'Three hosts, no open incidents',
        hosts_online: 3,
        vm_count: vms.length,
        monthly_cost_usd: 4180,
        security_risk: 'low',
        compliance_grade: 'A',
        highlights: ['db-01 is the busiest database', 'staging-web is stopped'],
      }
    case '/api/v1/ai/fleet/summary':
      return { summary: `${vms.length} VMs · ${running} running`, highlights: [], status: 'healthy' }
    case '/api/v1/ai/remediate/hub':
      return {
        summary: '3 suggestions waiting for review',
        items: [
          { id: 'r1', source: 'capacity', label: 'Move ci-runner-02 to kvm-02 to even out memory', review: 'needs approval', action: 'migrate', priority: 2, risk: 'low' },
          { id: 'r2', source: 'backup', label: 'Add a nightly backup for grafana-01', review: 'no backup yet', action: 'backup', priority: 2, risk: 'low' },
          { id: 'r3', source: 'rightsizing', label: 'win-ad-01 has used under 30% of its memory for 14 days', review: '8 GiB would be enough', action: 'resize', priority: 3, risk: 'low' },
        ],
      }
    case '/api/v1/zeus-security/status':
      return {
        fabric_reachable: true,
        native_bpf: { enabled: true, reachable: true, hosts_total: 3, hosts_reachable: 3, enforcing_hosts: 0, version: '0.5.0', summary: 'machina-bpfd healthy on 3/3 hosts' },
        zeus_firewall: { ready: true },
      }
    case '/api/v1/zeus-security/fleet/threat':
      return { fleet_threat_score: 96, firewall_targets: 3, critical_events: [], native_bpf: { fleet_threat_score: 96 }, security_graph_summary: '15 nodes · 22 edges' }
    case '/api/v1/zeus-security/fleet/timeline':
      return { events: [] }
    case '/api/v1/zeus-security/fabric/health':
      return { status: 'healthy', sensors_total: 3, sensors_healthy: 3, summary: '3 sensors healthy', issues: [] }
    case '/api/v1/zeus-security/fleet/sensors':
      return {
        summary: '3 hosts · 3 healthy machina-bpfd',
        sensors: hosts.map((h) => ({ host_id: h.id, status: 'healthy', version: '0.5.0', kind: 'machina-bpf' })),
        matrix: hosts.map((h) => ({ host_id: h.id, hostname: h.hostname, host_state: 'online', sensor_status: 'healthy' })),
      }
    case '/api/v1/zeus-firewall/overview':
      return {
        summary: '3 targets monitored',
        critical_count: 0,
        warning_count: 0,
        profiles: ['ProductionServer'],
        targets: hosts.map((h) => ({ id: h.id, name: h.hostname, hostname: h.hostname, kind: 'host', risk: 'low', score: 94, open_ports: 3, enabled: true, backend: 'nftables', agent_reachable: true, blocked_today: 12, profile: 'ProductionServer' })),
      }
    case '/api/v1/ha/status':
      return { status: { enabled_vms: vms.filter((v) => v.ha_enabled).length, offline_hosts: 0, recent_events: 0 }, events: [] }
    case '/api/v1/bpf/status':
      return bpfStatus
    case '/api/v1/bpf/health':
      return { drop_reasons: [], tcp: [], connect: [], pressure: [] }
    case '/api/v1/bpf/anomalies':
      return []
    default:
      return undefined
  }
}
