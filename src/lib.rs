use dioxus::fullstack::{AsStatusCode, StatusCode};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[cfg(feature = "server")]
pub mod kakao;
pub mod shortener;

use shortener::{Rejection, ShortLink, ShortLinkPage, MAX_LINK_NAME_CHARS};

pub const SERVICE_NAME: &str = "short-url";

/// 개인정보 문의처. 모든 화면 아래와 개인정보처리방침에 적는다(live.duse.dev와 같이 쓴다).
pub const CONTACT_EMAIL: &str = "contact@duse.dev";

/// 개인정보처리방침 시행일. 방침 내용을 바꾸면 배포하는 날로 고친다.
#[cfg(feature = "server")]
const PRIVACY_EFFECTIVE_DATE: &str = "2026년 12월 3일";

/// 첫 화면 스타일. 가운데 정렬한 한 단 구성에, 눈이 편한 차분한 청록-파랑 계열을 쓴다.
/// 카카오 로그인 버튼만 카카오 안내에 맞춘 노란색이다.
const STYLE: &str = r#"
:root {
  --bg: #f5f8f9;
  --card: #ffffff;
  --text: #24323a;
  --muted: #6b7c85;
  --border: #e1e9ec;
  --link: #2a7f93;
  --link-hover: #1d5f70;
  --accent: linear-gradient(135deg, #3a95a8, #4a7fb5);
  --title: linear-gradient(135deg, #15586a, #22487a);
  --error: #c8504f;
}
@media (prefers-color-scheme: dark) {
  :root {
    --bg: #141a1d;
    --card: #1c2428;
    --text: #e3ebee;
    --muted: #93a4ab;
    --border: #2b373c;
    --link: #79bccb;
    --link-hover: #a3d4df;
    --accent: linear-gradient(135deg, #3f8e9f, #4d79a8);
    --title: linear-gradient(135deg, #5fb3c6, #6d9fd6);
    --error: #e07a78;
  }
}
* { box-sizing: border-box; }
body {
  margin: 0;
  background: var(--bg);
  color: var(--text);
  font-family: -apple-system, BlinkMacSystemFont, "Apple SD Gothic Neo", "Pretendard", "Noto Sans KR", sans-serif;
}
main {
  max-width: 560px;
  margin: 0 auto;
  padding: 56px 16px;
  text-align: center;
}
h1 {
  margin: 0 0 28px;
  font-size: 2.4rem;
  background: var(--title);
  -webkit-background-clip: text;
  background-clip: text;
  color: transparent;
}
h2 { margin: 0 0 12px; font-size: 1.1rem; color: var(--muted); font-weight: 600; }
a { color: var(--link); font-weight: 600; text-decoration: none; }
a:hover { color: var(--link-hover); text-decoration: underline; }
form { display: flex; gap: 8px; }
input {
  flex: 1;
  min-width: 0;
  padding: 12px 14px;
  border: 1px solid var(--border);
  border-radius: 12px;
  background: var(--card);
  color: var(--text);
  font-size: 1rem;
}
input:focus { outline: 2px solid var(--link); outline-offset: 1px; }
button {
  padding: 12px 18px;
  border: 0;
  border-radius: 12px;
  background: var(--accent);
  color: #fff;
  font-size: 1rem;
  font-weight: 600;
  cursor: pointer;
}
button:hover { filter: brightness(1.08); }
button:disabled { opacity: 0.4; cursor: default; filter: none; }
.result {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 12px;
  margin: 20px 0 0;
  padding: 14px;
  border: 1px solid var(--border);
  border-radius: 12px;
  background: var(--card);
  word-break: break-all;
}
.result button { padding: 8px 14px; font-size: 0.9rem; }
.error { margin: 16px 0 0; color: var(--error); }
section {
  margin-top: 40px;
  padding: 20px;
  border: 1px solid var(--border);
  border-radius: 16px;
  background: var(--card);
}
ul { list-style: none; margin: 0; padding: 0; }
li {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 12px;
  padding: 8px 0;
  border-bottom: 1px solid var(--border);
}
li:last-child { border-bottom: 0; }
li .link {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 2px;
  text-align: left;
}
li .link a { max-width: 100%; }
li .name {
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}
li .short { font-size: 0.8rem; font-weight: 400; color: var(--muted); }
li .quiet { flex-shrink: 0; }
li:has(.rename) { flex-direction: column; align-items: stretch; gap: 4px; }
.rename { flex: 1; gap: 6px; }
.rename input { padding: 6px 10px; font-size: 0.9rem; border-radius: 8px; }
nav { display: flex; justify-content: center; gap: 8px; margin-top: 16px; }
nav button { padding: 8px 16px; font-size: 0.9rem; }
.empty { color: var(--muted); margin: 0; }
.quiet {
  padding: 4px 10px;
  border: 1px solid var(--border);
  background: transparent;
  color: var(--muted);
  font-size: 0.8rem;
}
.login {
  min-height: 100vh;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  padding: 16px;
}
.login h1 { margin-bottom: 36px; }
a.kakao {
  display: inline-block;
  padding: 14px 32px;
  border-radius: 12px;
  background: #fee500;
  color: rgba(0, 0, 0, 0.85);
}
a.kakao:hover { color: rgba(0, 0, 0, 0.85); text-decoration: none; filter: brightness(0.97); }
.account {
  position: absolute;
  top: 16px;
  right: 16px;
  display: flex;
  align-items: center;
  gap: 10px;
  color: var(--muted);
  font-weight: 600;
}
.account form { display: block; }
.account .quiet { font-size: 0.85rem; padding: 6px 12px; }
a.quiet { border-radius: 8px; font-weight: 600; }
a.quiet:hover { color: var(--text); text-decoration: none; }
.withdraw { text-align: left; }
.withdraw h1 { text-align: center; }
.withdraw ul, .policy ul { list-style: disc; padding-left: 20px; line-height: 1.7; }
.withdraw li, .policy li { display: list-item; padding: 0; border: 0; }
.policy { text-align: left; line-height: 1.7; }
.policy h1 { text-align: center; }
.policy h2 { margin: 32px 0 8px; font-size: 1.1rem; }
.policy table { width: 100%; border-collapse: collapse; font-size: 0.9rem; }
.policy th, .policy td { padding: 6px 8px; border: 1px solid var(--border); text-align: left; vertical-align: top; }
.policy th { width: 1%; white-space: nowrap; }
.policy .meta { color: var(--muted); font-size: 0.9rem; }
.login { min-height: calc(100vh - 64px); }
footer.site {
  padding: 20px 16px 28px;
  text-align: center;
  color: var(--muted);
  font-size: 0.85rem;
}
footer.site a { color: var(--muted); font-weight: 600; }
footer.site a:hover { color: var(--text); }
.withdraw form { justify-content: center; margin-top: 24px; }
.withdraw form + p { text-align: center; }
"#;

#[component]
pub fn App() -> Element {
    rsx! {
        document::Title { "{SERVICE_NAME}" }
        document::Style { {STYLE} }
        SuspenseBoundary {
            fallback: |_| rsx! {},
            Home {}
        }
        Footer {}
    }
}

/// 모든 화면 아래: 개인정보처리방침 링크와 문의 이메일.
#[component]
fn Footer() -> Element {
    rsx! {
        footer { class: "site",
            a { href: "/privacy", "개인정보처리방침" }
            " · 문의: "
            a { href: "mailto:{CONTACT_EMAIL}", "{CONTACT_EMAIL}" }
        }
    }
}

/// `/` 한 주소에서 로그인 상태에 따라 로그인 화면과 줄이기 화면 중 하나를 보여 준다.
#[component]
fn Home() -> Element {
    let me = use_server_future(current_user)?;
    match me() {
        Some(Ok(Some(nickname))) => rsx! { ShortenScreen { nickname } },
        Some(Ok(None)) => rsx! { LoginScreen {} },
        Some(Err(_)) => rsx! {
            main {
                h1 { "{SERVICE_NAME}" }
                p { class: "error", "지금은 열 수 없어요. 잠시 뒤 다시 시도해 주세요" }
            }
        },
        None => rsx! {},
    }
}

/// 로그인 전 화면: 가운데에 사이트 이름과 카카오 로그인 버튼만 있다.
#[component]
fn LoginScreen() -> Element {
    rsx! {
        main { class: "login",
            h1 { "{SERVICE_NAME}" }
            a { class: "kakao", href: "/auth/kakao/login", "카카오 로그인" }
        }
    }
}

/// 로그인 후 화면: 줄이기와 My Links. 오른쪽 위에 닉네임과 로그아웃 버튼이 있다.
#[component]
fn ShortenScreen(nickname: String) -> Element {
    let mut original_url = use_signal(String::new);
    let mut outcome = use_signal(|| None::<Result<String, ShortenError>>);
    // My Links 목록이 보여 주는 페이지(0부터)와, 줄이기나 Remove로 목록이 바뀌었을 때 다시 부르는 신호.
    let mut list_page = use_signal(|| 0u32);
    let mut list_version = use_signal(|| 0u32);

    rsx! {
        header { class: "account",
            span { "{nickname}" }
            a { class: "quiet", href: "/account/withdraw", "회원 탈퇴" }
            form { method: "post", action: "/auth/logout",
                button { class: "quiet", r#type: "submit", "로그아웃" }
            }
        }
        main {
            h1 { "{SERVICE_NAME}" }
            form {
                onsubmit: move |e| async move {
                    e.prevent_default();
                    let result = shorten(original_url()).await;
                    if result.is_ok() {
                        list_page.set(0);
                        list_version += 1;
                    }
                    outcome.set(Some(result));
                },
                input {
                    r#type: "text",
                    placeholder: "https://...",
                    value: "{original_url}",
                    oninput: move |e| original_url.set(e.value()),
                }
                button { r#type: "submit", "줄이기" }
            }
            match outcome() {
                Some(Ok(short_link)) => rsx! {
                    p { class: "result",
                        a { href: "{short_link}", "{short_link}" }
                        button {
                            r#type: "button",
                            onclick: move |_| {
                                let short_link = short_link.clone();
                                async move { copy_to_clipboard(short_link).await }
                            },
                            "복사"
                        }
                    }
                },
                Some(Err(e)) => rsx! { p { class: "error", "{e}" } },
                None => rsx! {},
            }
            SuspenseBoundary {
                fallback: |_| rsx! { p { "내 단축 링크를 불러오는 중이에요" } },
                ShortLinkList { page: list_page, version: list_version }
            }
        }
    }
}

/// 로그인한 User의 My Links. 담은 순서의 최신순, 한 페이지 50개, "이전"/"다음"으로 넘긴다 (주소는 그대로).
/// 각 줄은 [`MyLinkItem`]이다.
#[component]
fn ShortLinkList(page: Signal<u32>, version: Signal<u32>) -> Element {
    let list = use_server_future(move || {
        let page = page();
        version();
        short_links(page)
    })?;

    let content = match list() {
        Some(Ok(ShortLinkPage {
            short_links,
            has_next,
        })) => {
            let current = page();
            rsx! {
                if short_links.is_empty() {
                    p { class: "empty", "아직 만든 단축 링크가 없어요" }
                } else {
                    ul {
                        for link in short_links {
                            MyLinkItem { key: "{link.link_number}", link, version }
                        }
                    }
                }
                if current > 0 || has_next {
                    nav {
                        button {
                            r#type: "button",
                            disabled: current == 0,
                            onclick: move |_| page -= 1,
                            "이전"
                        }
                        button {
                            r#type: "button",
                            disabled: !has_next,
                            onclick: move |_| page += 1,
                            "다음"
                        }
                    }
                }
            }
        }
        Some(Err(_)) => rsx! { p { class: "error", "내 단축 링크를 불러오지 못했어요" } },
        None => rsx! {},
    };

    rsx! {
        section {
            h2 { "내 단축 링크" }
            {content}
        }
    }
}

/// My Links 한 줄. 첫 줄은 Link Name(없으면 Original URL)으로, 한 줄을 넘으면 …로 자르고
/// 누르면 Original URL로 간다. 둘째 줄은 Short Link. "이름 수정"을 누르면 그 줄이 입력칸으로
/// 바뀌고, "삭제"는 Remove(내 링크에서 빼기)다.
#[component]
fn MyLinkItem(link: ShortLink, version: Signal<u32>) -> Element {
    let mut editing = use_signal(|| false);
    let mut draft = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let link_number = link.link_number;
    let title = link
        .link_name
        .clone()
        .unwrap_or_else(|| link.original_url.clone());
    let current_name = link.link_name.clone().unwrap_or_default();

    if editing() {
        return rsx! {
            li {
                form {
                    class: "rename",
                    onsubmit: move |e| async move {
                        e.prevent_default();
                        match rename(link_number, draft()).await {
                            Ok(()) => {
                                editing.set(false);
                                error.set(None);
                                version += 1;
                            }
                            Err(e) => error.set(Some(server_message(e))),
                        }
                    },
                    input {
                        r#type: "text",
                        value: "{draft}",
                        maxlength: "{MAX_LINK_NAME_CHARS}",
                        placeholder: "{link.original_url}",
                        oninput: move |e| draft.set(e.value()),
                    }
                    button { class: "quiet", r#type: "submit", "저장" }
                    button {
                        class: "quiet",
                        r#type: "button",
                        onclick: move |_| {
                            editing.set(false);
                            error.set(None);
                        },
                        "취소"
                    }
                }
                if let Some(message) = error() {
                    p { class: "error", "{message}" }
                }
            }
        };
    }

    rsx! {
        li {
            div { class: "link",
                a { class: "name", href: "{link.original_url}", title: "{title}", "{title}" }
                a { class: "short", href: "{link.short_link}", "{link.short_link}" }
            }
            button {
                class: "quiet",
                r#type: "button",
                onclick: move |_| {
                    draft.set(current_name.clone());
                    editing.set(true);
                },
                "이름 수정"
            }
            button {
                class: "quiet",
                r#type: "button",
                onclick: move |_| async move {
                    if remove(link_number).await.is_ok() {
                        version += 1;
                    }
                },
                "삭제"
            }
        }
    }
}

/// 서버 함수 오류에서 화면에 보여 줄 문구.
fn server_message(e: ServerFnError) -> String {
    match e {
        ServerFnError::ServerError { message, .. } => message,
        _ => "서버와 통신하지 못했어요".to_string(),
    }
}

async fn copy_to_clipboard(text: String) {
    let eval = document::eval("await navigator.clipboard.writeText(await dioxus.recv());");
    if eval.send(text).is_ok() {
        let _ = eval.await;
    }
}

/// Shorten 서버 함수가 실패한 이유. 화면은 이 값의 문구를 그대로 보여 준다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ShortenError {
    /// 입력이 거절됐다 (400).
    Rejected(Rejection),
    /// 로그인하지 않았거나 세션이 만료됐다 (401).
    SignedOut,
    /// 저장소를 쓸 수 없다 (503).
    StorageUnavailable,
    /// 서버 함수 호출 자체가 실패했다.
    Server(String),
}

impl std::fmt::Display for ShortenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ShortenError::Rejected(rejection) => rejection.fmt(f),
            ShortenError::SignedOut => {
                f.write_str("로그인이 풀렸어요. 새로 고침한 뒤 다시 로그인해 주세요")
            }
            ShortenError::StorageUnavailable => {
                f.write_str("지금은 줄일 수 없어요. 잠시 뒤 다시 시도해 주세요")
            }
            ShortenError::Server(_) => f.write_str("서버와 통신하지 못했어요"),
        }
    }
}

impl std::error::Error for ShortenError {}

impl From<ServerFnError> for ShortenError {
    fn from(e: ServerFnError) -> Self {
        ShortenError::Server(e.to_string())
    }
}

impl AsStatusCode for ShortenError {
    fn as_status_code(&self) -> StatusCode {
        match self {
            ShortenError::Rejected(_) => StatusCode::BAD_REQUEST,
            ShortenError::SignedOut => StatusCode::UNAUTHORIZED,
            ShortenError::StorageUnavailable => StatusCode::SERVICE_UNAVAILABLE,
            ShortenError::Server(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

#[cfg(feature = "server")]
use dioxus::server::axum::{
    extract::{Form, Path, Query},
    http::{
        header::{AUTHORIZATION, COOKIE, LOCATION, SET_COOKIE},
        HeaderMap,
    },
    response::{AppendHeaders, Html, IntoResponse, Response},
    routing::{get, post},
    Extension, Json, Router,
};
#[cfg(feature = "server")]
use shortener::{Shortener, User};

#[cfg(feature = "server")]
type ShortenerExtension = Extension<std::sync::Arc<Shortener>>;
#[cfg(feature = "server")]
type KakaoExtension = Extension<std::sync::Arc<dyn kakao::Kakao>>;

/// 세션 토큰을 담는 쿠키 이름.
#[cfg(feature = "server")]
const SESSION_COOKIE: &str = "session";
/// 카카오 로그인 state를 콜백까지 들고 있는 쿠키 이름.
#[cfg(feature = "server")]
const STATE_COOKIE: &str = "kakao_state";

/// 요청 쿠키에서 `name`의 값을 찾는다.
#[cfg(feature = "server")]
fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|pair| {
            let (key, value) = pair.trim().split_once('=')?;
            (key == name && !value.is_empty()).then(|| value.to_string())
        })
}

/// 세션 쿠키의 User. 쿠키가 없거나 세션이 만료됐으면 `Ok(None)`.
#[cfg(feature = "server")]
async fn signed_in_user(
    shortener: &Shortener,
    headers: &HeaderMap,
) -> Result<Option<User>, shortener::StorageError> {
    match cookie_value(headers, SESSION_COOKIE) {
        Some(token) => shortener.user_for_session(&token).await,
        None => Ok(None),
    }
}

/// 서버 함수가 상태 코드와 함께 돌려주는 오류.
#[cfg(feature = "server")]
fn server_error(code: StatusCode, message: &str) -> ServerFnError {
    ServerFnError::ServerError {
        message: message.to_string(),
        code: code.as_u16(),
        details: None,
    }
}

/// 서버 함수에서 로그인한 User를 찾는다. 없으면 401, 저장소 오류면 503.
#[cfg(feature = "server")]
async fn require_user(shortener: &Shortener, headers: &HeaderMap) -> Result<User, ServerFnError> {
    match signed_in_user(shortener, headers).await {
        Ok(Some(user)) => Ok(user),
        Ok(None) => Err(server_error(StatusCode::UNAUTHORIZED, "로그인이 필요해요")),
        Err(e) => {
            dioxus::logger::tracing::error!("세션 확인 실패: {e}");
            Err(server_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "지금은 로그인을 확인할 수 없어요",
            ))
        }
    }
}

/// 지금 로그인한 User의 닉네임. 로그인하지 않았으면 `None`.
#[post("/api/me", shortener: ShortenerExtension, headers: HeaderMap)]
pub async fn current_user() -> Result<Option<String>, ServerFnError> {
    match signed_in_user(&shortener, &headers).await {
        Ok(user) => Ok(user.map(|user| user.nickname)),
        Err(e) => {
            dioxus::logger::tracing::error!("세션 확인 실패: {e}");
            Err(server_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "지금은 로그인을 확인할 수 없어요",
            ))
        }
    }
}

/// 로그인한 User가 Original URL을 Shorten해 Short Link를 돌려받는다.
#[post("/api/shorten", shortener: ShortenerExtension, headers: HeaderMap)]
pub async fn shorten(original_url: String) -> Result<String, ShortenError> {
    let user = match signed_in_user(&shortener, &headers).await {
        Ok(Some(user)) => user,
        Ok(None) => return Err(ShortenError::SignedOut),
        Err(e) => {
            dioxus::logger::tracing::error!("세션 확인 실패: {e}");
            return Err(ShortenError::StorageUnavailable);
        }
    };
    shortener
        .shorten(&user, &original_url)
        .await
        .map_err(|e| match e {
            shortener::ShortenError::Rejected(rejection) => ShortenError::Rejected(rejection),
            shortener::ShortenError::Storage(e) => {
                dioxus::logger::tracing::error!("Shorten 실패: {e}");
                ShortenError::StorageUnavailable
            }
        })
}

/// 로그인한 User의 My Links에서 `page`번째 페이지(0부터)를 최신순으로 돌려준다.
#[post("/api/short-links", shortener: ShortenerExtension, headers: HeaderMap)]
pub async fn short_links(page: u32) -> Result<ShortLinkPage, ServerFnError> {
    let user = require_user(&shortener, &headers).await?;
    shortener.my_links(&user, page).await.map_err(|e| {
        dioxus::logger::tracing::error!("My Links 읽기 실패: {e}");
        server_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "내 단축 링크를 불러오지 못했어요",
        )
    })
}

/// 로그인한 User의 My Links에서 Short Link를 뺀다(Remove).
#[post("/api/remove", shortener: ShortenerExtension, headers: HeaderMap)]
pub async fn remove(link_number: i64) -> Result<(), ServerFnError> {
    let user = require_user(&shortener, &headers).await?;
    shortener.remove(&user, link_number).await.map_err(|e| {
        dioxus::logger::tracing::error!("Remove 실패: {e}");
        server_error(StatusCode::SERVICE_UNAVAILABLE, "지금은 뺄 수 없어요")
    })
}

/// 로그인한 User가 자기 My Links에 담긴 Short Link의 Link Name을 고친다. 빈칸이면 이름을 없앤다.
#[post("/api/rename", shortener: ShortenerExtension, headers: HeaderMap)]
pub async fn rename(link_number: i64, link_name: String) -> Result<(), ServerFnError> {
    let user = require_user(&shortener, &headers).await?;
    shortener
        .rename(&user, link_number, &link_name)
        .await
        .map_err(|e| match e {
            shortener::RenameError::TooLong => server_error(
                StatusCode::BAD_REQUEST,
                &format!("이름은 {MAX_LINK_NAME_CHARS}자까지 붙일 수 있어요"),
            ),
            shortener::RenameError::Storage(e) => {
                dioxus::logger::tracing::error!("Link Name 고치기 실패: {e}");
                server_error(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "지금은 이름을 고칠 수 없어요",
                )
            }
        })
}

/// `DATABASE_URL`이 없을 때 쓰는 로컬 개발용 SQLite 파일(작업 폴더의 `short-url.db`, 없으면 만든다).
#[cfg(feature = "server")]
pub const LOCAL_DATABASE_URL: &str = "sqlite://short-url.db";

/// `BASE_URL` 환경 변수. 없으면 로컬 개발 주소 `http://localhost:8080`.
#[cfg(feature = "server")]
fn base_url_from_env() -> String {
    std::env::var("BASE_URL").unwrap_or_else(|_| "http://localhost:8080".to_string())
}

/// `BASE_URL`(기본 `http://localhost:8080`)과 `DATABASE_URL`(기본 [`LOCAL_DATABASE_URL`])로
/// Shortener를 연다. 테이블이 없으면 만든다. 배포 환경에서는 `DATABASE_URL`을 꼭 설정한다.
#[cfg(feature = "server")]
pub async fn shortener_from_env() -> Result<Shortener, shortener::OpenError> {
    let database_url =
        std::env::var("DATABASE_URL").unwrap_or_else(|_| LOCAL_DATABASE_URL.to_string());
    Shortener::open(&base_url_from_env(), &database_url).await
}

/// 꼭 있어야 하는 환경 변수가 없다.
#[cfg(feature = "server")]
#[derive(Debug)]
pub struct MissingEnv(&'static str);

#[cfg(feature = "server")]
impl std::fmt::Display for MissingEnv {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "환경 변수 {}가 없어요. 카카오 디벨로퍼스의 앱 키를 넣어 주세요 (docs/deploy/render.md)",
            self.0
        )
    }
}

#[cfg(feature = "server")]
impl std::error::Error for MissingEnv {}

/// `KAKAO_REST_API_KEY`, `KAKAO_CLIENT_SECRET`, `KAKAO_ADMIN_KEY`로 카카오 로그인과 연결 끊기를 준비한다.
/// Redirect URI는 `BASE_URL` + `/auth/kakao/callback`이다. 키가 없으면 실패한다.
#[cfg(feature = "server")]
pub fn kakao_from_env() -> Result<kakao::KakaoApi, MissingEnv> {
    let var = |name: &'static str| {
        std::env::var(name)
            .ok()
            .filter(|v| !v.trim().is_empty())
            .ok_or(MissingEnv(name))
    };
    let redirect_uri = format!(
        "{}/auth/kakao/callback",
        base_url_from_env().trim_end_matches('/')
    );
    Ok(kakao::KakaoApi::new(
        var("KAKAO_REST_API_KEY")?,
        var("KAKAO_CLIENT_SECRET")?,
        var("KAKAO_ADMIN_KEY")?,
        redirect_uri,
    ))
}

