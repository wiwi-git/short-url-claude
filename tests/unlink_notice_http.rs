#![cfg(feature = "server")]

//! 경계 2: HTTP 서버(얇게), 가짜 카카오. User가 카카오 쪽에서 연결을 끊었을 때 오는 알림을 확인한다.

mod common;

use dioxus::server::axum::{
    body::Body,
    http::{header, Request, Response, StatusCode},
    Router,
};
use tower::ServiceExt;

const VALID_AUTH: &str = "KakaoAK test-admin-key";

/// 앨리스(회원번호 1)만 담은 Short Link 1과, 앨리스와 밥(회원번호 2)이 함께 담은 Short Link 2가 있는
/// 저장소의 라우터.
async fn alice_and_bob() -> (Router, common::TestDb) {
    let db = common::TestDb::new().await;
    let shortener = common::shortener(&db).await;
    let alice = shortener.sign_in(1, "앨리스").await.unwrap();
    let bob = shortener.sign_in(2, "밥").await.unwrap();
    for (user, url) in [
        (&alice, "https://example.com/only-alice"),
        (&alice, "https://example.com/shared"),
        (&bob, "https://example.com/shared"),
    ] {
        shortener.shorten(user, url).await.unwrap();
    }
    (common::router_with(shortener), db)
}

async fn get_notice(app: &Router, query: &str, auth: Option<&str>) -> Response<Body> {
    let mut req = Request::get(format!("/auth/kakao/unlink?{query}"));
    if let Some(auth) = auth {
        req = req.header(header::AUTHORIZATION, auth);
    }
    app.clone()
        .oneshot(req.body(Body::empty()).unwrap())
        .await
        .unwrap()
}

async fn post_notice(app: &Router, form: &str, auth: Option<&str>) -> Response<Body> {
    let mut req = Request::post("/auth/kakao/unlink")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
    if let Some(auth) = auth {
        req = req.header(header::AUTHORIZATION, auth);
    }
    app.clone()
        .oneshot(req.body(Body::from(form.to_string())).unwrap())
        .await
        .unwrap()
}

async fn stats(app: &Router) -> serde_json::Value {
    let res = app
        .clone()
        .oneshot(Request::get("/api/stats").body(Body::empty()).unwrap())
        .await
        .unwrap();
    serde_json::from_str(&common::body_text(res).await).unwrap()
}

async fn status_of(app: &Router, path: &str) -> StatusCode {
    app.clone()
        .oneshot(Request::get(path).body(Body::empty()).unwrap())
        .await
        .unwrap()
        .status()
}

#[tokio::test]
async fn get_notice_from_kakao_withdraws_the_member() {
    let (app, _db) = alice_and_bob().await;

    let res = get_notice(
        &app,
        "app_id=123&user_id=1&referrer_type=UNLINK_FROM_APPS",
        Some(VALID_AUTH),
    )
    .await;

    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(
        stats(&app).await,
        serde_json::json!({ "users": 1, "short_links": 1 })
    );
    assert_eq!(status_of(&app, "/1").await, StatusCode::NOT_FOUND);
    assert_eq!(status_of(&app, "/2").await, StatusCode::FOUND);
}

#[tokio::test]
async fn post_notice_from_kakao_withdraws_the_member() {
    let (app, _db) = alice_and_bob().await;

    let res = post_notice(
        &app,
        "app_id=123&user_id=2&referrer_type=ACCOUNT_DELETE",
        Some(VALID_AUTH),
    )
    .await;

    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(
        stats(&app).await,
        serde_json::json!({ "users": 1, "short_links": 2 })
    );
}

#[tokio::test]
async fn notice_without_the_admin_key_is_refused_and_deletes_nothing() {
    let (app, _db) = alice_and_bob().await;
    let query = "app_id=123&user_id=1&referrer_type=UNLINK_FROM_APPS";

    for auth in [
        None,
        Some("KakaoAK wrong-key"),
        Some("test-admin-key"),
        Some("Bearer test-admin-key"),
    ] {
        assert_eq!(
            get_notice(&app, query, auth).await.status(),
            StatusCode::UNAUTHORIZED,
            "{auth:?}"
        );
        assert_eq!(
            post_notice(&app, query, auth).await.status(),
            StatusCode::UNAUTHORIZED,
            "{auth:?}"
        );
    }

    assert_eq!(
        stats(&app).await,
        serde_json::json!({ "users": 2, "short_links": 2 })
    );
}

#[tokio::test]
async fn notice_for_an_unknown_or_malformed_member_still_answers_ok() {
    let (app, _db) = alice_and_bob().await;

    for query in [
        "app_id=123&user_id=999&referrer_type=UNLINK_FROM_APPS",
        "app_id=123&user_id=abc&referrer_type=UNLINK_FROM_APPS",
        "app_id=123&referrer_type=UNLINK_FROM_APPS",
    ] {
        assert_eq!(
            get_notice(&app, query, Some(VALID_AUTH)).await.status(),
            StatusCode::OK,
            "{query}"
        );
    }

    assert_eq!(
        stats(&app).await,
        serde_json::json!({ "users": 2, "short_links": 2 })
    );
}
