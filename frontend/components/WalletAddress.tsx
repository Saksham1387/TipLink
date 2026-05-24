"use client";

import { useState } from "react";
import { Copy, Check } from "lucide-react";

interface WalletAddressProps {
  address: string;
}

export default function WalletAddress({ address }: WalletAddressProps) {
  const [copied, setCopied] = useState(false);

  const copy = async () => {
    await navigator.clipboard.writeText(address);
    setCopied(true);
    setTimeout(() => setCopied(false), 2000);
  };

  const short = `${address.slice(0, 6)}...${address.slice(-6)}`;

  return (
    <button
      onClick={copy}
      className="flex items-center gap-1.5 text-xs text-muted font-mono border border-border rounded-lg px-3 py-1.5 hover:border-accent hover:text-accent transition-all group"
    >
      {copied ? (
        <Check className="size-3 text-success" />
      ) : (
        <Copy className="size-3 group-hover:text-accent" />
      )}
      {copied ? "Copied!" : short}
    </button>
  );
}
