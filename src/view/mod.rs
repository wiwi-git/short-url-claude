//! 뷰(View): 사람이 보는 것.
//!
//! - `components`: 첫 화면(`/`)의 Dioxus 컴포넌트. 서버에서 SSR하고 브라우저에서 wasm으로 이어 받는다.
//! - `pages`: 서버가 직접 만드는 고정 HTML(탈퇴 확인, 404, 개인정보처리방침).
//! - `style.css`: 둘이 함께 쓰는 CSS.

mod components;
#[cfg(feature = "server")]
pub(crate) mod pages;

pub use components::App;
