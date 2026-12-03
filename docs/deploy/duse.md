# duse 서버 배포

short-url은 duse 서버(OCI 무료 범위의 ARM VM, 방송 프로젝트와 함께 씀)의 K3s에서 Pod 하나로 돈다(ADR 0005). 주소는 `https://s.duse.dev`이다. 저장소는 Pod 밖 서버 디스크에 둔 SQLite 파일이다(ADR 0004).

서버 공통 규칙(접속, 포트, Caddy, 비용, 비밀값 다루는 법)은 `AGENTS.md`의 "배포 서버"가 가리키는 문서를 따른다. 서버 주소와 비밀값은 이 저장소에 적지 않는다.

## 구성

| 항목 | 값 |
| --- | --- |
| 서버 폴더 | `/opt/short-url` (`k8s/`, `.env`, `data/`, `backups/`) |
| K3s | 네임스페이스 `short-url`, Deployment `short-url`(Pod 1개, `Recreate`), Secret `short-url-kakao` |
| 포트 | `hostNetwork`로 `127.0.0.1:8190`에만 연다. 밖에서는 Caddy의 `s.duse.dev` 블록으로만 닿는다. Service는 없다 |
| 저장소 | `/opt/short-url/data/short-url.db` (`hostPath`, Pod 안 `/data/short-url.db`) |
| 비밀값 | `/opt/short-url/.env`(권한 600)의 `KAKAO_REST_API_KEY`, `KAKAO_CLIENT_SECRET`, `KAKAO_ADMIN_KEY`. 배포 때마다 Secret으로 만든다 |
| 백업 | `short-url-backup.timer`가 매일 `/opt/short-url/backups/short-url-<날짜>.db`를 만들고 7일치만 남긴다 |
| 상태 확인 | `https://s.duse.dev/api/stats`, 홈 카드 `https://duse.dev` |

`deploy/` 폴더의 파일이 서버 파일의 원본이다. `deploy/k8s/`(kustomize)는 배포할 때마다 서버의 `/opt/short-url/k8s/`로 복사되고, 백업 systemd 파일은 처음 한 번 설정할 때 복사한다. kubectl은 Mac이 아니라 서버에서 `sudo k3s kubectl`로 돈다(Mac에 kubeconfig가 필요 없다).

## 배포

Mac에서 다음을 실행한다.

```bash
scripts/deploy.sh
```

스크립트는 `cargo test` → `docker build --platform linux/arm64` → 서버 확인(K3s, `.env`, `data/`) → `docker save | ssh duse sudo k3s ctr images import -` → `.env`로 Secret 생성 → `kubectl apply -k` → `rollout restart`·`rollout status` → `/api/stats` 응답 확인 순서로 진행하고, 어느 단계든 실패하면 멈춘다. git push로는 배포되지 않는다. Mac과 서버가 둘 다 arm64라 Mac에서 만든 이미지가 서버에서 그대로 돈다. 첫 빌드는 Rust와 wasm을 처음부터 컴파일해서 10분 이상 걸릴 수 있다.

필요한 것: Docker Desktop이 켜져 있을 것, `~/.ssh/config`에 서버 별칭 `duse`가 있을 것(다른 이름이면 `DUSE_SSH=<별칭> scripts/deploy.sh`), 서버에 K3s가 설치되어 있을 것(방송 프로젝트가 `--disable traefik`으로 설치한다).

## compose에서 옮긴 기록

2026-11-21까지는 `/opt/short-url/compose.yaml`(docker compose)로 돌았다. 그날 방송 프로젝트와 함께 K3s로 옮기고 서버에서 Docker를 지웠다. 데이터 폴더, `.env`, 백업 timer, Caddy 블록, 상태 카드의 `health_url`은 그대로 썼다. 옮기기 직전 백업은 `/opt/short-url/backups/short-url-before-k3s.db`에 있다(날짜 이름이 아니라서 7일 정리에 지워지지 않는다).

## 켜기·끄기·상태

```bash
ssh duse 'sudo k3s kubectl -n short-url scale deployment/short-url --replicas=1'   # 켜기
ssh duse 'sudo k3s kubectl -n short-url scale deployment/short-url --replicas=0'   # 끄기
ssh duse 'sudo k3s kubectl -n short-url get pods -o wide'                           # 상태
ssh duse 'sudo k3s kubectl -n short-url logs deploy/short-url --tail=100'           # 로그
```

replicas를 0으로 둔 채 `scripts/deploy.sh`를 돌려도 Deployment가 매니페스트대로 1로 돌아간다.

## 처음 한 번 설정

서버에서(`ssh duse`):

