"use client";

import { useAuth } from "@/lib/auth-context";
import { LogOut, Wallet } from "lucide-react";

export default function Navbar() {
  const { user, logout } = useAuth();
  const initial = user?.email?.charAt(0).toUpperCase() ?? "?";

  return (
    <nav className="w-full border-b border-border bg-surface/80 backdrop-blur-md px-6 py-3 flex items-center justify-between sticky top-0 z-40">
      {/* Logo */}
      <div className="flex items-center gap-2.5">
        <div className="w-7 h-7 rounded-lg bg-accent flex items-center justify-center">
          <Wallet className="size-4 text-bg" />
        </div>
        <span className="text-base font-semibold tracking-tight text-text">TipLink</span>
      </div>

      {/* Center tab */}
      <div className="flex items-center gap-1 bg-elevated rounded-full p-1 border border-border-subtle">
        <button className="bg-accent/15 text-accent text-xs font-medium px-4 py-1.5 rounded-full border border-accent/20">
          Wallet
        </button>
      </div>

      {/* Right */}
      <div className="flex items-center gap-3">
        <div className="w-8 h-8 rounded-full bg-elevated border border-border flex items-center justify-center text-xs font-bold text-accent">
          {initial}
        </div>
        <button
          onClick={logout}
          className="text-muted hover:text-text transition-colors"
          title="Logout"
        >
          <LogOut className="size-4" />
        </button>
      </div>
    </nav>
  );
}
