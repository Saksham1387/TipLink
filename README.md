# TipLink — Custodial Solana Wallet Platform

![TipLink Platform](./platform-ss.png)

A full-stack custodial Solana wallet platform built entirely in Rust (backend, MPC service, and on-chain indexer) with a Next.js frontend. Users sign up with email and password and instantly get a Solana keypair — no browser extension or seed phrase required. Private key material is managed server-side through a threshold signing service, and on-chain balance changes are tracked in real time by a Yellowstone gRPC indexer.

---

## Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                     Next.js Frontend :3000                  │
│          (Wallet UI · Send · Swap via Jupiter)              │
└──────────────────────┬──────────────────────────────────────┘
                       │ HTTP
┌──────────────────────▼──────────────────────────────────────┐
│               Backend API — Actix-web :8000  (Rust)         │
│    /signup  /signin  /me  /quote  /swap                     │
│    /sol-balance/:pubkey  /token-balance/:pubkey/:mint       │
└──────┬───────────────────────────┬──────────────────────────┘
       │ Postgres (tiplink1)        │ HTTP
┌──────▼──────────┐   ┌───────────▼──────────────────────────┐
│  Store Crate    │   │     MPC Service — Actix-web :8080     │
│  (Rust)         │   │          (Rust)                       │
│  users          │   │  /generate  /sign-transaction         │
│  assets         │   │  /send-single  /agg-send-step1/2      │
│  balances       │   │  Postgres (mpc1) · keyshare table     │
└─────────────────┘   └──────────────────────────────────────┘

┌─────────────────────────────────────────────────────────────┐
│         Indexer — Yellowstone gRPC Subscriber  (Rust)       │
│   Watches on-chain txns → writes balance deltas to DB       │
└─────────────────────────────────────────────────────────────┘
```

---

## Key Features

### Private Key Management via MPC
The MPC service (`/mpc`) handles all key lifecycle operations without the main backend ever seeing a raw private key.

- **Key generation** — on signup, `POST /generate` creates a Solana keypair, stores the private key in a dedicated `mpc1` Postgres database (`keyshare` table), and returns only the public key to the main backend.
- **Transaction signing** — `POST /sign-transaction` receives a base64-encoded unsigned transaction, loads the private key for that user, signs it, and returns the signed transaction. The main backend passes it straight to Jupiter for execution.
- **Direct SOL transfers** — `POST /send-single` assembles, signs, and broadcasts a SOL transfer in one call using the stored keypair.
- **Threshold signing (MuSig2)** — experimental aggregate signing endpoints (`/agg-send-step1`, `/agg-send-step2`, `/aggregate-keys`) implement MuSig2 via `multi-party-eddsa` for multi-party key ceremonies.

The private key database (`mpc1`) is intentionally separated from the user/balance database (`tiplink1`) so a breach of the application layer does not expose key material.

### On-chain Indexer
The indexer (`/indexer`) subscribes to the Solana validator stream via **Yellowstone gRPC** (Geyser plugin) and tracks real-time transaction activity for all registered wallet addresses.

- Loads user public keys from the store database on startup.
- Filters incoming transactions by System Program discriminator (`[2,0,0,0]`) for SOL transfers and by Token Program discriminators (3, 12) for SPL token transfers.
- Writes balance deltas into the `balances` table using an upsert (`ON CONFLICT … DO UPDATE`), keeping the database in sync with the chain without polling RPC.

### Everything in Rust
All backend services are written in Rust and share a single Cargo workspace:

| Crate | Role | Key dependencies |
|---|---|---|
| `backend` | Actix-web REST API, JWT auth, Jupiter proxy | `actix-web`, `jsonwebtoken`, `bcrypt`, `solana-client`, `reqwest` |
| `store` | Shared Postgres data layer | `sqlx`, `uuid`, `bcrypt`, `chrono` |
| `mpc` | Key generation & MuSig2 threshold signing | `ed25519-dalek`, `multi-party-eddsa`, `solana-sdk`, `sqlx` |
| `indexer` | Yellowstone gRPC subscriber & balance writer | `yellowstone-grpc-proto`, `tonic`, `futures` |

### Token Swap via Jupiter
Swaps are routed through the **Jupiter v2 API** entirely server-side:

1. Frontend calls `POST /quote` → backend proxies to `jup.ag/swap/v2/order` and returns the quote.
2. User confirms → frontend calls `POST /swap` → backend fetches a signed transaction order from Jupiter, sends it to the MPC service for signing, then submits it to `jup.ag/swap/v2/execute`.

Supported swap pairs include SOL, USDC, USDT, JUP, BONK, WIF, RAY, mSOL, and PYTH.

---

## Database Schema

### `tiplink1` (application DB)

```sql
users    — id, email, password (bcrypt), public_key, timestamps
assets   — id, mint_address, decimals, name, symbol, logo_url
balances — id, user_id → users, asset_id → assets, amount (lamports), timestamps
```

SOL is seeded into `assets` at migration time:

```
mint_address: So11111111111111111111111111111111111111112
decimals:     9
symbol:       SOL
```

### `mpc1` (key material DB)

```sql
keyshare — id (uuid), user_id, public_key, private_key, created_at
```

---

## API Reference

### Auth
| Method | Path | Auth | Description |
|--------|------|------|-------------|
| `POST` | `/signup` | — | Create account, generate wallet |
| `POST` | `/signin` | — | Returns JWT |
| `GET` | `/me` | JWT | Authenticated user object |

### Solana
| Method | Path | Auth | Description |
|--------|------|------|-------------|
| `GET` | `/sol-balance/:pubkey` | — | On-chain SOL balance |
| `GET` | `/token-balance/:pubkey/:mint` | — | SPL token balance |
| `POST` | `/quote` | — | Jupiter swap quote |
| `POST` | `/swap` | JWT | Execute swap via Jupiter + MPC signing |

> **Auth header format:** `Authorization: <token>` (no `Bearer` prefix)

---

## Running Locally

### Prerequisites
- Rust (stable, 2024 edition)
- PostgreSQL
- Node.js + pnpm

### 1. Databases

```bash
createdb tiplink1
createdb mpc1
```

### 2. Backend

```bash
cd store
DATABASE_URL=postgres://postgres:admin@localhost/tiplink1 sqlx migrate run

cd ../backend
# .env already configured — edit if needed
cargo run
# → http://localhost:8000
```

### 3. MPC Service

```bash
cd mpc
cargo run
# → http://localhost:8080
```

### 4. Indexer

```bash
cd indexer
# Set YELLOWSTONE_ENDPOINT and optionally YELLOWSTONE_X_TOKEN in .env
cargo run
```

### 5. Frontend

```bash
cd frontend
pnpm install
pnpm dev
# → http://localhost:3000
```

---

## Environment Variables

| Service | Variable | Example |
|---------|----------|---------|
| backend | `DATABASE_URL` | `postgres://postgres:admin@localhost/tiplink1` |
| backend | `MPC1_URL` | `http://localhost:8080` |
| backend | `SECRET_KEY` | `changeme` |
| backend | `JUPITER_API_KEY` | `jup_...` |
| backend | `SOLANA_RPC_URL` | `https://api.mainnet-beta.solana.com` |
| mpc | `DATABASE` | `postgres://postgres:admin@localhost/mpc1` |
| indexer | `DATABASE_URL` | `postgres://postgres:admin@localhost/tiplink1` |
| indexer | `YELLOWSTONE_ENDPOINT` | `https://...` |
| indexer | `YELLOWSTONE_X_TOKEN` | *(optional)* |
