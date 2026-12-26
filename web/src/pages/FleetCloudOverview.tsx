// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { Link } from 'react-router'
import { Cloud, Server, HardDrive, Plus, Globe, Camera } from 'lucide-react'
import PageLayout from '../components/FleetCloudPage'

const DESTINATIONS = [
  {
    to: '/fleet-cloud/instances',
    icon: Server,
    title: 'Instances',
    description: 'Start, stop, console, volumes, and security groups.',
  },
  {
    to: '/fleet-cloud/images',
    icon: HardDrive,
    title: 'Images',
    description: 'Golden images on this hypervisor.',
  },
  {
    to: '/fleet-cloud/create',
    icon: Plus,
    title: 'Create instance',
    description: 'Image, flavor, network, keypair, cloud-init.',
  },
  {
    to: '/fleet-cloud/volumes',
    icon: HardDrive,
    title: 'Volumes',
    description: 'Create, clone, attach, snapshot.',
  },
  {
    to: '/fleet-cloud/flavors',
    icon: Cloud,
    title: 'Flavors',
    description: 'Size catalog for new instances.',
  },
  {
    to: '/fleet-cloud/floating-ips',
    icon: Globe,
    title: 'Floating IPs',
    description: 'Allocate, associate, release.',
  },
  {
    to: '/fleet-cloud/volume-snapshots',
    icon: Camera,
    title: 'Volume snapshots',
    description: 'Snapshot list and restore.',
  },
] as const

export default function FleetCloudOverviewPage() {
  return (
    <PageLayout
      title="Fleet Cloud"
      actions={(
        <Link to="/fleet-cloud/create" className="btn-primary inline-flex items-center gap-2">
          <Plus className="w-4 h-4" />
          Create instance
        </Link>
      )}
    >
      <ul className="clean-card clean-links">
        {DESTINATIONS.map(({ to, title, description, icon: Icon }) => (
          <li key={to}>
            <Link to={to} className="clean-row">
              <Icon className="w-5 h-5 text-[var(--text-muted)]" aria-hidden />
              <span className="min-w-0 flex-1">
                <span className="block font-medium">{title}</span>
                <span className="block text-sm clean-dim">{description}</span>
              </span>
              <span className="clean-dim" aria-hidden>›</span>
            </Link>
          </li>
        ))}
      </ul>
    </PageLayout>
  )
}
