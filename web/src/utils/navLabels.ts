// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

/**
 * One name per destination. Menus, flyouts, the mobile sheet, section bars, tab strips, the palette
 * and the browser title all take their label from here, so a page is called the same thing
 * everywhere. Page headings are not touched: where a heading already says the same thing, the label
 * here matches it.
 *
 * Keys are a path, or a path with a query for destinations that are a tab of a page. A path with a
 * query is only ever matched exactly, so `/platform/ai?tab=fleet` never takes the label of
 * `/platform/ai`.
 */
export const NAV_LABELS: Record<string, string> = {
  '/': 'Host Dashboard',
  '/vms': 'Host Virtual Machines',
  '/create': 'Create Host VM',
  '/networks': 'Host Networks',
  '/storage': 'Host Storage',
  '/platform': 'Dashboard',
  '/platform/infrastructure': 'Infrastructure Overview',
  '/platform/operations': 'Operations Overview',
  '/platform/administration': 'Administration Overview',
  '/platform/workloads': 'Workloads Overview',
  '/platform/ai': 'AI Assistant',
  '/platform/vms': 'Virtual Machines',
  '/platform/hosts': 'Hosts',
  '/platform/hosts/finder': 'Virtual Machines by Host',
  '/platform/datacenter': 'Datacenter',
  '/platform/reports': 'Reports',
  '/platform/events': 'Event Log',
  '/platform/backups': 'Backups',
  '/platform/maintenance': 'Software Updates',
  '/platform/upgrade': 'Agent Updates',
  '/platform/migration': 'Migration Assistant',
  '/platform/fleet-snapshots': 'Snapshots',
  '/platform/blueprints': 'Blueprints',
  '/platform/soc': 'Security Operations',
  '/fleet-cloud': 'Cloud Overview',
  '/fleet-cloud/create': 'New Instance',
  '/fleet-cloud/vpcs': 'VPC Networks',
  '/fleet-cloud/networking': 'Cloud Networks',
  '/fleet-cloud/heat': 'Stacks',
  '/fleet-cloud/qos': 'QoS Limits',
  '/platform/applications': 'Applications',
  '/platform/apps': 'Container Apps',
  '/containers': 'Containers',
  '/platform/k8s-clusters': 'Kubernetes',
  '/platform/enroll': 'Add Host',
  '/platform/vm-builder': 'New VM',
  '/platform/zeus/security': 'Security Center',
  '/platform/zeus/security/firewall': 'Firewall',
  '/platform/ai/security/hunt': 'Threat Hunting',
  '/platform/ai/security/native-bpf': 'Native eBPF',
  '/platform/zeus/security/activity': 'Firewall Activity',
  '/platform/zeus/security/compliance': 'Firewall Compliance',
  '/platform/zeus/security/k8s': 'Kubernetes Firewall',
  '/platform/zeus/security/cloud': 'Cloud Security Groups',
  '/platform/zeus/security/connectivity': 'Connectivity Matrix',
  '/platform/zeus/security/services': 'Allowed Apps',
  '/platform/zeus/security/ports': 'Open Ports',
  '/platform/zeus/security/policies': 'Policy Studio',
  '/platform/ai/security/enforcement': 'Runtime Enforcement',
  '/platform/users': 'Users & Groups',
  '/platform/policy': 'Policy & Quotas',
  '/platform/enterprise': 'Enterprise Features',
  '/platform/developer': 'Developer Hub',
  '/platform/cloud-init': 'Cloud-Init',
  '/platform/ai?tab=baremetal': 'Bare Metal Setup',
  '/platform/integrations': 'Integrations',
  '/platform/settings?section=integrations': 'Integrations',
  '/k8s': 'Kubernetes',
  '/k8s/workloads': 'Kubernetes Workloads',
  '/containers/pods': 'Container Pods',
  '/snapshots': 'Host Snapshots',
  '/backups': 'Host Backups',
  '/settings': 'Host Settings',
  '/host-ssh': 'Host SSH',
  '/api-docs': 'API Docs',
  '/events': 'Live Metrics',
  '/jobs': 'Daemon Jobs',
  '/devices': 'Host Devices',
  '/services': 'Host Services',
  '/logs': 'System Logs',
  '/audit': 'Audit Log',
}

/**
 * Names a destination used to go by, kept searchable in the palette so muscle memory and old docs
 * still find it. Never shown as a label.
 */
