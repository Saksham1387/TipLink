INSERT INTO assets (id, mint_address, decimals, name, symbol, logo_url, created_at, updated_at)
VALUES (
    'sol-native',
    'So11111111111111111111111111111111111111112',
    9,
    'Solana',
    'SOL',
    'https://raw.githubusercontent.com/solana-labs/token-list/main/assets/mainnet/So11111111111111111111111111111111111111112/logo.png',
    CURRENT_TIMESTAMP,
    CURRENT_TIMESTAMP
)
ON CONFLICT (mint_address) DO NOTHING;
