# PSFlow

Aplicativo de Remote Play do PS5 para Windows x64. A interface é Rust + GPUI. O app busca consoles na rede, faz o pareamento na própria janela e aplica os ajustes de qualidade via D3D12. O perfil do console é criptografado pelo Windows e fica em %LOCALAPPDATA%\PortalPS5.

PSFlow é um projeto derivado de [Veyra-NRVideo](https://github.com/Likely7/Veyra-NRVideo), de Likely7 e colaboradores. O código do [repositório PSFlow](https://github.com/lippdev/PSFlow) é publicado sob a [GPLv3](LICENSE). Consulte os [créditos e a proveniência](docs/proveniencia.md) para ver as contribuições, revisões e licenças dos componentes reutilizados. Este repositório não publica executável, DLLs, modelos ou runtimes de terceiros.

## Build e pacote local

A interface precisa de Rust MSVC, do Windows SDK para a camada nativa e de `portal_media.lib`. Defina `PORTAL_NATIVE_DIR` com o diretório que contém essa biblioteca e a DLL correspondente. Execute `cargo build --locked` e, com a DLL e as dependências acessíveis pelo PATH, `cargo test --locked`.

```powershell
./package.ps1 -NativeBuild 'C:/build/portal-native' -RuntimeAssets 'C:/build/media-assets'
```

O executável fica em `dist/psflow.exe`. Mantenha as DLLs, os shaders e os modelos ao lado dele na estrutura criada pelo script.

A camada nativa usa Chiaki, FFmpeg, SDL e o motor D3D12 em C++. Para recompilar `portal_media` sem Qt, veja a [receita do motor fixado e do runtime VFG](docs/frame-gen-vfg.md). DLLs, modelos e runtimes são fornecidos localmente. Inclua `runtime/config/ngx-local.json` para o DLSS NR e os runtimes de geração de quadros correspondentes ao pacote local.

Na QA da base herdada, o Remote Play foi verificado com um PS5 já vinculado. A sessão confirmou DLSS NR antes do upscaling, MLAA, XeSS FG 2× e NVIDIA VFG 2× e 4×. O primeiro vínculo com um novo código e o despertar do console em repouso ainda precisam de validação ao vivo.

Na aba **DLSS 5**, escolha a DLL otimizada para RTX 20, 30 e 40 ou a original do pacote, recomendada para RTX 50. O empacotador espera o arquivo local `nvngx_dlssnr.dll` nas pastas `runtime/experimental/nr-ampere` e `runtime/experimental/nr-original` de RuntimeAssets.

Em **Frame Generation → Captura Next Boost → Contador de FPS**, o modo detalhado usa o contador do motor. **Somente FPS final** mostra a taxa de saída medida pelo Next Boost, atualizada durante a transmissão.

## Frame Generation por captura (Next Boost)

Para incluir o motor e os pacotes NVIDIA e Intel instalados nessa pasta no pacote local, passe também `-NextBoostEngine 'C:/caminho/framegen/engine'` ao script. O pacote local usa uma cópia do núcleo fornecida por quem o monta. Na aba **Frame Generation**, selecione **Captura Next Boost**, o gerador **Next Boost FG**, **NVIDIA DLSS MFG** ou **Intel XeSS MFG** e o multiplicador de 2× a 6×. Durante o jogo, F11 alterna a tela cheia sem bordas. Encoste o mouse na extremidade esquerda do player para abrir **Ajustes rápidos** e volte ao vídeo para recolher o painel. Em **Frame Gen**, escolha **Desligado** ou um multiplicador. O mesmo painel permite ajustar DLSS 5, antisserrilhamento e super-resolução enquanto a sessão continua. Ao sair da tela de streaming, a captura para. O contador informa as taxas observadas pelo motor. O DLSS NR continua sendo configurado na aba **DLSS 5**.

**F10** abre os Ajustes rápidos pelo teclado; **Tab** percorre os controles, **Page Up/Down** rola o painel e **Esc** fecha primeiro o seletor, depois o painel. Ao fixar o painel com Next Boost ativo, ele continua sobreposto e não redimensiona a janela capturada.

Em **Transmissão**, o bitrate mostra quantos megabits de vídeo chegaram do PS5 no último segundo. O painel também mostra o limite usado ao conectar, os FPS recebidos e decodificados e o total de quadros perdidos desde o início da conexão. O seletor **Limite na próxima conexão** permite salvar outro valor enquanto você joga.

Com uma ponte atualizada, **Espaço** ou **Pausar** alterna o estado de reprodução. O quadro fica visível enquanto o motor está pausado. Com uma ponte sem o export `portal_pause` ou durante a captura Next Boost, o controle fica indisponível.

Com uma ponte de vídeo compatível, **F9** volta ao painel com o vídeo em PiP. PiP fica indisponível enquanto o Next Boost está ativo ou iniciando, sem interromper o gerador. Para ativar Next Boost a partir do PiP, escolha **Expandir** e ative o gerador nos ajustes do player.

Com o motor Next Boost compatível, os ajustes de captura também incluem **Proteção do HUD** e **Fila · menor atraso**. Ambos são opcionais e começam desligados. O painel diferencia pedido, confirmação pelo motor e fallback. Veja [como comparar o Frame Gen externo](docs/frame-gen-next-boost.md).

Para testar sem console, use **Visão geral → Testar vídeo local** ou execute `psflow.exe --test-video "C:/videos/teste.mp4"`. O vídeo passa pelo mesmo renderer e pelos mesmos controles de qualidade, com [preferências e log separados do perfil do console](docs/teste-local-windows.md).

Para verificar o NVIDIA VFG, selecione **Frame Generation → Interno → NVIDIA VFG (interno) → 2×**. Em **Ajustes adicionais de Frame Generation**, **Proteção automática do HUD** restaura elementos detectados nos quadros gerados. Depois de começar a reprodução, volte à aba para conferir o que o motor aplicou. Esse gerador não usa a captura Next Boost.

Para testar resets e desvinculação sem alcançar dados reais, veja [a revisão local em um perfil descartável](docs/teste-local-windows.md).

## Fluidez e diagnóstico

Durante o jogo, **Conexão instável** aparece no canto superior esquerdo quando o receptor do PS5 observa perda ou interrupções na chegada do vídeo. O aviso desaparece após três segundos de recepção estável. Nos Ajustes rápidos, o estado da conexão aparece ao lado de **Transmissão**.

Em **Ajustes rápidos**, **Medir cadência · 15 s** registra os intervalos entre apresentações submetidas ao kernel gráfico pelo renderer e pelo motor Next Boost. A captura usa ETW do Windows. O relatório preserva os eventos dos processos do PSFlow e do motor. Uma medição com perdas é identificada como parcial. Se o Windows recusar a permissão de rastreamento, o painel informa e o streaming continua.

**Abrir relatório** abre a pasta da medição. `apresentacoes.csv` preserva o horário UTC em microssegundos Unix e o intervalo de cada chamada. `resumo.csv` agrupa mediana, P95 e máximo por processo e janela de destino. O campo `videoHwnd` identifica a superfície de vídeo entre as janelas do renderer. `sessao.log` usa UTC e registra a superfície de vídeo, ajustes, confirmações, FPS do motor e tempos de processamento. Durante Remote Play, `ratesReady=true` identifica amostras válidas de recepção e decodificação. A medição descreve submissões ao Windows; medir a latência do controle e a exibição física requer instrumentação separada.

## Git Flow

- `main` começa com o código-fonte inicial; isso não indica a existência de uma release ou instalador.
- Use `develop` para integrar as atualizações do dia a dia. Abra uma branch `feature/<nome>` a partir dela, publique a branch no GitHub e envie o PR de volta para `develop`.
- Abra `release/<versão>` a partir de `develop` para preparar uma versão. Para uma correção urgente em produção, abra `hotfix/<nome>` a partir de `main`. Integre ambas em `main` e `develop`.
- Registre cada atualização verificada em um commit convencional, como `feat(discovery): detect consoles on the LAN`. Os PRs incluem resumo, mudanças, verificação e documentação.
- Antes do push, aplique a skill [ship do LippStack](https://github.com/lippdev/lippstack) para revisar o diff, executar os testes e validar o build.
