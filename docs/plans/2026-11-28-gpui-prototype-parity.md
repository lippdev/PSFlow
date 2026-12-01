# PSFlow GPUI: paridade inicial

> Implementar na ordem abaixo e verificar cada etapa no worktree local.

**Objetivo:** Levar navegação, visão geral, vínculo e apresentação dos ajustes aprovados à UI Rust existente.
**Arquitetura:** `src/dashboard.rs` concentra layout, navegação, cartões e composição dos grupos; `src/main.rs` coordena passos do vínculo e ações existentes. `src/pairing.rs` reaproveita validação pura sem mudar FFI.
**Stack:** Windows x64, Rust MSVC e GPUI.
**Referência:** A cópia aprovada de `remote-play.html`, recebida separadamente do checkout.
**Limites:** Não tocar em develop, Veyra Qt ou pipeline. Não inventar estados ou telemetria. Preservar o contrato de bitrate, controles por camada, seleção de DLL e FG/ANR/Next Boost. A extensão nativa aprovada para PiP é opt-in e não altera o contrato legado. Restaurar só as categorias escolhidas; desvincular somente o perfil local explícito. Não publicar.

## Foco da verificação
Rede vazia ou erro oferece retry e IP manual. Seleção de console abre credenciais; IP manual preserva nomes suportados. Não declarar sucesso antes de registro nativo. Login PIN continua separado e mascarado. Resolução estreita e teclado mantêm navegação e bitrate utilizáveis. Todos os grupos e geradores existentes ficam acessíveis.

## 1. Navegação e sessão
- [x] Agrupar Filtros e Upscale, DLSS 5 e Frame Generation em Qualidade de imagem; manter telas existentes acessíveis. Usar estados reais no rodapé.
- [x] Montar hero do console, qualidade rápida e atalhos sem fabricar endereço ou sessão.
- [x] Verificar navegação, estados e bitrate na interface Windows e confirmar persistência no perfil isolado.

## 2. Vínculo
- [x] Cobrir validação de endereço manual e campos por etapa com testes das decisões puras.
- [x] Reusar scan/seleção/pareamento atual para descoberta, entrada manual, credenciais e confirmação; manter PIN de login independente.
- [x] Verificar no desktop abertura do assistente, mensagem de endereço vazio, avanço para credenciais e retorno sem registrar um console.
- [ ] Verificar descoberta, primeira vinculação, PIN, despertar e controle em um PS5 real.

## 3. Ajustes
- [x] Organizar os campos por grupos, com cabeçalhos e indicadores alimentados pelos valores atuais; manter os controles do schema e não inventar ações.
- [x] Verificar cobertura de grupos e comparar diff para confirmar que nenhum contrato nativo mudou.
- [x] Executar formatação, `cargo check --locked --offline --all-targets` e testes isolados de vínculo/qualidade.
- [x] Exercer build/test nativos (9 testes), render da UI e `--test-video` com a ponte compatível. As fontes da ponte, os 219 campos e o header de cadência coincidem com as entradas do build Ninja local; o par x64 exporta os 20 símbolos esperados.
- [ ] Confirmar os efeitos DLSS/FG em operação com os runtimes e a GPU/PS5 disponíveis; o vídeo local foi reproduzido com efeitos desativados.

## 4. Fidelidade ao HTML aprovado
- [x] Comparar o HTML externo e a área cliente do app em 1280×900 e 860×720, fator 1/96 DPI, sem perfis ou telemetria de demonstração. Omitir somente os hosts fixos da referência nas capturas.
- [x] Alinhar os pills do menu, paleta, hierarquia e espaçamento; usar fluxos de duas colunas acima de 880 px. Confirmar Tab no formulário de vínculo.
- [x] Dar às telas de ajustes switches, seleção, sliders e blocos avançados sem alterar o schema. Confirmar a DLL do DLSS acessível em ajustes adicionais e o slider por clique/seta.
- [x] Comparar Visão geral, Filtros, DLSS, FG, Configurações e vínculo manual nas duas áreas. Usar IP de documentação no formulário, sem registrar.
- [x] Verificar build/test no Windows com a ponte local aprovada e registrar as divergências no índice das capturas da FIL-6.

