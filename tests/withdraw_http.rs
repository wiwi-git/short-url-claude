#![cfg(feature = "server")]

//! 경계 2: HTTP 서버(얇게), 가짜 카카오. 회원 탈퇴 확인 화면과 탈퇴를 확인한다.

mod common;

use common::FakeKakao;
use dioxus::server::axum::{
    body::Body,
    http::{header, Request, Response, StatusCode},
    Router,
};
use std::sync::Arc;
use tower::ServiceExt;

async fn send(app: &Router, method: &str, path: &str, cookie: Option<&str>) -> Response<Body> {
    let mut req = Request::builder().method(method).uri(path);
    if let Some(cookie) = cookie {
        req = req.header(header::COOKIE, cookie);
    }
    app.clone()
        .oneshot(req.body(Body::empty()).unwrap())
        .await
        .unwrap()
}

fn session_set_cookie(res: &Response<Body>) -> Option<String> {
    res.headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .map(|v| v.to_str().unwrap().to_string())
        .find(|v| v.starts_with("session="))
}

/// 앨리스(회원번호 1)만 담은 Short Link 1과, 앨리스와 밥(회원번호 2)이 함께 담은 Short Link 2가 있는
/// 저장소의 라우터와, 앨리스의 세션 쿠키.
async fn alice_and_bob(kakao: Arc<FakeKakao>) -> (Router, common::TestDb, String) {
    let db = common::TestDb::new().await;
    let shortener = common::shortener(&db).await;
    let alice = shortener.sign_in(1, "앨리스").await.unwrap();
    let bob = shortener.sign_in(2, "밥").await.unwrap();
    shortener
        .shorten(&alice, "https://example.com/only-alice")
        .await
        .unwrap();
    shortener
        .shorten(&alice, "https://example.com/shared")
        .await
        .unwrap();
    shortener
        .shorten(&bob, "https://example.com/shared")
        .await
        .unwrap();
    let cookie = common::session_cookie(&shortener, &alice).await;
    (common::router_with_kakao(shortener, kakao), db, cookie)
}

async fn stats(app: &Router) -> serde_json::Value {
    let res = send(app, "GET", "/api/stats", None).await;
    serde_json::from_str(&common::body_text(res).await).unwrap()
}

#[tokio::test]
async fn withdraw_without_a_session_goes_home_and_deletes_nothing() {
    let kakao = Arc::new(FakeKakao::default());
    let (app, _db, _cookie) = alice_and_bob(kakao.clone()).await;

    for method in ["GET", "POST"] {
        let res = send(&app, method, "/account/withdraw", None).await;
        assert_eq!(res.status(), StatusCode::FOUND, "{method}");
        assert_eq!(res.headers()[header::LOCATION], "/", "{method}");
    }

    assert_eq!(
        stats(&app).await,
        serde_json::json!({ "users": 2, "short_links": 2 })
    );
    assert!(kakao.unlinked().is_empty());
}

#[tokio::test]
async fn home_links_to_the_withdraw_confirmation_which_explains_what_is_deleted() {
    let (app, _db, cookie) = alice_and_bob(Arc::new(FakeKakao::default())).await;

    let home = common::body_text(send(&app, "GET", "/", Some(&cookie)).await).await;
    assert!(
        home.contains(r#"href="/account/withdraw""#),
        "body was: {home}"
    );

    let res = send(&app, "GET", "/account/withdraw", Some(&cookie)).await;
    assert_eq!(res.status(), StatusCode::OK);
    let html = common::body_text(res).await;
    assert!(html.contains("앨리스"), "body was: {html}");
    assert!(html.contains("My Links"), "body was: {html}");
    assert!(html.contains("7일"), "백업 보관 안내: {html}");
    assert!(
        html.contains(r#"method="post" action="/account/withdraw""#),
        "body was: {html}"
    );
}

#[tokio::test]
async fn withdrawing_signs_out_unlinks_kakao_and_keeps_only_shared_short_links() {
    let kakao = Arc::new(FakeKakao::default());
    let (app, _db, cookie) = alice_and_bob(kakao.clone()).await;

    let res = send(&app, "POST", "/account/withdraw", Some(&cookie)).await;

    assert_eq!(res.status(), StatusCode::FOUND);
    assert_eq!(res.headers()[header::LOCATION], "/");
    assert!(session_set_cookie(&res).unwrap().contains("Max-Age=0"));
    assert_eq!(kakao.unlinked(), [1]);

    let home = common::body_text(send(&app, "GET", "/", Some(&cookie)).await).await;
    assert!(
        home.contains("카카오 로그인"),
        "예전 쿠키로는 로그인 화면: {home}"
    );
    assert_eq!(
        send(&app, "GET", "/1", None).await.status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        send(&app, "GET", "/2", None).await.status(),
        StatusCode::FOUND
    );
    assert_eq!(
        stats(&app).await,
        serde_json::json!({ "users": 1, "short_links": 1 })
    );
}

#[tokio::test]
async fn withdrawing_finishes_even_when_kakao_unlink_fails() {
    let kakao = Arc::new(FakeKakao {
        unlink_fails: true,
        ..FakeKakao::default()
    });
    let (app, _db, cookie) = alice_and_bob(kakao.clone()).await;

    let res = send(&app, "POST", "/account/withdraw", Some(&cookie)).await;

    assert_eq!(res.status(), StatusCode::FOUND);
    assert!(session_set_cookie(&res).unwrap().contains("Max-Age=0"));
    assert_eq!(kakao.unlinked(), [1]);
    assert_eq!(
        stats(&app).await,
        serde_json::json!({ "users": 1, "short_links": 1 })
    );
}
