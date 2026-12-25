// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { Sparkles, Bot } from 'lucide-react'
import { ASK_AI_LABEL, AI_ASSISTANT_NAME } from '../../config/aiBrand'
import { useAi } from '../../contexts/AiContext'

type AskAiButtonProps = {
  variant?: 'primary' | 'secondary' | 'icon'
  className?: string
  onClick?: () => void
}

export default function AskAiButton({ variant = 'secondary', className = '', onClick }: AskAiButtonProps) {
  const { openCopilot } = useAi()
  const handleClick = () => {
    openCopilot()
    onClick?.()
  }

  if (variant === 'icon') {
    return (
      <button
        type="button"
        className={`btn-secondary text-sm inline-flex items-center gap-1 ${className}`}
        onClick={handleClick}
        aria-label={ASK_AI_LABEL}
        title={ASK_AI_LABEL}
      >
        <Bot className="w-4 h-4" />
        {AI_ASSISTANT_NAME}
      </button>
    )
  }

  if (variant === 'primary') {
    return (
      <button type="button" className={`btn-primary flex items-center gap-2 text-sm ${className}`} onClick={handleClick}>
        <Sparkles className="w-4 h-4" /> {ASK_AI_LABEL}
      </button>
    )
  }

  return (
    <button type="button" className={`btn-secondary text-sm inline-flex items-center gap-1 ${className}`} onClick={handleClick}>
      <Bot className="w-4 h-4" /> {ASK_AI_LABEL}
    </button>
  )
}