/// 서버 라우터. `/`는 첫 화면(SSR, 로그인 상태에 따라 로그인 화면 또는 줄이기 화면),
/// `/auth/...`는 카카오 로그인과 로그아웃, `/account/withdraw`는 회원 탈퇴, `/api/stats`는 통계, `/{경로 조각 하나}`는 Follow,
/// 그 밖의 주소는 404 페이지다.
/// `dioxus::server::router`는 모든 GET을 SSR로 받는 fallback을 달기 때문에 쓰지 않고,
/// 같은 부품(server function, 정적 자산)으로 직접 조립한다.
#[cfg(feature = "server")]
pub fn build_router(shortener: Shortener, kakao: std::sync::Arc<dyn kakao::Kakao>) -> Router {
    use dioxus::server::{render_handler, DioxusRouterExt, FullstackState, ServeConfig};
    Router::new()
        .register_server_functions()
        .serve_static_assets()
        .route("/", get(render_handler))
        .route("/auth/kakao/login", get(kakao_login))
        .route("/auth/kakao/callback", get(kakao_callback))
        .route("/auth/logout", post(logout))
        .route(
            "/auth/kakao/unlink",
            get(unlink_notice_by_query).post(unlink_notice_by_form),
        )
        .route(
            "/account/withdraw",
            get(withdraw_confirmation).post(withdraw),
        )
        .route("/api/stats", get(stats))
        .route("/privacy", get(privacy))
        .route("/{link_number_text}", get(follow))
        .fallback(not_found)
        .with_state(FullstackState::new(ServeConfig::new(), App))
        .layer(Extension(std::sync::Arc::new(shortener)))
        .layer(Extension(kakao))
}

