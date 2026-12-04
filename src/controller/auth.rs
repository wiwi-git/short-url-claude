//! 카카오 로그인, 로그아웃, 회원 탈퇴, 카카오 연결 끊기 알림.

use dioxus::fullstack::StatusCode;
use dioxus::server::axum::{
    extract::{Form, Query},
    http::{
        header::{AUTHORIZATION, LOCATION, SET_COOKIE},
        HeaderMap,
    },
    response::{AppendHeaders, Html, IntoResponse, Response},
    Extension,
};
use serde::Deserialize;

use super::session::{
    cookie_value, redirect_home, set_cookie, signed_in_user, KakaoExtension, ShortenerExtension,
    SESSION_COOKIE, STATE_COOKIE,
};
use crate::client::kakao;
use crate::model;
use crate::service::{self, Shortener};
use crate::view::pages::withdraw_page;

/// 카카오 로그인 state 쿠키가 사는 시간(초).
pub(crate) const STATE_MAX_AGE: u64 = 10 * 60;

/// 로그인 버튼: state를 쿠키에 넣고 카카오 인가 주소로 보낸다.
pub(crate) async fn kakao_login(
    Extension(shortener): ShortenerExtension,
    Extension(kakao): KakaoExtension,
) -> Response {
    let state = service::random_token();
    (
        StatusCode::FOUND,
        AppendHeaders([
            (
                SET_COOKIE,
                set_cookie(
                    &shortener,
                    STATE_COOKIE,
                    &state,
                    "/auth/kakao",
                    STATE_MAX_AGE,
                ),
            ),
            (LOCATION, kakao.login_url(&state)),
        ]),
    )
        .into_response()
}

/// 카카오 콜백: state가 맞고 인가 코드가 있으면 User로 로그인시키고 세션 쿠키를 심는다.
/// 취소, 거절, state 불일치, 카카오나 저장소 실패는 모두 세션 없이 `/`(로그인 화면)로 보낸다.
pub(crate) async fn kakao_callback(
    Extension(shortener): ShortenerExtension,
    Extension(kakao): KakaoExtension,
    Query(params): Query<std::collections::HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    let clear_state = set_cookie(&shortener, STATE_COOKIE, "", "/auth/kakao", 0);
    let state_matches = matches!(
        (params.get("state"), cookie_value(&headers, STATE_COOKIE)),
        (Some(got), Some(expected)) if *got == expected
    );
    let token = match params.get("code") {
        Some(code) if state_matches => sign_in_with_kakao(&shortener, kakao.as_ref(), code).await,
        _ => None,
    };
    let mut cookies = vec![clear_state];
    if let Some(token) = token {
        cookies.push(set_cookie(
            &shortener,
            SESSION_COOKIE,
            &token,
            "/",
            model::SESSION_DAYS * 24 * 60 * 60,
        ));
    }
    redirect_home(cookies)
}

/// 인가 코드로 카카오 프로필을 받아 User로 로그인하고 세션 토큰을 돌려준다. 실패하면 `None`.
pub(crate) async fn sign_in_with_kakao(
    shortener: &Shortener,
    kakao: &dyn kakao::Kakao,
    code: &str,
) -> Option<String> {
    let profile = kakao
        .profile(code)
        .await
        .map_err(|e| dioxus::logger::tracing::error!("카카오 로그인 실패: {e}"))
        .ok()?;
    let session = async {
        let user = shortener
            .sign_in(profile.kakao_id, &profile.nickname)
            .await?;
        shortener.start_session(&user).await
    };
    session
        .await
        .map_err(|e| dioxus::logger::tracing::error!("로그인 저장 실패: {e}"))
        .ok()
}

/// 로그아웃: 세션을 닫고 쿠키를 지운 뒤 `/`(로그인 화면)로 보낸다.
pub(crate) async fn logout(
    Extension(shortener): ShortenerExtension,
    headers: HeaderMap,
) -> Response {
    if let Some(token) = cookie_value(&headers, SESSION_COOKIE) {
        if let Err(e) = shortener.end_session(&token).await {
            dioxus::logger::tracing::error!("로그아웃 실패: {e}");
        }
    }
    redirect_home(vec![set_cookie(&shortener, SESSION_COOKIE, "", "/", 0)])
}

