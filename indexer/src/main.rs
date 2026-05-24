use std::{collections::HashSet, env, sync::Arc, time::Duration};

use futures::{sink::SinkExt, stream::StreamExt};
use log::{error, info, warn};
use sqlx::postgres::PgPoolOptions;
use tokio::sync::RwLock;
use tonic::transport::channel::ClientTlsConfig;
use yellowstone_grpc_proto::prelude::{
    subscribe_update::UpdateOneof, CommitmentLevel, SubscribeRequest,
    SubscribeRequestFilterTransactions, SubscribeRequestPing,
};

pub mod yellowstone;
use store::{balance::UpdateBalanceRequest, Store};
use yellowstone::GeyserGrpcClient;

const SYSTEM_PROGRAM: &str = "11111111111111111111111111111111";
const TOKEN_PROGRAM: &str = "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA";
const USDT_MINT: &str = "Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB";
const SOL_MINT: &str = "So11111111111111111111111111111111111111112";

enum Mode {
    /// Full mode: load pubkeys from DB, update balances in DB
    Db { store: Arc<Store> },
    /// Manual mode: track a single address, just log (no DB writes)
    Manual { address: String },
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    unsafe {
        env::set_var(
            env_logger::DEFAULT_FILTER_ENV,
            env::var_os(env_logger::DEFAULT_FILTER_ENV).unwrap_or_else(|| "info".into()),
        );
    }
    env_logger::init();

    let grpc_endpoint =
        env::var("YELLOWSTONE_ENDPOINT").unwrap_or_else(|_| "http://127.0.0.1:10000".to_string());
    let x_token = env::var("YELLOWSTONE_X_TOKEN").ok();

    let network_hint = if grpc_endpoint.contains("devnet") {
        "DEVNET"
    } else if grpc_endpoint.contains("testnet") {
        "TESTNET"
    } else {
        "MAINNET"
    };
    info!("Yellowstone endpoint: {} ({})", grpc_endpoint, network_hint);

    // If --address is provided, run in manual/test mode (no DB needed)
    let manual_address = env::args()
        .position(|a| a == "--address")
        .and_then(|i| env::args().nth(i + 1));

    let mode = if let Some(address) = manual_address {
        info!("Running in MANUAL mode — tracking address: {}", address);
        Mode::Manual { address }
    } else {
        let database_url = env::var("DATABASE_URL").expect("DATABASE_URL must be set");
        let pool = PgPoolOptions::new()
            .max_connections(5)
            .connect(&database_url)
            .await?;
        info!("Running in DB mode — loading user pubkeys from database");
        Mode::Db {
            store: Arc::new(Store::new(pool)),
        }
    };

    let user_pubkeys: Arc<RwLock<HashSet<String>>> = Arc::new(RwLock::new(HashSet::new()));

    match &mode {
        Mode::Db { store } => {
            let pubkeys = store.get_all_pubkeys().await.unwrap_or_default();
            let mut set = user_pubkeys.write().await;
            for pk in pubkeys {
                set.insert(pk);
            }
            info!("Loaded {} user pubkeys from database", set.len());
        }
        Mode::Manual { address } => {
            user_pubkeys.write().await.insert(address.clone());
        }
    }

    // Periodically refresh pubkeys from DB (only in DB mode)
    if let Mode::Db { store } = &mode {
        let pubkeys_clone = user_pubkeys.clone();
        let store_clone = store.clone();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(60));
            loop {
                interval.tick().await;
                match store_clone.get_all_pubkeys().await {
                    Ok(pubkeys) => {
                        let mut set = pubkeys_clone.write().await;
                        let old_len = set.len();
                        for pk in pubkeys {
                            set.insert(pk);
                        }
                        if set.len() > old_len {
                            info!("Refreshed pubkeys: {} -> {}", old_len, set.len());
                        }
                    }
                    Err(e) => warn!("Failed to refresh pubkeys: {}", e),
                }
            }
        });
    }

    let mode = Arc::new(mode);

    loop {
        if let Err(e) =
            run_subscription(&grpc_endpoint, &x_token, &mode, &user_pubkeys).await
        {
            error!("Subscription error: {}. Reconnecting in 5s...", e);
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
    }
}

