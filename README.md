# 심플녹음 (Simple Recorder)

마이크 소리를 압축하지 않고 WAV 로 저장하는 윈도용 녹음기입니다. 광고도, 계정도, 편집 기능도 없습니다.

- 녹음하기 전부터 소리 크기가 막대로 보이고, 너무 크거나 작으면 글로 알려 줍니다. 너무 컸던 횟수는 저장한 뒤에도 알려 줍니다.
- 녹음하다 멈추고 계속할 수 있습니다. 모두 한 파일에 들어갑니다.
- 녹음하는 동안 파일에 바로 씁니다. 도중에 프로그램이 꺼져도 마지막 1초쯤만 빼고 남습니다.
- 마이크가 빠지면 그때까지의 소리를 저장하고, 몇 분까지 저장했는지 소리와 함께 알려 줍니다. 다시 꽂으면 저절로 잡습니다.
- 녹음한 파일을 목록에서 바로 다시 듣고, 이름을 바꾸고, 지울 수 있습니다.
- 윈도 화면 언어가 한국어면 한국어로, 아니면 영어로 나옵니다. ⋯ 메뉴에서 직접 고를 수도 있습니다.

## 받기

[가장 새 버전 받기](https://github.com/chokr0078/simple-recorder/releases/latest)

**English** — Simple Recorder saves your microphone to an uncompressed WAV file on Windows. It shows the level before you start, lets you pause and resume into the same file, play recordings back, rename or delete them from the list, and writes to disk as it records, so a crash costs you about a second. No ads, no account. The program is in English unless Windows is in Korean.

## 쓰는 법

설치는 없습니다. 압축을 풀어 원하는 곳에 두고 `SimpleRecorder.exe` 를 실행하세요.

| 하는 일 | 방법 |
|---|---|
| 녹음 | 「녹음」 단추, 스페이스, R |
| 일시 멈춤·계속 | 같은 단추, 스페이스, R |
| 끝내고 저장 | 「끝내고 저장」 단추, Ctrl+S. 일시 멈춤 때는 Enter 나 S 로도 됩니다. 창을 닫아도 저장합니다 |
| 마이크 고르기 | 맨 위의 마이크 이름을 누르기. 고르지 않으면 윈도의 기본 마이크를 씁니다 |
| 다시 듣기 | 목록에서 파일을 누르기. 스페이스나 왼쪽 그림으로 멈추고 계속 듣습니다. Esc 로 끝냅니다 |
| 듣는 위치 옮기기 | 듣고 있는 파일의 막대에서 원하는 곳을 누르기. ← 와 → 는 5초씩 옮깁니다 |
| 이름 바꾸기 | 파일 위에서 F2, 또는 오른쪽 클릭해 「이름 바꾸기」. Enter 로 마치고 Esc 로 그만둡니다 |
| 지우기 | 목록의 휴지통 그림을 누르거나, 파일을 오른쪽 클릭해 「휴지통으로 보내기…」. 지우기 전에 묻습니다 |
| 파일 찾기 | 목록의 파일을 오른쪽 클릭해 「폴더에서 보기」 |
| 저장할 폴더 바꾸기 | ⋯ 메뉴의 「저장할 폴더 바꾸기…」 |
| 스테레오로 녹음 | ⋯ 메뉴. 처음에는 모노입니다. 목소리는 모노로 충분합니다 |
| 항상 위에 보이기 | ⋯ 메뉴. 다른 창의 대본을 읽으며 녹음할 때 편합니다 |

처음에는 「음악」 폴더의 「심플녹음」 폴더에 `녹음 2026-01-02 09-30-00.wav` 처럼 날짜와 시각으로 저장합니다. 이미 있는 파일을 덮어쓰지 않습니다.

지운 파일은 윈도 휴지통에서 되살릴 수 있습니다. 파일이 휴지통에 들어가지 않을 만큼 크면 윈도가 「영구적으로 삭제」할지 한 번 더 묻습니다. 「예」를 누르면 되살릴 수 없습니다. 녹음하는 동안에는 지우지 못합니다.

## 소리

- 24비트 WAV 로 저장합니다. 1초의 표본 수(48kHz 등)는 윈도에서 그 마이크에 정해 둔 값을 그대로 따릅니다.
- 마이크에서 온 소리를 그대로 저장합니다. 윈도 11은 마이크 소리에 통화용 잡음 제거를 걸어 두는 일이 있는데, 심플녹음은 이것을 거치지 않습니다. 말끝이 잘리거나 쉬는 곳이 갑자기 조용해지는 일을 막으려는 것입니다.
- 주변이 시끄러워 잡음 제거를 쓰고 싶으면 ⋯ 메뉴의 「윈도의 잡음 제거 쓰기」를 켜세요. 마이크 안에 든 보정은 그 마이크에서 꺼야 합니다.
- 48kHz 모노로 한 시간이면 약 520MB 입니다. 파일 하나가 4GB 에 이르면 빠지는 소리 없이 새 파일로 넘어갑니다.
- 평소처럼 말할 때 막대가 초록의 오른쪽 끝에 오면 알맞습니다. 빨강까지 가면 소리가 찌그러질 수 있습니다.

## 마이크를 쓰는 때

창이 떠 있는 동안에는 녹음하지 않아도 소리 크기를 보이려고 마이크를 열어 둡니다. 그래서 작업 표시줄에 윈도의 마이크 표시가 나옵니다. 이 소리는 크기만 재고 저장하지 않습니다. 창을 내려 두면 마이크를 닫고, 녹음하는 중이면 계속 녹음합니다.

녹음한 소리는 이 컴퓨터에만 저장하며, 어디에도 보내지 않습니다.

기억하는 것은 고른 마이크, 저장할 폴더, 스테레오와 항상 위, 잡음 제거, 창의 위치와 크기, 고른 언어, 새 버전 확인에 쓰는 것뿐입니다. 같은 폴더의 `설정.txt` 에 적히고, 지우면 처음 상태로 돌아갑니다.

## 정보와 새 버전

⋯ 메뉴의 「정보…」에 버전과 라이선스가 나옵니다. 하루에 한 번 깃허브에 접속해 새 버전이 있는지 봅니다. 보내는 정보는 프로그램 이름뿐이고, 「정보」에서 끌 수 있습니다. 새 버전은 알리기만 하며, 「받아서 바꾸기」를 누를 때만 받습니다.

## 백신이 경고할 때

1.1.0 판의 파일을 여러 백신으로 검사하는 [VirusTotal](https://www.virustotal.com)에 올린 결과입니다(2027년 1월 1일 확인).

`SimpleRecorder.exe`는 백신 70곳 가운데 **69곳이 정상으로 판단했고, Microsoft 한 곳만 경고했습니다.**

**이런 경고는 잘못된 것(오탐)입니다.** 바이러스나 정보를 빼내는 기능은 없습니다.

- **Microsoft**의 경고 이름은 `Trojan:Win32/Wacatac.B!ml`입니다. `ml`은 기계 학습(machine learning)을 뜻합니다. 파일의 특징만 보고 짐작한 결과라는 표시입니다.
- 윈도 11에 든 Microsoft Defender로 직접 검사했을 때는 걸리지 않았습니다. 그래도 컴퓨터에 따라 윈도가 받는 것을 막을 수 있습니다.
- 개인이 만든 새 프로그램이라 받은 사람이 적고, 만든 곳을 증명하는 유료 전자 서명이 없습니다. 짐작으로 검사하는 백신은 이런 파일을 의심하곤 합니다.
- 소스 코드를 모두 공개하니 무엇을 하는 프로그램인지 누구나 확인할 수 있습니다.
- 이 저장소의 [Releases](https://github.com/chokr0078/simple-recorder/releases) 와 [연장통(= 툴박스)](https://tools.chokyoungrae.com/)에서 받은 파일에만 해당하는 말입니다. 다른 곳에서 받았다면 지우고 다시 받으세요. 백신은 끄지 마세요.

**Antivirus warnings** — Results for version 1.1.0 on [VirusTotal](https://www.virustotal.com), checked on January 1, 2027. `SimpleRecorder.exe`: **69 of 70 engines found nothing. Only Microsoft gave a warning.** **Such a warning is a false alarm.** The program contains no virus and nothing that steals your information. **Microsoft** reported `Trojan:Win32/Wacatac.B!ml`. The `ml` stands for machine learning. It means the result is a guess based on what the file looks like. Microsoft Defender in Windows 11 found nothing when I scanned the file with it. Even so, Windows may block the download on some computers. It is a new program by one person, so few people have downloaded it, and it has no paid digital signature to prove who made it. Engines that rely on guesses often suspect such files. All of the source code is public, so anyone can check what the program does. This applies only to files from this repository's Releases page or the Toolbox (= Yeonjangtong) site. Please keep your antivirus on.

## 만들기

Rust 와 윈도 SDK 가 있으면 `python -X utf8 tools/build.py` 로 빌드합니다. 창 시험은 `python -X utf8 tests/window_check.py <빈 폴더>` 입니다.

## 라이선스

MIT. 만든 사람은 Cho Kyoung Rae 입니다. 함께 든 부품의 라이선스는 `THIRD-PARTY.txt` 에 있습니다.
