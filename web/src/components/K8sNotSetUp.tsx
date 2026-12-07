// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { Boxes } from 'lucide-react'
import PageLayout from './PageLayout'

/** Shown instead of empty tables and zero counts when the host has no kubectl to ask. */
export default function K8sNotSetUp({ detail, onRetry }: { detail: string; onRetry: () => void }) {
  return (
    <PageLayout hideHeader title="Kubernetes">
      <div className="mx-auto max-w-xl space-y-4 py-16 text-center" data-testid="k8s-not-set-up">
        <Boxes className="mx-auto h-10 w-10 text-[var(--text-muted)]" aria-hidden />
        <h1 className="page-title">Kubernetes isn&apos;t set up on this host</h1>
        <p className="text-sm text-[var(--text-secondary)]">
          Machina manages clusters by running <code>kubectl</code> on this host, and it isn&apos;t installed.
          Your virtual machines are not affected.
        </p>
        <p className="text-sm text-[var(--text-secondary)]">
          To use these pages, install <code>kubectl</code> and give the Machina service a kubeconfig for the
          cluster you want it to manage. Machina will then be able to change that cluster.
        </p>
        <button type="button" className="btn-secondary text-sm" onClick={onRetry}>Check again</button>
        <details className="text-left text-xs text-[var(--text-muted)]">
          <summary className="cursor-pointer text-center">Technical details</summary>
          <pre className="mt-2 whitespace-pre-wrap break-words">{detail}</pre>
        </details>
      </div>
    </PageLayout>
  )
}
