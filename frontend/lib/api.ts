const API_BASE = "http://localhost:8000";

async function request<T>(
  path: string,
  options: RequestInit = {}
): Promise<T> {
  const token =
    typeof window !== "undefined" ? localStorage.getItem("token") : null;

  const headers: Record<string, string> = {
    "Content-Type": "application/json",
    ...(options.headers as Record<string, string>),
  };

  if (token) {
    headers["Authorization"] = token;
  }

  const res = await fetch(`${API_BASE}${path}`, {
    ...options,
    headers,
  });

  if (!res.ok) {
    const text = await res.text();
    throw new Error(text || res.statusText);
  }

  return res.json();
}

export interface User {
  id: string;
  email: string;
  public_key: string | null;
  created_at: string;
  updated_at: string;
}

export interface AuthResponse {
  token: string;
}

export interface SignupResponse {
  message: string;
}

export interface BalanceResponse {
  lamports: number;
  sol: number;
}

export interface SwapResponse {
  status?: string;
  signature?: string;
  slot?: string;
  error?: string;
  code?: number;
  totalInputAmount?: string;
  totalOutputAmount?: string;
  inputAmountResult?: string;
  outputAmountResult?: string;
}

export interface QuoteResponse {
  inputMint: string;
  inAmount: string;
  outputMint: string;
  outAmount: string;
  otherAmountThreshold: string;
  swapMode: string;
  slippageBps: number;
  priceImpactPct: string;
  routePlan: Array<{
    swapInfo: {
      ammKey: string;
      label: string;
      inputMint: string;
      outputMint: string;
      inAmount: string;
      outAmount: string;
    };
    percent: number;
  }>;
}

export const api = {
  signup(email: string, password: string) {
    return request<SignupResponse>("/signup", {
      method: "POST",
      body: JSON.stringify({ email, password }),
    });
  },

  signin(email: string, password: string) {
    return request<AuthResponse>("/signin", {
      method: "POST",
      body: JSON.stringify({ email, password }),
    });
  },

  getMe() {
    return request<User>("/me");
  },

  getSolBalance(pubkey: string) {
    return request<BalanceResponse>(`/sol-balance/${pubkey}`);
  },

  getQuote(inputMint: string, outputMint: string, amount: string) {
    return request<QuoteResponse>("/quote", {
      method: "POST",
      body: JSON.stringify({
        input_mint: inputMint,
        output_mint: outputMint,
        amount,
      }),
    });
  },

  swap(inputMint: string, outputMint: string, amount: string, slippageBps?: number) {
    return request<SwapResponse>("/swap", {
      method: "POST",
      body: JSON.stringify({
        user_id: "",
        input_mint: inputMint,
        output_mint: outputMint,
        amount,
        slippage_bps: slippageBps,
      }),
    });
  },
};
