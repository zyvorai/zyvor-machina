// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

export type MachinaClientOptions = {
  baseUrl: string
  token?: string
  username?: string
  password?: string
}

export type CreateVmOptions = {
  name: string
  project?: string
  vcpus?: number
  memory?: string
  diskSize?: string
  storageClass?: string
  network?: string
  hostId?: string
  tags?: string[]
  desiredState?: 'running' | 'stopped'
  /**
   * OS image, "name" or "name@version" (see listTemplates). Without one the disk is blank. If no machine of this name
   * is defined on the host but a disk file of its name is left there, the agent DELETES that file and builds a new one.
   */
  template?: string
  /** Login user; the controller uses "ubuntu" when empty. */
  cloudInitUser?: string
  sshPublicKey?: string
  /** cloud-config or script, at most 16 KiB. The controller stores it as written. */
  userData?: string
}

export type Template = {
  id: string
  name: string
  version: string
  os_family: string | null
  category: string
  description: string
  cloud_init: boolean
  project: string
  visibility: string
}

export class MachinaClient {
  private baseUrl: string
  private headers: Record<string, string>

  constructor(opts: MachinaClientOptions) {
    this.baseUrl = opts.baseUrl.replace(/\/$/, '')
    const headers: Record<string, string> = { 'Content-Type': 'application/json' }
    if (opts.token) {
      headers.Authorization = `Bearer ${opts.token}`
    } else if (opts.username && opts.password) {
      headers.Authorization = `Basic ${btoa(`${opts.username}:${opts.password}`)}`
    }
    this.headers = headers
  }

  private async fetch<T>(path: string, init?: RequestInit): Promise<T> {
    const res = await fetch(`${this.baseUrl}${path}`, {
      ...init,
      headers: { ...this.headers, ...(init?.headers as Record<string, string> | undefined) },
    })
    if (!res.ok) {
      throw new Error(`Machina API ${path} failed: HTTP ${res.status}`)
    }
    return res.json() as Promise<T>
  }

  health() {
    return this.fetch<{ status: string }>('/api/v1/health')
  }

  listHosts() {
    return this.fetch<Array<{ id: string; hostname: string; state: string }>>('/api/v1/hosts')
  }

  listVms(managed?: boolean) {
    const q = managed === undefined ? '' : `?managed=${managed}`
    return this.fetch<Array<{ id: string; name: string; observed_state: string }>>(`/api/v1/vms${q}`)
  }

  listTemplates(project?: string) {
    const q = project ? `?project=${encodeURIComponent(project)}` : ''
    return this.fetch<Template[]>(`/api/v1/templates${q}`)
  }

  createVm(o: CreateVmOptions) {
    const cloudInit = {
      user: o.cloudInitUser || undefined,
      ssh_pubkey: o.sshPublicKey || undefined,
      user_data: o.userData || undefined,
    }
    return this.fetch<{ task_id: string; status: string; operation: string }>('/api/v1/vms', {
      method: 'POST',
      body: JSON.stringify({
        api_version: 'virt.zyvor.dev/v1',
        kind: 'VirtualMachine',
        metadata: { name: o.name, project: o.project || undefined },
        spec: {
          cpu: { sockets: 1, cores: Math.max(1, o.vcpus ?? 1) },
          memory: o.memory ?? '2Gi',
          storage: [{ name: 'root', size: o.diskSize ?? '20Gi', class: o.storageClass ?? 'silver' }],
          network: [{ network: o.network ?? 'default', ip_mode: 'dhcp' }],
          firmware: 'bios',
          graphics: { type: 'vnc', listen: '127.0.0.1' },
          template_ref: o.template || undefined,
          cloud_init: Object.values(cloudInit).some(Boolean) ? cloudInit : undefined,
        },
        host_id: o.hostId || undefined,
        tags: o.tags ?? [],
        desired_state: o.desiredState ?? 'running',
      }),
    })
  }

  developerOverview() {
    return this.fetch<{ summary: string; openapi_url: string }>('/api/v1/developer/overview')
  }

  observabilityOverview() {
    return this.fetch<{ summary: string; slos: Array<{ name: string; current_pct: number; status: string }> }>(
      '/api/v1/observability/overview',
    )
  }

  operationsOverview() {
    return this.fetch<{ summary: string; runbook_count: number }>('/api/v1/operations/overview')
  }

  executeRunbook(incident: string, context: Record<string, unknown> = {}) {
    return this.fetch<{ summary: string; steps: string[] }>(
      `/api/v1/operations/runbooks/${encodeURIComponent(incident)}/execute`,
      { method: 'POST', body: JSON.stringify({ context }) },
    )
  }
}

export { MachinaClient as default }
