//! 브라우저 화면(Dioxus 컴포넌트). 서버에서는 SSR로, 브라우저에서는 wasm으로 같은 코드가 돈다.

use dioxus::prelude::*;

use crate::controller::api::{current_user, remove, rename, short_links, shorten, ShortenError};
use crate::model::{ShortLink, ShortLinkPage, MAX_LINK_NAME_CHARS};
use crate::{CONTACT_EMAIL, SERVICE_NAME, STYLE};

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