/// `Set-Cookie` 값. 서비스 주소가 https면 `Secure`를 붙인다. `max_age`가 0이면 쿠키를 지운다.
#[cfg(feature = "server")]
fn set_cookie(shortener: &Shortener, name: &str, value: &str, path: &str, max_age: u64) -> String {
    let secure = if shortener.base_url().starts_with("https://") {
        "; Secure"
    } else {
        ""
    };
    format!("{name}={value}; Path={path}; Max-Age={max_age}; HttpOnly; SameSite=Lax{secure}")
}

/// 카카오 로그인 state 쿠키가 사는 시간(초).
#[cfg(feature = "server")]
const STATE_MAX_AGE: u64 = 10 * 60;

/// 로그인 버튼: state를 쿠키에 넣고 카카오 인가 주소로 보낸다.
#[cfg(feature = "server")]
async fn kakao_login(
    Extension(shortener): ShortenerExtension,
    Extension(kakao): KakaoExtension,
) -> Response {
    let state = shortener::random_token();
    (
        StatusCode::FOUND,
        AppendHeaders([
            (
                SET_COOKIE,
                set_cookie(
                    &shortener,
                    STATE_COOKIE,
                    &state,
                    "/auth/kakao",
                    STATE_MAX_AGE,
                ),
            ),
            (LOCATION, kakao.login_url(&state)),
        ]),
    )
        .into_response()
}

