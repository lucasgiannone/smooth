# Visão de janelas: plano de construção

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `Alt+Tab` segurado e o canto superior esquerdo abrem uma tela do Smooth em que as janelas saem do lugar real, encolhem sobre o papel de parede e voltam ao escolher.

**Architecture:** O painel `What::Switcher` passa a ocupar o monitor inteiro, sem vidro. Uma camada nova (`Cover`) pinta o papel de parede no fundo da janela `show`, e `Thumbs` ganha animação própria no DirectComposition, com molas interrompíveis. As janelas reais nunca são movidas. O canto é uma regra pura alimentada por raw input, que só fica ligado enquanto o ponteiro está no canto.

**Tech Stack:** Rust, `windows` crate (DWM, DirectComposition, Windows.UI.Composition, raw input). Sem dependência nova.

**Spec:** `docs/superpowers/specs/2026-12-26-visao-de-janelas-design.md`

## Global Constraints

- Nenhuma janela real muda de lugar, tamanho ou visibilidade; só `activate` e `close`, a pedido.
- `Win+Tab` continua com o Windows: `keys.rs` não trata `Win+Tab`.
- Toque rápido de `Alt+Tab` troca direto; a espera de 90 ms fica.
- Sem piscar, sem sombra, sem azul, sem ondas no canto, sem ultrapassar o alvo (amortecimento 1.0).
- Padrões: canto ligado, força normal, tamanho normal, espaçamento normal, fundo 30%, velocidade normal.
- Todo texto em `tr("...")` entra em `crates/core/src/pl.txt`. Comentários do código em inglês, como no resto.
- `SMOOTH_TEST=1` (`run.hands_off`) não toma foco nem reage ao canto.
- Não tocar em `.github/workflows`. Commits terminam com `Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>`.
- Verificação de cada tarefa, abaixo chamada de **conferência completa**: `cargo test --workspace` com 0 falhas e `cargo clippy --workspace --all-targets -- -Dwarnings` limpo (antes: `export PATH="$HOME/.cargo/bin:$PATH"`).

## Review Focus

1. Alt solto no meio da abertura: inverte de onde está, sem salto (Tarefa 1).
2. A janela escolhida, ou outra, some durante a tela ou a volta: as demais seguem, nada trava (Tarefa 5).
3. Nenhuma janela aberta: o canto mostra "No windows" e fecha normalmente (Tarefa 8).
4. Papel de parede ausente ou ilegível: fundo liso, nunca transparente (Tarefa 3).
5. Janela muito larga, muito alta ou 40 janelas: tudo cabe e nada se sobrepõe (Tarefa 2).

## Arquivos

| Arquivo | Papel |
|---|---|
| `crates/compose/src/thumbs.rs` | miniaturas que voam e invertem |
| `crates/compose/examples/flight.rs` (novo) | medição de fluidez |
| `crates/compose/src/cover.rs` (novo) | papel de parede e escurecimento |
| `crates/core/src/config.rs` | seção `overview` |
| `crates/core/src/corner.rs` (novo) | regra do empurrão, sem sistema operacional |
| `crates/platform/src/wins.rs` | `frame`, `blocked` |
| `crates/platform/src/wallpaper.rs` | `sharp` |
| `crates/shell/src/views/switcher.rs` | arranjo em linhas e desenho |
| `crates/shell/src/overlay.rs`, `surface.rs` | ligar cobertura, voo e superfície |
| `crates/shell/src/input.rs`, `app.rs`, `win.rs`, `state.rs`, `jobs.rs` | abrir, escolher, fechar, canto |
| `crates/shell/src/views/settings.rs`, `crates/core/src/pl.txt` | opções e textos |

---

## Etapa 1: medir

### Task 1: Miniaturas que voam, e a medição

**Files:** Modify `crates/compose/src/thumbs.rs`, `crates/platform/src/wins.rs`; Create `crates/compose/examples/flight.rs`