1. 폴더를 만든다: `sudo mkdir -p /opt/short-url/data /opt/short-url/backups && sudo chown -R ubuntu:ubuntu /opt/short-url`
2. 카카오 키를 넣는다. 사용자가 Mac 터미널에서 직접 실행한다(값이 화면, 대화, git에 남지 않는다).
   ```bash
   ssh -t duse 'umask 077; read -rsp "KAKAO_REST_API_KEY: " a; echo; read -rsp "KAKAO_CLIENT_SECRET: " b; echo; read -rsp "KAKAO_ADMIN_KEY: " c; echo; printf "KAKAO_REST_API_KEY=%s\nKAKAO_CLIENT_SECRET=%s\nKAKAO_ADMIN_KEY=%s\n" "$a" "$b" "$c" > /opt/short-url/.env'
   ```
   이미 `.env`가 있고 어드민 키만 더할 때는 이렇게 덧붙인다.
   ```bash
   ssh -t duse 'read -rsp "KAKAO_ADMIN_KEY: " c; echo; printf "KAKAO_ADMIN_KEY=%s\n" "$c" >> /opt/short-url/.env'
   ```
3. 백업을 켠다: `sudo apt install -y sqlite3`, `deploy/short-url-backup.{service,timer}`를 `/etc/systemd/system/`에 복사한 뒤 `sudo systemctl daemon-reload && sudo systemctl enable --now short-url-backup.timer`
4. Caddy에 블록을 더한다(먼저 Caddyfile을 백업): `s.duse.dev { reverse_proxy 127.0.0.1:8190 }`
5. 홈 카드에 등록한다: `/etc/duse/services.json`에 `id` `short-url`, `kind` `k8s`, `namespace` `short-url`, `health_url` `http://127.0.0.1:8190/api/stats`인 항목을 더한다.

Mac에서는 `scripts/deploy.sh`를 실행한다.

## 백업에서 되살리기

```bash
ssh duse 'set -e; k="sudo k3s kubectl -n short-url"; $k scale deployment/short-url --replicas=0; $k wait --for=delete pod -l app.kubernetes.io/name=short-url --timeout=60s; cd /opt/short-url; cp backups/short-url-<날짜>.db data/short-url.db; rm -f data/short-url.db-wal data/short-url.db-shm; $k scale deployment/short-url --replicas=1'
```

백업은 같은 VM 안에 있으므로 VM을 잃으면 함께 잃는다. 중요한 시점에는 Mac으로 받아 둔다: `scp duse:/opt/short-url/backups/short-url-<날짜>.db .`

## 카카오 로그인 설정

줄이기와 My Links는 카카오로 로그인해야 쓴다(ADR 0003). 서버는 `KAKAO_REST_API_KEY`, `KAKAO_CLIENT_SECRET`, `KAKAO_ADMIN_KEY` 가운데 하나라도 없으면 시작하지 않는다.

1. [카카오 디벨로퍼스](https://developers.kakao.com)에서 앱을 만든다.
2. **카카오 로그인**을 켠다(상태 ON).
3. **Redirect URI**에 두 주소를 등록한다. 끝에 `/`를 붙이지 않고 스킴까지 똑같이 쓴다.
   - `https://s.duse.dev/auth/kakao/callback`
   - `http://localhost:8080/auth/kakao/callback` (로컬 개발용)
4. **동의 항목**에서 닉네임(프로필 정보)을 켠다. 이메일, 프로필 사진은 받지 않는다.
5. **앱 키**에서 REST API 키를 복사해 `KAKAO_REST_API_KEY`로 쓴다.
6. REST API 키의 **클라이언트 시크릿** 코드를 만들고 활성화 상태를 **사용함**으로 둔 뒤 `KAKAO_CLIENT_SECRET`으로 쓴다. 이 값은 서버만 알아야 하므로 저장소나 채팅에 남기지 않는다.
7. **어드민 키**(앱 관리 페이지의 [앱] > [어드민 키], 대표 키)를 복사해 `KAKAO_ADMIN_KEY`로 쓴다. 회원 탈퇴할 때 카카오 토큰 없이 그 User의 연결을 끊는 데 쓴다(`/v1/user/unlink`). 모든 권한이 있는 키라 다른 두 값보다 더 조심해서 다룬다.
8. **연결 해제 웹훅**(연결 끊기 알림) URL에 `https://s.duse.dev/auth/kakao/unlink`를 등록한다. User가 카카오계정의 연결된 서비스 관리에서 연결을 끊거나 카카오계정을 탈퇴하면 카카오가 이 주소로 알리고, 서비스는 그 User를 탈퇴 처리한다. 카카오는 요청에 `Authorization: KakaoAK <대표 어드민 키>`를 붙이므로, 서버의 `KAKAO_ADMIN_KEY`가 대표 어드민 키여야 한다.

## 통계 API

로그인 없이 `GET https://s.duse.dev/api/stats`를 열면 `{"users": 한 번이라도 로그인한 User 수, "short_links": 지금 Follow되는 Short Link 수}`를 돌려준다.

## 로컬에서 이미지 확인

```bash
docker build -t short-url:local .
docker run --rm -p 10000:8080 -v "$PWD/.local-data:/data" -e BASE_URL=http://localhost:10000 -e DATABASE_URL=sqlite:///data/short-url.db -e KAKAO_REST_API_KEY -e KAKAO_CLIENT_SECRET -e KAKAO_ADMIN_KEY short-url:local
```

## 남은 결정

- 요청 속도 제한 등 남용 방지 (명세에서 배포 때 정하기로 미룬 항목)