/// 카카오 콜백: state가 맞고 인가 코드가 있으면 User로 로그인시키고 세션 쿠키를 심는다.
/// 취소, 거절, state 불일치, 카카오나 저장소 실패는 모두 세션 없이 `/`(로그인 화면)로 보낸다.
#[cfg(feature = "server")]
async fn kakao_callback(
    Extension(shortener): ShortenerExtension,
    Extension(kakao): KakaoExtension,
    Query(params): Query<std::collections::HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    let clear_state = set_cookie(&shortener, STATE_COOKIE, "", "/auth/kakao", 0);
    let state_matches = matches!(
        (params.get("state"), cookie_value(&headers, STATE_COOKIE)),
        (Some(got), Some(expected)) if *got == expected
    );
    let token = match params.get("code") {
        Some(code) if state_matches => sign_in_with_kakao(&shortener, kakao.as_ref(), code).await,
        _ => None,
    };
    let mut cookies = vec![clear_state];
    if let Some(token) = token {
        cookies.push(set_cookie(
            &shortener,
            SESSION_COOKIE,
            &token,
            "/",
            shortener::SESSION_DAYS * 24 * 60 * 60,
        ));
    }
    redirect_home(cookies)
}

/// 인가 코드로 카카오 프로필을 받아 User로 로그인하고 세션 토큰을 돌려준다. 실패하면 `None`.
#[cfg(feature = "server")]
async fn sign_in_with_kakao(
    shortener: &Shortener,
    kakao: &dyn kakao::Kakao,
    code: &str,
) -> Option<String> {
    let profile = kakao
        .profile(code)
        .await
        .map_err(|e| dioxus::logger::tracing::error!("카카오 로그인 실패: {e}"))
        .ok()?;
    let session = async {
        let user = shortener
            .sign_in(profile.kakao_id, &profile.nickname)
            .await?;
        shortener.start_session(&user).await
    };
    session
        .await
        .map_err(|e| dioxus::logger::tracing::error!("로그인 저장 실패: {e}"))
        .ok()
}

