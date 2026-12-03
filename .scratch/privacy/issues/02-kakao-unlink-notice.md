# 02: 카카오 연결 끊기 알림 받기

**What to build:** User가 카카오 계정 설정에서 이 서비스와의 연결을 끊으면 카카오가 `/auth/kakao/unlink`로 알림을 보낸다. 알림의 `Authorization: KakaoAK <어드민 키>`가 우리 `KAKAO_ADMIN_KEY`와 같으면 그 `user_id`(회원번호)로 `withdraw`를 부르고 200을 돌려준다. 키가 다르거나 없으면 401을 돌려주고 아무것도 지우지 않는다. 그래야 카카오 쪽에서 떠난 User가 유령회원으로 남지 않는다. 명세: `.scratch/privacy/spec.md`

**Blocked by:** 01

**Status:** ready-for-human

- [x] 구현 전에 카카오 개발자 문서에서 알림의 메서드(GET/POST), 파라미터 이름(`app_id`, `user_id`, `referrer_type`), 헤더 형식을 확인하고 이 파일 Comments에 적는다
- [x] `/auth/kakao/unlink` 라우트(`build_router`): 헤더를 확인하고 `withdraw`를 부른다. 이미 지운 User면 200을 돌려주고 아무 일도 하지 않는다
- [x] 경계 2 테스트: 맞는 헤더면 200이고 User가 지워짐, 헤더가 없거나 틀리면 401이고 그대로, 없는 회원번호면 200
- [x] `docs/deploy/duse.md`에 카카오 디벨로퍼스의 연결 끊기 알림 URL(`https://s.duse.dev/auth/kakao/unlink`) 등록 방법을 적는다(서비스 주인이 직접 등록한다)
- [ ] 배포한 뒤 테스트 계정으로 로그인하고, 카카오 계정 설정에서 연결을 끊은 다음 `/api/stats`의 User 수가 줄었는지 확인

## Comments

- 카카오 문서 확인(2026-12-03, developers.kakao.com/docs/ko/kakaologin/callback#unlink "연결 해제 웹훅"):
  - 메서드는 GET(쿼리 파라미터) 또는 POST(폼 본문). 파라미터는 `app_id`, `user_id`(회원번호), `referrer_type`(`ACCOUNT_DELETE`, `FORCED_ACCOUNT_DELETE`, `UNLINK_FROM_ADMIN`, `UNLINK_FROM_APPS`, `INCOMPLETE_SIGN_UP`), 그룹앱이면 `group_user_token`.
  - 헤더는 `Authorization: KakaoAK ${PRIMARY_ADMIN_KEY}`(대표 어드민 키).
  - 3초 안에 200 OK로 답해야 하고, 사용자 정보가 없거나 오류가 나도 200으로 답하라고 한다. 재전송 정책은 찾지 못했다.
  - 서비스가 연결 끊기 API를 부른 경우에는 알림을 보내지 않는다.
- 구현 완료(2026-12-03). 키가 맞으면 저장소 오류나 잘못된 `user_id`에도 200을 돌려주고 로그를 남긴다. 키가 없거나 틀리거나 `KakaoAK ` 접두어가 없으면 401. 어드민 키는 길이가 같으면 끝까지 비교한다. `cargo test` 전체 통과(알림 HTTP 4, 키 비교 단위 1 포함).
- 남은 일(사람): 카카오 디벨로퍼스에 연결 해제 웹훅 URL 등록(`docs/deploy/duse.md` 8번), 서버 `.env`의 `KAKAO_ADMIN_KEY`를 대표 어드민 키로, 배포 후 테스트 계정으로 확인.
