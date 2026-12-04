//! 화면이 부르는 server function(`POST /api/...`). 클라이언트 빌드에서는 호출 껍데기만 남는다.

use dioxus::fullstack::{AsStatusCode, StatusCode};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[cfg(feature = "server")]
use super::session::{signed_in_user, ShortenerExtension};
use crate::model::{Rejection, ShortLinkPage};
#[cfg(feature = "server")]
use crate::model::{User, MAX_LINK_NAME_CHARS};
#[cfg(feature = "server")]
use crate::service::{self, Shortener};
#[cfg(feature = "server")]
use dioxus::server::axum::http::HeaderMap;

/// Shorten 서버 함수가 실패한 이유. 화면은 이 값의 문구를 그대로 보여 준다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ShortenError {
    /// 입력이 거절됐다 (400).
    Rejected(Rejection),
    /// 로그인하지 않았거나 세션이 만료됐다 (401).
    SignedOut,
    /// 저장소를 쓸 수 없다 (503).
    StorageUnavailable,
    /// 서버 함수 호출 자체가 실패했다.
    Server(String),
}

impl std::fmt::Display for ShortenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ShortenError::Rejected(rejection) => rejection.fmt(f),
            ShortenError::SignedOut => {
                f.write_str("로그인이 풀렸어요. 새로 고침한 뒤 다시 로그인해 주세요")
            }
            ShortenError::StorageUnavailable => {
                f.write_str("지금은 줄일 수 없어요. 잠시 뒤 다시 시도해 주세요")
            }
            ShortenError::Server(_) => f.write_str("서버와 통신하지 못했어요"),
        }
    }
}

impl std::error::Error for ShortenError {}

impl From<ServerFnError> for ShortenError {
    fn from(e: ServerFnError) -> Self {
        ShortenError::Server(e.to_string())
    }
}

impl AsStatusCode for ShortenError {
    fn as_status_code(&self) -> StatusCode {
        match self {
            ShortenError::Rejected(_) => StatusCode::BAD_REQUEST,
            ShortenError::SignedOut => StatusCode::UNAUTHORIZED,
            ShortenError::StorageUnavailable => StatusCode::SERVICE_UNAVAILABLE,
            ShortenError::Server(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

/// 서버 함수가 상태 코드와 함께 돌려주는 오류.
#[cfg(feature = "server")]
fn server_error(code: StatusCode, message: &str) -> ServerFnError {
    ServerFnError::ServerError {
        message: message.to_string(),
        code: code.as_u16(),
        details: None,
    }
}

/// 서버 함수에서 로그인한 User를 찾는다. 없으면 401, 저장소 오류면 503.
#[cfg(feature = "server")]
async fn require_user(shortener: &Shortener, headers: &HeaderMap) -> Result<User, ServerFnError> {
    match signed_in_user(shortener, headers).await {
        Ok(Some(user)) => Ok(user),
        Ok(None) => Err(server_error(StatusCode::UNAUTHORIZED, "로그인이 필요해요")),
        Err(e) => {
            dioxus::logger::tracing::error!("세션 확인 실패: {e}");
            Err(server_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "지금은 로그인을 확인할 수 없어요",
            ))
        }
    }
}

/// 지금 로그인한 User의 닉네임. 로그인하지 않았으면 `None`.
#[post("/api/me", shortener: ShortenerExtension, headers: HeaderMap)]
pub async fn current_user() -> Result<Option<String>, ServerFnError> {
    match signed_in_user(&shortener, &headers).await {
        Ok(user) => Ok(user.map(|user| user.nickname)),
        Err(e) => {
            dioxus::logger::tracing::error!("세션 확인 실패: {e}");
            Err(server_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "지금은 로그인을 확인할 수 없어요",
            ))
        }
    }
}

/// 로그인한 User가 Original URL을 Shorten해 Short Link를 돌려받는다.
#[post("/api/shorten", shortener: ShortenerExtension, headers: HeaderMap)]
pub async fn shorten(original_url: String) -> Result<String, ShortenError> {
    let user = match signed_in_user(&shortener, &headers).await {
        Ok(Some(user)) => user,
        Ok(None) => return Err(ShortenError::SignedOut),
        Err(e) => {
            dioxus::logger::tracing::error!("세션 확인 실패: {e}");
            return Err(ShortenError::StorageUnavailable);
        }
    };
    shortener
        .shorten(&user, &original_url)
        .await
        .map_err(|e| match e {
            service::ShortenError::Rejected(rejection) => ShortenError::Rejected(rejection),
            service::ShortenError::Storage(e) => {
                dioxus::logger::tracing::error!("Shorten 실패: {e}");
                ShortenError::StorageUnavailable
            }
        })
}

/// 로그인한 User의 My Links에서 `page`번째 페이지(0부터)를 최신순으로 돌려준다.
#[post("/api/short-links", shortener: ShortenerExtension, headers: HeaderMap)]
pub async fn short_links(page: u32) -> Result<ShortLinkPage, ServerFnError> {
    let user = require_user(&shortener, &headers).await?;
    shortener.my_links(&user, page).await.map_err(|e| {
        dioxus::logger::tracing::error!("My Links 읽기 실패: {e}");
        server_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "내 단축 링크를 불러오지 못했어요",
        )
    })
}

/// 로그인한 User의 My Links에서 Short Link를 뺀다(Remove).
#[post("/api/remove", shortener: ShortenerExtension, headers: HeaderMap)]
pub async fn remove(link_number: i64) -> Result<(), ServerFnError> {
    let user = require_user(&shortener, &headers).await?;
    shortener.remove(&user, link_number).await.map_err(|e| {
        dioxus::logger::tracing::error!("Remove 실패: {e}");
        server_error(StatusCode::SERVICE_UNAVAILABLE, "지금은 뺄 수 없어요")
    })
}

/// 로그인한 User가 자기 My Links에 담긴 Short Link의 Link Name을 고친다. 빈칸이면 이름을 없앤다.
#[post("/api/rename", shortener: ShortenerExtension, headers: HeaderMap)]
pub async fn rename(link_number: i64, link_name: String) -> Result<(), ServerFnError> {
    let user = require_user(&shortener, &headers).await?;
    shortener
        .rename(&user, link_number, &link_name)
        .await
        .map_err(|e| match e {
            service::RenameError::TooLong => server_error(
                StatusCode::BAD_REQUEST,
                &format!("이름은 {MAX_LINK_NAME_CHARS}자까지 붙일 수 있어요"),
            ),
            service::RenameError::Storage(e) => {
                dioxus::logger::tracing::error!("Link Name 고치기 실패: {e}");
                server_error(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "지금은 이름을 고칠 수 없어요",
                )
            }
        })
}
