// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useEffect, useState, type InputHTMLAttributes } from "react";

type Props = Omit<
  InputHTMLAttributes<HTMLInputElement>,
  "value" | "onChange" | "type"
> & {
  value: number;
  onValue: (n: number) => void;
};

/**
 * Number input that lets the field be emptied while typing. The parent only
 * receives finite, positive numbers; on blur an empty or invalid draft snaps
 * back to the last good value.
 */
export default function DraftNumberInput({
  value,
  onValue,
  onBlur,
  ...rest
}: Props) {
  const [draft, setDraft] = useState(String(value));
  useEffect(() => {
    setDraft((d) => (Number(d) === value ? d : String(value)));
  }, [value]);
  return (
    <input
      {...rest}
      type="number"
      value={draft}
      onChange={(e) => {
        setDraft(e.target.value);
        const n = Number(e.target.value);
        if (e.target.value.trim() !== "" && Number.isFinite(n) && n > 0)
          onValue(n);
      }}
      onBlur={(e) => {
        setDraft(String(value));
        onBlur?.(e);
      }}
    />
  );
}
