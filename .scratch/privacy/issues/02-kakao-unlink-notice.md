# 02: 카카오 연결 끊기 알림 받기

**What to build:** User가 카카오 계정 설정에서 이 서비스와의 연결을 끊으면 카카오가 `/auth/kakao/unlink`로 알림을 보낸다. 알림의 `Authorization: KakaoAK <어드민 키>`가 우리 `KAKAO_ADMIN_KEY`와 같으면 그 `user_id`(회원번호)로 `withdraw`를 부르고 200을 돌려준다. 키가 다르거나 없으면 401을 돌려주고 아무것도 지우지 않는다. 그래야 카카오 쪽에서 떠난 User가 유령회원으로 남지 않는다. 명세: `.scratch/privacy/spec.md`

**Blocked by:** 01

**Status:** ready-for-agent

- [ ] 구현 전에 카카오 개발자 문서에서 알림의 메서드(GET/POST), 파라미터 이름(`app_id`, `user_id`, `referrer_type`), 헤더 형식을 확인하고 이 파일 Comments에 적는다
- [ ] `/auth/kakao/unlink` 라우트(`build_router`): 헤더를 확인하고 `withdraw`를 부른다. 이미 지운 User면 200을 돌려주고 아무 일도 하지 않는다
- [ ] 경계 2 테스트: 맞는 헤더면 200이고 User가 지워짐, 헤더가 없거나 틀리면 401이고 그대로, 없는 회원번호면 200
- [ ] `docs/deploy/duse.md`에 카카오 디벨로퍼스의 연결 끊기 알림 URL(`https://s.duse.dev/auth/kakao/unlink`) 등록 방법을 적는다(서비스 주인이 직접 등록한다)
- [ ] 배포한 뒤 테스트 계정으로 로그인하고, 카카오 계정 설정에서 연결을 끊은 다음 `/api/stats`의 User 수가 줄었는지 확인

## Comments
