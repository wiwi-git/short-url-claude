# 03: 개인정보처리방침 페이지와 하단 문의처

**What to build:** 로그인 없이 볼 수 있는 `GET /privacy` 페이지에 개인정보처리방침을 싣는다. 담을 항목은 명세의 "방침 페이지" 목록을 따른다. 로그인 화면, 로그인 후 화면, 404 화면, 방침 페이지 아래에는 "개인정보처리방침 · 문의: contact@duse.dev"를 둔다. 방침이 탈퇴와 연결 끊기를 권리 행사 방법으로 안내하므로 01과 02 다음에 한다. 명세: `.scratch/privacy/spec.md`

**Blocked by:** 01, 02

**Status:** resolved

## 정한 것 (2026-12-03)

- 개인정보 보호책임자: "운영자", 문의 `contact@duse.dev`
- 시행일: 배포일. 코드 상수 `PRIVACY_EFFECTIVE_DATE`를 2026년 12월 3일로 두었다. 다른 날 배포하면 그날로 고친다.

## 할 일

- [x] `/privacy` SSR 페이지(기존 STYLE, 내용은 코드 상수, 시행일 포함)
- [x] 처리 목적, 처리 항목, 보유 기간과 파기(백업 7일 포함), 제3자 제공 없음, 처리 위탁과 국외 이전(Oracle Cloud 도쿄), 권리 행사 방법(탈퇴, 카카오 연결 끊기, 이메일), 쿠키, 보호책임자
- [x] 네 화면의 footer에 방침 링크와 `contact@duse.dev`
- [x] 경계 2 테스트: `/privacy`가 쿠키 없이 200이고 이메일이 보임, 로그인 화면과 404 화면에 방침 링크가 있음
- [ ] 카카오 디벨로퍼스 앱 설정에 방침 URL(`https://s.duse.dev/privacy`)을 넣을 칸이 있으면 등록 방법을 `docs/deploy/duse.md`에 적는다

## Comments

- 구현 완료(2026-12-03). `/privacy`는 서버가 직접 만드는 HTML 페이지(404, 탈퇴 확인과 같은 방식)다. footer는 SSR 화면에는 `Footer` 컴포넌트로, HTML 페이지에는 `footer_html()`로 같은 내용을 넣는다. `cargo test` 전체 70개 통과, clippy, wasm 빌드 확인. `dx serve`로 로그인 전·후 화면의 footer, 방침 페이지(데스크톱, 375px 폭에서 가로 스크롤 없음)를 직접 확인했다.
- 방침의 사실 근거: 처리 항목은 스키마(users, sessions, my_links, short_links), 백업 7일은 `deploy/short-url-backup.service`, 서버 위치는 OCI ap-tokyo-1(서버 문서), 쿠키는 `session`(30일)과 `kakao_state`(10분).
- 참고: 개인정보 보호법은 보호책임자의 성명을 적게 한다. 지금은 사용자 결정대로 "운영자"로 두었다. 법률 검토는 하지 않았다.
- 카카오 디벨로퍼스에 방침 URL 칸이 있는지는 확인하지 않았다. 있으면 `https://s.duse.dev/privacy`를 넣는다.
