// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

/** What the FluxVM resource-limit form holds: every field is text, empty means "leave unchanged". */
export interface ResourceForm {
  cpuQuotaPercent: string
  memoryMaxMiB: string
  ioWeight: string
  pidsMax: string
  cpuset: string
}

/** Body of `POST /vms/{name}/fluxvm/resources`; only the fields that were filled in are present. */
export interface ResourcePatch {
  cpu_quota_percent?: number
  memory_max_bytes?: number
  io_weight?: number
  pids_max?: number
  cpuset_cpus?: string
}

export const emptyResourceForm: ResourceForm = {
  cpuQuotaPercent: '',
  memoryMaxMiB: '',
  ioWeight: '',
  pidsMax: '',
  cpuset: '',
}

const whole = (s: string) => /^\d+$/.test(s)

/** Smallest memory limit: FluxVM accepts any value, and one below what the guest uses gets it killed. */
export const MIN_MEMORY_LIMIT_MIB = 64

/** Highest host CPU id accepted (matches core's `MAX_CPU_ID`). */
const MAX_CPU_ID = 4095

/** `cpuset.cpus` list syntax: `0`, `0-3`, `0,2,4`, `0-1,4-5` (ascending ranges). */
export function isValidCpuset(s: string): boolean {
  if (!s) return false
  return s.split(',').every((part) => {
    const m = /^(\d+)(?:-(\d+))?$/.exec(part)
    if (!m) return false
    const a = Number(m[1])
    const b = m[2] === undefined ? a : Number(m[2])
    return a <= b && b <= MAX_CPU_ID
  })
}

/**
 * Turn the form into the request body, or say what to fix. Mirrors the server's rules
 * (`ResourcePatch::validate` in core) so a mistake is reported before anything is sent.
 */
export function buildResourcePatch(f: ResourceForm): { patch: ResourcePatch } | { error: string } {
  const patch: ResourcePatch = {}
  const cpu = f.cpuQuotaPercent.trim()
  const mem = f.memoryMaxMiB.trim()
  const io = f.ioWeight.trim()
  const pids = f.pidsMax.trim()
  const cpuset = f.cpuset.trim()

  if (cpu) {
    if (!whole(cpu) || Number(cpu) < 1) return { error: 'CPU quota is a whole number of percent, 1 or more (150 = 1.5 cores).' }
    patch.cpu_quota_percent = Number(cpu)
  }
  if (mem) {
    if (!whole(mem) || Number(mem) < MIN_MEMORY_LIMIT_MIB) {
      return { error: `Memory limit is a whole number of MiB, ${MIN_MEMORY_LIMIT_MIB} or more (a lower limit gets the machine killed).` }
    }
    patch.memory_max_bytes = Number(mem) * 1024 * 1024
  }
  if (io) {
    if (!whole(io) || Number(io) < 1 || Number(io) > 10000) return { error: 'I/O weight is a whole number from 1 to 10000.' }
    patch.io_weight = Number(io)
  }
  if (pids) {
    if (!whole(pids) || Number(pids) < 1) return { error: 'Max processes is a whole number, 1 or more.' }
    patch.pids_max = Number(pids)
  }
  if (cpuset) {
    if (!isValidCpuset(cpuset)) return { error: 'CPU pinning looks like 0-3, 0,2,4 or 0-1,4-5.' }
    patch.cpuset_cpus = cpuset
  }
  if (Object.keys(patch).length === 0) return { error: 'Fill in at least one limit.' }
  return { patch }
}
