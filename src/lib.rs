//! short-url: 긴 URL을 번호 주소로 줄이는 서비스.
//!
//! 계층형 구조다. 요청은 위에서 아래로만 흐른다.
//!
//! ```text
//! view        화면(Dioxus 컴포넌트)과 서버가 만드는 HTML, CSS
//! controller  HTTP 입구: server function(/api/*)과 axum 핸들러
//! service     업무 규칙: Shorten, Follow, 세션, My Links
//! repository  SQL: SQLite 테이블마다 하나
//! model       화면과 서버가 함께 쓰는 데이터 모양(브라우저에서도 컴파일된다)
//! client      바깥 API(카카오)
//! app         환경 변수로 부품을 만들고 라우터를 조립한다
//! ```

#[cfg(feature = "server")]
mod app;
#[cfg(feature = "server")]
pub mod client;
pub mod controller;
pub mod model;
#[cfg(feature = "server")]
pub mod repository;
#[cfg(feature = "server")]
pub mod service;
pub mod view;

#[cfg(feature = "server")]
pub use app::{build_router, kakao_from_env, shortener_from_env, MissingEnv, LOCAL_DATABASE_URL};
pub use view::App;

pub const SERVICE_NAME: &str = "short-url";

/// 개인정보 문의처. 모든 화면 아래와 개인정보처리방침에 적는다(live.duse.dev와 같이 쓴다).
pub const CONTACT_EMAIL: &str = "contact@duse.dev";

/// 첫 화면 스타일. 가운데 정렬한 한 단 구성에, 눈이 편한 차분한 청록-파랑 계열을 쓴다.
/// 카카오 로그인 버튼만 카카오 안내에 맞춘 노란색이다.
/// 첫 화면과 서버가 직접 만드는 HTML 페이지가 함께 쓴다.
const STYLE: &str = include_str!("view/style.css");
