//! User 테이블(users). 지울 때는 그 User만 담던 Short Link도 함께 지운다.

use sqlx::SqlitePool;

use super::{begin_writing, delete_if_unheld, StorageResult};

#[derive(Clone)]
pub struct UserRepository {
    pool: SqlitePool,
}

impl UserRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    /// 카카오 회원번호로 User를 찾거나 만들고 닉네임을 바꾼다. User의 `id`를 돌려준다.
    pub async fn upsert(&self, kakao_id: i64, nickname: &str) -> StorageResult<i64> {
        Ok(sqlx::query_scalar(
            "INSERT INTO users (kakao_id, nickname) VALUES ($1, $2)
             ON CONFLICT (kakao_id) DO UPDATE SET nickname = EXCLUDED.nickname
             RETURNING id",
        )
        .bind(kakao_id)
        .bind(nickname)
        .fetch_one(&self.pool)
        .await?)
    }

    /// 카카오 회원번호의 User를 지운다. 세션과 My Links는 ON DELETE CASCADE로 함께 지워지고,
    /// 그 User만 담고 있던 Short Link도 같은 트랜잭션에서 지운다. 없는 회원번호면 아무 일도 하지 않는다.
    pub async fn delete_by_kakao_id(&self, kakao_id: i64) -> StorageResult<()> {
        let mut tx = begin_writing(&self.pool).await?;
        let held: Vec<i64> = sqlx::query_scalar(
            "SELECT my_links.link_number FROM my_links
             JOIN users ON users.id = my_links.user_id
             WHERE users.kakao_id = $1",
        )
        .bind(kakao_id)
        .fetch_all(&mut *tx)
        .await?;
        sqlx::query("DELETE FROM users WHERE kakao_id = $1")
            .bind(kakao_id)
            .execute(&mut *tx)
            .await?;
        for link_number in held {
            delete_if_unheld(&mut tx, link_number).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// 한 번이라도 로그인한 User 수.
    pub async fn count(&self) -> StorageResult<i64> {
        Ok(sqlx::query_scalar("SELECT count(*) FROM users")
            .fetch_one(&self.pool)
            .await?)
    }
}
