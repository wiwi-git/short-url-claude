//! 서비스(Service): 업무 규칙. Controller가 부르고, 저장은 [`crate::repository`]에 맡긴다.
//!
//! [`Shortener`] 하나가 Shorten, Follow, User, 세션, My Links, 통계를 다룬다(ADR 0003).
//! 저장소와 상관없는 순수 규칙(URL 검사, 기본 Link Name, Link Number 읽기)은 `rules`에 있다.

mod rules;
mod shortener;

pub use crate::repository::StorageError;
pub use rules::random_token;
pub use shortener::{OpenError, RenameError, ShortenError, Shortener};