export const LEGACY_NAMES: Record<string, string[]> = {
  '/platform': ['Overview'],
  '/fleet-cloud/vpcs': ['VPCs & elastic compute'],
  '/fleet-cloud/networking': ['Networking'],
  '/fleet-cloud/qos': ['VM QoS'],
  '/platform/vm-builder': ['VM Builder'],
  '/': ['Dashboard'],
  '/vms': ['Virtual Machines', 'VMs'],
  '/create': ['Create VM', 'New VM'],
  '/networks': ['Networks'],
  '/storage': ['Storage', 'Storage Pools', 'Pools'],
  '/platform/vms': ['Finder', 'Machine Finder', 'VMs'],
  '/platform/hosts': ['Machines'],
  '/platform/hosts/finder': ['Finder', 'Machine Finder'],
  '/platform/datacenter': ['Clusters', 'Datacenter View'],
  '/platform/reports': ['Capacity'],
  '/platform/events': ['Events', 'Console'],
  '/platform/backups': ['Backup & Restore'],
  '/platform/maintenance': ['Upgrades', 'Maintenance', 'Software Update'],
  '/platform/upgrade': ['Agent Upgrades'],
  '/platform/migration': ['Migration', 'Import VM'],
  '/platform/fleet-snapshots': ['Fleet Snapshots'],
  '/platform/blueprints': ['Shortcuts', 'Launchpad'],
  '/platform/soc': ['SOC', 'Security Operations Center'],
  '/platform/zeus/security': ['Zeus', 'Security'],
  '/platform/zeus/security/activity': ['Activity', 'Security Activity'],
  '/platform/zeus/security/compliance': ['Compliance'],
  '/platform/zeus/security/k8s': ['K8s Firewall', 'Kubernetes Security'],
  '/platform/zeus/security/cloud': ['Cloud SGs', 'Cloud Security', 'Security Groups'],
  '/platform/zeus/security/connectivity': ['Connectivity'],
  '/platform/zeus/security/services': ['Service Guard', 'Services'],
  '/platform/zeus/security/ports': ['Port Control'],
  '/platform/zeus/security/policies': ['Policies', 'Firewall Policies'],
  '/platform/ai/security/enforcement': ['Enforcement'],
  '/platform/users': ['Users', 'Groups'],
  '/platform/policy': ['Policy', 'Policies', 'Quotas'],
  '/platform/enterprise': ['Enterprise'],
  '/platform/developer': ['SDK & Terraform', 'Terraform'],
  '/platform/ai': ['AI', 'Assistant'],
  '/platform/ai?tab=baremetal': ['Bare Metal'],
  '/platform/infrastructure': ['Infra', 'Resources'],
  '/platform/operations': ['Ops'],
  '/platform/administration': ['Admin'],
  '/platform/storage-atlas': ['Atlas'],
  '/platform/network-canvas': ['Canvas'],
  '/platform/mission-control/live': ['Mission Control', 'Wall'],
  '/platform/enroll': ['Enroll', 'Join host'],
  '/k8s/workloads': ['K8s Workloads', 'KubeVirt'],
  '/devices': ['Node Devices'],
  '/services': ['Services', 'Systemd'],
  '/backups': ['Backups'],
  '/snapshots': ['Snapshots'],
  '/settings': ['Settings'],
  '/fleet-cloud': ['Fleet Cloud', 'Fleet Cloud Overview', 'OpenStack', 'Cloud'],
  '/fleet-cloud/heat': ['Heat', 'Heat Orchestration'],
  '/fleet-cloud/keypairs': ['Keys', 'SSH keys'],
  '/fleet-cloud/server-groups': ['Groups'],
  '/fleet-cloud/volume-snapshots': ['Snapshots'],
  '/fleet-cloud/security-groups': ['Security'],
  '/fleet-cloud/create': ['Create', 'Create Instance'],
  '/fleet-cloud/chaos': ['Chaos', 'Game days'],
}

/** The canonical label for a destination, or `fallback` when none is registered. */
export function navLabel(to: string, fallback: string): string {
  return NAV_LABELS[to] ?? fallback
}

/** Old names for a destination, matched exactly like labels. */
export function legacyNames(to: string): string[] {
  return LEGACY_NAMES[to] ?? []
}

/** Relabel a list of `{ to, label }` items by the canonical table. */
export function relabel<T extends { to: string; label: string }>(items: T[]): T[] {
  return items.map((item) => {
    const label = navLabel(item.to, item.label)
    return label === item.label ? item : { ...item, label }
  })
}
