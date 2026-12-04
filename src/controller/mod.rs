//! 컨트롤러(Controller): HTTP 요청을 받아 [`crate::service`]를 부르고 응답을 만든다.
//! 규칙은 여기 두지 않는다.
//!
//! - `api`: 화면이 부르는 server function(`POST /api/*`). 브라우저 빌드에도 호출 껍데기가 들어간다.
//! - `auth`: 카카오 로그인, 로그아웃, 회원 탈퇴, 연결 끊기 알림.
//! - `public`: 로그인 없이 쓰는 경로(Follow, 통계, 개인정보처리방침, 404).
//! - `session`: 핸들러들이 함께 쓰는 쿠키·세션 도우미.

pub mod api;
#[cfg(feature = "server")]
pub(crate) mod auth;
#[cfg(feature = "server")]
pub(crate) mod public;
#[cfg(feature = "server")]
pub(crate) mod session;
