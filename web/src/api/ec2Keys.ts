// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

// Access keys for the EC2-compatible endpoint (controller::api::ec2). Admin only.
// The secret is in the create response and nowhere else; callers must not store or log it.

import { platformFetch } from './platform'

export interface Ec2AccessKey {
  access_key_id: string
  username: string
  role: string
  description: string
  /** UTC, "YYYY-MM-DD HH:MM:SS". */
  created_at: string
  last_used_at: string | null
  revoked: boolean
}

export interface NewEc2AccessKey {
  access_key_id: string
  secret_access_key: string
  username: string
  role: string
}

export const listEc2AccessKeys = () => platformFetch<Ec2AccessKey[]>('/api/v1/ec2/access-keys')

export const createEc2AccessKey = (description: string) =>
  platformFetch<NewEc2AccessKey>('/api/v1/ec2/access-keys', { method: 'POST', body: JSON.stringify({ description }) })

export const revokeEc2AccessKey = (id: string) =>
  platformFetch<{ revoked: string }>(`/api/v1/ec2/access-keys/${encodeURIComponent(id)}`, { method: 'DELETE' })