/// 로그아웃: 세션을 닫고 쿠키를 지운 뒤 `/`(로그인 화면)로 보낸다.
#[cfg(feature = "server")]
async fn logout(Extension(shortener): ShortenerExtension, headers: HeaderMap) -> Response {
    if let Some(token) = cookie_value(&headers, SESSION_COOKIE) {
        if let Err(e) = shortener.end_session(&token).await {
            dioxus::logger::tracing::error!("로그아웃 실패: {e}");
        }
    }
    redirect_home(vec![set_cookie(&shortener, SESSION_COOKIE, "", "/", 0)])
}

/// 회원 탈퇴 확인 화면. 무엇이 지워지고 남는지 보여 주고 "탈퇴하기" 폼 버튼을 둔다.
/// 로그인하지 않았으면 `/`로 보낸다.
#[cfg(feature = "server")]
async fn withdraw_confirmation(
    Extension(shortener): ShortenerExtension,
    headers: HeaderMap,
) -> Response {
    match signed_in_user(&shortener, &headers).await {
        Ok(Some(user)) => Html(withdraw_page(&user.nickname)).into_response(),
        Ok(None) => redirect_home(vec![]),
        Err(e) => {
            dioxus::logger::tracing::error!("세션 확인 실패: {e}");
            StatusCode::SERVICE_UNAVAILABLE.into_response()
        }
    }
}

