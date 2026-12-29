// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

// Container apps on the controller (experimental). Shapes mirror controller/src/api/apps.rs.

import { platformFetch } from './platform'

export interface AppCopy {
  id: string
  /** Empty when the host's name could not be found. */
  host: string
  image: string
  /** `running`, `pending`, `failed`, `unknown` or whatever the container engine reports. */
  state: string
  attempts: number
  error: string
}

export interface ContainerApp {
  project: string
  name: string
  image: string
  replicas: number
  running: number
  generation: number
  /** Why the controller is waiting; empty when it has nothing to say. */
  status: string
  copies: AppCopy[]
}

export interface AppliedApp {
  project: string
  name: string
  replicas: number
  generation: number
}

const appPath = (project: string, name: string) =>
  `/api/v1/apps/${encodeURIComponent(project)}/${encodeURIComponent(name)}`

export function listApps(): Promise<ContainerApp[]> {
  return platformFetch<ContainerApp[]>('/api/v1/apps')
}

export function getApp(project: string, name: string): Promise<ContainerApp> {
  return platformFetch<ContainerApp>(appPath(project, name))
}

/** The body is the app file itself (YAML or JSON), not a JSON wrapper around it. */
export function applyApp(spec: string): Promise<AppliedApp> {
  return platformFetch<AppliedApp>('/api/v1/apps/apply', {
    method: 'POST',
    headers: { 'Content-Type': 'application/yaml' },
    body: spec,
  })
}

export function deleteApp(project: string, name: string): Promise<{ deleted: boolean }> {
  return platformFetch<{ deleted: boolean }>(appPath(project, name), { method: 'DELETE' })
}
