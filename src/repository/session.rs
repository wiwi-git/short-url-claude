//! 로그인 세션 테이블(sessions). 시각은 유닉스 시각(초, 소수 포함)으로 받는다.

use sqlx::SqlitePool;

use super::StorageResult;
use crate::model::User;

#[derive(Clone)]
pub struct SessionRepository {
    pool: SqlitePool,
}

impl SessionRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn insert(&self, token: &str, user_id: i64, expires_at: f64) -> StorageResult<()> {
        sqlx::query("INSERT INTO sessions (token, user_id, expires_at) VALUES ($1, $2, $3)")
            .bind(token)
            .bind(user_id)
            .bind(expires_at)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// `now`에 아직 살아 있는 세션 토큰의 User. 없거나 만료됐으면 `None`.
    pub async fn find_user(&self, token: &str, now: f64) -> StorageResult<Option<User>> {
        let row: Option<(i64, i64, String)> = sqlx::query_as(
            "SELECT users.id, users.kakao_id, users.nickname FROM sessions
             JOIN users ON users.id = sessions.user_id
             WHERE sessions.token = $1 AND sessions.expires_at > $2",
        )
        .bind(token)
        .bind(now)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|(id, kakao_id, nickname)| User {
            id,
            kakao_id,
            nickname,
        }))
    }

    pub async fn delete(&self, token: &str) -> StorageResult<()> {
        sqlx::query("DELETE FROM sessions WHERE token = $1")
            .bind(token)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}
