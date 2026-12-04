//! 로그인 없이 누구나 쓰는 경로(Controller): Follow, 통계, 개인정보처리방침, 404.

use dioxus::fullstack::StatusCode;
use dioxus::server::axum::{
    extract::Path,
    http::header::LOCATION,
    response::{Html, IntoResponse, Response},
    Extension, Json,
};

use super::session::ShortenerExtension;
use crate::view::pages::{not_found_page, privacy_page};

/// Short Link로 들어온 사람을 Original URL로 보낸다(302). 없는 번호면 404 페이지.
pub(crate) async fn follow(
    Extension(shortener): ShortenerExtension,
    Path(link_number_text): Path<String>,
) -> Response {
    match shortener.follow(&link_number_text).await {
        Ok(Some(original_url)) => (StatusCode::FOUND, [(LOCATION, original_url)]).into_response(),
        Ok(None) => not_found().await,
        Err(e) => {
            dioxus::logger::tracing::error!("Follow 실패: {e}");
            StatusCode::SERVICE_UNAVAILABLE.into_response()
        }
    }
}

/// 통계: 로그인 없이 User 수와 Short Link 수를 JSON으로 돌려준다.
pub(crate) async fn stats(Extension(shortener): ShortenerExtension) -> Response {
    match shortener.stats().await {
        Ok(stats) => Json(stats).into_response(),
        Err(e) => {
            dioxus::logger::tracing::error!("통계 읽기 실패: {e}");
            StatusCode::SERVICE_UNAVAILABLE.into_response()
        }
    }
}

pub(crate) async fn not_found() -> Response {
    (StatusCode::NOT_FOUND, Html(not_found_page())).into_response()
}

/// 개인정보처리방침: 로그인 없이 누구나 본다.
pub(crate) async fn privacy() -> Response {
    Html(privacy_page()).into_response()
}
