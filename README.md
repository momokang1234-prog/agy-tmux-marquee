# AGY Tmux Marquee 🚀

**AGY Tmux Marquee**는 tmux 창(Pane) 아래에 고해상도 TUI(Text User Interface) 전광판을 동적으로 렌더링해주는 플러그인입니다. 
Rust의 강력한 성능과 `crossterm`을 활용하여 깜빡임 없는 매끄러운 텍스트 흐름을 제공하며, Node.js 매니저를 통해 tmux의 복잡한 레이아웃 구조 속에서도 각 전광판이 부모 창의 위치와 크기를 똑똑하게 추적합니다.

---

## 💡 핵심 기능 (Features)

1. **독립된 Pane 기반 렌더링**
   - 테두리(pane-border-status) 기능에 의존하지 않고, tmux의 온전한 1줄짜리 독립 창(Pane)을 생성하여 그 안에 렌더링합니다.
   - 배경색과 글자색이 완전히 분리된 아름다운 커스텀 UI를 그릴 수 있습니다.

2. **자동 레이아웃 복원기 (Auto-Layout Fixer)**
   - tmux의 `split-window`로 인해 창 레이아웃이 복잡해져도, 전광판 프로그램(Rust) 스스로 1.5초마다 자신의 위치를 검사합니다.
   - 만약 자신이 엉뚱한 부모 아래에 묶여있거나 너비가 틀어졌다면, 내부적으로 `tmux move-pane`과 `tmux resize-pane`을 호출하여 **부모 창 바로 밑으로 순간이동(Auto-snapping)**합니다.

3. **스마트 텍스트 대비 및 그라데이션**
   - Oh My Posh의 노드(Node) 스타일 디자인을 차용했습니다.
   - 텍스트 덩어리가 1.5초 간격으로 점프하듯 이동하여, 터미널 렌더링의 고질적인 문제인 '빠른 스크롤 시 화면 깜빡임'을 원천 차단했습니다.
   - 배경색의 명도를 계산하여(Luminance check), 밝은색 배경에서는 자동으로 글자색을 검정색으로 반전시켜 최적의 가독성을 유지합니다.

---

## ⚙️ 작동 흐름 (Architecture Flow)

이 시스템은 크게 **Node.js 매니저**와 **Rust 렌더러** 두 축으로 나뉩니다.

```mermaid
graph TD;
    A[Agent Action / User Trigger] -->|Call| B(Node.js: tmux_manager.cjs);
    B -->|Check Tmux Layout| C{Is Marquee Running?};
    C -- No --> D[Spawn `tmux split-window -l 1 -v`];
    D --> E[Launch Rust Binary];
    C -- Yes --> F[Update JSON State File];
    E --> G[Rust Daemon Loop];
    F --> G;
    G -->|Every 1.5s| H{Am I strictly below my Parent?};
    H -- No --> I[Execute `tmux move-pane -v`];
    I --> J[Render Marquee to stdout];
    H -- Yes --> J;
```

1. **상태 업데이트 (Node.js)**: 에이전트나 사용자가 이벤트를 발생시키면, Node.js 스크립트가 `/tmp/tmux_agy_[pane_id].json` 형태의 상태 파일을 생성하거나 갱신합니다.
2. **프로세스 유지 (Node.js)**: 해당 tmux Pane에 연결된 Rust 데몬이 살아있는지 확인하고, 없다면 맨 밑에 1줄짜리 창을 쪼개어(split-window) Rust 데몬을 실행합니다.
3. **상태 모니터링 (Rust)**: Rust 데몬은 0.1초 단위로 루프를 돌며 상태 파일의 수정 시간을 감시하고, 변경 시 즉각 텍스트를 업데이트합니다.
4. **레이아웃 자가 치유 (Rust)**: Rust 데몬은 `tmux list-panes`를 호출해 부모 창의 `[X 좌표, Y 좌표, 너비]`를 가져옵니다. 자신이 부모 창 바로 밑에 있지 않다면 스스로 tmux 명령어를 실행해 레이아웃을 교정합니다.

---

## ⚠️ 한계점 (Limitations)

이 시스템은 tmux의 태생적인 한계를 우회하기 위해 극한의 꼼수(Auto-Fixer)를 사용했습니다. 따라서 다음과 같은 제약사항이 존재합니다.

1. **초기 분할 시 찰나의 깜빡임**
   - tmux에서 창을 좌우(`-h`)로 분할하면, 구조상 하단에 있던 전광판이 일시적으로 양쪽 창 모두를 덮는 넓은 형태가 됩니다. 
   - 1.5초 뒤 Rust 데몬이 이를 감지하고 위치를 복구하기 전까지 아주 찰나의 시간 동안 레이아웃이 틀어져 보일 수 있습니다.

2. **최소 창 높이 제한**
   - tmux는 창이 일정 높이 이하로 작아지면 더 이상 창을 분할(`split-window`)할 수 없거나 `move-pane`을 거부합니다. 부모 창의 세로 크기가 너무 작을 경우 레이아웃 복원기가 동작하지 않을 수 있습니다.

3. **외부 플러그인과의 충돌 가능성**
   - `tmux-layout-auto-fix` 같은 다른 tmux 레이아웃 관리 플러그인과 동시에 사용할 경우, 서로 레이아웃을 수정하려고 핑퐁을 치는 무한 루프가 발생할 여지가 있습니다.

---

## 🛠️ 설치 및 사용법 (Usage)

### 1. Rust 렌더러 빌드
```bash
cd agy-marquee
cargo build --release
```

### 2. Node.js 연동 스크립트 실행
특정 tmux Pane 내부에서 아래 명령어를 실행하여 전광판을 초기화하거나 업데이트할 수 있습니다.
```bash
# 초기화
node tmux_manager.cjs init

# 텍스트 흐름 업데이트
node tmux_manager.cjs update <conversationId>
```
