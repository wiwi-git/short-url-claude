# 01: 회원 탈퇴

**What to build:** 로그인한 User가 header의 "회원 탈퇴" 링크를 누르면 확인 화면(`GET /account/withdraw`)이 나온다. "탈퇴하기"(`POST /account/withdraw`)를 누르면 그 User의 행, 세션, My Links를 지우고, 그 User만 담고 있던 Short Link도 지운다(Remove와 같은 규칙). 그다음 어드민 키로 카카오 연결 끊기를 요청하고, 세션 쿠키를 만료시킨 뒤 `/`로 보낸다. 명세: `.scratch/privacy/spec.md`

**Blocked by:** None (can start immediately)

**Status:** ready-for-human

- [x] `Shortener::withdraw(kakao_id)`: 한 트랜잭션 안에서 User를 지우고(CASCADE로 세션과 My Links도 지워진다), 담은 User가 없어진 Short Link를 지운다. 없는 회원번호면 아무 일도 하지 않는다. 발급 번호는 줄지 않는다
- [x] `Kakao` 트레이트에 `unlink(kakao_id)`를 더한다. 실제 구현은 `KAKAO_ADMIN_KEY`로 `/v1/user/unlink`를 부르고, 가짜는 호출을 기록한다
- [x] `KAKAO_ADMIN_KEY`가 없으면 서버가 뜨지 않는다
- [x] 확인 화면에 지워지는 것, 남는 것, 백업에 최대 7일 남는다는 안내를 보여 준다. 로그인하지 않았으면 `/`로 302
- [x] POST는 unlink가 실패해도 탈퇴를 끝내고 로그를 남긴다. 쿠키를 만료시키고 `/`로 302
- [x] 경계 1 테스트: 공유된 Short Link는 남고 혼자 담은 Short Link는 404, 번호를 다시 쓰지 않음, 같은 회원번호로 두 번 탈퇴, 다시 로그인하면 빈 My Links, stats가 줄어듦
- [x] 경계 2 테스트: 세션 없으면 302이고 아무것도 지우지 않음, 탈퇴 후 예전 쿠키로 열면 로그인 화면, unlink 기록, unlink가 실패해도 탈퇴됨
- [x] AGENTS.md와 `docs/deploy/duse.md`에 `KAKAO_ADMIN_KEY`
- [ ] 배포한 뒤 테스트 계정으로 탈퇴하고, 카카오 계정 설정의 연결된 서비스 목록에서 빠졌는지 확인

## Comments

- 구현 완료(2026-12-03). `cargo test` 전체 통과(Shortener 42, 탈퇴 HTTP 4 포함), clippy, fmt, wasm 빌드 확인. 가짜 키로 `dx serve`를 띄우고 DB에 넣은 테스트 세션으로 헤더의 "회원 탈퇴" 링크, 확인 화면, 탈퇴 후 로그인 화면, 혼자 담은 Short Link 404, stats 감소를 직접 확인했다. 가짜 어드민 키라 카카오 연결 끊기는 실패 로그만 남기고 탈퇴는 끝났다(의도한 동작).
- `User`에 `kakao_id`를 더했다(탈퇴 라우트가 세션의 User로 카카오 연결을 끊으려고). SQLite는 지운 User의 `id`를 다시 쓸 수 있지만 세션과 My Links가 CASCADE로 함께 지워져 문제없다.
- 남은 일(사람): 서버 `.env`에 `KAKAO_ADMIN_KEY` 추가(`docs/deploy/duse.md`의 덧붙이기 명령), 배포, 테스트 계정으로 탈퇴 후 카카오 계정의 연결된 서비스에서 빠졌는지 확인. `scripts/deploy.sh`는 이 키가 없으면 배포를 멈춘다.