async fn run_subscription(
    endpoint: &str,
    x_token: &Option<String>,
    mode: &Arc<Mode>,
    user_pubkeys: &Arc<RwLock<HashSet<String>>>,
) -> anyhow::Result<()> {
    let mut builder = GeyserGrpcClient::build_from_shared(endpoint.to_string())?;
    builder = builder.x_token(x_token.clone())?;

    if endpoint.starts_with("https") {
        builder = builder.tls_config(ClientTlsConfig::new().with_native_roots())?;
    }

    let mut client = builder.connect().await?;
    info!("Connected to Yellowstone gRPC at {}", endpoint);

    let (mut subscribe_tx, mut stream) = client.subscribe().await?;

    let pubkeys: Vec<String> = {
        let set = user_pubkeys.read().await;
        set.iter().cloned().collect()
    };

    if pubkeys.is_empty() {
        warn!("No pubkeys to track. Waiting...");
        tokio::time::sleep(Duration::from_secs(30)).await;
        return Ok(());
    }

    info!("Subscribing to transactions for {} pubkeys", pubkeys.len());

    subscribe_tx
        .send(SubscribeRequest {
            transactions: maplit::hashmap! {
                "user_txns".to_owned() => SubscribeRequestFilterTransactions {
                    account_include: pubkeys,
                    account_exclude: vec![],
                    account_required: vec![],
                    vote: Some(false),
                    failed: Some(false),
                    signature: None,
                }
            },
            commitment: Some(CommitmentLevel::Confirmed as i32),
            ..Default::default()
        })
        .await?;

    // Ping keep-alive
    let mut ping_tx = subscribe_tx;
    let ping_handle = tokio::spawn(async move {
        let mut timer = tokio::time::interval(Duration::from_secs(5));
        let mut id = 0;
        loop {
            timer.tick().await;
            id += 1;
            if ping_tx
                .send(SubscribeRequest {
                    ping: Some(SubscribeRequestPing { id }),
                    ..Default::default()
                })
                .await
                .is_err()
            {
                break;
            }
        }
    });

    while let Some(message) = stream.next().await {
        let update = message?;
        match update.update_oneof {
            Some(UpdateOneof::Transaction(tx_update)) => {
                let slot = tx_update.slot;
                if let Some(tx_info) = tx_update.transaction {
                    let signature = bs58::encode(&tx_info.signature).into_string();

                    info!(
                        "[TX] Received transaction | sig={} | slot={}",
                        signature, slot
                    );

                    if let Some(transaction) = tx_info.transaction {
                        if let Some(msg) = transaction.message {
                            process_transaction(
                                mode,
                                user_pubkeys,
                                &signature,
                                slot,
                                &msg.account_keys,
                                &msg.instructions,
                            )
                            .await;
                        }
                    }
                }
            }
            Some(UpdateOneof::Pong(pong)) => {
                log::trace!("Pong: id#{}", pong.id);
            }
            Some(UpdateOneof::Ping(_)) => {}
            _ => {}
        }
    }

    ping_handle.abort();
    Err(anyhow::anyhow!("Stream ended unexpectedly"))
}

