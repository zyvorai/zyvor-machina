// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

/**
 * apple.com account sign-in composition: slim header, one centred column
 * (mark, title, host, credentials), quiet footer. Stays light in every theme.
 */
import type { InputHTMLAttributes, ReactNode } from 'react'
import { AlertCircle, ArrowRight, Loader2 } from 'lucide-react'
import '../styles/zyvor-premium-login.css'

type PremiumLoginShellProps = {
  /** Which system you're signing into. */
  host?: string
  title: string
  subtitle?: ReactNode
  footer?: ReactNode
  children: ReactNode
}

export function PremiumLoginShell({ host, title, subtitle, footer, children }: PremiumLoginShellProps) {
  return (
    <div className="login-page">
      <header className="login-bar">
        <span className="login-bar-brand">Machina</span>
        {host ? <span className="login-bar-host">{host}</span> : null}
      </header>

      <main className="login-main" aria-label="Sign in">
        <section id="login-sign-in" className="login-column" aria-label="Credentials">
          <img className="login-mark" src="/zyvor-logomark.svg" alt="" width={72} height={72} />
          <h1 className="login-title">{title}</h1>
          {subtitle ? <p className="login-subtitle">{subtitle}</p> : null}
          {children}
        </section>
      </main>

      {footer ? <footer className="login-footer">{footer}</footer> : null}
    </div>
  )
}

/** One row of the stacked field group: floating label, optional trailing controls. */
export function LoginField({
  label,
  id,
  trailing,
  ...input
}: { label: string; id: string; trailing?: ReactNode } & InputHTMLAttributes<HTMLInputElement>) {
  return (
    <div className="login-field">
      {/* The blank placeholder drives :placeholder-shown, which floats the label. */}
      <input {...input} id={id} className="login-input" placeholder=" " />
      <label htmlFor={id} className="login-label">
        {label}
      </label>
      {trailing ? <div className="login-trailing">{trailing}</div> : null}
    </div>
  )
}

/** The round arrow button inside the active field. */
export function LoginArrow({ label, loading, disabled }: { label: string; loading?: boolean; disabled?: boolean }) {
  return (
    <button type="submit" className="login-arrow" aria-label={label} disabled={disabled || loading}>
      {loading ? (
        <Loader2 aria-hidden className="h-4 w-4 animate-spin" />
      ) : (
        <ArrowRight aria-hidden className="h-4 w-4" />
      )}
    </button>
  )
}

export function LoginError({ id, message }: { id: string; message: string }) {
  return (
    <div id={id} className="login-error" role="alert" aria-live="assertive">
      <AlertCircle className="login-error-icon" aria-hidden />
      <p>{message}</p>
    </div>
  )
}

export function LoginRemember({
  checked,
  onChange,
  label,
}: {
  checked: boolean
  onChange: (checked: boolean) => void
  label: string
}) {
  return (
    <label className="login-remember">
      <input type="checkbox" checked={checked} onChange={(e) => onChange(e.target.checked)} />
      <span>{label}</span>
    </label>
  )
}
