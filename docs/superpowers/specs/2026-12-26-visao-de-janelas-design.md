# Visão de janelas: Alt+Tab, Win+Tab e canto superior esquerdo

Data: 26/12/2026. Estado: aguardando aprovação do Lucas.

Itens marcados com (minha escolha) não foram ditos pelo Lucas: são propostas para ele corrigir.

## Intenção

Um gesto só para ver todas as janelas e ir para uma delas, com a sensação do Win+Tab: as janelas
saem do lugar onde estão, sobra só a área de trabalho e a seleção. Precisa ser do Smooth, e não do
Windows, para poder ser customizado. O gesto do canto vem do Ubuntu (GNOME).

## Objetivos

- `Alt+Tab`, `Win+Tab` e o canto superior esquerdo abrem a mesma tela.
- O fundo vira o papel de parede, e cada janela desliza e encolhe do lugar real até o lugar na seleção.
- Ao escolher, o caminho inverso: as janelas voltam ao lugar, com a escolhida na frente.
- Tamanho, espaçamento, fundo e velocidade ajustáveis nas configurações.

## Fora do escopo

- Áreas de trabalho virtuais: o Lucas não usa. Nada de faixa, criar, trocar ou mover entre elas.
  `Win+Ctrl+setas` e `Win+Ctrl+D` continuam com o Windows.
- Outros cantos e outras ações no canto.
- Mover, minimizar ou esconder as janelas de verdade.

## O que faria isso dar errado

- Piscar, dar tranco ou aparecer de repente. O Lucas já pediu mais de uma vez transições secas e suaves.
- O canto abrir sem querer, ou abrir por cima de jogo ou vídeo em tela cheia.
- Deixar mais lento o toque rápido de `Alt+Tab`.
- Azul, sombra marcada ou brilho forte. O visual segue a barra: transparente, cinza, limpo.

## Abordagens

1. **Tela própria do Smooth (escolhida pelo Lucas).** Uma camada com o papel de parede cobre as
   janelas, e as miniaturas ao vivo se movem por cima. Customizável e sem risco para as janelas reais.
   Dá mais trabalho; a fluidez com muitas janelas ainda precisa ser medida.
2. **O canto dispara o Win+Tab do Windows.** Rápido de fazer e com a animação original, mas sem
   customização, com a faixa de áreas de trabalho e com o Alt+Tab diferente.
3. **Mover ou minimizar as janelas reais.** Descartada: uma falha no meio as deixaria fora do lugar.

## Comportamento

### A tela

- Cobre o monitor onde está o ponteiro (minha escolha). Mostra as janelas de todos os monitores, na
  ordem de uso mais recente, como o Alt+Tab de hoje. Os outros monitores não mudam.
- Fundo: papel de parede daquele monitor, um pouco escurecido (minha escolha), sem ícones da área de trabalho.
- As miniaturas ficam em linhas e mantêm a proporção de cada janela (minha escolha), em vez das
  caixas iguais de hoje. Todas cabem sem rolagem.
- Cada uma tem ícone, título e número de 1 a 9. A selecionada ganha o contorno cinza claro atual.
- Sem o painel de vidro atrás da grade: só o papel de parede e as janelas.
- A barra do Smooth fica como estava: visível se estava visível, escondida se estava escondida (minha escolha).

### Abrir e fechar

- Abrindo: o fundo aparece enquanto as miniaturas saem do retângulo real de cada janela.
- Janela minimizada, ou de outro monitor, surge no próprio lugar com um esmaecer. A minimizada
  mostra só o ícone, como hoje: o Windows não fornece imagem ao vivo dela.
- Escolhendo: a janela real é ativada por baixo, as miniaturas voltam ao lugar, e só então a camada
  sai. Se a escolhida estava minimizada, a camada sai com um esmaecer.
- Cancelando: as miniaturas voltam ao lugar, e a janela em uso continua a mesma.
- Interromper no meio (soltar o Alt durante a abertura) inverte o movimento a partir de onde ele está.
- Com os efeitos de animação do Windows desligados, tudo aparece direto.

### Os três jeitos de abrir

