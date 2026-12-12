> **한국어** · [English](README.en.md)
>
> **Muelle-sj**는 Muelle 기여자들이 만든
> [Muelle](https://github.com/crafter-station/Muelle)(MIT 라이선스)의
> 비공식 포크예요. 원본에서 요청된 기능
> [crafter-station/Muelle#194](https://github.com/crafter-station/Muelle/issues/194)인
> **디스플레이마다 다른 독 위치**(예: 한 모니터는 오른쪽, 다른 모니터는 왼쪽,
> 또 다른 모니터는 아래)와, 아래에 적은 여러 모니터 관련 기능을 더했어요.
> 나머지는 모두 원본 Muelle 그대로예요. 다른 문제는 원본 저장소에 알려주세요.
> 설치 없이 쓰는 실행 파일은 이 포크의
> [Releases](https://github.com/1awardjun/Muelle-sj/releases)에서 받을 수 있어요.
>
> - 설정 → 독 (Dock) → *독 표시 위치* → **모든 디스플레이**를 고른 다음,
>   **디스플레이별 위치**에서 디스플레이마다 위치를 고르세요. *위와 같게*로
>   둔 디스플레이는 공통 설정인 *화면 위치*를 따라요.
> - 자동 숨김과 스마트 숨김이 모든 디스플레이의 독에서 동작해요(원본
>   Muelle에서는 주 디스플레이의 독만 숨었어요). 각 독은 자기 디스플레이에서
>   창이 덮을 때 숨고, 자기 가장자리에 마우스를 대면 다시 나와요.
> - 상단바(메뉴 막대)를 디스플레이마다 켜고 끌 수 있어요: 설정 → 메뉴 막대 →
>   **디스플레이별 상단바**(*모든 디스플레이에 표시*가 켜져 있을 때).
>   `menuBarOffDisplays`에 저장돼요.
> - **트레이 아이콘 항상 모두 표시**(설정 → 메뉴 막대): 숨겨진 아이콘 메뉴에
>   들어가던 아이콘까지, 새로 생기는 아이콘도 모두 상단바에 보여줘요. 끄면 이
>   기능이 꺼냈던 아이콘만 다시 숨겨요. 또 Windows가 알려주는 아이콘 위치와
>   실제 작업 표시줄 버튼 위치가 어긋나서 상단바에 트레이 아이콘이 하나도
>   안 보이던 문제(일부 Windows 11 빌드)를 고쳤어요.
> - **상단바를 독과 합치기**(설정 → 메뉴 막대, `menuBarWithDock`): 독이 있는
>   디스플레이에서는 화면 위 상단바 대신, 독이 있는 화면 가장자리 전체에 띠가
>   생기고 상단바의 모든 항목이 거기에 나와요. 독은 그 띠 바로 안쪽에 놓여요.
>   동그라미 메뉴는 띠의 시작, 시계·와이파이·소리·배터리·입력 언어·트레이
>   아이콘·미디어 플레이어·AI 사용량·주변기기 배터리·시스템 모니터는 반대쪽
>   끝부터 놓여요. 독이 왼쪽·오른쪽에 있으면 세로로 쌓이고 시계는 짧게 보여요.
>   메뉴와 미디어·AI 사용량·소리 패널은 띠 옆, 독 바깥쪽(화면 가운데 쪽)에서
>   열려요. 띠는 독과 함께 보이고 숨어요.
> - 독 위치는 `%APPDATA%\Muelle\config.json`의 `dockPositionByDisplay`에
>   디스플레이 고유 식별값으로 저장돼서, 모니터 배치가 바뀌어도 그 모니터를
>   따라가요.
> - 이 포크에서는 자동 업데이트를 꺼뒀어요. 켜두면 Muelle의 업데이트 기능이
>   이 포크 위에 원본 Muelle을 설치해 버리기 때문이에요.

<div align="center">
  
<img width="50%" alt="Frame 1116606779" src="https://github.com/user-attachments/assets/8c715a53-a0df-4780-9dd4-09ce3ccd9043" />

### Windows 10·11용 가볍고 macOS 느낌의 독

  Muelle는 Windows 작업 표시줄을 원하는 대로 꾸밀 수 있는 독과, 선택해서 쓰는
  macOS 스타일 메뉴 막대로 바꿔줘요.

</div>

<img width="1500" height="436" alt="Frame 1116606780" src="https://github.com/user-attachments/assets/3c91b488-214d-453d-a8c2-a9e0dc7f245e" />

<img width="1000" height="259" alt="ezgif-6345057d171e16ef" src="https://github.com/user-attachments/assets/e5b2ce63-cec1-4d1d-8ef1-a4fa1c668c40" />

| Clawd 펫 | 최소화할 때 지니 효과 |
| :---: | :---: |
| ![독과 메뉴 막대의 마스코트 GIF](https://github.com/user-attachments/assets/580b235e-6141-493a-a333-8f2b96f3acca) | ![창이 지니 효과로 독에 최소화되는 GIF](https://github.com/user-attachments/assets/878503a8-7286-445d-826b-41c18da013bc) |
| **사용량 미리 보기** | **사용량 자세히** |
| ![독과 메뉴 막대가 자동으로 숨었다 나타나는 GIF](https://github.com/user-attachments/assets/60a8f7c0-20fc-429b-977f-d5b4b7d97d88) | ![사용량 자세히 보기 GIF](https://github.com/user-attachments/assets/fbf21cf6-c1c0-4173-9d68-ae883f0d2a45) |

## 기능

- 유리 느낌의 독, 마우스 위치에 따라 부드럽게 커지는 아이콘.
- 설정 → 독 (Dock) → *화면 위치*에서 독을 둘 가장자리를 골라요: 왼쪽, 아래,
  오른쪽. 기본값은 아래예요.
- 설정 → 독 (Dock) → *표시할 앱*에서 모든 디스플레이의 실행 중인 앱을 보일지,
  이 디스플레이의 앱만 보일지 골라요. 고정한 앱은 모든 독에 있어요.
- 앱 실행, 고정, 순서 바꾸기, 관리. 최근 앱과 열린 창도 포함돼요.
- 고정한 앱을 독 아이콘 하나로 묶을 수 있어요: 앱을 다른 앱 위에 놓으면
  그룹이 되고, 그룹을 누르면 앱들이 펼쳐지며, 펼친 곳에서 하나를 끌어내면
  다시 빠져요.
- 실행 중인 앱에 마우스를 올리면 창 제목이 붙은 실시간 미리 보기가 떠요
  (설정 → 창에서 모든 앱, 창이 여러 개인 앱만, 또는 끄기를 골라요). 미리 보기에
  마우스를 올리면 그 창을 활성화하지 않고 원래 크기로 볼 수 있고, 누르면 그
  창으로 넘어가요. 미리 보기 위에서 스크롤하면 창을 더 볼 수 있고, Esc로 닫아요.
- 최소화한 창은 지니 효과와 함께 앱 아이콘 속으로 접혀요. 설정 → 창 →
  *최소화된 창 표시*를 켜면 대신 독 오른쪽에 실시간 썸네일로 남아요.
- 맨 앞에 있는 앱을 누르면 Windows 작업 표시줄처럼 최소화돼요.
- 앱을 오른쪽 클릭하면 Windows 작업 표시줄처럼 아이콘이 붙은 점프 목록이
  떠요: 고정 항목과 최근 항목, 앱이 정한 분류와 작업.
- 파일을 앱, 다운로드, 휴지통으로 끌어다 놓을 수 있어요.
- 독 끝 날씨 옆에 시계를 둘 수 있어요: 지역 형식에 맞춘 시각과 짧은 날짜.
  설정 → 독 (Dock)에서 켜고, 독을 따라 끌어서 날씨 앞이나 뒤에 둬요.
- 독 오른쪽의 바로 가기 폴더: Windows 10 작업 표시줄 도구 모음처럼, 내용이
  메뉴로 열리고 안의 폴더마다 하위 메뉴가 생겨요.
- 독과 메뉴 막대 표시 방식: 항상 표시, 자동 숨김, 스마트 숨김(앞에 있는
  창이 그 밑까지 닿을 때만 숨김).
- 화면 모양: Windows를 따르거나 밝게, 어둡게, 반투명 유리, 투명, Liquid Glass
  중에서 고르고, 배경 화면 갤러리와 자동 변경도 있어요. 미리 보기는 함께
  들어 있고, 원본은 한 번만 내려받으며 바꾸는 건 Windows가 오프라인으로 해요.
- 메뉴 막대에 시스템 모니터를 띄울 수 있어요: CPU, 메모리, 네트워크 속도.
- Alt+Space나 메뉴 막대의 검색 버튼으로 여는 검색 창: 앱, Windows 설정,
  파일 이름과 내용(Windows 검색 색인 사용), 계산기, 웹·키워드 검색, 오프라인
  사전. 칩이나 Ctrl+1~Ctrl+4로 결과를 한 종류로 좁혀요. 독의 테마와 언어를
  따르고, 설정 → 검색에서 설정하거나 끌 수 있어요. 사전은 영어만 되고
  [WordNet 3.1](https://wordnet.princeton.edu/) 사전이 필요해요: 이 저장소를
  받은 폴더에서 `scripts\Get-Dictionary.ps1`을 한 번 실행하세요.
- 음악 막대는 기본 오디오 출력의 최근 음량을 따라 움직여요. 소리를 녹음하지
  않고, 일시 정지·숨김·음소거 중에는 측정하지 않아요.
- 의미 있는 순간에 나오는 픽셀 아트 마스코트: AI 요금제, 배터리, 네트워크,
  휴지통, 하루 인사. 기본은 산타이고, Claude의 게, 고양이, 여우, 카피바라,
  모찌, 소녀도 고를 수 있어요. 고른 건 저장되고, 휴식 알림은 기본으로 꺼져
  있어요.
- 연결된 호환 마우스와 헤드셋의 배터리 잔량을 볼 수 있어요. 설정 → 메뉴 막대
  → *주변기기 배터리*를 켜세요. 기본은 꺼져 있어요.
- 맨 앞 앱 이름, 시계, 네트워크, 음량, 배터리, 입력 언어, 사용 중인 마이크·
  카메라, 숨겨진 트레이 아이콘, 그리고 Windows 작업 표시줄에서 켜둔 경우 검색과
  작업 보기 버튼이 있는 상단 메뉴 막대. 위젯 버튼은 기본으로 꺼져 있고 설정에서
  켤 수 있어요. 디스플레이가 여러 개면 디스플레이마다 메뉴 막대가 떠요(이
  포크에서는 디스플레이별로 끌 수 있어요). 고정된 트레이 아이콘은 Windows가
  저장해둔 이미지를 써서 실시간 애니메이션이나 말하기·음소거 상태가 안 보일 수
  있고, 숨겨진 아이콘 창은 Windows 기본 그대로예요.
- 앱 이름 앞의 빈 동그라미를 누르면 macOS의 Apple 메뉴 같은 메뉴가 열려요:
  이 PC 정보, 설정, 최근 앱, 강제 종료, 절전, 다시 시작, 시스템 종료, 잠금,
  로그아웃. 작업을 잃을 수 있는 건 먼저 물어봐요. 메뉴가 튀어나오면서 동그라미가
  채워져요. Windows 로고나 직접 고른 그림으로 바꿀 수 있어요: PNG(투명 배경이
  가장 좋음), ICO, JPG, BMP, 정사각형 32~1024픽셀, 1MB 이하. 설정 → 메뉴 막대에서
  끄거나, 메뉴나 움직임만 끌 수 있어요.
- 메뉴 막대의 둥근 섬에 Claude Code, Codex, OpenCode Go, Z.ai GLM Coding Plan,
  Gemini CLI, Antigravity의 사용 한도가 떠요. Z.ai는 5시간·주간 한도를,
  Gemini는 가능하면 Pro와 Flash 할당량을 따로 보여줘요.
  Claude는 Claude Code 로그인을 쓰고, 계정과 조직이 확인되고 저장된 할당량이
  20분 이내일 때만 Desktop 앱의 로컬 정보를 대신 써요. 웹에서만 로그인한 건
  읽지 않아요.
- 바로 반영되는 별도 설정 앱, 지니 효과 애니메이션 조절. 한국어, 영어,
  스페인어, 프랑스어, 중국어 간체, 힌디어, 아랍어, 벵골어, 포르투갈어,
  러시아어를 지원하고, 언어를 고르거나 Windows를 자동으로 따를 수 있어요.

지니 효과는 **기본으로 켜져 있고** 설정 → 창에서 끌 수 있어요. 켜져 있는
동안 Muelle는 최소화 애니메이션을 위해 추적하는 창의 Windows 창 전환 효과를
잠시 끄고, Muelle가 끝나면 되돌려요.

## 설치 (Muelle-sj)

[Releases](https://github.com/1awardjun/Muelle-sj/releases)에서
`Muelle-sj-…-windows-x64.zip`을 받으세요(Windows 10 1903 이상 또는
Windows 11, 64비트).

1. 아무 폴더에나 압축을 풀고 `muelle.exe`, `muelle-settings.exe`,
   `WebView2Loader.dll` 세 파일을 같은 폴더에 두세요.
2. 작업 표시줄을 대신하는 다른 독(원본 Muelle, Seelen UI 등)은 먼저 끄고
   `muelle.exe`를 실행하세요.
3. 코드 서명이 없어서 처음 실행할 때 Windows SmartScreen이 경고할 수 있어요.
   **추가 정보 → 실행**을 고르면 돼요.
4. 끄고 작업 표시줄을 되돌리려면: `muelle.exe --quit`

원본 Muelle 설치 파일은 [원본 Releases](https://github.com/crafter-station/Muelle/releases)에
있어요. 그건 원본을 설치하고, 이 포크의 기능은 들어 있지 않아요.

## Windows에서 직접 실행해 보기

### 준비물

- Windows 10(1903 이상) 또는 Windows 11. Windows 10에서는 Windows 투명 효과가
  켜져 있으면 시스템 배경 흐림을 쓰고, 꺼져 있으면 단색 패널을 써요.
- Rust와 MSVC 툴체인, Visual Studio C++ 빌드 도구
- Node.js와 pnpm

### 독 실행

저장소 최상위 폴더에서:

```powershell
cargo run -p muelle
```

독이 실행되는 동안 작업 표시줄은 숨겨져요. 터미널에서 **Ctrl+C**를 누르면
끝나고, 작업 표시줄은 자동으로 돌아와요. 직접 되돌려야 하면:

```powershell
cargo run -p muelle -- --restore
```

### 설정 앱 실행

독을 켜둔 채로 터미널을 하나 더 열고:

```powershell
cd apps\settings
pnpm install
pnpm tauri dev
```

설정 창이 열려요. 화면 쪽 코드를 고치면 바로 반영되고, Rust 쪽을 고치면
`tauri dev`를 다시 시작하세요. 설정을 바꾸면 실행 중인 독에 바로 적용돼요.

## 빌드와 테스트

기여 조건과 PR에 붙일 증거는 [CONTRIBUTING.md](CONTRIBUTING.md)를 보세요.

저장소 최상위 폴더에서:

```powershell
cargo fmt --all -- --check
cargo test --workspace --locked
```

설정 앱 화면 빌드:

```powershell
cd apps\settings
pnpm build
```

## 폴더 구성

| 경로 | 용도 |
|---|---|
| `apps/dock` | Windows 독 본체 |
| `apps/settings` | Tauri 설정 앱 |
| `crates/muelle-core` | 플랫폼과 무관한 배치·애니메이션 로직 |
| `crates/muelle-shell` | Windows 셸 연동 |
| `crates/muelle-config` | 공용 설정과 저장 |
| `crates/muelle-search` | 독이 별도 프로세스로 띄우는 검색 창 |
| `muelle` | Astro 웹사이트 |

## 개인 정보

Muelle는 데이터를 모으지 않고, 원격 측정도 없으며, 프로젝트로 아무것도
보내지 않아요. 네트워크를 쓰는 기능은 모두 선택 사항이에요:

- **업데이트:** 원본 Muelle는 GitHub Releases에서 새 버전을 확인하고 설치해요.
  **이 포크에서는 꺼져 있어서** 업데이트 확인을 하지 않아요.
- **AI 서비스 사용량:** 지원하는 프로그램이 실행 중이면, Muelle는 그 프로그램의
  기존 로컬 로그인 정보를 읽어서, 화면에 보이는 동안 5분마다 또는 새로고침을
  누를 때 해당 서비스에 요금제 한도를 물어봐요. Gemini CLI와 Antigravity는
  가능하면 Pro와 Flash 할당량을 따로 보여주고, Antigravity는 로컬 서비스로
  조회해요. 인증 정보는 메모리에만 있고 Muelle가 저장하지 않아요.
  Claude Desktop 대체 방식은 로컬 계정 정보와 저장된 할당량 기록만 읽어요.
  Desktop 인증 정보를 풀거나 HTTP 요청을 더 하지 않아요. 없거나, 애매하거나,
  오래된 기록은 표시하지 않아요.
  Z.ai Coding Plan은 OpenCode의 로컬 `auth.json`이나 `ZAI_API_KEY` /
  `ZHIPU_API_KEY`에서 키를 읽어 Z.ai 할당량 서비스로 보내요. 사용량 조회는
  설정 → 메뉴 막대 → *AI 사용량*에서 꺼요.

- **날씨:** 켜면 Windows의 대략적인 좌표를 Open-Meteo로 보내 예보를 받아
  저장해둬요(보이는 동안 30분마다, 절전 모드에서는 60분마다). 설정 앱은
  Windows 위치 권한을 받은 뒤 BigDataCloud로 현재 기기의 도시 이름을 찾고,
  같은 대략 좌표에 그 이름을 저장해둬요. IP로 위치를 추측하지 않아요.
  BigDataCloud는 익명의 위치·IP 쌍을 위치 데이터 개선에 쓸 수 있어요. 도시를
  직접 검색할 때만 Open-Meteo를 써요. 날씨를 끄면 이 요청들도 멈춰요.

날씨 데이터: [Open-Meteo](https://open-meteo.com/) · 위치 검색:
Open-Meteo를 통한 [GeoNames](https://www.geonames.org/) ·
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
기온은 반올림하고, 시간별 값은 묶어서 보여줘요.
자동 도시 이름: [BigDataCloud](https://www.bigdatacloud.com/docs/free-api/free-reverse-geocode-to-city-api).

검색은 PC 안에서만 해요: 입력한 내용은 어디에도 보내지 않고, 웹 검색은 그
결과를 골랐을 때만 브라우저를 열어요. 검색에서 연 항목은 순위를 높이려고
`%APPDATA%\Muelle\search-history.tsv`에 기억해두고, 설정 → 검색에서 끄거나
지울 수 있어요.

자세히: [muelle.crafter.run/privacy](https://muelle.crafter.run/privacy)

## 라이선스

MIT. 원본 저작권은 Muelle 기여자들에게 있어요([LICENSE](LICENSE)).