**Interfaces — Produces:**
```rust
pub struct Flyer { pub source: isize, pub from: Rect, pub to: Rect, pub round: (f32, f32), pub fade: bool }
impl Thumbs {
    /// Fly to `to`. One already shown turns from where it is, with its speed; one no longer listed goes.
    pub fn fly(&mut self, list: &[Flyer], on: Option<Spring>);
    /// Everything back to `from`, `first` on top. Returns when it has landed.
    pub fn back(&mut self, first: Option<isize>, on: Option<Spring>) -> Instant;
}
fn cubics(a: &Animated, now: Instant) -> Vec<(f64, [f32; 4])>   // start in seconds, a + bt + ct² + dt³
// wins.rs
pub fn frame(h: isize) -> Option<(i32, i32, i32, i32)>          // DWMWA_EXTENDED_FRAME_BOUNDS: x, y, w, h
```
`Rect` em pixels da janela `show`. `round` é o raio na tela na origem e no destino. `show`/`clear` continuam iguais, porque as prévias da barra os usam.

- [ ] **Step 1: Testes que falham** em `thumbs.rs`
```rust
#[test] fn cubics_follow_the_spring() {
    // Animated 0 -> 100 with Spring::new(15.0, 1.0): sampled every 5 ms, off by less than 0.25.
}
#[test] fn turning_round_does_not_jump() {
    // go(100), 60 ms later go(0): first cubic starts at the value and the speed the first had then (±0.1, ±1.0).
}
```
- [ ] **Step 2:** `cargo test -p smooth-compose cubics turning` (um filtro por vez). Esperado: não compila, `cubics` não existe.
- [ ] **Step 3: Implementar.** Cada `Pic` guarda cinco `Animated`: x, y, escala, raio e opacidade. `cubics` corta a curva em trechos de 25 ms até assentar e monta cada trecho por Hermite (valor e velocidade nas pontas). Cada curva vira um `IDCompositionAnimation` (`AddCubic`, `End`) nos transforms de escala e posição, no recorte e na opacidade. O raio do recorte é em pixels da fonte: dividir pela escala em cada ponta. Inserir as miniaturas de trás para a frente, na ordem da lista. Sem a função 147, posicionar direto no destino. `on: None` também.
- [ ] **Step 4:** os dois testes passam.
- [ ] **Step 5: Exemplo `flight`.** `cargo run --release -p smooth-compose --example flight -- 10` cria N janelas próprias de tamanhos variados e uma por cima, voa ida e volta 10 vezes e fecha tudo sozinho. Durante o voo chama `DwmFlush` em laço e imprime: quadros, intervalos acima de 1,5 período do monitor, pior intervalo. Imprime também `DwmQueryThumbnailSourceSize` contra `wins::frame`, para saber se os tamanhos batem (se não baterem, `fly` recorta a fonte pela borda visível).
- [ ] **Step 6: Medir** com 5, 10 e 20, três rodadas cada, com o PC em uso normal. Passa com até 1 intervalo longo por voo em 5 e 10.
- [ ] **Step 7:** conferência completa e commit `Miniaturas que voam e voltam`.

**PARADA:** se 5 ou 10 não passar, mostrar os números ao Lucas antes de seguir. O resultado de 20 vai para ele de qualquer forma.

---

## Etapa 2: Alt+Tab

### Task 2: Opções e arranjo em linhas

**Files:** Modify `crates/core/src/config.rs`, `crates/shell/src/views/switcher.rs`

