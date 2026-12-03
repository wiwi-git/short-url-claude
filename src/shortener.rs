//! Shortener: Shorten과 Follow 규칙을 화면, HTTP와 떼어 놓은 모듈.
//!
//! User(카카오 로그인), My Links, Remove, 세션, 통계도 같은 저장소에 두므로 함께 다룬다 (ADR 0003).
//! 서비스 주소와 저장소(SQLite 파일 주소, ADR 0004)는 생성 시점에 받는다.
//! [`Rejection`], [`ShortLinkPage`], [`Stats`]는 화면에서도 쓰므로 server 기능 없이도 컴파일된다.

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

#[cfg(feature = "server")]
pub use server::{random_token, OpenError, RenameError, ShortenError, Shortener, StorageError};

#[cfg(feature = "server")]
mod server {
    use super::{
        Rejection, ShortLink, ShortLinkPage, Stats, User, MAX_INPUT_CHARS, MAX_LINK_NAME_CHARS,
        SESSION_DAYS, SHORT_LINKS_PER_PAGE,
    };
    use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions};
    use sqlx::{Sqlite, Transaction};
    use std::str::FromStr;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};
    use url::{Host, Url};

    pub struct Shortener {
        base_url: String,
        /// 서비스 주소의 호스트와 포트(스킴 기본 포트면 `None`). 자기 주소 판단에 쓴다.
        own_host: HostAndPort,
        pool: SqlitePool,
    }

    type HostAndPort = (String, Option<u16>);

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

    impl From<sqlx::Error> for RenameError {
        fn from(e: sqlx::Error) -> Self {
            RenameError::Storage(e.into())
        }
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

    /// 저장소(SQLite)를 쓰거나 읽지 못했다.
    #[derive(Debug)]
    pub struct StorageError(sqlx::Error);

    /// 테스트에서 `Result`를 비교할 수 있게 한다. 오류 문구가 같으면 같다고 본다.
    impl PartialEq for StorageError {
        fn eq(&self, other: &Self) -> bool {
            self.0.to_string() == other.0.to_string()
        }
    }

    impl std::fmt::Display for StorageError {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "저장소 오류: {}", self.0)
        }
    }

    impl std::error::Error for StorageError {
        fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
            Some(&self.0)
        }
    }

    impl From<sqlx::Error> for StorageError {
        fn from(e: sqlx::Error) -> Self {
            StorageError(e)
        }
    }

    /// 호스트(소문자)와 기본 포트가 아닌 포트. URL 파서가 호스트를 소문자로, 기본 포트를 `None`으로 만든다.
    fn host_and_port(url: &Url) -> Option<HostAndPort> {
        Some((url.host_str()?.to_string(), url.port()))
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
            let pool = open_storage(database_url)
                .await
                .map_err(|e| OpenError::Storage(e.into()))?;
            Ok(Self {
                base_url: base_url.trim_end_matches('/').to_string(),
                own_host,
                pool,
            })
        }

        /// Short Link 앞부분(끝의 `/`를 뗀 서비스 주소).
        pub fn base_url(&self) -> &str {
            &self.base_url
        }

        /// User가 Original URL을 Shorten한다. Link Number를 발급하고 Short Link를 그 User의
        /// My Links에 담아 돌려준다. 이미 줄인 Original URL이면 기존 Link Number를 돌려주고
        /// 새 번호를 쓰지 않는다. 이미 My Links에 있으면 그대로 둔다.
        pub async fn shorten(&self, user: &User, input: &str) -> Result<String, ShortenError> {
            let original_url = self
                .accepted_original_url(input)
                .map_err(ShortenError::Rejected)?;
            let link_number = shorten_into_my_links(&self.pool, user.id, &original_url)
                .await
                .map_err(|e| ShortenError::Storage(e.into()))?;
            Ok(self.short_link(link_number))
        }

        fn short_link(&self, link_number: i64) -> String {
            format!("{}/{}", self.base_url, link_number)
        }

        /// 카카오 회원번호로 User를 찾거나 만든다. 닉네임은 늘 받은 값으로 바꾼다.
        pub async fn sign_in(&self, kakao_id: i64, nickname: &str) -> Result<User, StorageError> {
            let id = sqlx::query_scalar(
                "INSERT INTO users (kakao_id, nickname) VALUES ($1, $2)
                 ON CONFLICT (kakao_id) DO UPDATE SET nickname = EXCLUDED.nickname
                 RETURNING id",
            )
            .bind(kakao_id)
            .bind(nickname)
            .fetch_one(&self.pool)
            .await?;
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
            sqlx::query("INSERT INTO sessions (token, user_id, expires_at) VALUES ($1, $2, $3)")
                .bind(&token)
                .bind(user.id)
                .bind(now_seconds() + lifetime.as_secs_f64())
                .execute(&self.pool)
                .await?;
            Ok(token)
        }

        /// 세션 토큰의 User. 없거나 만료된 세션이면 `Ok(None)`.
        pub async fn user_for_session(&self, token: &str) -> Result<Option<User>, StorageError> {
            let row: Option<(i64, i64, String)> = sqlx::query_as(
                "SELECT users.id, users.kakao_id, users.nickname FROM sessions
                 JOIN users ON users.id = sessions.user_id
                 WHERE sessions.token = $1 AND sessions.expires_at > $2",
            )
            .bind(token)
            .bind(now_seconds())
            .fetch_optional(&self.pool)
            .await?;
            Ok(row.map(|(id, kakao_id, nickname)| User {
                id,
                kakao_id,
                nickname,
            }))
        }

        /// 세션을 닫는다(로그아웃). 없는 토큰이면 아무 일도 하지 않는다.
        pub async fn end_session(&self, token: &str) -> Result<(), StorageError> {
            sqlx::query("DELETE FROM sessions WHERE token = $1")
                .bind(token)
                .execute(&self.pool)
                .await?;
            Ok(())
        }

        /// User의 My Links에서 Short Link를 뺀다. 그 Short Link를 담은 User가 더는 없으면
        /// Short Link도 지운다(그 번호는 다시 쓰지 않는다). 내 My Links에 없는 번호면 아무 일도 하지 않는다.
        pub async fn remove(&self, user: &User, link_number: i64) -> Result<(), StorageError> {
            // Shorten이 같은 Short Link를 동시에 다시 담는 것과 엇갈리지 않게 쓰기 잠금을 먼저 잡는다.
            let mut tx = begin_writing(&self.pool).await?;
            let removed =
                sqlx::query("DELETE FROM my_links WHERE user_id = $1 AND link_number = $2")
                    .bind(user.id)
                    .bind(link_number)
                    .execute(&mut *tx)
                    .await?
                    .rows_affected();
            if removed > 0 {
                sqlx::query(
                    "DELETE FROM short_links WHERE link_number = $1
                     AND NOT EXISTS (SELECT 1 FROM my_links WHERE link_number = $1)",
                )
                .bind(link_number)
                .execute(&mut *tx)
                .await?;
            }
            tx.commit().await?;
            Ok(())
        }

        /// 카카오 회원번호의 User를 지운다(Withdraw). 세션과 My Links도 함께 지워지고,
        /// 그 User만 담고 있던 Short Link는 Remove처럼 지운다(그 번호는 다시 쓰지 않는다).
        /// 다른 User도 담은 Short Link는 남는다. 없는 회원번호면 아무 일도 하지 않는다.
        pub async fn withdraw(&self, kakao_id: i64) -> Result<(), StorageError> {
            let mut tx = begin_writing(&self.pool).await?;
            let held: Vec<i64> = sqlx::query_scalar(
                "SELECT my_links.link_number FROM my_links
                 JOIN users ON users.id = my_links.user_id
                 WHERE users.kakao_id = $1",
            )
            .bind(kakao_id)
            .fetch_all(&mut *tx)
            .await?;
            // 세션과 My Links는 ON DELETE CASCADE로 함께 지워진다.
            sqlx::query("DELETE FROM users WHERE kakao_id = $1")
                .bind(kakao_id)
                .execute(&mut *tx)
                .await?;
            for link_number in held {
                sqlx::query(
                    "DELETE FROM short_links WHERE link_number = $1
                     AND NOT EXISTS (SELECT 1 FROM my_links WHERE link_number = $1)",
                )
                .bind(link_number)
                .execute(&mut *tx)
                .await?;
            }
            tx.commit().await?;
            Ok(())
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
            sqlx::query(
                "UPDATE my_links SET link_name = $1 WHERE user_id = $2 AND link_number = $3",
            )
            .bind(link_name)
            .bind(user.id)
            .bind(link_number)
            .execute(&self.pool)
            .await?;
            Ok(())
        }

        /// 한 번이라도 로그인한 User 수와 지금 Follow되는 Short Link 수.
        pub async fn stats(&self) -> Result<Stats, StorageError> {
            let (users, short_links) = sqlx::query_as(
                "SELECT (SELECT count(*) FROM users), (SELECT count(*) FROM short_links)",
            )
            .fetch_one(&self.pool)
            .await?;
            Ok(Stats { users, short_links })
        }

        /// 입력이 Original URL로 받아들일 만한지 보고, 받아들이면 정리한 Original URL을 돌려준다.
        /// 거절이면 저장소에 손대지 않는다.
        fn accepted_original_url(&self, input: &str) -> Result<String, Rejection> {
            let trimmed = input.trim();
            if trimmed.is_empty() {
                return Err(Rejection::Empty);
            }
            if input.chars().count() > MAX_INPUT_CHARS {
                return Err(Rejection::TooLong);
            }
            let url = Url::parse(trimmed).map_err(|_| Rejection::NotAUrl)?;
            if !matches!(url.scheme(), "http" | "https") {
                return Err(Rejection::UnsupportedScheme);
            }
            if host_and_port(&url).as_ref() == Some(&self.own_host) {
                return Err(Rejection::SelfAddress);
            }
            Ok(normalize(trimmed, &url))
        }

        /// 경로 조각 하나를 Link Number로 읽어 Original URL을 찾는다. 없으면 `Ok(None)`.
        /// 올바른 Link Number가 아닌 경로 조각(`0`, `007`, `abc`, `+1`, 정수 범위를 넘는 수)도
        /// 저장소를 보지 않고 `Ok(None)`. 저장소를 읽지 못하면 `Err`.
        pub async fn follow(&self, link_number_text: &str) -> Result<Option<String>, StorageError> {
            let Some(link_number) = parse_link_number(link_number_text) else {
                return Ok(None);
            };
            let original_url =
                sqlx::query_scalar("SELECT original_url FROM short_links WHERE link_number = $1")
                    .bind(link_number)
                    .fetch_optional(&self.pool)
                    .await?;
            Ok(original_url)
        }

        /// User의 My Links에서 0부터 세는 `page`번째 페이지를 담은 순서의 최신순으로
        /// [`SHORT_LINKS_PER_PAGE`]개까지 돌려준다. 범위를 넘는 페이지는 빈 페이지다.
        pub async fn my_links(
            &self,
            user: &User,
            page: u32,
        ) -> Result<ShortLinkPage, StorageError> {
            let per_page = i64::from(SHORT_LINKS_PER_PAGE);
            // 다음 페이지가 있는지 보려고 하나 더 읽는다.
            let mut rows: Vec<(i64, String, Option<String>)> = sqlx::query_as(
                "SELECT my_links.link_number, short_links.original_url, my_links.link_name
                 FROM my_links JOIN short_links USING (link_number)
                 WHERE my_links.user_id = $1
                 ORDER BY my_links.rowid DESC LIMIT $2 OFFSET $3",
            )
            .bind(user.id)
            .bind(per_page + 1)
            .bind(i64::from(page) * per_page)
            .fetch_all(&self.pool)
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

    /// Shorten할 때 붙이는 기본 Link Name: Original URL의 호스트. 앞의 `www.`만 떼고
    /// 다른 서브도메인은 둔다. 포트는 빼고, 한글 도메인(`xn--...`)은 읽을 수 있는 글자로 바꾼다.
    /// 외부 사이트에는 접속하지 않는다. 호스트가 없으면 `None`.
    fn default_link_name(original_url: &str) -> Option<String> {
        let url = Url::parse(original_url).ok()?;
        let host = match url.host()? {
            Host::Domain(domain) => idna::domain_to_unicode(domain).0,
            Host::Ipv4(ip) => ip.to_string(),
            Host::Ipv6(ip) => format!("[{ip}]"),
        };
        let name = match host.strip_prefix("www.") {
            Some(rest) if !rest.is_empty() => rest,
            _ => host.as_str(),
        };
        Some(name.chars().take(MAX_LINK_NAME_CHARS).collect())
    }

    /// URL 정리 규칙: 스킴과 호스트를 소문자로, 기본 포트를 뺀다 (앞뒤 공백은 이미 뗐다).
    /// 사용자 정보, 경로, 쿼리, 프래그먼트, 끝의 `/`는 입력 그대로 둔다. 그래서
    /// `https://example.com`과 `https://example.com/`는 다른 Original URL이다.
    /// `url` 크레이트의 직렬화는 빈 경로에 `/`를 붙이고 퍼센트 인코딩도 하므로 쓰지 않는다.
    ///
    /// `scheme://` 꼴이 아니거나(`http:example.com` 등) 역슬래시, 제어 문자가 있어
    /// 입력 그대로 둘 수 없는 드문 입력만 파서가 다듬은 형태로 저장한다.
    fn normalize(trimmed: &str, url: &Url) -> String {
        let scheme = url.scheme();
        let after_scheme = trimmed
            .get(scheme.len()..)
            .and_then(|rest| rest.strip_prefix("://"));
        let after_scheme = match after_scheme {
            Some(rest) if !rest.contains('\\') && !rest.chars().any(|c| c.is_control()) => rest,
            _ => return url.as_str().to_string(),
        };
        let authority_end = after_scheme
            .find(['/', '?', '#'])
            .unwrap_or(after_scheme.len());
        let (authority, tail) = after_scheme.split_at(authority_end);
        let (userinfo, host_and_port) = match authority.rfind('@') {
            Some(at) => authority.split_at(at + 1),
            None => ("", authority),
        };
        // IPv6 호스트(`[::1]`) 안의 `:`는 포트 구분자가 아니다.
        let host_end = match host_and_port.rfind(':') {
            Some(colon) if !host_and_port[colon..].contains(']') => colon,
            _ => host_and_port.len(),
        };
        let (host, port) = host_and_port.split_at(host_end);
        // 파서가 기본 포트(와 빈 포트)를 `None`으로 읽는다.
        let port = if url.port().is_some() { port } else { "" };
        format!("{scheme}://{userinfo}{}{port}{tail}", host.to_lowercase())
    }

    /// 저장소를 열고 테이블이 없으면 만든다. WAL 모드라 읽기는 쓰기를 기다리지 않는다.
    /// 여러 서버(연결 풀)가 같은 파일을 동시에 열어도 쓰기 잠금 아래에서 만들어 부딪치지 않는다.
    async fn open_storage(database_url: &str) -> sqlx::Result<SqlitePool> {
        let options = SqliteConnectOptions::from_str(database_url)?
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .foreign_keys(true)
            // 다른 연결이 쓰기 잠금을 쥐고 있으면 이만큼 기다린다.
            .busy_timeout(Duration::from_secs(5));
        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .acquire_timeout(Duration::from_secs(5))
            .connect_with(options)
            .await?;
        let mut tx = begin_writing(&pool).await?;
        sqlx::raw_sql(
            "CREATE TABLE IF NOT EXISTS short_links (
                 link_number  INTEGER PRIMARY KEY,
                 original_url TEXT NOT NULL UNIQUE
             );
             CREATE TABLE IF NOT EXISTS link_number_issuer (
                 only_row    INTEGER PRIMARY KEY DEFAULT 1 CHECK (only_row = 1),
                 last_issued INTEGER NOT NULL
             );
             INSERT OR IGNORE INTO link_number_issuer (only_row, last_issued) VALUES (1, 0);
             CREATE TABLE IF NOT EXISTS users (
                 id         INTEGER PRIMARY KEY,
                 kakao_id   INTEGER NOT NULL UNIQUE,
                 nickname   TEXT NOT NULL,
                 created_at INTEGER NOT NULL DEFAULT (unixepoch())
             );
             -- 담은 순서는 rowid(늘 커지는 행 번호)로 본다.
             CREATE TABLE IF NOT EXISTS my_links (
                 user_id     INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
                 link_number INTEGER NOT NULL REFERENCES short_links (link_number) ON DELETE CASCADE,
                 link_name   TEXT,
                 PRIMARY KEY (user_id, link_number)
             );
             CREATE INDEX IF NOT EXISTS my_links_link_number ON my_links (link_number);
             -- expires_at은 유닉스 시각(초, 소수 포함).
             CREATE TABLE IF NOT EXISTS sessions (
                 token      TEXT PRIMARY KEY,
                 user_id    INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
                 expires_at REAL NOT NULL
             );",
        )
        .execute(&mut *tx)
        .await?;
        add_link_names(&mut tx).await?;
        tx.commit().await?;
        Ok(pool)
    }

    /// Link Name이 생기기 전 저장소면 `link_name` 칸을 더하고, 이미 담긴 항목을 기본 Link Name으로
    /// 한 번만 채운다. 칸이 이미 있으면 아무것도 하지 않는다(User가 지운 이름을 다시 채우지 않는다).
    async fn add_link_names(tx: &mut Transaction<'static, Sqlite>) -> sqlx::Result<()> {
        let has_column: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM pragma_table_info('my_links') WHERE name = 'link_name')",
        )
        .fetch_one(&mut **tx)
        .await?;
        if has_column {
            return Ok(());
        }
        sqlx::query("ALTER TABLE my_links ADD COLUMN link_name TEXT")
            .execute(&mut **tx)
            .await?;
        let links: Vec<(i64, String)> = sqlx::query_as(
            "SELECT link_number, original_url FROM short_links
             WHERE link_number IN (SELECT link_number FROM my_links)",
        )
        .fetch_all(&mut **tx)
        .await?;
        for (link_number, original_url) in links {
            sqlx::query("UPDATE my_links SET link_name = $1 WHERE link_number = $2")
                .bind(default_link_name(&original_url))
                .bind(link_number)
                .execute(&mut **tx)
                .await?;
        }
        Ok(())
    }

    /// 처음부터 쓰기 잠금을 잡는 트랜잭션(`BEGIN IMMEDIATE`)을 연다. SQLite는 쓰는 쪽이 늘
    /// 하나뿐이라, 이 잠금이 Link Number 발급과 Remove를 한 번에 하나씩 세운다(ADR 0001).
    /// 보통 `BEGIN`은 읽다가 쓰기로 넘어갈 때 다른 쓰기와 부딪쳐 기다리지 않고 실패할 수 있다.
    async fn begin_writing(pool: &SqlitePool) -> sqlx::Result<Transaction<'static, Sqlite>> {
        pool.begin_with("BEGIN IMMEDIATE").await
    }

    /// 지금 유닉스 시각(초, 소수 포함). 세션 만료에 쓴다.
    fn now_seconds() -> f64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("시계가 1970년보다 이르다")
            .as_secs_f64()
    }

    /// Original URL의 Link Number를 찾거나 새로 발급하고, User의 My Links에 기본 Link Name과 함께
    /// 담는다. 이미 담겨 있으면 Link Name을 포함해 그대로 둔다.
    ///
    /// 쓰기 잠금으로 발급을 한 번에 하나씩 세운 뒤 기존 행을 찾고, 없으면 지금까지 발급한
    /// 가장 큰 번호(`link_number_issuer`) 다음 번호로 넣는다.
    /// Short Link가 지워져도 발급한 가장 큰 번호는 줄지 않아 번호를 다시 쓰지 않는다(ADR 0003).
    /// 롤백된 발급은 번호를 남기지 않는다.
    async fn shorten_into_my_links(
        pool: &SqlitePool,
        user_id: i64,
        original_url: &str,
    ) -> sqlx::Result<i64> {
        let mut tx = begin_writing(pool).await?;
        let existing: Option<i64> =
            sqlx::query_scalar("SELECT link_number FROM short_links WHERE original_url = $1")
                .bind(original_url)
                .fetch_optional(&mut *tx)
                .await?;
        let link_number = match existing {
            Some(link_number) => link_number,
            None => {
                let link_number: i64 = sqlx::query_scalar(
                    "UPDATE link_number_issuer SET last_issued = last_issued + 1
                     RETURNING last_issued",
                )
                .fetch_one(&mut *tx)
                .await?;
                sqlx::query("INSERT INTO short_links (link_number, original_url) VALUES ($1, $2)")
                    .bind(link_number)
                    .bind(original_url)
                    .execute(&mut *tx)
                    .await?;
                link_number
            }
        };
        sqlx::query(
            "INSERT INTO my_links (user_id, link_number, link_name) VALUES ($1, $2, $3)
             ON CONFLICT DO NOTHING",
        )
        .bind(user_id)
        .bind(link_number)
        .bind(default_link_name(original_url))
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(link_number)
    }

    /// 추측할 수 없는 256비트 무작위 값(16진수). 세션 토큰과 로그인 state에 쓴다.
    pub fn random_token() -> String {
        let mut bytes = [0u8; 32];
        getrandom::fill(&mut bytes).expect("운영체제 난수를 읽지 못했어요");
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    /// 1부터 시작하는 10진수만 Link Number로 읽는다 (ADR 0001). 앞자리 0과 부호는 받지 않는다.
    fn parse_link_number(link_number_text: &str) -> Option<i64> {
        let first = link_number_text.bytes().next()?;
        if !(b'1'..=b'9').contains(&first) || !link_number_text.bytes().all(|b| b.is_ascii_digit())
        {
            return None;
        }
        link_number_text.parse().ok()
    }
}
