use std::str::FromStr;

pub use crate::error::Error;
use actix_web::{
    App, HttpServer,
    web::{self, Json, post},
};
use serde::{Deserialize, Serialize};
use solana_client::nonblocking::rpc_client::RpcClient;
use solana_sdk::instruction::Instruction;
use solana_sdk::message::Message;
use solana_sdk::native_token::LAMPORTS_PER_SOL;
use solana_sdk::pubkey::Pubkey;
use solana_sdk::signature::Keypair;
use solana_sdk::signer::Signer;
use solana_sdk::transaction::Transaction;
use sqlx::PgPool;

pub mod error;
pub mod models;
pub mod serialization;
pub mod tss;

pub struct Store {
    pub pool: PgPool,
}

const SPL_MEMO_PROGRAM_ID: &str = "MemoSq4gqABAXKb96qnH8TysNcWxMyWCqXgDLGmfcHr";

fn sol_to_lamports(sol: f64) -> u64 {
    (sol * LAMPORTS_PER_SOL as f64) as u64
}

pub fn create_unsigned_transfer_transaction(
    amount: f64,
    to: &Pubkey,
    memo: Option<String>,
    payer: &Pubkey,
) -> Transaction {
    let amount = sol_to_lamports(amount);
    let transfer_ins = solana_sdk::system_instruction::transfer(payer, to, amount);
    let msg = match memo {
        None => Message::new(&[transfer_ins], Some(payer)),
        Some(memo) => {
            let memo_program_id: Pubkey =
                SPL_MEMO_PROGRAM_ID.parse().expect("valid memo program id");
            let memo_ins = Instruction {
                program_id: memo_program_id,
                accounts: Vec::new(),
                data: memo.into_bytes(),
            };
            Message::new(&[transfer_ins, memo_ins], Some(payer))
        }
    };
    Transaction::new_unsigned(msg)
}

#[actix_web::main]
async fn main() -> Result<(), std::io::Error> {
    dotenvy::dotenv().ok();
    let database_url = std::env::var("DATABASE").expect("DATABASE must be set");
    let pool = PgPool::connect(&database_url)
        .await
        .expect("Failed to connect to Postgres");

    let store = web::Data::new(Store { pool });

    HttpServer::new(move || {
        App::new()
            .app_data(store.clone())
            .route("/generate", post().to(generate))
            .route("/send-single", post().to(send_single))
            .route("/aggregate-keys", post().to(aggregate_keys))
            .route("/sign-transaction", post().to(sign_transaction))
            .route("/agg-send-step1", post().to(agg_send_step1))
            .route("/agg-send-step2", post().to(agg_send_step2))
    })
    .bind("127.0.0.1:8080")?
    .run()
    .await
}

#[derive(Deserialize)]
struct SignTransactionRequest {
    user_id: String,
    transaction: String, // base64-encoded VersionedTransaction from Jupiter
}

#[derive(Serialize)]
struct SignTransactionResponse {
    signed_transaction: String, // base64-encoded, ready for Jupiter /execute
}

async fn sign_transaction(
    req: web::Json<SignTransactionRequest>,
    store: web::Data<Store>,
) -> actix_web::Result<Json<SignTransactionResponse>> {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use solana_sdk::transaction::VersionedTransaction;

    // Load the user's keypair from the DB
    let keys = store
        .get_keyshare(&req.user_id)
        .await
        .map_err(|e| actix_web::error::ErrorInternalServerError(e.to_string()))?
        .ok_or_else(|| actix_web::error::ErrorNotFound("user not found"))?;

    let keypair = Keypair::from_base58_string(&keys.private_key);

    // Decode the base64 transaction Jupiter assembled
    let tx_bytes = STANDARD
        .decode(&req.transaction)
        .map_err(|e| actix_web::error::ErrorBadRequest(format!("Bad base64: {}", e)))?;

    // Deserialize — works for both legacy and v0 (address lookup table) transactions
    let mut tx: VersionedTransaction = bincode::deserialize(&tx_bytes)
        .map_err(|e| actix_web::error::ErrorBadRequest(format!("Bad transaction: {}", e)))?;

    // Sign the message bytes (blockhash is already set by Jupiter, we don't touch it)
    let signature = keypair.sign_message(&tx.message.serialize());

    // Signers are always in the static account keys — find our slot and place the sig
    let pubkey = keypair.pubkey();
    let idx = tx
        .message
        .static_account_keys()
        .iter()
        .position(|k| k == &pubkey)
        .ok_or_else(|| {
            actix_web::error::ErrorBadRequest(
                "User keypair is not a required signer of this transaction",
            )
        })?;

    tx.signatures[idx] = signature;

    let signed_bytes = bincode::serialize(&tx)
        .map_err(|e| actix_web::error::ErrorInternalServerError(e.to_string()))?;

    Ok(Json(SignTransactionResponse {
        signed_transaction: STANDARD.encode(signed_bytes),
    }))
}

#[derive(Deserialize)]
struct GenerateRequest {
    user_id: String,
}
#[derive(Serialize)]
struct GenerateResponse {
    pub_key: String,
}

async fn generate(
    req: web::Json<GenerateRequest>,
    store: web::Data<Store>,
) -> actix_web::Result<Json<GenerateResponse>> {
    let keys = Keypair::new();
    let pubkey = keys.pubkey().to_string();
    let privkey = bs58::encode(keys.to_bytes()).into_string();

    store
        .save_keyshare(models::KeyShare {
            user_id: req.user_id.clone(),
            public_key: pubkey.clone(),
            private_key: privkey,
        })
        .await
        .map_err(|e| actix_web::error::ErrorInternalServerError(e.to_string()))?;

    Ok(Json(GenerateResponse { pub_key: pubkey }))
}