**Interfaces — Produces:**
```rust
choice!(Tiles { Normal, Small, Large });  choice!(Gap { Normal, Tight, Wide });
pub struct Overview { pub tiles: Tiles, pub gap: Gap, pub dim: u32 /* % */, pub speed: MotionSpeed }  // Config.overview
pub fn arrange(sizes: &[(f32, f32)], area: Rect, tiles: Tiles, gap: Gap) -> Vec<Rect>;  // tile = HEAD (32) + picture
```
- [ ] **Step 1: Testes que falham**
```rust
#[test] fn everything_fits_and_nothing_overlaps() {
    // n in 1..=40; areas 2560x1080, 1920x1080, 1366x768, 1080x1920; sizes cycling (1920,1040), (800,1000), (400,300), (2560,400);
    // every Tiles and Gap: tiles inside the area, no two intersect, picture height >= 24.
}
#[test] fn pictures_keep_their_shape() { /* w/h of the picture = source's within 1%, for aspects 0.4..=3.2 */ }
#[test] fn never_larger_than_the_window() { /* a 300x200 window alone: picture <= 300x200 */ }
#[test] fn order_reads_like_text() { /* left to right, then down, in the order given */ }
```
Em `config.rs`: configuração antiga sem `[overview]` carrega com `dim == 30` e tudo `Normal`.
- [ ] **Step 2:** rodar; falham por falta de `arrange` e `Overview`.
- [ ] **Step 3: Implementar.** Altura da imagem igual em todas as linhas, no máximo 180/270/380 (pequeno/normal/grande); espaço de 12/24/40 (justo/normal/amplo). Testar de 1 a n linhas, dividindo em sequência com larguras parecidas, e ficar com a maior altura que cabe; no empate, menos linhas. Linhas centralizadas. Proporção limitada a 0,4–3,2. O teste antigo de `grid` sai junto com `grid`.
- [ ] **Step 4:** testes passam; conferência completa; commit `Janelas em linhas, com a forma de cada uma`.

### Task 3: O papel de parede por trás

**Files:** Create `crates/compose/src/cover.rs`; Modify `crates/compose/src/lib.rs`, `crates/platform/src/wallpaper.rs`, `crates/shell/src/jobs.rs`, `crates/shell/src/app.rs`

**Interfaces — Produces:**
```rust
pub fn sharp(p: &Picture, w: u32, h: u32) -> Pixels;           // wallpaper.rs: exactly w×h, smoothly scaled
impl Cover {
    pub fn new(gfx: &Rc<Gfx>, size: (f32, f32), picture: &Bitmap) -> Result<Cover>;
    pub fn visual(&self) -> &ContainerVisual;
    pub fn show(&self, dim: f32, time: Duration) -> Result<()>;   // turns round if it was leaving
    pub fn hide(&self, after: Duration, time: Duration) -> Result<()>;
}
// app.rs: covers: HashMap<isize, Rc<Bitmap>> by monitor id, filled by Msg::Covers(Vec<(isize, Pixels)>)
```
- [ ] **Step 1: Testes que falham** em `wallpaper.rs`: `sharp` de `Picture::Colour(1,2,3)` em 64x32 dá 64x32 opaco dessa cor; `Picture::File("nao-existe.png")` dá 64x32 opaco (cor 20,22,30); um PNG temporário 200x50 em 64x32 dá 64x32 opaco.
- [ ] **Step 2:** rodar; falham.
- [ ] **Step 3: Implementar.** `sharp` recorta como o Windows preenche a tela e reduz com média de área, porque `crop` pega o ponto mais próximo e serrilha. A imagem é carregada em segundo plano na partida e quando o papel de parede ou os monitores mudam (mesmos pontos que chamam `App::wallpaper`), só com `general.alt_tab` ligado. Sem imagem pronta, a cor lisa.
- [ ] **Step 4:** testes passam; conferência completa; commit `Papel de parede nítido para a visão de janelas`.

### Task 4: Alt+Tab com a tela nova

**Files:** Modify `crates/shell/src/overlay.rs`, `surface.rs`, `state.rs`, `input.rs`, `app.rs`, `views/switcher.rs`, `views/mod.rs`

