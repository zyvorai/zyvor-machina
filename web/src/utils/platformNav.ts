// Copyright 2027 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import React from 'react'
import { navLabel, relabel } from './navLabels'
import {
  LayoutDashboard,
  Monitor,
  Server,
  Package,
  Settings,
  Cpu,
  ShieldAlert,
  Shield,
  UserPlus,
  Wrench,
  BrainCircuit,
  Cog,
  Building2,
  Home,
  Cloud,
  HardDrive,
  Network, MessageSquare,
} from 'lucide-react'

export interface PlatformNavItem {
  to: string
  label: string
  icon: React.ReactNode
  /** Optional Go-menu subsection header (not shown in sidebar). */
  subsection?: string
}

export interface PlatformNavSection {
  label: string
  items: PlatformNavItem[]
  /** macOS Finder-style collapsible section */
  collapsible?: boolean
  defaultCollapsed?: boolean
}

const ic = (Icon: React.ComponentType<{ className?: string }>) =>
  React.createElement(Icon, { className: 'w-4 h-4' })

/** macOS 26 Tahoe–style Finder sidebar — Zeus OS 1:1 (host + platform). */
const RAW_PLATFORM_SIDEBAR: PlatformNavSection[] = [
  {
    label: 'Favorites',
    items: [
      { to: '/platform', label: 'Overview', icon: ic(LayoutDashboard) },
      { to: '/', label: 'Dashboard', icon: ic(Home) },
      { to: '/vms', label: 'Host Virtual Machines', icon: ic(Monitor) },
      { to: '/platform/vms', label: 'Virtual Machines', icon: ic(Monitor) },
      { to: '/platform/hosts', label: 'Hosts', icon: ic(Server) },
      { to: '/platform/settings', label: 'Settings', icon: ic(Settings) },
    ],
  },
  {
    label: 'Host',
    collapsible: true,
    items: [
      { to: '/vms', label: 'Host Virtual Machines', icon: ic(Monitor) },
      { to: '/create', label: 'Create VM', icon: ic(Cpu) },
      { to: '/networks', label: 'Networks', icon: ic(Network) },
      { to: '/storage', label: 'Storage', icon: ic(HardDrive) },
      { to: '/fleet-cloud', label: 'Fleet Cloud', icon: ic(Cloud) },
      { to: '/containers', label: 'Containers', icon: ic(Package) },
    ],
  },
  {
    label: 'Fleet',
    collapsible: true,
    items: [
      { to: '/platform/ai', label: 'AI Assistant', icon: ic(Cpu) },
      { to: '/platform/ai/assistant', label: 'Assistant', icon: ic(MessageSquare) },
      { to: '/platform/ai/configure', label: 'Configure AI', icon: ic(Cog) },
      { to: '/platform/ai-providers', label: 'AI Providers', icon: ic(BrainCircuit) },
      { to: '/platform/enroll', label: 'Add Host', icon: ic(UserPlus) },
    ],
  },
  {
    label: 'Platform',
    collapsible: true,
    items: [
      { to: '/platform/datacenter', label: 'Datacenter View', icon: ic(Building2) },
      { to: '/platform/infrastructure', label: 'Infrastructure', icon: ic(Server) },
      { to: '/platform/workloads', label: 'Workloads', icon: ic(Package) },
      { to: '/platform/operations', label: 'Operations', icon: ic(Wrench) },
      { to: '/platform/upgrade', label: 'Agent Upgrades', icon: ic(Cog) },
      { to: '/platform/administration', label: 'Administration', icon: ic(Settings) },
      { to: '/platform/zeus/security', label: 'Security Center', icon: ic(ShieldAlert) },
      { to: '/platform/zeus/security/firewall', label: 'Firewall', icon: ic(Shield) },
    ],
  },
]

export const PLATFORM_SIDEBAR: PlatformNavSection[] = RAW_PLATFORM_SIDEBAR.map((s) => ({ ...s, items: relabel(s.items) }))

/** Normal-tier sidebar favorites (flat list). */
export const NORMAL_FAVORITE_PATHS = [
  '/platform',
  '/',
  '/vms',
  '/platform/vms',
  '/platform/hosts',
  '/platform/settings',
] as const

