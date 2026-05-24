"use client";

import { useState, useEffect, useRef } from "react";
import { ArrowUpDown, CheckCircle2, Loader2 } from "lucide-react";
import { api } from "@/lib/api";
import { cn } from "@/lib/utils";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogDescription,
} from "@/components/ui/dialog";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";

const TOKENS = [
  { key: "SOL",  symbol: "SOL",  name: "Solana",         mint: "So11111111111111111111111111111111111111112", decimals: 9,  logo: "https://raw.githubusercontent.com/solana-labs/token-list/main/assets/mainnet/So11111111111111111111111111111111111111112/logo.png" },
  { key: "USDC", symbol: "USDC", name: "USD Coin",        mint: "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v", decimals: 6,  logo: "https://raw.githubusercontent.com/solana-labs/token-list/main/assets/mainnet/EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v/logo.png" },
  { key: "USDT", symbol: "USDT", name: "Tether USD",      mint: "Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB", decimals: 6,  logo: "https://raw.githubusercontent.com/solana-labs/token-list/main/assets/mainnet/Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB/logo.svg" },
  { key: "JUP",  symbol: "JUP",  name: "Jupiter",         mint: "JUPyiwrYJFskUPiHa7hkeR8VUtAeFoSYbKedZNsDvCN", decimals: 6,  logo: "https://static.jup.ag/jup/icon.png" },
  { key: "BONK", symbol: "BONK", name: "Bonk",            mint: "DezXAZ8z7PnrnRJjz3wXBoRgixCa6xjnB7YaB1pPB263", decimals: 5,  logo: "https://arweave.net/hQiPZOsRZXGXBJd_82PhVdlM_hACsT_q6wqwf5cSY7I" },
  { key: "WIF",  symbol: "WIF",  name: "dogwifhat",       mint: "EKpQGSJtjMFqKZ9KQanSqYXRcF8fBopzLHYxdM65zcjm", decimals: 6,  logo: "https://bafkreibk3covs5ltyqxa272uodhculbgn2deskr3zyo3pq5q24nttwwjia.ipfs.nftstorage.link" },
  { key: "RAY",  symbol: "RAY",  name: "Raydium",         mint: "4k3Dyjzvzp8eMZWUXbBCjEvwSkkk59S5iCNLY3QrkX6R", decimals: 6,  logo: "https://raw.githubusercontent.com/solana-labs/token-list/main/assets/mainnet/4k3Dyjzvzp8eMZWUXbBCjEvwSkkk59S5iCNLY3QrkX6R/logo.png" },
  { key: "MSOL", symbol: "mSOL", name: "Marinade Staked", mint: "mSoLzYCxHdYgdzU16g5QSh3i5K3z3KZK7ytfqcJm7So", decimals: 9,  logo: "https://raw.githubusercontent.com/solana-labs/token-list/main/assets/mainnet/mSoLzYCxHdYgdzU16g5QSh3i5K3z3KZK7ytfqcJm7So/logo.png" },
  { key: "PYTH", symbol: "PYTH", name: "Pyth Network",    mint: "HZ1JovNiVvGrGNiiYvEozEVgZ58xaU3RKwX8eACQBCt3", decimals: 6,  logo: "https://pyth.network/token.svg" },
];

const tokenMap = Object.fromEntries(TOKENS.map((t) => [t.key, t]));

interface SwapModalProps {
  open: boolean;
  onClose: () => void;
  solBalance: number;
  onSuccess: () => void;
}

