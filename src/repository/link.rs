//! Short Link와 My Links 테이블(short_links, my_links, link_number_issuer).

use sqlx::SqlitePool;

use super::{begin_writing, delete_if_unheld, StorageResult};

/// My Links 한 줄을 저장소에서 읽은 모양: (Link Number, Original URL, Link Name).
pub type MyLinkRow = (i64, String, Option<String>);

#[derive(Clone)]
pub struct LinkRepository {
    pool: SqlitePool,
}

impl LinkRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    /// Original URL의 Link Number를 찾거나 새로 발급하고, User의 My Links에 `link_name`과 함께
    /// 담는다. 이미 담겨 있으면 Link Name을 포함해 그대로 둔다.
    ///
    /// 쓰기 잠금으로 발급을 한 번에 하나씩 세운 뒤 기존 행을 찾고, 없으면 지금까지 발급한
    /// 가장 큰 번호(`link_number_issuer`) 다음 번호로 넣는다.
    /// Short Link가 지워져도 발급한 가장 큰 번호는 줄지 않아 번호를 다시 쓰지 않는다(ADR 0003).
    /// 롤백된 발급은 번호를 남기지 않는다.
    pub async fn shorten_into_my_links(
        &self,
        user_id: i64,
        original_url: &str,
        link_name: Option<String>,
    ) -> StorageResult<i64> {
        let mut tx = begin_writing(&self.pool).await?;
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
        .bind(link_name)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(link_number)
    }

    /// Link Number의 Original URL. 없으면 `None`.
    pub async fn original_url(&self, link_number: i64) -> StorageResult<Option<String>> {
        Ok(
            sqlx::query_scalar("SELECT original_url FROM short_links WHERE link_number = $1")
                .bind(link_number)
                .fetch_optional(&self.pool)
                .await?,
        )
    }

    /// User의 My Links에서 Short Link를 빼고, 담은 User가 더는 없으면 Short Link도 지운다.
    pub async fn remove(&self, user_id: i64, link_number: i64) -> StorageResult<()> {
        // Shorten이 같은 Short Link를 동시에 다시 담는 것과 엇갈리지 않게 쓰기 잠금을 먼저 잡는다.
        let mut tx = begin_writing(&self.pool).await?;
        let removed = sqlx::query("DELETE FROM my_links WHERE user_id = $1 AND link_number = $2")
            .bind(user_id)
            .bind(link_number)
            .execute(&mut *tx)
            .await?
            .rows_affected();
        if removed > 0 {
            delete_if_unheld(&mut tx, link_number).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// My Links 한 줄의 Link Name을 바꾼다(`None`이면 없앤다). 없는 줄이면 아무 일도 하지 않는다.
    pub async fn rename(
        &self,
        user_id: i64,
        link_number: i64,
        link_name: Option<&str>,
    ) -> StorageResult<()> {
        sqlx::query("UPDATE my_links SET link_name = $1 WHERE user_id = $2 AND link_number = $3")
            .bind(link_name)
            .bind(user_id)
            .bind(link_number)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// User의 My Links를 담은 순서의 최신순으로 `offset`부터 `limit`개 읽는다.
    pub async fn my_links(
        &self,
        user_id: i64,
        limit: i64,
        offset: i64,
    ) -> StorageResult<Vec<MyLinkRow>> {
        Ok(sqlx::query_as(
            "SELECT my_links.link_number, short_links.original_url, my_links.link_name
             FROM my_links JOIN short_links USING (link_number)
             WHERE my_links.user_id = $1
             ORDER BY my_links.rowid DESC LIMIT $2 OFFSET $3",
        )
        .bind(user_id)
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await?)
    }

    /// 지금 Follow되는 Short Link 수.
    pub async fn count(&self) -> StorageResult<i64> {
        Ok(sqlx::query_scalar("SELECT count(*) FROM short_links")
            .fetch_one(&self.pool)
            .await?)
    }
}
