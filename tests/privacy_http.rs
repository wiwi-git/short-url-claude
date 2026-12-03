#![cfg(feature = "server")]

//! 경계 2: HTTP 서버(얇게). 개인정보처리방침 페이지와 모든 화면 아래의 방침 링크·문의처를 확인한다.

mod common;

use dioxus::server::axum::{
    body::Body,
    http::{header, Request, StatusCode},
    Router,
};
use tower::ServiceExt;

async fn page(app: &Router, path: &str, cookie: Option<&str>) -> (StatusCode, String) {
    let mut req = Request::get(path);
    if let Some(cookie) = cookie {
        req = req.header(header::COOKIE, cookie);
    }
    let res = app
        .clone()
        .oneshot(req.body(Body::empty()).unwrap())
        .await
        .unwrap();
    (res.status(), common::body_text(res).await)
}

fn assert_has_footer(path: &str, html: &str) {
    assert!(
        html.contains(r#"href="/privacy""#),
        "{path}에 방침 링크가 없음: {html}"
    );
    assert!(
        html.contains("contact@duse.dev"),
        "{path}에 문의 이메일이 없음: {html}"
    );
}

#[tokio::test]
async fn privacy_policy_is_public_and_covers_what_the_law_asks() {
    let (app, _db) = common::router().await;

    let (status, html) = page(&app, "/privacy", None).await;

    assert_eq!(status, StatusCode::OK);
    for must in [
        "개인정보처리방침",
        "처리 목적",
        "카카오 회원번호",
        "닉네임",
        "보유 기간",
        "7일",
        "제3자",
        "국외 이전",
        "Oracle",
        "일본",
        "회원 탈퇴",
        "쿠키",
        "개인정보 보호책임자",
        "운영자",
        "contact@duse.dev",
        "시행일",
    ] {
        assert!(html.contains(must), "방침에 '{must}'가 없음: {html}");
    }
    assert_has_footer("/privacy", &html);
}

#[tokio::test]
async fn every_screen_shows_the_policy_link_and_contact() {
    let (app, _db, cookie) = common::signed_in_router().await;

    let (_, html) = page(&app, "/", None).await;
    assert_has_footer("로그인 화면", &html);
    let (_, html) = page(&app, "/", Some(&cookie)).await;
    assert_has_footer("로그인 후 화면", &html);
    let (status, html) = page(&app, "/999", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_has_footer("404 화면", &html);
    let (_, html) = page(&app, "/account/withdraw", Some(&cookie)).await;
    assert_has_footer("탈퇴 확인 화면", &html);
}