export default function SwapModal({ open, onClose, solBalance, onSuccess }: SwapModalProps) {
  const [fromKey, setFromKey] = useState("SOL");
  const [toKey, setToKey] = useState("USDC");
  const [amount, setAmount] = useState("");
  const [outAmount, setOutAmount] = useState<string | null>(null);
  const [quoting, setQuoting] = useState(false);
  const [quoteError, setQuoteError] = useState("");
  const [swapping, setSwapping] = useState(false);
  const [success, setSuccess] = useState("");
  const [swapError, setSwapError] = useState("");
  const debounceRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  const fromToken = tokenMap[fromKey];
  const toToken = tokenMap[toKey];

  // Auto-quote whenever amount / tokens change
  useEffect(() => {
    if (!amount || parseFloat(amount) <= 0) {
      setOutAmount(null);
      setQuoteError("");
      return;
    }

    if (debounceRef.current) clearTimeout(debounceRef.current);

    debounceRef.current = setTimeout(async () => {
      setQuoting(true);
      setQuoteError("");
      setOutAmount(null);
      try {
        const rawAmount = Math.round(parseFloat(amount) * 10 ** fromToken.decimals).toString();
        const res = await api.getQuote(fromToken.mint, toToken.mint, rawAmount);
        const out = parseInt(res.outAmount) / 10 ** toToken.decimals;
        setOutAmount(out.toFixed(toToken.decimals >= 6 ? 4 : 5));
      } catch {
        setQuoteError("No route found");
        setOutAmount(null);
      } finally {
        setQuoting(false);
      }
    }, 600);

    return () => {
      if (debounceRef.current) clearTimeout(debounceRef.current);
    };
  }, [amount, fromKey, toKey, fromToken, toToken]);

  const handleSwap = async () => {
    if (!amount || !outAmount) return;
    setSwapping(true);
    setSwapError("");
    try {
      const rawAmount = Math.round(parseFloat(amount) * 10 ** fromToken.decimals).toString();
      const res = await api.swap(fromToken.mint, toToken.mint, rawAmount, 300);
      if (res.error) throw new Error(res.error);
      setSuccess(res.signature || "confirmed");
      onSuccess();
    } catch (e: unknown) {
      setSwapError(e instanceof Error ? e.message : "Swap failed");
    } finally {
      setSwapping(false);
    }
  };

  const flip = () => {
    setFromKey(toKey);
    setToKey(fromKey);
    setAmount("");
    setOutAmount(null);
  };

  const handleClose = () => {
    setAmount("");
    setOutAmount(null);
    setQuoteError("");
    setSuccess("");
    setSwapError("");
    onClose();
  };

  const canSwap = !!outAmount && !quoting && !swapping;

  return (
    <Dialog open={open} onOpenChange={(o) => !o && handleClose()}>
      <DialogContent className="max-w-[440px]">
        {success ? (
          <div className="flex flex-col items-center py-8 text-center">
            <div className="w-14 h-14 rounded-full bg-success/10 flex items-center justify-center mb-4">
              <CheckCircle2 className="size-7 text-success" />
            </div>
            <p className="text-lg font-semibold text-text mb-1">Swap Complete</p>
            <p className="text-xs text-muted font-mono break-all px-4">{success}</p>
            <button
              onClick={handleClose}
              className="mt-6 w-full py-2.5 rounded-xl bg-accent text-bg text-sm font-semibold hover:opacity-90 transition-opacity"
            >
              Done
            </button>
          </div>
        ) : (
          <>
            <DialogHeader>
              <DialogTitle>Swap</DialogTitle>
              <DialogDescription>
                {fromKey === "SOL"
                  ? `Balance: ${solBalance.toFixed(4)} SOL`
                  : "Select tokens and enter an amount"}
              </DialogDescription>
            </DialogHeader>

            <div className="space-y-2">
              {/* From panel */}
              <div className="rounded-xl bg-elevated border border-border-subtle p-4 space-y-3">
                <div className="flex items-center justify-between">
                  <span className="text-xs text-muted uppercase tracking-wider">From</span>
                  <Select
                    value={fromKey}
                    onValueChange={(v) => {
                      if (v === toKey) setToKey(fromKey);
                      setFromKey(v);
                      setAmount("");
                      setOutAmount(null);
                    }}
                  >
                    <SelectTrigger className="w-36 h-8 text-sm bg-surface">
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      {TOKENS.map((t) => (
                        <SelectItem key={t.key} value={t.key}>
                          <span className="flex items-center gap-2">
                            <img src={t.logo} alt={t.symbol} className="size-4 rounded-full" onError={(e) => (e.currentTarget.style.display = "none")} />
                            {t.symbol}
                          </span>
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                </div>
                <input
                  type="number"
                  value={amount}
                  onChange={(e) => setAmount(e.target.value)}
                  placeholder="0"
                  className="w-full bg-transparent text-3xl font-semibold text-text placeholder:text-muted/30 border-none outline-none font-mono"
                />
                <p className="text-xs text-muted">{fromToken.name}</p>
              </div>

              {/* Flip button */}
              <div className="flex justify-center -my-1 relative z-10">
                <button
                  onClick={flip}
                  className="w-9 h-9 rounded-full bg-surface border border-border flex items-center justify-center text-muted hover:text-text hover:border-accent transition-all"
                >
                  <ArrowUpDown className="size-4" />
                </button>
              </div>

              {/* To panel */}
              <div className="rounded-xl bg-elevated border border-border-subtle p-4 space-y-3">
                <div className="flex items-center justify-between">
                  <span className="text-xs text-muted uppercase tracking-wider">To</span>
                  <Select
                    value={toKey}
                    onValueChange={(v) => {
                      if (v === fromKey) setFromKey(toKey);
                      setToKey(v);
                      setOutAmount(null);
                    }}
                  >
                    <SelectTrigger className="w-36 h-8 text-sm bg-surface">
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      {TOKENS.map((t) => (
                        <SelectItem key={t.key} value={t.key}>
                          <span className="flex items-center gap-2">
                            <img src={t.logo} alt={t.symbol} className="size-4 rounded-full" onError={(e) => (e.currentTarget.style.display = "none")} />
                            {t.symbol}
                          </span>
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                </div>
                <div className="flex items-center gap-2 min-h-[2.25rem]">
                  {quoting ? (
                    <Loader2 className="size-5 animate-spin text-muted" />
                  ) : (
                    <p className={cn("text-3xl font-semibold font-mono", outAmount ? "text-text" : "text-muted/30")}>
                      {outAmount ?? "0"}
                    </p>
                  )}
                </div>
                <p className="text-xs text-muted">{toToken.name}</p>
              </div>
            </div>

            {/* Route info */}
            {outAmount && !quoting && (
              <div className="flex items-center justify-between text-xs text-muted px-1 mt-1">
                <span>Rate</span>
                <span className="font-mono">
                  1 {fromToken.symbol} ≈ {(parseFloat(outAmount) / parseFloat(amount)).toFixed(4)} {toToken.symbol}
                </span>
              </div>
            )}

            {(quoteError || swapError) && (
              <p className="text-xs text-error px-1">{quoteError || swapError}</p>
            )}

            <button
              onClick={handleSwap}
              disabled={!canSwap}
              className={cn(
                "w-full mt-2 py-3 rounded-xl text-sm font-semibold transition-all",
                canSwap
                  ? "bg-accent text-bg hover:opacity-90"
                  : "bg-elevated text-muted cursor-not-allowed"
              )}
            >
              {swapping ? (
                <span className="flex items-center justify-center gap-2">
                  <Loader2 className="size-4 animate-spin" /> Swapping…
                </span>
              ) : quoting ? (
                <span className="flex items-center justify-center gap-2">
                  <Loader2 className="size-4 animate-spin" /> Getting quote…
                </span>
              ) : !amount ? (
                "Enter an amount"
              ) : quoteError ? (
                "No route available"
              ) : (
                `Swap ${fromToken.symbol} → ${toToken.symbol}`
              )}
            </button>
          </>
        )}
      </DialogContent>
    </Dialog>
  );
}
