// Copyright 2027 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

// Container apps on the controller (experimental). Shapes mirror controller/src/api/apps.rs.

import { parse } from 'yaml'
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

/**
 * "." and ".." are dropped from a URL path even when percent-encoded, so an app in such a project has no address:
 * asking for it would reach a different route.
 */
export const isUnaddressableProject = (project: string) => project === '.' || project === '..'

function appPath(project: string, name: string): string {
  if (isUnaddressableProject(project)) {
    throw new Error(`A project called "${project}" does not fit in a web address, so its apps cannot be opened or deleted`)
  }
  return `/api/v1/apps/${encodeURIComponent(project)}/${encodeURIComponent(name)}`
}

/** Which app a file would apply, or null when the file does not say (the controller then explains what is wrong). */
export function appTarget(spec: string): { project: string; name: string } | null {
  try {
    // `failsafe` keeps every scalar as written: `app: 007` names "007", not 7.
    const doc: unknown = parse(spec, { schema: 'failsafe' })
    if (!doc || typeof doc !== 'object') return null
    const { app, project = 'default' } = doc as { app?: unknown; project?: unknown }
    return typeof app === 'string' && app && typeof project === 'string' && project ? { project, name: app } : null
  } catch {
    return null
  }
}

export function listApps(): Promise<ContainerApp[]> {
  return platformFetch<ContainerApp[]>('/api/v1/apps')
}

export async function getApp(project: string, name: string): Promise<ContainerApp> {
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

export async function deleteApp(project: string, name: string): Promise<{ deleted: boolean }> {
  return platformFetch<{ deleted: boolean }>(appPath(project, name), { method: 'DELETE' })
}
