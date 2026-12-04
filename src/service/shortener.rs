//! Shortener: Shorten과 Follow, 로그인 세션, My Links의 규칙.
//! 서비스 주소와 저장소(SQLite 파일 주소, ADR 0004)는 생성 시점에 받는다.

use std::time::{Duration, SystemTime, UNIX_EPOCH};
use url::Url;

use super::rules::{
    accepted_original_url, default_link_name, host_and_port, parse_link_number, random_token,
    HostAndPort,
};
use crate::model::{
    Rejection, ShortLink, ShortLinkPage, Stats, User, MAX_LINK_NAME_CHARS, SESSION_DAYS,
    SHORT_LINKS_PER_PAGE,
};
use crate::repository::{self, LinkRepository, SessionRepository, StorageError, UserRepository};

pub struct Shortener {
    base_url: String,
    /// 서비스 주소의 호스트와 포트(스킴 기본 포트면 `None`). 자기 주소 판단에 쓴다.
    own_host: HostAndPort,
    links: LinkRepository,
    users: UserRepository,
    sessions: SessionRepository,
}

/// Shorten이 Short Link를 돌려주지 못한 이유.
#[derive(Debug, PartialEq)]
pub enum ShortenError {
    /// 입력을 Original URL로 받아들이지 않았다. 사용자가 입력을 고쳐야 한다.
    Rejected(Rejection),
    /// 입력은 받아들였지만 저장소에 쓰거나 읽지 못했다.
    Storage(StorageError),
}

/// Link Name을 고치지 못한 이유.
#[derive(Debug, PartialEq)]
pub enum RenameError {
    /// 앞뒤 공백을 뗀 이름이 [`MAX_LINK_NAME_CHARS`]자를 넘는다.
    TooLong,
    /// 저장소에 쓰지 못했다.
    Storage(StorageError),
}

/// Shortener를 열지 못한 이유.
#[derive(Debug)]
pub enum OpenError {
    /// 서비스 주소가 호스트가 있는 http(s) URL이 아니다.
    InvalidBaseUrl(String),
    /// 저장소에 붙거나 테이블을 준비하지 못했다.
    Storage(StorageError),
}

impl std::fmt::Display for OpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OpenError::InvalidBaseUrl(base_url) => write!(
                f,
                "서비스 주소(BASE_URL) {base_url:?}는 호스트가 있는 http:// 또는 https:// 주소여야 해요"
            ),
            OpenError::Storage(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for OpenError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            OpenError::InvalidBaseUrl(_) => None,
            OpenError::Storage(e) => Some(e),
        }
    }
}