/// 회원 탈퇴 확인 화면. 무엇이 지워지고 남는지 보여 주고 "탈퇴하기" 폼 버튼을 둔다.
/// 로그인하지 않았으면 `/`로 보낸다.
pub(crate) async fn withdraw_confirmation(
    Extension(shortener): ShortenerExtension,
    headers: HeaderMap,
) -> Response {
    match signed_in_user(&shortener, &headers).await {
        Ok(Some(user)) => Html(withdraw_page(&user.nickname)).into_response(),
        Ok(None) => redirect_home(vec![]),
        Err(e) => {
            dioxus::logger::tracing::error!("세션 확인 실패: {e}");
            StatusCode::SERVICE_UNAVAILABLE.into_response()
        }
    }
}

/// 회원 탈퇴(Withdraw): User와 세션, My Links를 지우고, 그 User만 담던 Short Link도 지운 뒤
/// 카카오 연결을 끊는다. 카카오 연결 끊기가 실패해도 탈퇴는 끝낸다(로그만 남긴다).
/// 세션 쿠키를 지우고 `/`(로그인 화면)로 보낸다. 로그인하지 않았으면 아무것도 하지 않고 `/`로 보낸다.
pub(crate) async fn withdraw(
    Extension(shortener): ShortenerExtension,
    Extension(kakao): KakaoExtension,
    headers: HeaderMap,
) -> Response {
    let user = match signed_in_user(&shortener, &headers).await {
        Ok(Some(user)) => user,
        Ok(None) => return redirect_home(vec![]),
        Err(e) => {
            dioxus::logger::tracing::error!("세션 확인 실패: {e}");
            return StatusCode::SERVICE_UNAVAILABLE.into_response();
        }
    };
    if let Err(e) = shortener.withdraw(user.kakao_id).await {
        dioxus::logger::tracing::error!("탈퇴 실패: {e}");
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    if let Err(e) = kakao.unlink(user.kakao_id).await {
        dioxus::logger::tracing::error!("탈퇴는 했지만 카카오 연결을 끊지 못함: {e}");
    }
    redirect_home(vec![set_cookie(&shortener, SESSION_COOKIE, "", "/", 0)])
}

/// 연결 끊기 알림의 파라미터. `user_id`가 연결을 끊은 User의 카카오 회원번호다.
/// `app_id`, `referrer_type`(연결을 끊은 경로)은 쓰지 않는다.
#[derive(Deserialize)]
pub(crate) struct UnlinkNotice {
    user_id: Option<String>,
}

/// 카카오 연결 끊기 알림(GET, 쿼리 파라미터).
pub(crate) async fn unlink_notice_by_query(
    Extension(shortener): ShortenerExtension,
    Extension(kakao): KakaoExtension,
    headers: HeaderMap,
    Query(notice): Query<UnlinkNotice>,
) -> Response {
    unlink_notice(&shortener, kakao.as_ref(), &headers, notice).await
}

/// 카카오 연결 끊기 알림(POST, 폼 본문).
pub(crate) async fn unlink_notice_by_form(
    Extension(shortener): ShortenerExtension,
    Extension(kakao): KakaoExtension,
    headers: HeaderMap,
    Form(notice): Form<UnlinkNotice>,
) -> Response {
    unlink_notice(&shortener, kakao.as_ref(), &headers, notice).await
}

/// User가 카카오 쪽(카카오계정의 연결된 서비스 관리, 카카오계정 탈퇴 등)에서 이 서비스와의 연결을 끊으면
/// 카카오가 보내는 알림. `Authorization: KakaoAK <어드민 키>`가 맞을 때만 그 User를 Withdraw한다.
/// 키가 틀리면 401. 키가 맞으면 카카오 안내대로 오류가 나도 200으로 답하고 로그를 남긴다.
/// 우리가 탈퇴 버튼에서 연결을 끊을 때는 카카오가 이 알림을 보내지 않는다.
pub(crate) async fn unlink_notice(
    shortener: &Shortener,
    kakao: &dyn kakao::Kakao,
    headers: &HeaderMap,
    notice: UnlinkNotice,
) -> Response {
    let from_kakao = headers
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("KakaoAK "))
        .is_some_and(|key| kakao.is_admin_key(key));
    if !from_kakao {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    match notice.user_id.as_deref().map(str::parse::<i64>) {
        Some(Ok(kakao_id)) => {
            if let Err(e) = shortener.withdraw(kakao_id).await {
                dioxus::logger::tracing::error!(
                    "카카오 연결 끊기 알림을 받았지만 회원번호 {kakao_id}를 지우지 못함: {e}"
                );
            }
        }
        _ => dioxus::logger::tracing::error!("카카오 연결 끊기 알림에 올바른 user_id가 없음"),
    }
    StatusCode::OK.into_response()
}