**Interfaces — Consumes:** `Flyer`, `fly`, `back`, `frame`, `arrange`, `Overview`, `Cover`. **Produces:**
```rust
// state.rs
pub frames: HashMap<isize, (i32, i32, i32, i32)>,   // where each window was when the view opened
pub switch_to: Option<isize>,                        // chosen; None: cancelled
// input.rs
fn begin_switch(&mut self);                          // the list, the frames, selected = 0
fn pick_window(&mut self);                           // activates the selected one and closes the view
// app.rs
fn overview_motion(&self) -> Motion;                 // cfg.overview.speed, Style::Calm, the system's `reduced`
```
- [ ] **Step 1: Teste que falha:** em `views/switcher.rs`, `flyers(st, ctx, scale, monitor)` (pura) devolve, para uma janela normal deste monitor, `from` igual ao retângulo real menos a origem do monitor e `fade == false`; de outro monitor, `from == to` e `fade == true`; minimizada não entra (só o ícone no desenho).
- [ ] **Step 2:** rodar; falha.
- [ ] **Step 3: Superfície.** `What::Switcher` ocupa `ctx.w × ctx.h`, sem vidro (corpo 0, sem borda), entra e sai só por opacidade. As janelas ficam na área acima da faixa da barra (`layout::STRIP`). A região clicável é o monitor inteiro; clicar fora de uma miniatura cancela.
- [ ] **Step 4: Abrir.** Ordem: `fly` com tudo ainda em `from`, depois a cobertura em 90 ms e o voo juntos. A cobertura vai no fundo de `root`, abaixo da barra. Raio na origem: 8 px, ou 0 se maximizada; no destino, 9.
- [ ] **Step 5: Fechar.** `activate` primeiro, `back(switch_to)`, cobertura saindo nos últimos 90 ms, miniaturas soltas só depois dela sumir. Escolhida minimizada: `back` das outras com a cobertura saindo já. `hide_at` não pode esconder `show` antes do pouso. `Alt+Tab` de novo durante a volta reabre do ponto atual.
- [ ] **Step 6:** testes passam; conferência completa.
- [ ] **Step 7: Ver funcionando** com cópia de teste (`SMOOTH_HOME` próprio): abrir, escolher, cancelar, soltar no meio, toque rápido. Comparar `wins::frame` de todas as janelas antes e depois: iguais. Foto da tela aberta.
- [ ] **Step 8:** commit `Alt+Tab: as janelas saem do lugar e voltam`.

### Task 5: Fechar janelas e mudanças com a tela aberta

**Files:** Modify `crates/platform/src/wins.rs`, `crates/shell/src/input.rs`, `app.rs`, `views/switcher.rs`

**Interfaces — Produces:** `pub fn blocked(h: isize) -> bool` (janela desabilitada por um diálogo próprio); `fn sync(list: &[isize], now: &[isize], selected: usize) -> (Vec<isize>, usize)` em `input.rs`, pura.

- [ ] **Step 1: Testes que falham:** `sync` tira a que sumiu e mantém a seleção na mesma janela; se sumiu a selecionada, vai para a que ocupou o lugar, ou a última; janela nova entra no fim; lista vazia dá seleção 0.
- [ ] **Step 2:** rodar; falham.
- [ ] **Step 3: Implementar.** O X fica na linha do título (as miniaturas são desenhadas por cima do resto), aparece com o ponteiro na miniatura e troca de lugar com o número. X e `Delete` só pedem para fechar; a miniatura sai quando `Change::List` disser que a janela sumiu, com as outras deslizando por `fly`. Enquanto um pedido está pendente, conferir `blocked` a cada 150 ms por até 3 s: se bloqueou, a tela fecha com essa janela na frente. Filtrar por digitação também rearruma por `fly`.
- [ ] **Step 4:** testes passam; conferência completa.
- [ ] **Step 5: Ver funcionando** só com janelas abertas para o teste: Bloco de Notas vazio fecha e as outras deslizam; com texto não salvo, a pergunta aparece na frente. Encerrar por PID o que abri.
- [ ] **Step 6:** commit `Fechar janelas pela visão, sem esconder perguntas`.

### Task 6: Opções de aparência, instalar e entregar

**Files:** Modify `crates/shell/src/views/settings.rs`, `crates/core/src/pl.txt`

- [ ] **Step 1:** seção `tr("Window view")` em `Page::Keys`, com `pick`: `Size` (Small, Normal, Large), `Spacing` (Tight, Normal, Wide), `Darken the wallpaper` (0, 15, 30, 50, 80%), `Speed` (Calm → `Relaxed`, Normal, Fast → `Snappy`). Textos novos em `pl.txt`.
- [ ] **Step 2:** conferência completa (o teste de tradução acusa o que faltar) e foto da página.
- [ ] **Step 3:** commit, build release, backup da configuração, instalar pelo roteiro já usado e conferir hash e processo respondendo.
- [ ] **Step 4:** medir memória e CPU em repouso contra a versão anterior e contar ao Lucas.

