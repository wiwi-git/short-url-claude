//! 저장소와 상관없는 순수 규칙: Original URL 검사와 정리, 기본 Link Name, Link Number 읽기.

use url::{Host, Url};

use crate::model::{Rejection, MAX_INPUT_CHARS, MAX_LINK_NAME_CHARS};

/// 호스트(소문자)와 기본 포트가 아닌 포트(스킴 기본 포트면 `None`).
pub(super) type HostAndPort = (String, Option<u16>);

/// URL 파서가 호스트를 소문자로, 기본 포트를 `None`으로 만든다.
pub(super) fn host_and_port(url: &Url) -> Option<HostAndPort> {
    Some((url.host_str()?.to_string(), url.port()))
}

/// 입력이 Original URL로 받아들일 만한지 보고, 받아들이면 정리한 Original URL을 돌려준다.
/// `own_host`는 이 서비스 자기 주소의 호스트와 포트다.
pub(super) fn accepted_original_url(
    input: &str,
    own_host: &HostAndPort,
) -> Result<String, Rejection> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(Rejection::Empty);
    }
    if input.chars().count() > MAX_INPUT_CHARS {
        return Err(Rejection::TooLong);
    }
    let url = Url::parse(trimmed).map_err(|_| Rejection::NotAUrl)?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(Rejection::UnsupportedScheme);
    }
    if host_and_port(&url).as_ref() == Some(own_host) {
        return Err(Rejection::SelfAddress);
    }
    Ok(normalize(trimmed, &url))
}

/// Shorten할 때 붙이는 기본 Link Name: Original URL의 호스트. 앞의 `www.`만 떼고
/// 다른 서브도메인은 둔다. 포트는 빼고, 한글 도메인(`xn--...`)은 읽을 수 있는 글자로 바꾼다.
/// 외부 사이트에는 접속하지 않는다. 호스트가 없으면 `None`.
pub(super) fn default_link_name(original_url: &str) -> Option<String> {
    let url = Url::parse(original_url).ok()?;
    let host = match url.host()? {
        Host::Domain(domain) => idna::domain_to_unicode(domain).0,
        Host::Ipv4(ip) => ip.to_string(),
        Host::Ipv6(ip) => format!("[{ip}]"),
    };
    let name = match host.strip_prefix("www.") {
        Some(rest) if !rest.is_empty() => rest,
        _ => host.as_str(),
    };
    Some(name.chars().take(MAX_LINK_NAME_CHARS).collect())
}

/// URL 정리 규칙: 스킴과 호스트를 소문자로, 기본 포트를 뺀다 (앞뒤 공백은 이미 뗐다).
/// 사용자 정보, 경로, 쿼리, 프래그먼트, 끝의 `/`는 입력 그대로 둔다. 그래서
/// `https://example.com`과 `https://example.com/`는 다른 Original URL이다.
/// `url` 크레이트의 직렬화는 빈 경로에 `/`를 붙이고 퍼센트 인코딩도 하므로 쓰지 않는다.
///
/// `scheme://` 꼴이 아니거나(`http:example.com` 등) 역슬래시, 제어 문자가 있어
/// 입력 그대로 둘 수 없는 드문 입력만 파서가 다듬은 형태로 저장한다.
fn normalize(trimmed: &str, url: &Url) -> String {
    let scheme = url.scheme();
    let after_scheme = trimmed
        .get(scheme.len()..)
        .and_then(|rest| rest.strip_prefix("://"));
    let after_scheme = match after_scheme {
        Some(rest) if !rest.contains('\\') && !rest.chars().any(|c| c.is_control()) => rest,
        _ => return url.as_str().to_string(),
    };
    let authority_end = after_scheme
        .find(['/', '?', '#'])
        .unwrap_or(after_scheme.len());
    let (authority, tail) = after_scheme.split_at(authority_end);
    let (userinfo, host_and_port) = match authority.rfind('@') {
        Some(at) => authority.split_at(at + 1),
        None => ("", authority),
    };
    // IPv6 호스트(`[::1]`) 안의 `:`는 포트 구분자가 아니다.
    let host_end = match host_and_port.rfind(':') {
        Some(colon) if !host_and_port[colon..].contains(']') => colon,
        _ => host_and_port.len(),
    };
    let (host, port) = host_and_port.split_at(host_end);
    // 파서가 기본 포트(와 빈 포트)를 `None`으로 읽는다.
    let port = if url.port().is_some() { port } else { "" };
    format!("{scheme}://{userinfo}{}{port}{tail}", host.to_lowercase())
}

/// 1부터 시작하는 10진수만 Link Number로 읽는다 (ADR 0001). 앞자리 0과 부호는 받지 않는다.
pub(super) fn parse_link_number(link_number_text: &str) -> Option<i64> {
    let first = link_number_text.bytes().next()?;
    if !(b'1'..=b'9').contains(&first) || !link_number_text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    link_number_text.parse().ok()
}

/// 추측할 수 없는 256비트 무작위 값(16진수). 세션 토큰과 로그인 state에 쓴다.
pub fn random_token() -> String {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).expect("운영체제 난수를 읽지 못했어요");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
