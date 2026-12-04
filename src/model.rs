//! 모델(Model/DTO): 화면과 서버가 함께 쓰는 데이터 모양과 상수.
//!
//! 브라우저(wasm)에서도 컴파일되므로 서버 전용 크레이트(sqlx, url 등)를 쓰지 않는다.
//! 규칙은 [`crate::service`], 저장은 [`crate::repository`]에 있다.

use serde::{Deserialize, Serialize};

/// Shorten이 받는 입력의 최대 길이(문자 수, 앞뒤 공백 포함).
pub const MAX_INPUT_CHARS: usize = 2048;

/// Shorten이 Original URL을 받아들이지 않은 이유.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rejection {
    /// 비었거나 공백뿐이다.
    Empty,
    /// 절대 URL로 읽을 수 없다.
    NotAUrl,
    /// 스킴이 `http`나 `https`가 아니다.
    UnsupportedScheme,
    /// 앞뒤 공백을 떼기 전 입력이 [`MAX_INPUT_CHARS`]자를 넘는다.
    TooLong,
    /// 이 서비스 자기 주소다 (호스트와 포트가 서비스 주소와 같다).
    SelfAddress,
}

impl std::fmt::Display for Rejection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Rejection::Empty => f.write_str("줄일 주소를 입력해 주세요"),
            Rejection::NotAUrl => {
                f.write_str("주소 형식이 아니에요. https://로 시작하는 전체 주소를 넣어 주세요")
            }
            Rejection::UnsupportedScheme => {
                f.write_str("http:// 또는 https://로 시작하는 주소만 줄일 수 있어요")
            }
            Rejection::TooLong => write!(
                f,
                "주소가 너무 길어요. {MAX_INPUT_CHARS}자까지 줄일 수 있어요"
            ),
            Rejection::SelfAddress => f.write_str("이 서비스의 주소는 줄일 수 없어요"),
        }
    }
}

/// Short Link 목록 한 페이지에 담는 Short Link 수.
pub const SHORT_LINKS_PER_PAGE: u32 = 50;

/// Link Name의 최대 길이(문자 수, 앞뒤 공백을 뗀 뒤).
pub const MAX_LINK_NAME_CHARS: usize = 100;

/// 목록에 보여 줄 My Links 항목 하나. Remove와 이름 고치기에 Link Number를 쓴다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortLink {
    pub link_number: i64,
    pub short_link: String,
    pub original_url: String,
    /// 이 User가 붙인 Link Name. `None`이면 화면은 Original URL을 대신 보여 준다.
    pub link_name: Option<String>,
}

/// My Links의 한 페이지. 담은 순서의 최신순이다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortLinkPage {
    pub short_links: Vec<ShortLink>,
    /// 이 페이지 뒤에 Short Link가 더 있다.
    pub has_next: bool,
}

/// 카카오로 로그인한 User. `id`는 이 서비스의 번호이고 카카오 회원번호가 아니다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct User {
    pub id: i64,
    /// 카카오 회원번호. Withdraw할 때 카카오 연결 끊기에 쓴다.
    pub kakao_id: i64,
    pub nickname: String,
}

/// 서비스 주인이 보는 수. `short_links`는 지금 Follow되는 Short Link 수다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stats {
    pub users: i64,
    pub short_links: i64,
}

/// 로그인 상태(세션)가 유지되는 기간.
pub const SESSION_DAYS: u64 = 30;
