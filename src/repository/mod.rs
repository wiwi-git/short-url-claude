//! 저장소(Repository): SQLite에 SQL을 보내는 일만 한다. 업무 규칙(입력 검사, 이름 짓기)은
//! [`crate::service`]가 정해서 값으로 넘긴다.
//!
//! 테이블마다 하나씩: [`LinkRepository`](short_links, my_links, link_number_issuer),
//! [`UserRepository`](users), [`SessionRepository`](sessions). 연결 풀은 [`connect`]가 열고
//! 스키마도 이때 만든다(ADR 0004).

mod link;
mod session;
mod user;

pub use link::LinkRepository;
pub use session::SessionRepository;
pub use user::UserRepository;

use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions};
use sqlx::{Sqlite, Transaction};
use std::str::FromStr;
use std::time::Duration;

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

/// 저장소 메서드의 결과.
pub type StorageResult<T> = Result<T, StorageError>;

/// 저장소를 열고 테이블이 없으면 만든다. WAL 모드라 읽기는 쓰기를 기다리지 않는다.
/// 여러 서버(연결 풀)가 같은 파일을 동시에 열어도 쓰기 잠금 아래에서 만들어 부딪치지 않는다.
///
/// `default_link_name`은 Link Name이 생기기 전 저장소를 옮길 때 이미 담긴 항목에 붙일 이름을
/// 짓는 규칙이다. 규칙은 service가 갖고 있어서 함수로 받는다.
pub async fn connect(
    database_url: &str,
    default_link_name: fn(&str) -> Option<String>,
) -> StorageResult<SqlitePool> {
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
    add_link_names(&mut tx, default_link_name).await?;
    tx.commit().await?;
    Ok(pool)
}

/// Link Name이 생기기 전 저장소면 `link_name` 칸을 더하고, 이미 담긴 항목을 기본 Link Name으로
/// 한 번만 채운다. 칸이 이미 있으면 아무것도 하지 않는다(User가 지운 이름을 다시 채우지 않는다).
async fn add_link_names(
    tx: &mut Transaction<'static, Sqlite>,
    default_link_name: fn(&str) -> Option<String>,
) -> sqlx::Result<()> {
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

/// 아무도 담지 않은 Short Link를 지운다. 그 번호는 발급기가 줄지 않아 다시 쓰이지 않는다.
async fn delete_if_unheld(
    tx: &mut Transaction<'static, Sqlite>,
    link_number: i64,
) -> sqlx::Result<()> {
    sqlx::query(
        "DELETE FROM short_links WHERE link_number = $1
         AND NOT EXISTS (SELECT 1 FROM my_links WHERE link_number = $1)",
    )
    .bind(link_number)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
