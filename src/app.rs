//! 앱 조립(Spring의 설정 클래스와 같은 자리): 환경 변수로 부품을 만들고, 경로마다 Controller를 붙인다.
//! 서버 빌드에만 들어간다.

use dioxus::server::axum::{
    routing::{get, post},
    Extension, Router,
};

use crate::client::kakao::{Kakao, KakaoApi};
use crate::service::{OpenError, Shortener};

/// `DATABASE_URL`이 없을 때 쓰는 로컬 개발용 SQLite 파일(작업 폴더의 `short-url.db`, 없으면 만든다).
pub const LOCAL_DATABASE_URL: &str = "sqlite://short-url.db";

/// `BASE_URL` 환경 변수. 없으면 로컬 개발 주소 `http://localhost:8080`.
fn base_url_from_env() -> String {
    std::env::var("BASE_URL").unwrap_or_else(|_| "http://localhost:8080".to_string())
}

/// `BASE_URL`(기본 `http://localhost:8080`)과 `DATABASE_URL`(기본 [`LOCAL_DATABASE_URL`])로
/// Shortener를 연다. 테이블이 없으면 만든다. 배포 환경에서는 `DATABASE_URL`을 꼭 설정한다.
pub async fn shortener_from_env() -> Result<Shortener, OpenError> {
    let database_url =
        std::env::var("DATABASE_URL").unwrap_or_else(|_| LOCAL_DATABASE_URL.to_string());
    Shortener::open(&base_url_from_env(), &database_url).await
}

/// 꼭 있어야 하는 환경 변수가 없다.
#[derive(Debug)]
pub struct MissingEnv(&'static str);

impl std::fmt::Display for MissingEnv {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "환경 변수 {}가 없어요. 카카오 디벨로퍼스의 앱 키를 넣어 주세요 (docs/deploy/render.md)",
            self.0
        )
    }
}

impl std::error::Error for MissingEnv {}

/// `KAKAO_REST_API_KEY`, `KAKAO_CLIENT_SECRET`, `KAKAO_ADMIN_KEY`로 카카오 로그인과 연결 끊기를 준비한다.
/// Redirect URI는 `BASE_URL` + `/auth/kakao/callback`이다. 키가 없으면 실패한다.
pub fn kakao_from_env() -> Result<KakaoApi, MissingEnv> {
    let var = |name: &'static str| {
        std::env::var(name)
            .ok()
            .filter(|v| !v.trim().is_empty())
            .ok_or(MissingEnv(name))
    };
    let redirect_uri = format!(
        "{}/auth/kakao/callback",
        base_url_from_env().trim_end_matches('/')
    );
    Ok(KakaoApi::new(
        var("KAKAO_REST_API_KEY")?,
        var("KAKAO_CLIENT_SECRET")?,
        var("KAKAO_ADMIN_KEY")?,
        redirect_uri,
    ))
}

/// 서버 라우터. `/`는 첫 화면(SSR, 로그인 상태에 따라 로그인 화면 또는 줄이기 화면),
/// `/auth/...`는 카카오 로그인과 로그아웃, `/account/withdraw`는 회원 탈퇴, `/api/stats`는 통계, `/{경로 조각 하나}`는 Follow,
/// 그 밖의 주소는 404 페이지다.
/// `dioxus::server::router`는 모든 GET을 SSR로 받는 fallback을 달기 때문에 쓰지 않고,
/// 같은 부품(server function, 정적 자산)으로 직접 조립한다.
pub fn build_router(shortener: Shortener, kakao: std::sync::Arc<dyn Kakao>) -> Router {
    use crate::controller::auth::{
        kakao_callback, kakao_login, logout, unlink_notice_by_form, unlink_notice_by_query,
        withdraw, withdraw_confirmation,
    };
    use crate::controller::public::{follow, not_found, privacy, stats};
    use dioxus::server::{render_handler, DioxusRouterExt, FullstackState, ServeConfig};
    Router::new()
        .register_server_functions()
        .serve_static_assets()
        .route("/", get(render_handler))
        .route("/auth/kakao/login", get(kakao_login))
        .route("/auth/kakao/callback", get(kakao_callback))
        .route("/auth/logout", post(logout))
        .route(
            "/auth/kakao/unlink",
            get(unlink_notice_by_query).post(unlink_notice_by_form),
        )
        .route(
            "/account/withdraw",
            get(withdraw_confirmation).post(withdraw),
        )
        .route("/api/stats", get(stats))
        .route("/privacy", get(privacy))
        .route("/{link_number_text}", get(follow))
        .fallback(not_found)
        .with_state(FullstackState::new(ServeConfig::new(), crate::view::App))
        .layer(Extension(std::sync::Arc::new(shortener)))
        .layer(Extension(kakao))
}