impl Shortener {
    /// `database_url`(`sqlite://<파일 경로>`)의 SQLite 파일을 열고(없으면 만든다),
    /// 테이블이 없으면 만들어 저장소를 준비한다.
    /// `base_url`은 Short Link 앞부분이며 끝의 `/`는 뗀다.
    /// `base_url`이 호스트가 있는 http(s) URL이 아니면 저장소에 붙지 않고 실패한다.
    pub async fn open(base_url: &str, database_url: &str) -> Result<Self, OpenError> {
        let own_host = Url::parse(base_url)
            .ok()
            .filter(|url| matches!(url.scheme(), "http" | "https"))
            .as_ref()
            .and_then(host_and_port)
            .ok_or_else(|| OpenError::InvalidBaseUrl(base_url.to_string()))?;
        let pool = repository::connect(database_url, default_link_name)
            .await
            .map_err(OpenError::Storage)?;
        Ok(Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            own_host,
            links: LinkRepository::new(pool.clone()),
            users: UserRepository::new(pool.clone()),
            sessions: SessionRepository::new(pool),
        })
    }

    /// Short Link 앞부분(끝의 `/`를 뗀 서비스 주소).
    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    fn short_link(&self, link_number: i64) -> String {
        format!("{}/{}", self.base_url, link_number)
    }

    /// User가 Original URL을 Shorten한다. Link Number를 발급하고 Short Link를 그 User의
    /// My Links에 담아 돌려준다. 이미 줄인 Original URL이면 기존 Link Number를 돌려주고
    /// 새 번호를 쓰지 않는다. 이미 My Links에 있으면 그대로 둔다. 거절이면 저장소에 손대지 않는다.
    pub async fn shorten(&self, user: &User, input: &str) -> Result<String, ShortenError> {
        let original_url =
            accepted_original_url(input, &self.own_host).map_err(ShortenError::Rejected)?;
        let link_number = self
            .links
            .shorten_into_my_links(user.id, &original_url, default_link_name(&original_url))
            .await
            .map_err(ShortenError::Storage)?;
        Ok(self.short_link(link_number))
    }

    /// 경로 조각 하나를 Link Number로 읽어 Original URL을 찾는다. 없으면 `Ok(None)`.
    /// 올바른 Link Number가 아닌 경로 조각(`0`, `007`, `abc`, `+1`, 정수 범위를 넘는 수)도
    /// 저장소를 보지 않고 `Ok(None)`. 저장소를 읽지 못하면 `Err`.
    pub async fn follow(&self, link_number_text: &str) -> Result<Option<String>, StorageError> {
        match parse_link_number(link_number_text) {
            Some(link_number) => self.links.original_url(link_number).await,
            None => Ok(None),
        }
    }

    /// 카카오 회원번호로 User를 찾거나 만든다. 닉네임은 늘 받은 값으로 바꾼다.
    pub async fn sign_in(&self, kakao_id: i64, nickname: &str) -> Result<User, StorageError> {
        let id = self.users.upsert(kakao_id, nickname).await?;
        Ok(User {
            id,
            kakao_id,
            nickname: nickname.to_string(),
        })
    }

    /// User의 세션을 [`SESSION_DAYS`]일 동안 열고, 쿠키에 넣을 토큰을 돌려준다.
    pub async fn start_session(&self, user: &User) -> Result<String, StorageError> {
        self.start_session_lasting(user, Duration::from_secs(SESSION_DAYS * 24 * 60 * 60))
            .await
    }

    /// [`Shortener::start_session`]과 같되 유지 기간을 정한다. 만료를 확인하는 테스트에서 쓴다.
    pub async fn start_session_lasting(
        &self,
        user: &User,
        lifetime: Duration,
    ) -> Result<String, StorageError> {
        let token = random_token();
        self.sessions
            .insert(&token, user.id, now_seconds() + lifetime.as_secs_f64())
            .await?;
        Ok(token)
    }

    /// 세션 토큰의 User. 없거나 만료된 세션이면 `Ok(None)`.
    pub async fn user_for_session(&self, token: &str) -> Result<Option<User>, StorageError> {
        self.sessions.find_user(token, now_seconds()).await
    }

    /// 세션을 닫는다(로그아웃). 없는 토큰이면 아무 일도 하지 않는다.
    pub async fn end_session(&self, token: &str) -> Result<(), StorageError> {
        self.sessions.delete(token).await
    }

    /// User의 My Links에서 Short Link를 뺀다. 그 Short Link를 담은 User가 더는 없으면
    /// Short Link도 지운다(그 번호는 다시 쓰지 않는다). 내 My Links에 없는 번호면 아무 일도 하지 않는다.
    pub async fn remove(&self, user: &User, link_number: i64) -> Result<(), StorageError> {
        self.links.remove(user.id, link_number).await
    }

    /// 카카오 회원번호의 User를 지운다(Withdraw). 세션과 My Links도 함께 지워지고,
    /// 그 User만 담고 있던 Short Link는 Remove처럼 지운다(그 번호는 다시 쓰지 않는다).
    /// 다른 User도 담은 Short Link는 남는다. 없는 회원번호면 아무 일도 하지 않는다.
    pub async fn withdraw(&self, kakao_id: i64) -> Result<(), StorageError> {
        self.users.delete_by_kakao_id(kakao_id).await
    }

    /// User의 My Links에 담긴 Short Link의 Link Name을 고친다. 앞뒤 공백을 떼고,
    /// 비면 Link Name을 없앤다. 내 My Links에 없는 번호면 아무 일도 하지 않는다.
    pub async fn rename(
        &self,
        user: &User,
        link_number: i64,
        input: &str,
    ) -> Result<(), RenameError> {
        let trimmed = input.trim();
        if trimmed.chars().count() > MAX_LINK_NAME_CHARS {
            return Err(RenameError::TooLong);
        }
        let link_name = (!trimmed.is_empty()).then_some(trimmed);
        self.links
            .rename(user.id, link_number, link_name)
            .await
            .map_err(RenameError::Storage)
    }

    /// 한 번이라도 로그인한 User 수와 지금 Follow되는 Short Link 수.
    pub async fn stats(&self) -> Result<Stats, StorageError> {
        Ok(Stats {
            users: self.users.count().await?,
            short_links: self.links.count().await?,
        })
    }

    /// User의 My Links에서 0부터 세는 `page`번째 페이지를 담은 순서의 최신순으로
    /// [`SHORT_LINKS_PER_PAGE`]개까지 돌려준다. 범위를 넘는 페이지는 빈 페이지다.
    pub async fn my_links(&self, user: &User, page: u32) -> Result<ShortLinkPage, StorageError> {
        let per_page = i64::from(SHORT_LINKS_PER_PAGE);
        // 다음 페이지가 있는지 보려고 하나 더 읽는다.
        let mut rows = self
            .links
            .my_links(user.id, per_page + 1, i64::from(page) * per_page)
            .await?;
        let has_next = rows.len() as i64 > per_page;
        rows.truncate(SHORT_LINKS_PER_PAGE as usize);
        Ok(ShortLinkPage {
            short_links: rows
                .into_iter()
                .map(|(link_number, original_url, link_name)| ShortLink {
                    link_number,
                    short_link: self.short_link(link_number),
                    original_url,
                    link_name,
                })
                .collect(),
            has_next,
        })
    }
}

/// 지금 유닉스 시각(초, 소수 포함). 세션 만료에 쓴다.
fn now_seconds() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("시계가 1970년보다 이르다")
        .as_secs_f64()
}
