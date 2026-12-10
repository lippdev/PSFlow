# Frame Gen externo: HUD e fila do Next Boost

[English](frame-gen-next-boost.md) · **Português (Brasil)**

Em **Frame Generation → Externo · Captura Next Boost**, os ajustes **Proteção do HUD** e **Fila · menor atraso** também aparecem nos Ajustes rápidos do player. Mudar um deles reinicia a captura e não ativa FG interno. Ao selecionar o modo interno, o player encerra a captura externa antes de ativar o gerador. Se a fila curta atrasar pelo menos um quarto dos pares em uma amostra de 100 ou mais, o player passa para a fila equilibrada. Entrar no PiP pausa o Next Boost. Expandir o vídeo em reprodução retoma a captura com o gerador e o multiplicador selecionados.

O player solicita VSync a cada atualização do monitor (`sync=2`) na saída dos geradores externos. No motor 1.1.1 a opção de fila continua independente. Em teste com o monitor a 240 Hz e captura WGC a 3×, Next Boost FG e NVIDIA DLSS MFG confirmaram VSync, limite de 232 apresentações por segundo e no máximo um quadro na fila com **Fila · menor atraso** ligada.

- **Proteção do HUD** pede `hud_ai=1` ao motor. No 1.1.1, o compositor compartilhado com **NVIDIA DLSS MFG** e os outros geradores detecta o HUD sobre dois quadros capturados e pode compor pixels do quadro real mais próximo apenas nos sintéticos. Mudar o ajuste com o motor rodando encerra o processo antigo e abre outro com a nova configuração: não é uma alteração na apresentação em andamento. O painel só marca **Aplicada** se o motor atual informar uma contagem positiva de composições após confirmar o HWND WGC e geração acima de 1×. Depois de 25 s sem essa confirmação, fica **Solicitada · composição não confirmada**. Um relatório positivo posterior ainda pode confirmar. Motor/hash fora da lista, dependências ausentes ou falha reportada tornam a proteção **Indisponível**; isso não é o mesmo que um detector que não encontrou HUD. O contador não mede a mudança visual no monitor.
- **Fila · menor atraso** pede `queue=0` no lugar da fila equilibrada (`queue=1`). O Next Boost usa a mediana do custo recente para sua fase de saída; pode perder fluidez sob pressão. O painel só confirma `Queue 0` depois de o próprio motor informar o alvo da fase em uso. A opção não é um novo descarte exclusivo de sintéticos por deadline e não mede atraso do controle.

## Contrato verificado

O PSFlow lança `framegen/engine/nvngx.dll` com `--config` e um HWND de vídeo próprio, `capture_api=1` (WGC), `source=0` (janela), `window_mode=2` (sem redimensionar a origem) e os IDs de gerador existentes: Next Boost FG `2`, NVIDIA DLSS MFG `0`, Intel XeSS MFG `1`. A ponte apresenta a fonte em 1×. A captura, as texturas reais/sintéticas, a composição e o Present de saída pertencem ao processo Next Boost; o PSFlow não tem acesso aos seus pixels ou fences. No motor conhecido também é enviado `link=0` para impedir que uma sessão DLSS 5 Manager substitua a fonte. Um `@source` que indique outro HWND ou API encerra a captura; um HWND recriado exige reinício. `@mfg` informa multiplicador e `@fps` informa taxas do motor, não a conclusão do HUD ou a aceitação de um deadline.

O pacote auditado é o motor **1.1.1**, SHA-256 `966998205b6e90e298badf6610b64f8eb345652d588a0b7fbcd3a2a779484375`. Essa versão não tem uma consulta de capacidades. O PSFlow só transmite as opções extras ao binário identificado e verifica as dependências locais do HUD. Usa `--verbose` para ler os diagnósticos de saída dessa execução, sem ler logs de outros processos. Em outro binário, mantém os parâmetros antigos e informa que a opção pedida não está disponível. Um motor futuro pode substituir a identificação por hash por um contrato versionado que confirme capacidades por gerador, estado aplicado e contagem de reais, sintéticos e descartes por motivo e por sessão. O produto não envia chaves de deadline sem esse contrato.

No diagnóstico desse motor, as mensagens `[hud] SMHUD:`, `[hud] SMHUD is not available` e `[hud] SMHUD off` informam o estado de composição. O modelo é fornecido no caminho `ai/smhud.onnx`. Esses nomes pertencem ao protocolo e ao pacote do motor.

As configurações do PSFlow para **DLSS MFG** (`generator=0`, HUD ligado/desligado, fila igual) podem ser conferidas com `--cards`. Essa opção faz o parser e lista adaptadores; não abre WGC, não avalia o DLSS MFG e não mostra aplicação do HUD. No binário 1.1.1, iniciar uma sessão DLSS MFG pode alterar o perfil NVIDIA do processo do motor, mesmo com um perfil de app descartável. Só execute um A/B de saída DLSS MFG em um ambiente onde isso esteja autorizado; use o mesmo gerador nas duas rodadas. Resultados do Next Boost FG não substituem essa verificação.

## Verificar a geometria dos Ajustes rápidos

Com a ponte recém-compilada em `PORTAL_NATIVE_DIR` e as dependências no `PATH`, execute `cargo run --locked --example panel_geometry_check`. A fixture mantém as janelas ocultas e não injeta entrada. Ela confere o HWND, o viewport e o primeiro layout do GPUI na primeira e na segunda expansão de 100×48 para o painel completo, em proporções estreitas e com altura de 1080. Também confere o hit-test do aviso compacto e que fixar/soltar não muda o HWND nem o retângulo de vídeo externo. Isso usa o DPI real da máquina, sem alterar as configurações do Windows.