**PARADA:** o Lucas usa e ajusta. A etapa 3 começa quando ele disser que o `Alt+Tab` está redondo.

---

## Etapa 3: canto

### Task 7: A regra do empurrão

**Files:** Create `crates/core/src/corner.rs`; Modify `crates/core/src/config.rs`

**Interfaces — Produces:**
```rust
choice!(Push { Normal, Light, Firm });      // Overview gains: corner: bool (true), push: Push
impl Push { pub fn needs(self) -> f32 }      // 100, 50, 200
impl Corner {
    pub fn push(&mut self, now: Instant, dx: f32, dy: f32, needs: f32) -> bool;  // true once, then only after `left`
    pub fn left(&mut self);
}
```
- [ ] **Step 1: Testes que falham:** 10 passos de (-10, 0) em 200 ms abrem no décimo; os mesmos em 2 s não abrem; (10, 10) nunca abre; ficar parado nunca abre; depois de abrir, continuar empurrando não repete; depois de `left`, abre de novo; `Light` abre com 50 e `Firm` só com 200.
- [ ] **Step 2:** rodar; falham.
- [ ] **Step 3: Implementar.** Cada passo vale `max(-dx, -dy, 0)`; soma dos últimos 1000 ms.
- [ ] **Step 4:** testes passam; conferência completa; commit `Regra do canto`.

### Task 8: O canto abre, e a tela fica aberta

**Files:** Modify `crates/shell/src/win.rs`, `overlay.rs`, `app.rs`, `input.rs`, `views/settings.rs`, `crates/core/src/pl.txt`

**Interfaces — Consumes:** `Corner`, `begin_switch`, `pick_window`. **Produces:** `enum Hold { Alt, Open }` em `App.hold`; `fn on_release(hold: Hold) -> bool` (pura: escolhe ao soltar?); `Ev::Nudge(isize, i32, i32)` em `win.rs`.

- [ ] **Step 1: Testes que falham:** `on_release(Hold::Alt)` é verdadeiro e `on_release(Hold::Open)` falso; em `keys.rs`, `Win+Tab` com tudo ligado não é engolido nem gera tecla (trava contra regressão, já passa).
- [ ] **Step 2: Detectar.** `mask` ganha um quadrado de 2 px no canto superior esquerdo, exceto com `kept_off`, em jogo, com o canto desligado ou em `hands_off`. `Ev::Move` ali registra o raw input do mouse para essa janela; sair do canto cancela o registro e chama `left`. Assim, mover o mouse no resto da tela não custa nada. Botão pressionado zera a contagem.
- [ ] **Step 3: Abrir.** `begin_switch`, seleção na segunda janela (ou na única), `hold = Open`, foco na janela `input` (como os outros painéis). Teclas chegam por `Ev::Key` e vão para `switch_key`. Perder o foco fecha. Sem janelas, mostra "No windows".
- [ ] **Step 4: Misturas.** Com `Open`: `Alt+Tab` só avança, `SwitchDone` não escolhe, `Enter` chama `pick_window`. Com `Alt`: o canto não faz nada. Empurrar de novo depois de sair do canto cancela. Cancelar devolve o foco à janela de antes.
- [ ] **Step 5: Opções:** `Top left corner` (liga e desliga) e `How hard to push` (Light, Normal, Firm).
- [ ] **Step 6:** conferência completa. Ver funcionando: empurrar abre; passar perto não; vídeo em tela cheia não; arrastando não; `Win+Tab` abre o do Windows. O raw input conta passos do mouse, e não pixels: calibrar os três valores com o mouse do Lucas.
- [ ] **Step 7:** commit `Canto superior esquerdo abre a visão de janelas`, build, instalar e conferir como na Tarefa 6.

**PARADA:** o Lucas confirma no uso real, inclusive em um jogo.

## Limite conhecido

Com outro monitor à esquerda ou acima, o ponteiro passa direto pelo canto e o empurrão não acumula. Hoje há um monitor só; rever se isso mudar.
