"use client";

import { useState, useEffect, useCallback } from "react";
import { Send, ArrowUpDown, RefreshCw } from "lucide-react";
import { useAuth } from "@/lib/auth-context";
import { api } from "@/lib/api";
import Navbar from "./Navbar";
import WalletAddress from "./WalletAddress";
import SendModal from "./SendModal";
import SwapModal from "./SwapModal";

export default function Dashboard() {
  const { user } = useAuth();
  const [solBalance, setSolBalance] = useState(0);
  const [loadingBalance, setLoadingBalance] = useState(true);
  const [sendOpen, setSendOpen] = useState(false);
  const [swapOpen, setSwapOpen] = useState(false);
  const [refreshing, setRefreshing] = useState(false);

  const fetchBalance = useCallback(async () => {
    if (!user?.public_key) { setLoadingBalance(false); return; }
    try {
      const bal = await api.getSolBalance(user.public_key);
      setSolBalance(bal.sol);
    } catch {
      setSolBalance(0);
    } finally {
      setLoadingBalance(false);
    }
  }, [user?.public_key]);

  useEffect(() => { fetchBalance(); }, [fetchBalance]);

  const handleRefresh = async () => {
    setRefreshing(true);
    await fetchBalance();
    setRefreshing(false);
  };

  const displayName =
    (user?.email?.split("@")[0] ?? "User").replace(/^./, (c) => c.toUpperCase());

  return (
    <div className="min-h-screen bg-bg flex flex-col relative">
      {/* Ambient glow */}
      <div className="pointer-events-none fixed top-0 left-1/2 -translate-x-1/2 w-[600px] h-[300px] rounded-full bg-accent/5 blur-3xl" />

      <Navbar />

      <main className="flex-1 flex justify-center pt-10 px-4 pb-16 relative z-10">
        <div className="w-full max-w-xl space-y-4">

          {/* Balance card */}
          <div className="rounded-2xl border border-border bg-surface p-6">
            <div className="flex items-center justify-between mb-6">
              <div className="flex items-center gap-3">
                <div className="w-10 h-10 rounded-full bg-elevated border border-border flex items-center justify-center text-sm font-bold text-accent">
                  {displayName.charAt(0)}
                </div>
                <div>
                  <p className="text-xs text-muted">Welcome back</p>
                  <p className="text-sm font-semibold text-text">{displayName}</p>
                </div>
              </div>
              <div className="flex items-center gap-2">
                {user?.public_key && <WalletAddress address={user.public_key} />}
                <button
                  onClick={handleRefresh}
                  className="text-muted hover:text-text transition-colors"
                  title="Refresh balance"
                >
                  <RefreshCw className={`size-4 ${refreshing ? "animate-spin" : ""}`} />
                </button>
              </div>
            </div>

            <div className="mb-6">
              <p className="text-xs text-muted uppercase tracking-wider mb-1">TipLink Account Assets</p>
              {loadingBalance ? (
                <div className="h-12 w-48 rounded-lg bg-elevated animate-pulse" />
              ) : (
                <div className="flex items-baseline gap-2">
                  <p className="text-5xl font-semibold text-text font-mono tracking-tight">
                    {solBalance.toFixed(4)}
                  </p>
                  <span className="text-lg text-muted">SOL</span>
                </div>
              )}
            </div>

            {/* Actions */}
            <div className="grid grid-cols-2 gap-3">
              <button
                onClick={() => setSendOpen(true)}
                className="flex items-center justify-center gap-2 py-2.5 px-4 rounded-xl bg-accent text-bg text-sm font-semibold hover:opacity-90 transition-opacity"
              >
                <Send className="size-4" />
                Send
              </button>
              <button
                onClick={() => setSwapOpen(true)}
                className="flex items-center justify-center gap-2 py-2.5 px-4 rounded-xl border border-border bg-elevated text-text text-sm font-semibold hover:border-accent hover:text-accent transition-all"
              >
                <ArrowUpDown className="size-4" />
                Swap
              </button>
            </div>
          </div>

          {/* Assets card */}
          <div className="rounded-2xl border border-border bg-surface overflow-hidden">
            <div className="px-5 pt-4 pb-0">
              <div className="flex gap-5 border-b border-border">
                <button className="text-xs font-semibold text-accent border-b-2 border-accent pb-3 uppercase tracking-wider">
                  Tokens
                </button>
              </div>
            </div>

            <div className="p-5">
              {loadingBalance ? (
                <div className="h-16 rounded-xl bg-elevated animate-pulse" />
              ) : solBalance > 0 ? (
                <div className="flex items-center justify-between py-3 px-4 rounded-xl hover:bg-elevated transition-colors group cursor-default">
                  <div className="flex items-center gap-3">
                    <div className="w-10 h-10 rounded-full bg-black border border-border flex items-center justify-center overflow-hidden shrink-0">
                      <img
                        src="https://raw.githubusercontent.com/solana-labs/token-list/main/assets/mainnet/So11111111111111111111111111111111111111112/logo.png"
                        alt="SOL"
                        className="w-full h-full object-cover rounded-full"
                      />
                    </div>
                    <div>
                      <p className="text-sm font-medium text-text">Solana</p>
                      <p className="text-xs text-muted">SOL</p>
                    </div>
                  </div>
                  <div className="text-right">
                    <p className="text-sm font-medium text-text font-mono">{solBalance.toFixed(4)}</p>
                    <p className="text-xs text-muted">SOL</p>
                  </div>
                </div>
              ) : (
                <div className="py-12 text-center">
                  <div className="w-12 h-12 rounded-full bg-elevated border border-border flex items-center justify-center mx-auto mb-4">
                    <ArrowUpDown className="size-5 text-muted" />
                  </div>
                  <p className="text-sm font-medium text-text mb-1">No assets yet</p>
                  <p className="text-xs text-muted mb-4">Deposit SOL to get started</p>
                  {user?.public_key && <WalletAddress address={user.public_key} />}
                </div>
              )}
            </div>
          </div>

        </div>
      </main>

      <SendModal
        open={sendOpen}
        onClose={() => setSendOpen(false)}
        solBalance={solBalance}
        onSuccess={fetchBalance}
      />
      <SwapModal
        open={swapOpen}
        onClose={() => setSwapOpen(false)}
        solBalance={solBalance}
        onSuccess={fetchBalance}
      />
    </div>
  );
}