## Comparação em sessão gráfica reservada

1. Abra o mesmo arquivo sintético com `psflow.exe --test-video "C:/QA/30fps-hud.mp4"` em um perfil descartável. O Next Boost pode trazer o HWND capturado para frente, então só inicie a captura quando a sessão puder ser usada para o teste. Não use o PS5, desktop inteiro ou um perfil real. No primeiro teste selecione **Next Boost FG**, que não usa o ramo que gerencia o perfil NVIDIA do DLSS MFG do motor.
2. Mantenha clipe, gerador **Next Boost FG**, saída, frequência, geometria e filtros constantes. Compare uma condição por rodada: **A** = Externo 2×, HUD e menor atraso desligados; **B** = A com HUD ligado; **C** = A com menor atraso ligado. Para 1× desligue FG como referência separada, não como baseline do efeito A/B. Reabra o clipe desde o início e use três repetições em ordem alternada. Descarte rodadas sem confirmação de que o HWND WGC é o da janela de vídeo daquela sessão, `@mfg 2` e o estado aplicado que cada condição exige.
3. **HUD:** compare sintéticos do mesmo ponto do clipe, identificando `made` no diagnóstico do Next Boost e alinhando pelo ID de origem quando houver captura de saída alinhada. Examine HUD fixo/móvel, bordas e uma região externa de fundo. O contador de composições prova que houve composições, não que melhoraram todos os elementos. Não use `SM_HUD_SHOW` ou `SM_HUD_NOSHOW` no A/B.
4. **Cadência:** opcionalmente, inicie todas as condições com `SM_FRAME_LOG=1` no ambiente do processo de teste. O `frames.log` do motor registra chamadas de apresentação com classe `REAL` ou `made`; o log do PSFlow registra FPS e as linhas periódicas de pacing quando a opção é solicitada. Compare taxa-base, p50/p95/p99 dos intervalos e contagem de `REAL`/`made` no mesmo trecho. Registre pares atrasados e frames passados à frente separadamente, sem chamá-los todos de descarte por deadline. ETW interno pode corroborar intervalos por PID/HWND sem provar scanout nem latência input→fóton.

Não compare apenas FPS final. Com menos atraso de fila e mais sintéticos perdidos, pode haver uma troca de fluidez por atraso no próprio pipeline. Medir input→fóton exige estímulo e leitura física fora desses logs.

## DLSS SR com Next Boost FG

Em **Super-resolução**, selecione **DLSS** e **Fonte de movimento → Automático**. Em 4K, 6K e 8K, o player pede o perfil rápido do fluxo óptico NVIDIA quando usa uma única etapa de DLSS SR, com NR, DLAA e geração interna desligados. O modelo DLSS escolhido continua ativo. A estimativa de movimento pode diferir em contornos móveis. **Fluxo óptico** mantém a estimativa equilibrada. Em 5K, o perfil rápido testado levou 16,24–16,30 ms até o quadro ficar pronto, contra 15,96–15,97 ms com o equilibrado. O player conserva o equilibrado nesse alvo.

Com **Next Boost FG**, DLSS em 8K e movimento automático, a fila equilibrada pede prioridade normal de GPU ao motor de captura 1.1.1. Isso dá mais tempo de GPU ao player que produz os quadros reais. A opção **Fila · menor atraso** mantém a prioridade do gerador e pede a fila curta. A prioridade se aplica apenas ao processo de captura desta sessão.

### Medição na RTX 3070

O teste usou o player com vídeo local 1080p60, DLSS modelo K, Next Boost FG 2× e janela de captura de 1150×680. O alvo de DLSS é a resolução processada antes de apresentar a imagem nessa janela. Cada intervalo contém duas rodadas. Os FPS incluem os quadros reais e os gerados nas chamadas de apresentação do Next Boost.

| Alvo e métrica | Anterior | Otimizado |
| --- | ---: | ---: |
| 4K · P95 até o quadro ficar pronto | 12,17–12,25 ms | 11,55–11,73 ms |
| 6K · P95 até o quadro ficar pronto | 25,37–27,04 ms | 18,56–19,45 ms |
| 8K · FPS de saída sob carga | 95,48–96,16 | 101,09–101,50 |
| 8K · atraso mediano frente ao horário previsto pelo gerador | 11,77–12,64 ms | 20,45–20,89 ms |

Em 4K e 6K a saída permaneceu em cerca de 120 FPS. No ensaio de 8K, a ordem foi versão anterior, alteração de fluxo isolada, versão com as duas alterações duas vezes, fluxo isolado e versão anterior. Uma nova comparação em ordem inversa com o pacote final mediu 109,59 FPS na versão anterior e 111,10 FPS na nova. O atraso de fase passou de 9,01 para 17,17 ms nesse par. Rodadas em que outra janela ocultou o gerador foram descartadas. Os resultados cobrem o arquivo local nesta placa.

Para repetir, mantenha o mesmo clipe, janela, perfil e trecho, deixe o player à frente e inicie com `SM_FRAME_LOG=1`. Use um perfil novo por rodada. Ao fechar o player, copie o `stream.log` desse perfil e o `%LOCALAPPDATA%/MFG SUPER MOTION/Engine/frames.log` para o mesmo diretório antes da próxima sessão.

Execute `python scripts/medir-dlss-next-boost.py rodada-A rodada-B` para gerar um CSV. O relatório verifica os identificadores das janelas, a criação do DLSS, o fluxo NVIDIA e o gerador 2×. Calcula a mediana das amostras de `gpuReadyP95Ms` entre os quadros 240 e 1100 e conta as apresentações reais e geradas entre os segundos 5 e 17 da captura. O atraso de fase vem do relógio interno do Next Boost.