async fn process_transaction(
    mode: &Arc<Mode>,
    user_pubkeys: &Arc<RwLock<HashSet<String>>>,
    signature: &str,
    slot: u64,
    account_keys: &[Vec<u8>],
    instructions: &[yellowstone_grpc_proto::prelude::CompiledInstruction],
) {
    let pubkey_set = user_pubkeys.read().await;
    let account_keys_b58: Vec<String> = account_keys
        .iter()
        .map(|k| bs58::encode(k).into_string())
        .collect();

    for ix in instructions {
        let program_id = match account_keys_b58.get(ix.program_id_index as usize) {
            Some(pid) => pid.as_str(),
            None => continue,
        };

        match program_id {
            SYSTEM_PROGRAM => {
                // Native SOL transfer: discriminator [2,0,0,0] + 8 bytes lamports (LE)
                if ix.data.len() == 12 && ix.data[0..4] == [2, 0, 0, 0] {
                    let lamports =
                        u64::from_le_bytes(ix.data[4..12].try_into().unwrap_or_default());

                    if ix.accounts.len() < 2 {
                        continue;
                    }

                    let from = account_keys_b58
                        .get(ix.accounts[0] as usize)
                        .cloned()
                        .unwrap_or_default();
                    let to = account_keys_b58
                        .get(ix.accounts[1] as usize)
                        .cloned()
                        .unwrap_or_default();

                    let is_from_user = pubkey_set.contains(&from);
                    let is_to_user = pubkey_set.contains(&to);

                    if !is_from_user && !is_to_user {
                        continue;
                    }

                    info!(
                        "[SOL] {} -> {} | {} lamports | slot={} | sig={}",
                        from, to, lamports, slot, signature
                    );

                    if let Mode::Db { store } = mode.as_ref() {
                        // Debit sender if they're our user
                        if is_from_user {
                            if let Some(user) = store.get_user_by_pubkey(&from).await.ok().flatten()
                            {
                                let _ = store
                                    .update_balance(UpdateBalanceRequest {
                                        user_id: user.id,
                                        asset_id: SOL_MINT.to_string(),
                                        amount: -(lamports as i64),
                                    })
                                    .await
                                    .map_err(|e| error!("Failed to debit SOL balance: {}", e));
                            }
                        }
                        // Credit receiver if they're our user
                        if is_to_user {
                            if let Some(user) = store.get_user_by_pubkey(&to).await.ok().flatten() {
                                let _ = store
                                    .update_balance(UpdateBalanceRequest {
                                        user_id: user.id,
                                        asset_id: SOL_MINT.to_string(),
                                        amount: lamports as i64,
                                    })
                                    .await
                                    .map_err(|e| error!("Failed to credit SOL balance: {}", e));
                            }
                        }
                    }
                }
            }
            TOKEN_PROGRAM => {
                if ix.data.is_empty() {
                    continue;
                }
                let discriminator = ix.data[0];
                // Transfer = 3, TransferChecked = 12
                if discriminator != 3 && discriminator != 12 {
                    continue;
                }

                let amount = if ix.data.len() >= 9 {
                    u64::from_le_bytes(ix.data[1..9].try_into().unwrap_or_default())
                } else {
                    continue;
                };

                if ix.accounts.len() < 3 {
                    continue;
                }

                let (source_idx, dest_idx) = if discriminator == 3 {
                    // Transfer: [source, destination, authority]
                    (ix.accounts[0], ix.accounts[1])
                } else {
                    // TransferChecked: [source, mint, destination, authority]
                    if ix.accounts.len() < 4 {
                        continue;
                    }
                    (ix.accounts[0], ix.accounts[2])
                };

                let source = account_keys_b58
                    .get(source_idx as usize)
                    .cloned()
                    .unwrap_or_default();
                let dest = account_keys_b58
                    .get(dest_idx as usize)
                    .cloned()
                    .unwrap_or_default();

                let is_from_user = pubkey_set.contains(&source);
                let is_to_user = pubkey_set.contains(&dest);

                if !is_from_user && !is_to_user {
                    continue;
                }

                info!(
                    "[USDT] {} -> {} | {} tokens | slot={} | sig={}",
                    source, dest, amount, slot, signature
                );

                if let Mode::Db { store } = mode.as_ref() {
                    if is_from_user {
                        if let Some(user) =
                            store.get_user_by_pubkey(&source).await.ok().flatten()
                        {
                            let _ = store
                                .update_balance(UpdateBalanceRequest {
                                    user_id: user.id,
                                    asset_id: USDT_MINT.to_string(),
                                    amount: -(amount as i64),
                                })
                                .await
                                .map_err(|e| error!("Failed to debit USDT balance: {}", e));
                        }
                    }
                    if is_to_user {
                        if let Some(user) = store.get_user_by_pubkey(&dest).await.ok().flatten() {
                            let _ = store
                                .update_balance(UpdateBalanceRequest {
                                    user_id: user.id,
                                    asset_id: USDT_MINT.to_string(),
                                    amount: amount as i64,
                                })
                                .await
                                .map_err(|e| error!("Failed to credit USDT balance: {}", e));
                        }
                    }
                }
            }
            _ => {}
        }
    }
}