const RAW_PLATFORM_PAGE_LABELS: Record<string, string> = {
  '/platform': 'Overview',
  '/platform/vms': 'Finder',
  '/platform/applications': 'Applications',
  '/platform/apps': 'Container Apps',
  '/platform/hosts': 'Hosts',
  '/platform/hosts/finder': 'Virtual Machines',
  '/platform/integrations': 'Apps & Integrations',
  '/platform/infrastructure': 'Infrastructure',
  '/platform/workloads': 'Workloads',
  '/platform/administration': 'Administration',
  '/platform/resources': 'Infrastructure',
  '/platform/operations': 'Operations',
  '/platform/storage': 'Storage',
  '/platform/gpu': 'GPUs',
  '/platform/networks': 'Networks',
  '/platform/content': 'Images & ISOs',
  '/platform/templates': 'Templates',
  '/platform/cloud-init': 'Cloud-Init',
  '/platform/network-canvas': 'Network Map',
  '/platform/datacenter': 'Datacenter View',
  '/platform/fleet-snapshots': 'Fleet Snapshots',
  '/platform/migration': 'Migration Assistant',
  '/platform/backups': 'Backups',
  '/platform/placement': 'Disaster Recovery',
  '/platform/tasks': 'Tasks',
  '/platform/notifications': 'Alerts',
  '/platform/activity': 'Monitoring',
  '/platform/maintenance': 'Software Update',
  '/platform/recommendations': 'Recommendations',
  '/platform/blueprints': 'Shortcuts',
  '/platform/ai': 'AI Assistant',
  '/platform/soc': 'Security Operations Center',
  '/platform/zeus/security': 'Security Center',
  '/platform/ai/security/hunt': 'Threat Hunting',
  '/platform/ai/security/enforcement': 'Runtime Enforcement',
  '/platform/ai/security/native-bpf': 'Native eBPF',
  '/platform/ai/security/network-policies': 'VM Network Policies',
  '/platform/zeus/security/firewall': 'Firewall',
  '/platform/zeus/security/ports': 'Open Ports',
  '/platform/zeus/security/services': 'Allowed Apps',
  '/platform/zeus/security/activity': 'Firewall Activity',
  '/platform/zeus/security/compliance': 'Firewall Compliance',
  '/platform/zeus/security/k8s': 'K8s Firewall',
  '/platform/zeus/security/cloud': 'Cloud Security Groups',
  '/platform/zeus/security/connectivity': 'Connectivity Matrix',
  '/platform/topology': 'Topology',
  '/platform/observability': 'Observability',
  '/platform/developer': 'SDK & Terraform',
  '/platform/enterprise': 'Enterprise Features',
  '/platform/users': 'Users & Groups',
  '/platform/projects': 'Projects',
  '/platform/reports': 'Reports',
  '/platform/support': 'Support',
  '/platform/settings': 'Settings',
  '/platform/enroll': 'Add Host',
  '/platform/events': 'Console',
  '/platform/webhooks': 'Webhooks',
  '/platform/api-keys': 'API Keys',
  '/platform/policy': 'Policy & Quotas',
  '/platform/zeus/security/policies': 'Firewall Policies',
  '/platform/ai-providers': 'AI Providers',
  '/platform/ai/assistant': 'Assistant',
  '/platform/ai/configure': 'Configure AI',
  '/platform/ha': 'High Availability',
  '/platform/baremetal': 'Bare Metal',
  '/platform/storage-tiers': 'Storage Tiers',
  '/platform/marketplace': 'Marketplace',
  '/platform/upgrade': 'Agent Upgrades',
  '/platform/mission-control/live': 'Live Wall',
  '/platform/create-iso': 'Create ISO',
  '/platform/create-advanced': 'Advanced Create',
  '/platform/vm-builder': 'VM Builder',
  '/platform/ai/rightsizing': 'Rightsizing',
  '/platform/ai/incidents': 'Incidents',
  '/platform/ai/approvals': 'Approvals',
}

/** Window / tab titles by path; the label table in navLabels.ts wins over the entries above. */
export const PLATFORM_PAGE_LABELS: Record<string, string> = Object.fromEntries(
  Object.entries(RAW_PLATFORM_PAGE_LABELS).map(([path, label]) => [path, navLabel(path, label)]),
)
