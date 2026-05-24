use actix_web::{HttpResponse, Result, web};
use bcrypt::verify;
use jsonwebtoken::{EncodingKey, Header, encode};
use serde::{Deserialize, Serialize};
use store::{Store, user::CreateUserRequest};

use crate::middleware::JwtClaims;

#[derive(Deserialize)]
pub struct SignUpRequest {
    pub email: String,
    pub password: String,
}

#[derive(Deserialize)]
pub struct SignInRequest {
    pub email: String,
    pub password: String,
}

#[derive(Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub exp: usize,
}

#[derive(Serialize)]
pub struct AuthResponse {
    pub token: String,
}

#[derive(Serialize)]
pub struct SignupResponse {
    message: String,
}

#[derive(Deserialize, Serialize)]
struct MpcGenerateRequest {
    user_id: String,
}

#[derive(Serialize, Deserialize)]
struct MpcGenerateResponse {
    pub_key: String,
}

impl Claims {
    pub fn new(sub: String) -> Self {
        Self {
            sub,
            exp: 10000000000000000000,
        }
    }
}

#[actix_web::post("/signup")]
pub async fn sign_up(
    store: web::Data<Store>,
    req: web::Json<SignUpRequest>,
) -> actix_web::Result<HttpResponse> {
    let created_user = store
        .create_user(CreateUserRequest {
            email: req.email.clone(),
            password: req.password.clone(),
        })
        .await
        .unwrap();

    let mpc1_url = std::env::var("MPC1_URL").expect("DATABASE must be set");
    // let mpc2_url = std::env::var("MPC2_URL").expect("DATABASE must be set");

    let client = reqwest::Client::new();
    let body = MpcGenerateRequest {
        user_id: created_user.id.clone(),
    };

    let res: MpcGenerateResponse = client
        .post(format!("{}/generate", mpc1_url))
        .json(&body)
        .send()
        .await
        .map_err(|e| actix_web::error::ErrorInternalServerError(e))?
        .json()
        .await
        .map_err(|e| actix_web::error::ErrorInternalServerError(e))?;

    println!("Public Key: {}", res.pub_key);

    let _ = store
        .update_user_public_key(&created_user.id, &res.pub_key)
        .await
        .unwrap();

    //TODO: Handle this DB commit as well

    let response = SignupResponse {
        message: "User created successfully".to_string(),
    };

    Ok(HttpResponse::Created().json(response))
}

#[actix_web::post("/signin")]
pub async fn sign_in(
    req: web::Json<SignInRequest>,
    store: web::Data<Store>,
) -> Result<HttpResponse> {
    let existing_user = store.get_user_with_password(req.email.clone()).await;
    let user1;
    match existing_user {
        Ok(user) => user1 = user,
        Err(r) => return Err(actix_web::error::ErrorInternalServerError(r)),
    }

    let is_valid = verify(&req.password, &user1.password)
        .map_err(|_| actix_web::error::ErrorInternalServerError("Password verification failed"))?;

    if !is_valid {
        return Err(actix_web::error::ErrorInternalServerError(
            "Incorrect Password",
        ));
    }
    let token = encode(
        &Header::default(),
        &Claims::new(user1.id),
        &EncodingKey::from_secret(
            std::env::var("SECRET_KEY")
                .map_err(|e| actix_web::error::ErrorInternalServerError(e.to_string()))?
                .as_bytes(),
        ),
    )
    .map_err(|e| actix_web::error::ErrorInternalServerError(e.to_string()))?;

    let response = AuthResponse { token };

    Ok(HttpResponse::Ok().json(response))
}

#[actix_web::get("/me")]
pub async fn get_user(claims: JwtClaims, store: web::Data<Store>) -> Result<HttpResponse> {
    let user_id = claims.0.sub;
    let user = store.get_user_by_id(user_id).await.unwrap();

    Ok(HttpResponse::Ok().json(user))
}