/// 회원 탈퇴(Withdraw): User와 세션, My Links를 지우고, 그 User만 담던 Short Link도 지운 뒤
/// 카카오 연결을 끊는다. 카카오 연결 끊기가 실패해도 탈퇴는 끝낸다(로그만 남긴다).
/// 세션 쿠키를 지우고 `/`(로그인 화면)로 보낸다. 로그인하지 않았으면 아무것도 하지 않고 `/`로 보낸다.
#[cfg(feature = "server")]
async fn withdraw(
    Extension(shortener): ShortenerExtension,
    Extension(kakao): KakaoExtension,
    headers: HeaderMap,
) -> Response {
    let user = match signed_in_user(&shortener, &headers).await {
        Ok(Some(user)) => user,
        Ok(None) => return redirect_home(vec![]),
        Err(e) => {
            dioxus::logger::tracing::error!("세션 확인 실패: {e}");
            return StatusCode::SERVICE_UNAVAILABLE.into_response();
        }
    };
    if let Err(e) = shortener.withdraw(user.kakao_id).await {
        dioxus::logger::tracing::error!("탈퇴 실패: {e}");
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    if let Err(e) = kakao.unlink(user.kakao_id).await {
        dioxus::logger::tracing::error!("탈퇴는 했지만 카카오 연결을 끊지 못함: {e}");
    }
    redirect_home(vec![set_cookie(&shortener, SESSION_COOKIE, "", "/", 0)])
}

/// HTML 본문에 넣을 글자를 이스케이프한다.
#[cfg(feature = "server")]
fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// 회원 탈퇴 확인 페이지.
#[cfg(feature = "server")]
fn withdraw_page(nickname: &str) -> String {
    let nickname = escape_html(nickname);
    let footer = footer_html();
    format!(
        r#"<!DOCTYPE html>
<html lang="ko">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>회원 탈퇴 - {SERVICE_NAME}</title>
<style>{STYLE}</style>
</head>
<body>
<main class="withdraw">
<h1>회원 탈퇴</h1>
<p><strong>{nickname}</strong>님, 탈퇴하면 아래 정보가 바로 지워지고 되돌릴 수 없어요.</p>
<ul>
<li>카카오 회원번호와 닉네임</li>
<li>My Links와 붙인 Link Name</li>
<li>로그인 상태(모든 기기에서 로그아웃돼요)</li>
<li>나만 담고 있던 Short Link. 이 링크를 열면 "없는 링크예요"가 나와요</li>
</ul>
<p>다른 사람도 담은 Short Link는 그 사람을 위해 계속 동작해요. 이 서비스와 카카오 계정의 연결도 끊어요.
지운 정보는 서버 백업에 최대 7일 남았다가 지워져요.</p>
<form method="post" action="/account/withdraw">
<button type="submit">탈퇴하기</button>
</form>
<p><a href="/">취소하고 돌아가기</a></p>
</main>
{footer}
</body>
</html>
"#
    )
}

/// 연결 끊기 알림의 파라미터. `user_id`가 연결을 끊은 User의 카카오 회원번호다.
/// `app_id`, `referrer_type`(연결을 끊은 경로)은 쓰지 않는다.
#[cfg(feature = "server")]
#[derive(Deserialize)]
struct UnlinkNotice {
    user_id: Option<String>,
}

/// 카카오 연결 끊기 알림(GET, 쿼리 파라미터).
#[cfg(feature = "server")]
async fn unlink_notice_by_query(
    Extension(shortener): ShortenerExtension,
    Extension(kakao): KakaoExtension,
    headers: HeaderMap,
    Query(notice): Query<UnlinkNotice>,
) -> Response {
    unlink_notice(&shortener, kakao.as_ref(), &headers, notice).await
}

/// 카카오 연결 끊기 알림(POST, 폼 본문).
#[cfg(feature = "server")]
async fn unlink_notice_by_form(
    Extension(shortener): ShortenerExtension,
    Extension(kakao): KakaoExtension,
    headers: HeaderMap,
    Form(notice): Form<UnlinkNotice>,
) -> Response {
    unlink_notice(&shortener, kakao.as_ref(), &headers, notice).await
}

/// User가 카카오 쪽(카카오계정의 연결된 서비스 관리, 카카오계정 탈퇴 등)에서 이 서비스와의 연결을 끊으면
/// 카카오가 보내는 알림. `Authorization: KakaoAK <어드민 키>`가 맞을 때만 그 User를 Withdraw한다.
/// 키가 틀리면 401. 키가 맞으면 카카오 안내대로 오류가 나도 200으로 답하고 로그를 남긴다.
/// 우리가 탈퇴 버튼에서 연결을 끊을 때는 카카오가 이 알림을 보내지 않는다.
#[cfg(feature = "server")]
async fn unlink_notice(
    shortener: &Shortener,
    kakao: &dyn kakao::Kakao,
    headers: &HeaderMap,
    notice: UnlinkNotice,
) -> Response {
    let from_kakao = headers
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("KakaoAK "))
        .is_some_and(|key| kakao.is_admin_key(key));
    if !from_kakao {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    match notice.user_id.as_deref().map(str::parse::<i64>) {
        Some(Ok(kakao_id)) => {
            if let Err(e) = shortener.withdraw(kakao_id).await {
                dioxus::logger::tracing::error!(
                    "카카오 연결 끊기 알림을 받았지만 회원번호 {kakao_id}를 지우지 못함: {e}"
                );
            }
        }
        _ => dioxus::logger::tracing::error!("카카오 연결 끊기 알림에 올바른 user_id가 없음"),
    }
    StatusCode::OK.into_response()
}

/// 쿠키를 심으며 `/`로 302.
#[cfg(feature = "server")]
fn redirect_home(cookies: Vec<String>) -> Response {
    let mut res = (StatusCode::FOUND, [(LOCATION, "/")]).into_response();
    for cookie in cookies {
        if let Ok(value) = cookie.parse() {
            res.headers_mut().append(SET_COOKIE, value);
        }
    }
    res
}

/// 통계: 로그인 없이 User 수와 Short Link 수를 JSON으로 돌려준다.
#[cfg(feature = "server")]
async fn stats(Extension(shortener): ShortenerExtension) -> Response {
    match shortener.stats().await {
        Ok(stats) => Json(stats).into_response(),
        Err(e) => {
            dioxus::logger::tracing::error!("통계 읽기 실패: {e}");
            StatusCode::SERVICE_UNAVAILABLE.into_response()
        }
    }
}

#[cfg(feature = "server")]
async fn follow(
    Extension(shortener): ShortenerExtension,
    Path(link_number_text): Path<String>,
) -> Response {
    match shortener.follow(&link_number_text).await {
        Ok(Some(original_url)) => (StatusCode::FOUND, [(LOCATION, original_url)]).into_response(),
        Ok(None) => not_found().await,
        Err(e) => {
            dioxus::logger::tracing::error!("Follow 실패: {e}");
            StatusCode::SERVICE_UNAVAILABLE.into_response()
        }
    }
}

#[cfg(feature = "server")]
async fn not_found() -> Response {
    (StatusCode::NOT_FOUND, Html(not_found_page())).into_response()
}

/// 없는 Short Link나 올바른 Short Link가 아닌 주소에 보여 주는 404 페이지.
#[cfg(feature = "server")]
fn not_found_page() -> String {
    let footer = footer_html();
    format!(
        r#"<!DOCTYPE html>
<html lang="ko">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>없는 링크 - {SERVICE_NAME}</title>
<style>{STYLE}</style>
</head>
<body>
<main>
<h1>없는 링크예요</h1>
<p>이 Short Link는 없거나 지워졌어요. 주소를 다시 확인해 주세요.</p>
<p><a href="/">첫 화면으로</a></p>
</main>
{footer}
</body>
</html>
"#
    )
}

/// 서버가 직접 만드는 HTML 페이지(404, 탈퇴 확인, 개인정보처리방침)의 아래: [`Footer`]와 같은 내용.
#[cfg(feature = "server")]
fn footer_html() -> String {
    format!(
        r#"<footer class="site"><a href="/privacy">개인정보처리방침</a> · 문의: <a href="mailto:{CONTACT_EMAIL}">{CONTACT_EMAIL}</a></footer>"#
    )
}

/// 개인정보처리방침: 로그인 없이 누구나 본다.
#[cfg(feature = "server")]
async fn privacy() -> Response {
    Html(privacy_page()).into_response()
}

/// 개인정보처리방침 페이지. 개인정보 보호법 제30조의 기재 사항을 따른다. 내용을 바꾸면
/// [`PRIVACY_EFFECTIVE_DATE`]도 고친다.
#[cfg(feature = "server")]
fn privacy_page() -> String {
    let footer = footer_html();
    format!(
        r#"<!DOCTYPE html>
<html lang="ko">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>개인정보처리방침 - {SERVICE_NAME}</title>
<style>{STYLE}</style>
</head>
<body>
<main class="policy">
<h1>개인정보처리방침</h1>
<p>{SERVICE_NAME}(이하 "서비스")는 긴 URL을 짧은 주소로 바꿔 주는 개인 운영 서비스입니다. 서비스는 이용자의 개인정보를 아래와 같이 처리합니다.</p>

<h2>1. 처리 목적</h2>
<ul>
<li>카카오 로그인으로 이용자를 구분하고 로그인 상태를 유지합니다.</li>
<li>이용자가 줄인 단축 링크를 "내 단축 링크" 목록으로 보여 주고, 이름을 붙이거나 지울 수 있게 합니다.</li>
</ul>
<p>위 목적 밖으로 쓰지 않으며, 광고나 마케팅에 쓰지 않습니다.</p>

<h2>2. 처리 항목과 수집 방법</h2>
<table>
<tr><th>항목</th><th>수집 방법</th></tr>
<tr><td>카카오 회원번호, 닉네임</td><td>카카오 로그인에 동의하면 카카오에게서 받습니다. 닉네임은 로그인할 때마다 최신 값으로 바꿉니다.</td></tr>
<tr><td>가입 시각</td><td>처음 로그인할 때 서비스가 기록합니다.</td></tr>
<tr><td>로그인 세션(무작위 토큰)</td><td>로그인할 때 서비스가 만듭니다.</td></tr>
<tr><td>이용자가 줄인 원래 URL, 링크 이름</td><td>이용자가 직접 입력합니다. URL에 개인정보를 넣지 않도록 주의해 주세요.</td></tr>
</table>
<p>이메일, 프로필 사진, 전화번호는 받지 않습니다. 카카오 토큰은 이용자 정보를 읽는 데만 쓰고 저장하지 않습니다.</p>

<h2>3. 보유 기간과 파기</h2>
<ul>
<li>회원 탈퇴하거나 카카오에서 서비스 연결을 끊으면 회원번호, 닉네임, 가입 시각, 로그인 세션, 내 단축 링크 목록과 링크 이름을 바로 지웁니다.</li>
<li>나만 담고 있던 단축 링크와 원래 URL도 함께 지웁니다. 다른 이용자도 담은 단축 링크와 원래 URL은 그 이용자를 위해 남지만, 탈퇴한 이용자와의 연결은 지워집니다.</li>
<li>로그인 세션은 30일이 지나거나 로그아웃하면 쓸 수 없습니다.</li>
<li>서버는 장애에 대비해 데이터베이스를 매일 백업하고 7일이 지난 백업을 지웁니다. 그래서 지운 정보도 백업에는 최대 7일 남았다가 파기됩니다.</li>
<li>파기는 데이터베이스와 백업 파일에서 되살릴 수 없게 지우는 방식으로 합니다.</li>
</ul>

<h2>4. 제3자 제공</h2>
<p>개인정보를 제3자에게 제공하지 않습니다. 법령에 따른 요청이 있을 때만 예외로 합니다.</p>

<h2>5. 처리 위탁과 국외 이전</h2>
<p>서비스는 서버를 Oracle Corporation의 클라우드(Oracle Cloud Infrastructure)에 두고 있어, 개인정보가 일본에 저장됩니다.</p>
<table>
<tr><th>받는 자</th><td>Oracle Corporation (Oracle Cloud Infrastructure)</td></tr>
<tr><th>이전 국가</th><td>일본(도쿄 리전)</td></tr>
<tr><th>이전 항목</th><td>2번의 모든 항목</td></tr>
<tr><th>이전 시기와 방법</th><td>서비스를 이용할 때마다 암호화된 네트워크(HTTPS)로 서버에 저장됩니다.</td></tr>
<tr><th>목적과 보유 기간</th><td>서비스 운영을 위한 서버 보관. 보유 기간은 3번과 같습니다.</td></tr>
</table>
<p>국외 이전을 원하지 않으면 서비스에 로그인하지 않거나 회원 탈퇴하면 됩니다. 이 경우 단축 링크 만들기를 쓸 수 없습니다.</p>

<h2>6. 이용자의 권리와 행사 방법</h2>
<ul>
<li>언제든 자기 개인정보를 열람, 정정, 삭제하거나 처리 정지를 요구할 수 있습니다.</li>
<li>로그인 후 오른쪽 위의 <a href="/account/withdraw">회원 탈퇴</a>로 직접 모든 정보를 지울 수 있습니다.</li>
<li>카카오계정의 "연결된 서비스 관리"에서 이 서비스 연결을 끊어도 탈퇴와 같이 지워집니다.</li>
<li>그 밖의 요청은 아래 문의처로 메일을 보내 주시면 지체 없이 처리합니다.</li>
</ul>

<h2>7. 쿠키</h2>
<ul>
<li><code>session</code>: 로그인 상태를 유지합니다. 30일 동안 보관되며, 자바스크립트로 읽을 수 없게(HttpOnly) 저장합니다.</li>
<li><code>kakao_state</code>: 카카오 로그인 중 위조 요청을 막기 위해 10분 동안만 씁니다.</li>
</ul>
<p>광고나 분석용 쿠키는 쓰지 않습니다. 브라우저 설정에서 쿠키를 막을 수 있지만, 그러면 로그인할 수 없습니다.</p>

<h2>8. 안전성 확보 조치</h2>
<ul>
<li>모든 통신은 HTTPS로 암호화합니다.</li>
<li>서버에는 운영자만 접속할 수 있고, 로그인용 비밀값은 서버에서만 보관합니다.</li>
<li>개인정보는 위 목적에 필요한 최소 항목만 처리합니다.</li>
</ul>

<h2>9. 개인정보 보호책임자와 문의처</h2>
<table>
<tr><th>개인정보 보호책임자</th><td>운영자</td></tr>
<tr><th>문의</th><td><a href="mailto:{CONTACT_EMAIL}">{CONTACT_EMAIL}</a></td></tr>
</table>
<p>개인정보 침해에 대한 상담이나 신고는 개인정보침해신고센터(privacy.kisa.or.kr, 국번 없이 118), 개인정보분쟁조정위원회(www.kopico.go.kr, 1833-6972)에도 할 수 있습니다.</p>

<h2>10. 방침의 변경</h2>
<p>이 방침을 바꾸면 이 페이지에 시행일과 함께 알립니다.</p>
<p class="meta">시행일: {PRIVACY_EFFECTIVE_DATE}</p>

<p><a href="/">첫 화면으로</a></p>
</main>
{footer}
</body>
</html>
"#
    )
}
