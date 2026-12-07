// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useEffect, useMemo, useState, type FormEvent } from 'react'
import { useAuth } from '../contexts/AuthContext'
import { beginOidcLogin, getAuthProviders, type AuthProviders } from '../api/auth'
import { describeLoginError } from '../utils/loginError'
import { Eye, EyeOff } from 'lucide-react'
import {
  PremiumLoginShell,
  LoginArrow,
  LoginField,
  LoginRemember,
  LoginError,
} from '../components/PremiumLoginShell'

type LoginStep = 'identify' | 'password'

export default function LoginPage() {
  const saved = (() => {
    try {
      const raw = localStorage.getItem('machina-saved-login')
      return raw ? (JSON.parse(raw) as { username?: string }) : null
    } catch {
      return null
    }
  })()

  const [step, setStep] = useState<LoginStep>(saved?.username ? 'password' : 'identify')
  const [username, setUsername] = useState(saved?.username ?? '')
  const [password, setPassword] = useState('')
  const [error, setError] = useState('')
  const [submitting, setSubmitting] = useState(false)
  const [showPassword, setShowPassword] = useState(false)
  const [rememberMe, setRememberMe] = useState(!!saved)
  const [providers, setProviders] = useState<AuthProviders>({
    pam: { enabled: true },
    ldap: { enabled: false },
    oidc: { enabled: false, button_label: 'Sign in with SSO' },
    saml: { enabled: false, button_label: 'Sign in with SAML', login_available: false },
  })
  const { login } = useAuth()
  const loginDest = useMemo(() => {
    if (typeof window === 'undefined') return { host: '', origin: '', port: '', protocol: '' }
    const { hostname, origin, port, protocol } = window.location
    return {
      host: hostname || 'localhost',
      origin: origin || '',
      port: port || (protocol === 'https:' ? '443' : protocol === 'http:' ? '80' : ''),
      protocol: protocol.replace(':', '') || 'https',
    }
  }, [])
  const oidcEnabled = providers.oidc.enabled
  const ldapEnabled = providers.ldap.enabled

  useEffect(() => {
    document.title = `Sign in · machina · ${loginDest.host || 'cluster'}`
    return () => {
      document.title = 'machina'
    }
  }, [loginDest.host])

  useEffect(() => {
    void getAuthProviders().then(setProviders).catch(() => {})
    const params = new URLSearchParams(window.location.search)
    const errorParam = params.get('error')
    if (errorParam === 'oidc') {
      setError('SSO login failed — try again, or sign in with a local account below. If it repeats, ask your administrator to check the SSO settings.')
    } else if (errorParam === 'token') {
      setError('Sign-in link is invalid or expired — request a new one or sign in with your password')
    } else if (errorParam === 'saml') {
      setError('SAML authentication failed — try again, or sign in with a local account below')
    } else if (errorParam) {
      setError('Authentication failed — try again, or sign in with your username and password')
    }
  }, [])

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault()
    if (!username.trim()) return
    if (step === 'identify') {
      setError('')
      setStep('password')
      return
    }
    if (!password) return
    setSubmitting(true)
    setError('')
    try {
      await login(username.trim(), password)
      if (rememberMe) {
        localStorage.setItem('machina-saved-login', JSON.stringify({ username: username.trim() }))
      } else {
        localStorage.removeItem('machina-saved-login')
      }
    } catch (e: unknown) {
      setError(describeLoginError(e, { ldap: ldapEnabled }))
    } finally {
      setSubmitting(false)
    }
  }

  // Editing the account name goes back to the first step, so a typed password is never sent for another user.
  const handleUsername = (value: string) => {
    setUsername(value)
    setError('')
    if (step === 'password') {
      setStep('identify')
      setPassword('')
      setShowPassword(false)
    }
  }

  const errorId = error ? 'login-error' : undefined

  return (
    <PremiumLoginShell
      host={loginDest.host || undefined}
      title="Sign in to Machina"
      subtitle={
        ldapEnabled
          ? 'Use your directory or system account.'
          : 'Use a system account on this host.'
      }
      footer={
        <>
          <span>{ldapEnabled ? 'Directory and PAM authentication' : 'Secured with system PAM authentication'}</span>
          <span>© Zyvor AI Labs</span>
        </>
      }
    >
      <form onSubmit={handleSubmit} autoComplete="on" aria-label="Account" className="login-form">
        <div className="login-group" data-invalid={error ? true : undefined}>
          <LoginField
            label="Username"
            id="username"
            name="username"
            type="text"
            value={username}
            onChange={(e) => handleUsername(e.target.value)}
            autoComplete="username"
            autoFocus={step === 'identify'}
            spellCheck={false}
            autoCapitalize="none"
            required
            disabled={submitting}
            trailing={step === 'identify' ? <LoginArrow label="Continue" disabled={!username.trim()} /> : null}
          />
          {step === 'password' ? (
            <LoginField
              label="Password"
              id="password"
              name="password"
              type={showPassword ? 'text' : 'password'}
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              autoComplete="current-password"
              autoFocus
              aria-invalid={error ? true : undefined}
              aria-describedby={errorId}
              required
              disabled={submitting}
              trailing={
                <>
                  <button
                    type="button"
                    onClick={() => setShowPassword(!showPassword)}
                    className="login-reveal"
                    aria-label={showPassword ? 'Hide password' : 'Show password'}
                    aria-pressed={showPassword}
                  >
                    {showPassword ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
                  </button>
                  <LoginArrow label="Sign In" loading={submitting} disabled={!password} />
                </>
              }
            />
          ) : null}
        </div>

        {error ? <LoginError id="login-error" message={error} /> : null}

        <LoginRemember
          checked={rememberMe}
          onChange={(checked) => {
            setRememberMe(checked)
            if (!checked) localStorage.removeItem('machina-saved-login')
          }}
          label="Remember me"
        />
      </form>

      {providers.saml?.enabled && !providers.saml.login_available ? (
        <p className="login-note">
          SAML metadata is configured for IdP federation — use SSO or your local account.
        </p>
      ) : null}

      {oidcEnabled ? (
        <button type="button" onClick={() => beginOidcLogin()} className="login-sso">
          {providers.oidc.button_label}
        </button>
      ) : null}

      <details className="login-help">
        <summary>Need help signing in?</summary>
        <p>
          {ldapEnabled
            ? 'Sign in with your directory (LDAP/AD) username, or a PAM system account on this host.'
            : 'Machina uses the accounts on this host.'}{' '}
          An administrator can run <code>sudo machinactl show-login</code> on the host to see the
          sign-in details.
        </p>
      </details>
    </PremiumLoginShell>
  )
}
