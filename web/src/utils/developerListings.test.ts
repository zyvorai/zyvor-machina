// Copyright 2027 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

// The Developer page shows what controller/src/engine/developer.rs lists. This keeps that list to things that exist
// in the TypeScript SDK and the Terraform provider in this repository.

import { describe, expect, it } from 'vitest'
import listing from '../../../controller/src/engine/developer.rs?raw'
import client from '../../../sdk/typescript/src/client.ts?raw'
import sdkPackage from '../../../sdk/typescript/package.json?raw'
import images from '../../../terraform/provider/internal/provider/image.go?raw'
import datasources from '../../../terraform/provider/internal/provider/datasources.go?raw'
import providerGo from '../../../terraform/provider/internal/provider/provider.go?raw'
import vmResource from '../../../terraform/provider/internal/provider/vm_resource.go?raw'

const strings = (block: string) => [...block.matchAll(/"([^"]*)"/g)].map((m) => m[1])

/** name → [kind, attributes] as listed for the Developer page. */
const listed = new Map(
  [...listing.matchAll(/schema\(\s*"(machina_\w+)",\s*"(\w+)",\s*"[^"]*",\s*&\[([^\]]*)\]/g)].map((m) => [
    m[1],
    { kind: m[2], attributes: strings(m[3]) },
  ]),
)

/** Attribute names declared by one Schema() method of the provider. */
function goAttributes(source: string, receiver: string): string[] {
  const start = source.indexOf(`func (${receiver}) Schema(`)
  expect(start).toBeGreaterThan(-1)
  const body = source.slice(start, source.indexOf('\n}\n', start))
  return [...body.matchAll(/"(\w+)":\s*(?:schema\.\w+Attribute\{|computed\b)/g)].map((m) => m[1])
}

describe('Developer page listings', () => {
  it('lists exactly the resources and data sources the Terraform provider registers', () => {
    const registered = [...providerGo.matchAll(/return \[\]func\(\) (?:resource\.Resource|datasource\.DataSource)\{([^}]*)\}/g)]
      .flatMap((m) => m[1].split(',').map((s) => s.trim()).filter(Boolean))
    expect(registered).toEqual(['NewVMResource', 'NewHostsDataSource', 'NewTemplatesDataSource', 'NewVMsDataSource'])
    expect([...listed].map(([name, s]) => `${s.kind} ${name}`)).toEqual([
      'resource machina_vm',
      'data machina_hosts',
      'data machina_templates',
      'data machina_vms',
    ])
  })

  it('lists the attributes those schemas declare', () => {
    const declared = {
      machina_vm: goAttributes(vmResource, 'r *vmResource'),
      machina_hosts: goAttributes(datasources, 'd *hostsDataSource'),
      machina_templates: goAttributes(images, 'd *templatesDataSource'),
      machina_vms: goAttributes(datasources, 'd *vmsDataSource'),
    }
    for (const [name, attributes] of Object.entries(declared)) {
      expect(listed.get(name)?.attributes, name).toEqual(attributes)
    }
  })

  it('lists only methods the TypeScript SDK has, at its version', () => {
    const methods = strings(/resources: \[([^\]]*)\]/.exec(listing)![1])
    expect(methods.length).toBeGreaterThan(0)
    const actual = [...client.matchAll(/^ {2}(\w+)\([^)]*\) \{/gm)].map((m) => m[1]).filter((m) => m !== 'constructor')
    expect(methods).toEqual(actual)
    const { version } = JSON.parse(sdkPackage) as { version: string }
    expect(listing).toContain(`version: "${version}".into()`)
  })

  it('exports IaC using attributes the provider accepts', () => {
    const block = /resource "machina_vm" "\{name\}" \{\{([\s\S]*?)\}\}/.exec(listing)![1]
    const used = [...block.matchAll(/^\s*(\w+)\s*=/gm)].map((m) => m[1])
    const accepted = goAttributes(vmResource, 'r *vmResource')
    expect(used.filter((a) => !accepted.includes(a))).toEqual([])
  })
})