## 5. Player e PiP
- [x] Alinhar o painel in-game existente ao HTML: fonte/estado reais, HUD só com dados disponíveis, imagem, FG, tela cheia e encerrar. Preservar fixação, atalhos e captura de cadência.
- [x] Verificar `--test-video` no binário normal: resize e ida/volta de tela cheia no mesmo HWND, sem reabrir a fonte nem escrever no perfil real.
- [x] Renderizar o conteúdo do painel num binário de QA isolado, usando o mesmo método GPUI e vídeo de teste; o Windows não deu foreground à instância normal nesta sessão.
- [ ] Verificar o overlay e seus atalhos em conjunto com vídeo em uma janela ativa; validar também o controle com PS5 real.
- [x] Separar apresentação da rota do painel. Resolver `portal_tick_rect` em tempo de execução, manter os 20 exports preexistentes e mostrar “Sem PiP” na ponte antiga. O retângulo é do HWND de vídeo; os botões ficam fora dele no dashboard GPUI.
- [x] Com `--test-video` e o binário normal: entrar em PiP, navegar, redimensionar, expandir, usar F11, minimizar/restaurar e encerrar. A fonte abriu uma vez e os frames avançaram no mesmo HWND. A DLL antiga aceitou o mesmo EXE e manteve o player ao tentar F9.
- [x] Diagnosticar a saída do pacote real: no mesmo PID e alvo WGC, `a janela de saída do motor` seguiu x/y do vídeo ao reduzir o alvo para 286×161, mas manteve 1024×640. O apresentador está no executável externo `framegen/engine/nvngx.dll`; o PSFlow só passa a configuração de inicialização, lê telemetria e envia `stop`. Não há contrato de resize da saída no checkout.
- [x] Aplicar a restrição aprovada. Enquanto houver processo de FG externo ou uma inicialização pendente com runtime disponível, F9 fica indisponível sem interromper a sessão. Em PiP, uma tentativa de ativar FG externo é rejeitada sem salvar ou alterar a configuração; a UI orienta a expandir.
- [x] Repetir as duas direções no Windows, com clipe em movimento. F9 foi rejeitado com Next Boost real em Next Boost FG 2× (`@fps 32 62`), mantendo PID, alvo WGC, tamanho e fonte. Em PiP, ativar o toggle de FG mostrou a orientação, conservou 1× e não criou processo nem configuração. O mesmo EXE foi usado no controle com a ponte antiga.

## 6. Restaurar ajustes e desvincular perfil local

- [x] Classificar os 219 campos de `quality.def` em Filtros (85), DLSS (124) e FG (10). O reset geral inclui essas páginas e o bitrate (15 Mbps no Rust); por página, bitrate fica intacto.
- [x] Preparar os arquivos antes de enviar uma configuração inteira à ponte. Preservar chaves alheias e presets; em falha de gravação, reapresentar os ajustes anteriores ao motor e restaurar o bitrate. A UI relata se a reversão falhar, sem mostrar sucesso parcial.
- [x] Confirmar ou cancelar antes de agir. Remover só o arquivo `console.dat` do PSFlow identificado no diálogo, sem ler/decriptar credenciais. Bloquear durante sessão, PIN e pareamento e recusar o arquivo que mudar antes da confirmação.
- [x] Verificar escopos, rejeição simulada do motor, rollback com arquivo bloqueado no Windows, Esc, fixture substituída e preservação de arquivos vizinhos. Repetir com vídeo local ativo e com o Next Boost real. [Como revisar a build em perfil descartável](../teste-local-windows.md).
- [ ] Testar primeira vinculação, PIN, despertar, controle e reconexão com PS5 real após uma desvinculação deliberada. Verificar também DLSS/FG em hardware real quando ativados; o reset no perfil descartável não valida seus efeitos visuais.
