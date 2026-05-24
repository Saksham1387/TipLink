use actix_web::{HttpResponse, Result, web};
use serde::{Deserialize, Serialize};
use solana_client::nonblocking::rpc_client::RpcClient;
use solana_client::rpc_request::TokenAccountsFilter;
use solana_sdk::pubkey::Pubkey;
use std::str::FromStr;

#[derive(Deserialize)]
pub struct QuoteRequest {
    pub input_mint: String,
    pub output_mint: String,
    pub amount: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JupiterQuoteResponse {
    pub input_mint: String,
    pub in_amount: String,
    pub output_mint: String,
    pub out_amount: String,
    pub other_amount_threshold: String,
    pub swap_mode: String,
    pub slippage_bps: u32,
    pub price_impact_pct: String,
    pub platform_fee: Option<PlatformFee>,
    pub route_plan: Vec<RoutePlan>,
    pub context_slot: Option<u64>, // was u64 — missing in this response
    pub time_taken: Option<f64>,   // was f64 — missing in this response
    pub total_time: Option<u64>,   // the actual field returned ("totalTime": 372)
    pub request_id: Option<String>,
    pub quote_id: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformFee {
    pub amount: Option<String>,
    pub fee_bps: u32,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoutePlan {
    pub swap_info: SwapInfo,
    pub percent: u32,
    pub bps: Option<u32>,
    pub usd_value: Option<f64>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SwapInfo {
    pub amm_key: String,
    pub label: String,
    pub input_mint: String,
    pub output_mint: String,
    pub in_amount: String,
    pub out_amount: String,
    pub fee_amount: Option<String>,
    pub fee_mint: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct JupiterExecuteRequest {
    signed_transaction: String,
    request_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_valid_block_height: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SwapResponse {
    pub status: Option<String>,
    pub signature: Option<String>,
    pub slot: Option<String>,
    pub error: Option<String>,
    pub code: Option<i64>,
    pub total_input_amount: Option<String>,
    pub total_output_amount: Option<String>,
    pub input_amount_result: Option<String>,
    pub output_amount_result: Option<String>,
}

#[derive(Deserialize)]
pub struct SwapRequest {
    pub user_id: String,
    pub input_mint: String,
    pub output_mint: String,
    /// Amount in the token's smallest unit (e.g. lamports for SOL)
    pub amount: String,
    /// Optional slippage tolerance in basis points
    pub slippage_bps: Option<u32>,
}

/// Minimal view of the Jupiter /order response — only what we need for execute
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct JupiterSwapOrder {
    request_id: String,
    /// Base64-encoded assembled transaction; None when taker not provided,
    /// empty string when Jupiter failed to build (check errorCode)
    transaction: Option<String>,
    last_valid_block_height: Option<String>,
    error_code: Option<i64>,
    error_message: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct JupiterOrderForSwap {
    request_id: String,
    transaction: Option<String>,
    last_valid_block_height: Option<String>,
    error_code: Option<i64>,
    error_message: Option<String>,
}

#[derive(Serialize)]
pub struct BalanceResponse {
    pub lamports: u64,
    pub sol: f64,
}

#[derive(Serialize)]
pub struct TokenBalanceResponse {
    pub amount: String,
    pub decimals: u8,
    pub ui_amount: Option<f64>,
}
#[derive(Deserialize)]
struct MpcSignedTxResponse {
    signed_transaction: String,
}

fn rpc_client() -> RpcClient {
    let url = std::env::var("SOLANA_RPC_URL")
        .unwrap_or_else(|_| "https://api.devnet.solana.com".to_string());
    RpcClient::new(url)
}

fn mpc_url() -> String {
    std::env::var("MPC_URL").unwrap_or_else(|_| "http://localhost:8080".to_string())
}

#[actix_web::post("/quote")]
pub async fn quote(req: web::Json<QuoteRequest>) -> Result<HttpResponse> {
    let client = reqwest::Client::new();
    let api_key = std::env::var("JUPITER_API_KEY").unwrap_or_default();

    let response = client
        .get(format!(
            "https://api.jup.ag/swap/v2/order?inputMint={}&outputMint={}&amount={}",
            req.input_mint, req.output_mint, req.amount
        ))
        .header("x-api-key", api_key)
        .send()
        .await
        .map_err(|e| actix_web::error::ErrorInternalServerError(e))?;

    if !response.status().is_success() {
        let err_body = response.text().await.unwrap_or_default();
        return Err(actix_web::error::ErrorBadRequest(format!(
            "Jupiter API error: {}",
            err_body
        )));
    }

    let res: JupiterQuoteResponse = response
        .json()
        .await
        .map_err(|e| actix_web::error::ErrorInternalServerError(format!("Mapping error: {}", e)))?;

    Ok(HttpResponse::Ok().json(res))
}

#[actix_web::post("/swap")]
pub async fn swap(
    claims: crate::middleware::JwtClaims,
    req: web::Json<SwapRequest>,
    store: web::Data<store::Store>,
) -> Result<HttpResponse> {
    let http = reqwest::Client::new();
    let api_key = std::env::var("JUPITER_API_KEY").unwrap_or_default();
    let mpc_url = std::env::var("MPC1_URL").expect("MPC1_URL must be set");
    let user_id = claims.0.sub;

    // ── 1. Get user's pubkey from backend DB ─────────────────────────────────
    let user = store
        .get_user_by_id(user_id.clone())
        .await
        .map_err(|e| actix_web::error::ErrorInternalServerError(e.to_string()))?;

    let pub_key = user.public_key.ok_or_else(|| {
        actix_web::error::ErrorBadRequest("User has no wallet — call /signup first")
    })?;

    // ── 2. Get quote + assembled transaction from Jupiter ────────────────────
    let mut order_url = format!(
        "https://api.jup.ag/swap/v2/order?inputMint={}&outputMint={}&amount={}&taker={}",
        req.input_mint, req.output_mint, req.amount, pub_key
    );
    if let Some(slippage) = req.slippage_bps {
        order_url.push_str(&format!("&slippageBps={}", slippage));
    }

    let order_res = http
        .get(&order_url)
        .header("x-api-key", &api_key)
        .send()
        .await
        .map_err(|e| {
            actix_web::error::ErrorInternalServerError(format!("Jupiter /order: {}", e))
        })?;

    if !order_res.status().is_success() {
        let body = order_res.text().await.unwrap_or_default();
        return Err(actix_web::error::ErrorBadRequest(format!(
            "Jupiter /order error: {}",
            body
        )));
    }

    let order: JupiterOrderForSwap = order_res.json().await.map_err(|e| {
        actix_web::error::ErrorInternalServerError(format!("Jupiter /order parse: {}", e))
    })?;

    let tx_b64 = match order.transaction.as_deref() {
        Some(t) if !t.is_empty() => t.to_string(),
        Some(_) => {
            return Err(actix_web::error::ErrorInternalServerError(format!(
                "Jupiter could not build transaction (code={:?}): {}",
                order.error_code,
                order.error_message.unwrap_or_default()
            )));
        }
        None => {
            return Err(actix_web::error::ErrorInternalServerError(
                "Jupiter returned no transaction",
            ));
        }
    };

    // ── 3. Sign the transaction via MPC ──────────────────────────────────────
    let sign_res = http
        .post(format!("{}/sign-transaction", mpc_url))
        .json(&serde_json::json!({
            "user_id": user_id,
            "transaction": tx_b64,
        }))
        .send()
        .await
        .map_err(|e| {
            actix_web::error::ErrorInternalServerError(format!("MPC /sign-transaction: {}", e))
        })?;

    if !sign_res.status().is_success() {
        let body = sign_res.text().await.unwrap_or_default();
        return Err(actix_web::error::ErrorInternalServerError(format!(
            "MPC signing failed: {}",
            body
        )));
    }

    let MpcSignedTxResponse { signed_transaction } = sign_res.json().await.map_err(|e| {
        actix_web::error::ErrorInternalServerError(format!("MPC sign parse: {}", e))
    })?;

    // ── 4. Submit the signed transaction to Jupiter ───────────────────────────
    let exec_res = http
        .post("https://api.jup.ag/swap/v2/execute")
        .header("x-api-key", &api_key)
        .json(&JupiterExecuteRequest {
            signed_transaction,
            request_id: order.request_id,
            last_valid_block_height: order.last_valid_block_height,
        })
        .send()
        .await
        .map_err(|e| {
            actix_web::error::ErrorInternalServerError(format!("Jupiter /execute: {}", e))
        })?;

    if !exec_res.status().is_success() {
        let body = exec_res.text().await.unwrap_or_default();
        return Err(actix_web::error::ErrorBadRequest(format!(
            "Jupiter /execute error: {}",
            body
        )));
    }

    let result: SwapResponse = exec_res.json().await.map_err(|e| {
        actix_web::error::ErrorInternalServerError(format!("Jupiter /execute parse: {}", e))
    })?;

    Ok(HttpResponse::Ok().json(result))
}

#[actix_web::get("/sol-balance/{pubkey}")]
pub async fn sol_balance(path: web::Path<String>) -> Result<HttpResponse> {
    let pubkey_str = path.into_inner();

    let pubkey = Pubkey::from_str(&pubkey_str)
        .map_err(|e| actix_web::error::ErrorBadRequest(format!("Invalid pubkey: {}", e)))?;

    let client = rpc_client();

    let lamports = client
        .get_balance(&pubkey)
        .await
        .map_err(|e| actix_web::error::ErrorInternalServerError(format!("RPC error: {}", e)))?;

    Ok(HttpResponse::Ok().json(BalanceResponse {
        lamports,
        sol: lamports as f64 / 1_000_000_000.0,
    }))
}

#[actix_web::get("/token-balance/{pubkey}/{mint}")]
pub async fn token_balance(path: web::Path<(String, String)>) -> Result<HttpResponse> {
    let (pubkey_str, mint_str) = path.into_inner();

    let pubkey = Pubkey::from_str(&pubkey_str)
        .map_err(|e| actix_web::error::ErrorBadRequest(format!("Invalid pubkey: {}", e)))?;

    let mint = Pubkey::from_str(&mint_str)
        .map_err(|e| actix_web::error::ErrorBadRequest(format!("Invalid mint: {}", e)))?;

    let client = rpc_client();

    let accounts = client
        .get_token_accounts_by_owner(&pubkey, TokenAccountsFilter::Mint(mint))
        .await
        .map_err(|e| actix_web::error::ErrorInternalServerError(format!("RPC error: {}", e)))?;

    if accounts.is_empty() {
        return Ok(HttpResponse::Ok().json(TokenBalanceResponse {
            amount: "0".to_string(),
            decimals: 0,
            ui_amount: Some(0.0),
        }));
    }

    let token_account_pubkey = Pubkey::from_str(&accounts[0].pubkey).map_err(|e| {
        actix_web::error::ErrorInternalServerError(format!("Invalid token account pubkey: {}", e))
    })?;

    let balance = client
        .get_token_account_balance(&token_account_pubkey)
        .await
        .map_err(|e| actix_web::error::ErrorInternalServerError(format!("RPC error: {}", e)))?;

    Ok(HttpResponse::Ok().json(TokenBalanceResponse {
        amount: balance.amount,
        decimals: balance.decimals,
        ui_amount: balance.ui_amount,
    }))
}