#[derive(Deserialize)]
struct SendSingleRequest {
    user_id: String,
    amount: f64,
    to: String,
    memo: Option<String>,
}

#[derive(Serialize)]
struct SendSingleResponnse {
    transaction_id: String,
}

async fn send_single(
    req: web::Json<SendSingleRequest>,
    store: web::Data<Store>,
) -> actix_web::Result<Json<SendSingleResponnse>> {
    let keys = store
        .get_keyshare(&req.user_id)
        .await
        .unwrap()
        .ok_or_else(|| actix_web::error::ErrorNotFound("user not found"))?;

    let keypair = Keypair::from_base58_string(&keys.private_key);

    let rpc_client = RpcClient::new("https://api.devnet.solana.com".to_string());
    let to_pub_key = Pubkey::from_str(&req.to).unwrap();

    let mut tx = create_unsigned_transfer_transaction(
        req.amount,
        &to_pub_key,
        req.memo.clone(),
        &keypair.pubkey(),
    );

    let recent_hash = rpc_client
        .get_latest_blockhash()
        .await
        .map_err(Error::RecentHashFailed)
        .unwrap();
    tx.sign(&[&keypair], recent_hash);
    let sig = rpc_client
        .send_transaction(&tx)
        .await
        .map_err(Error::SendTransactionFailed)
        .unwrap();

    Ok(Json(SendSingleResponnse {
        transaction_id: sig.to_string(),
    }))
}

#[derive(Deserialize)]
struct AggregateKeysRequest {
    keys: Vec<String>,
}

#[derive(Serialize)]
struct AggregateKeysResponse {
    public_key: String,
}
async fn aggregate_keys(
    req: web::Json<AggregateKeysRequest>,
) -> actix_web::Result<Json<AggregateKeysResponse>> {
    let pubkeys: Result<Vec<Pubkey>, _> = req.keys.iter().map(|k| k.parse()).collect();
    let pubkeys = pubkeys.map_err(|_| actix_web::error::ErrorBadRequest("invalid pubkey"))?;
    let pub_key = tss::key_agg(pubkeys, None).unwrap();

    let public_key = serde_json::to_string(&pub_key.agg_public_key)
        .map_err(|e| actix_web::error::ErrorInternalServerError(e.to_string()))?;

    Ok(Json(AggregateKeysResponse {
        public_key: public_key,
    }))
}

#[derive(Deserialize)]
struct AggStep1Request {
    user_id: String,
}

#[derive(Serialize)]
struct AggStep1Response {
    first_msg: String,
    secret: String,
}

async fn agg_send_step1(
    req: web::Json<AggStep1Request>,
    store: web::Data<Store>,
) -> actix_web::Result<Json<AggStep1Response>> {
    use crate::serialization::Serialize as _;

    let keys = store
        .get_keyshare(&req.user_id)
        .await
        .map_err(|e| actix_web::error::ErrorInternalServerError(e.to_string()))?
        .ok_or_else(|| actix_web::error::ErrorNotFound("user not found"))?;

    let keypair = Keypair::from_base58_string(&keys.private_key);
    let (first_msg, secret) = tss::step_one(keypair);

    Ok(Json(AggStep1Response {
        first_msg: first_msg.serialize_bs58(),
        secret: secret.serialize_bs58(),
    }))
}

#[derive(Deserialize)]
struct AggStep2Request {
    user_id: String,
    amount: f64,
    to: String,
    memo: Option<String>,
    recent_block_hash: String,
    keys: Vec<String>,
    first_messages: Vec<String>,
    secret_state: String,
}

#[derive(Serialize)]
struct AggStep2Response {
    partial_signature: String,
}

async fn agg_send_step2(
    req: web::Json<AggStep2Request>,
    store: web::Data<Store>,
) -> actix_web::Result<Json<AggStep2Response>> {
    use crate::serialization::Serialize as _;
    use solana_sdk::hash::Hash;
    use std::str::FromStr;

    let keys_row = store
        .get_keyshare(&req.user_id)
        .await
        .map_err(|e| actix_web::error::ErrorInternalServerError(e.to_string()))?
        .ok_or_else(|| actix_web::error::ErrorNotFound("user not found"))?;

    let keypair = Keypair::from_base58_string(&keys_row.private_key);

    let to = Pubkey::from_str(&req.to)
        .map_err(|_| actix_web::error::ErrorBadRequest("invalid `to` pubkey"))?;

    let recent_block_hash = Hash::from_str(&req.recent_block_hash)
        .map_err(|_| actix_web::error::ErrorBadRequest("invalid recent_block_hash"))?;

    let keys: Vec<Pubkey> = req
        .keys
        .iter()
        .map(|k| k.parse())
        .collect::<Result<_, _>>()
        .map_err(|_| actix_web::error::ErrorBadRequest("invalid pubkey in keys"))?;

    let first_messages: Vec<serialization::AggMessage1> = req
        .first_messages
        .iter()
        .map(|m| serialization::AggMessage1::deserialize_bs58(m))
        .collect::<Result<_, _>>()
        .map_err(|e| actix_web::error::ErrorBadRequest(e.to_string()))?;

    let secret_state = serialization::SecretAggStepOne::deserialize_bs58(&req.secret_state)
        .map_err(|e| actix_web::error::ErrorBadRequest(e.to_string()))?;

    let sig = tss::step_two(
        keypair,
        req.amount,
        to,
        req.memo.clone(),
        recent_block_hash,
        keys,
        first_messages,
        secret_state,
    )
    .map_err(|e| actix_web::error::ErrorInternalServerError(e.to_string()))?;

    Ok(Json(AggStep2Response {
        partial_signature: sig.serialize_bs58(),
    }))
}
