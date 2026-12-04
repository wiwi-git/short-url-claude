//! 서버가 직접 만드는 HTML 페이지(View): 탈퇴 확인, 404, 개인정보처리방침.
//! 첫 화면은 Dioxus 컴포넌트([`super::components`])이고, 이 페이지들은 자바스크립트 없이 쓰는 고정 HTML이다.

use crate::{CONTACT_EMAIL, SERVICE_NAME, STYLE};

/// 회원 탈퇴 확인 페이지.
pub(crate) fn withdraw_page(nickname: &str) -> String {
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

/// 개인정보처리방침 시행일. 방침 내용을 바꾸면 배포하는 날로 고친다.
const PRIVACY_EFFECTIVE_DATE: &str = "2026년 12월 3일";

/// 없는 Short Link나 올바른 Short Link가 아닌 주소에 보여 주는 404 페이지.
pub(crate) fn not_found_page() -> String {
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
pub(crate) fn footer_html() -> String {
    format!(
        r#"<footer class="site"><a href="/privacy">개인정보처리방침</a> · 문의: <a href="mailto:{CONTACT_EMAIL}">{CONTACT_EMAIL}</a></footer>"#
    )
}

/// 개인정보처리방침 페이지. 개인정보 보호법 제30조의 기재 사항을 따른다. 내용을 바꾸면
/// [`PRIVACY_EFFECTIVE_DATE`]도 고친다.
pub(crate) fn privacy_page() -> String {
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

/// HTML 본문에 넣을 글자를 이스케이프한다.
pub(crate) fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