| | `Alt+Tab` | `Win+Tab` | Canto |
|---|---|---|---|
| Fica aberta | enquanto o Alt está preso | até escolher ou cancelar | até escolher ou cancelar |
| Seleção inicial | a janela anterior | a janela anterior (minha escolha) | a janela anterior (minha escolha) |
| Repetir | próxima janela (Shift: anterior) | fecha | fecha, depois de sair do canto |

- Toque rápido de `Alt+Tab`: troca direto, sem mostrar nada, com a espera de 90 ms de hoje.
- Misturando (minha escolha): o jeito como abriu decide como fecha. `Alt+Tab` numa tela que fica aberta
  só avança a seleção, e soltar o Alt não escolhe. Com o Alt preso, `Win+Tab` e o canto não fazem nada.
- Nos três: setas, `Enter`, `Esc`, `1`–`9`, `Delete` fecha a janela selecionada, digitar filtra.
- Mouse: clicar escolhe; clicar no vazio cancela; um X aparece ao passar por cima e fecha a janela
  (minha escolha, como no Win+Tab).
- Fechar pela tela: a miniatura só sai quando a janela realmente fecha. Se o programa perguntar algo,
  como salvar o arquivo, a tela fecha e traz essa janela para a frente (minha escolha).
- Se uma janela abre ou fecha com a tela aberta, as outras se rearrumam deslizando.

### O canto

- Só o superior esquerdo, em cada monitor.
- Exige empurrar: cerca de 100 px de movimento contra o canto em até 1 segundo, como no GNOME.
  Passar ou parar perto não abre.
- Não abre com tela cheia naquele monitor, durante jogos, nem com um botão do mouse pressionado
  (minha escolha, para não atrapalhar arrastos).
- Sem efeito de ondas (minha escolha: o Lucas prefere efeitos discretos).

### Configurações

| Opção | Valores | Padrão |
|---|---|---|
| `Alt+Tab` | já existe | ligado |
| `Win+Tab` | ligado, desligado (devolve ao Windows) | ligado |
| Canto superior esquerdo | ligado, desligado | ligado |
| Força do canto | leve, normal, firme | normal |
| Tamanho das miniaturas | pequeno, normal, grande | normal |
| Espaçamento | justo, normal, amplo | normal |
| Escurecer o fundo | 0 a 80% | 30% |
| Velocidade | calma, normal, rápida | normal |

Os padrões são minha escolha. Mudar uma opção vale na próxima abertura, sem reiniciar.

## Restrições

- Windows 11, Rust, sem dependência nova. Textos novos entram na tradução (`crates/core/src/pl.txt`).
- A função de miniaturas com cantos arredondados não é documentada. Se sumir numa atualização, a tela
  continua funcionando com cantos retos.
- Com um programa de administrador em foco, o Smooth não recebe as teclas, e o Windows abre os dele.
  Já é assim com o Alt+Tab.
- Durante jogos o Smooth solta todas as teclas, como hoje.
- `SMOOTH_TEST=1` continua sem tomar o foco nem reagir ao canto.
- `docs/DESIGN.md` lista substituir o Win+Tab como não objetivo: atualizar esse trecho (só as áreas
  de trabalho virtuais continuam de fora).

## Ordem

1. Medir a animação com 5, 10 e 20 janelas neste PC (2560x1080). Passa se não houver
   quadros perdidos visíveis com 5 e 10 (minha escolha). Se não passar, voltar ao Lucas antes de seguir.
   Com 20, mostrar o resultado a ele de qualquer forma.
2. `Alt+Tab` com a tela nova e as opções de aparência. Instalar, e o Lucas usa e ajusta.
3. `Win+Tab` e o canto, com as opções deles, só depois que ele achar o Alt+Tab redondo.

## Pronto quando

- Abrir e fechar não pisca, e nenhuma janela real muda de lugar ou tamanho.
- O toque rápido de `Alt+Tab` continua como hoje.
- Vídeo em tela cheia e jogo: o canto não faz nada.
- Desligar `Win+Tab` devolve o do Windows na hora.
- Testes automáticos cobrem o arranjo das miniaturas, a máquina de teclas e a regra do canto.

## Fica com quem constrói

A curva da animação, o algoritmo das linhas, como medir o empurrão, como receber as teclas quando a
tela abre sem o Alt e a organização do código.
