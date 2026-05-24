"use client";

import { useState } from "react";
import { CheckCircle2, Loader2 } from "lucide-react";
import { useAuth } from "@/lib/auth-context";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogDescription,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";

interface SendModalProps {
  open: boolean;
  onClose: () => void;
  solBalance: number;
  onSuccess: () => void;
}

export default function SendModal({ open, onClose, solBalance, onSuccess }: SendModalProps) {
  const { user } = useAuth();
  const [to, setTo] = useState("");
  const [amount, setAmount] = useState("");
  const [memo, setMemo] = useState("");
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");
  const [txId, setTxId] = useState("");

  const handleSend = async () => {
    if (!to || !amount) { setError("Recipient address and amount are required"); return; }
    const amtNum = parseFloat(amount);
    if (isNaN(amtNum) || amtNum <= 0) { setError("Invalid amount"); return; }
    if (amtNum > solBalance) { setError("Insufficient balance"); return; }

    setLoading(true);
    setError("");
    setTxId("");
    try {
      const lamports = Math.round(amtNum * 1_000_000_000);
      const res = await fetch("http://localhost:8080/send-single", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ user_id: user?.id, amount: lamports, to, memo: memo || undefined }),
      });
      if (!res.ok) throw new Error((await res.text()) || "Send failed");
      const data = await res.json();
      setTxId(data.transaction_id || "confirmed");
      onSuccess();
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : "Send failed");
    } finally {
      setLoading(false);
    }
  };

  const handleClose = () => {
    setTo(""); setAmount(""); setMemo(""); setError(""); setTxId("");
    onClose();
  };

  return (
    <Dialog open={open} onOpenChange={(o) => !o && handleClose()}>
      <DialogContent className="max-w-[440px]">
        {txId ? (
          <div className="flex flex-col items-center py-8 text-center">
            <div className="w-14 h-14 rounded-full bg-success/10 flex items-center justify-center mb-4">
              <CheckCircle2 className="size-7 text-success" />
            </div>
            <p className="text-lg font-semibold text-text mb-1">Sent!</p>
            <p className="text-xs text-muted font-mono break-all px-4">{txId}</p>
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
              <DialogTitle>Send SOL</DialogTitle>
              <DialogDescription>
                Available: <span className="font-mono">{solBalance.toFixed(4)}</span> SOL
              </DialogDescription>
            </DialogHeader>

            <div className="space-y-4">
              <div>
                <Label htmlFor="send-to">Recipient Address</Label>
                <Input
                  id="send-to"
                  value={to}
                  onChange={(e) => setTo(e.target.value)}
                  placeholder="Solana wallet address"
                  className="font-mono text-xs"
                />
              </div>

              <div>
                <div className="flex items-center justify-between mb-1.5">
                  <Label htmlFor="send-amount" className="mb-0">Amount (SOL)</Label>
                  <button
                    onClick={() => setAmount(solBalance.toFixed(6))}
                    className="text-[10px] text-accent hover:underline uppercase tracking-wider"
                  >
                    Max
                  </button>
                </div>
                <Input
                  id="send-amount"
                  type="number"
                  value={amount}
                  onChange={(e) => setAmount(e.target.value)}
                  placeholder="0.00"
                  step="0.001"
                  min="0"
                />
              </div>

              <div>
                <Label htmlFor="send-memo">Memo <span className="normal-case font-normal text-muted/60">(optional)</span></Label>
                <Input
                  id="send-memo"
                  value={memo}
                  onChange={(e) => setMemo(e.target.value)}
                  placeholder="Add a note"
                />
              </div>
            </div>

            {error && (
              <p className="text-xs text-error mt-3">{error}</p>
            )}

            <button
              onClick={handleSend}
              disabled={loading || !to || !amount}
              className="mt-5 w-full py-3 rounded-xl bg-accent text-bg text-sm font-semibold hover:opacity-90 transition-opacity disabled:opacity-40 disabled:cursor-not-allowed"
            >
              {loading ? (
                <span className="flex items-center justify-center gap-2">
                  <Loader2 className="size-4 animate-spin" /> Sending…
                </span>
              ) : (
                "Send"
              )}
            </button>
          </>
        )}
      </DialogContent>
    </Dialog>
  );
}
