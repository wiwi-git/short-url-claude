//! 서버 핸들러들이 함께 쓰는 것: 주입된 부품의 타입, 세션·state 쿠키, `/`로 돌려보내기.

use dioxus::fullstack::StatusCode;
use dioxus::server::axum::{
    http::{
        header::{COOKIE, LOCATION, SET_COOKIE},
        HeaderMap,
    },
    response::{IntoResponse, Response},
    Extension,
};

use crate::client::kakao;
use crate::model::User;
use crate::service::{self, Shortener};

pub(crate) type ShortenerExtension = Extension<std::sync::Arc<Shortener>>;
pub(crate) type KakaoExtension = Extension<std::sync::Arc<dyn kakao::Kakao>>;

/// 세션 토큰을 담는 쿠키 이름.
pub(crate) const SESSION_COOKIE: &str = "session";
/// 카카오 로그인 state를 콜백까지 들고 있는 쿠키 이름.
pub(crate) const STATE_COOKIE: &str = "kakao_state";

/// 요청 쿠키에서 `name`의 값을 찾는다.
pub(crate) fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|pair| {
            let (key, value) = pair.trim().split_once('=')?;
            (key == name && !value.is_empty()).then(|| value.to_string())
        })
}

/// 세션 쿠키의 User. 쿠키가 없거나 세션이 만료됐으면 `Ok(None)`.
pub(crate) async fn signed_in_user(
    shortener: &Shortener,
    headers: &HeaderMap,
) -> Result<Option<User>, service::StorageError> {
    match cookie_value(headers, SESSION_COOKIE) {
        Some(token) => shortener.user_for_session(&token).await,
        None => Ok(None),
    }
}

/// `Set-Cookie` 값. 서비스 주소가 https면 `Secure`를 붙인다. `max_age`가 0이면 쿠키를 지운다.
pub(crate) fn set_cookie(
    shortener: &Shortener,
    name: &str,
    value: &str,
    path: &str,
    max_age: u64,
) -> String {
    let secure = if shortener.base_url().starts_with("https://") {
        "; Secure"
    } else {
        ""
    };
    format!("{name}={value}; Path={path}; Max-Age={max_age}; HttpOnly; SameSite=Lax{secure}")
}

/// 쿠키를 심으며 `/`로 302.
pub(crate) fn redirect_home(cookies: Vec<String>) -> Response {
    let mut res = (StatusCode::FOUND, [(LOCATION, "/")]).into_response();
    for cookie in cookies {
        if let Ok(value) = cookie.parse() {
            res.headers_mut().append(SET_COOKIE, value);
        }
    }
    res
}
