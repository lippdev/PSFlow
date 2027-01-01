# PSFlow

[English](README.md) · **Português (Brasil)** · [Español](README.es.md)

Jogue o seu PlayStation 5 no PC por Remote Play. O PSFlow recebe o vídeo pela rede local e usa a GPU do Windows para processar a imagem. Durante a partida, você pode ajustar a super-resolução e acompanhar quanto vídeo está chegando do console.

[**Baixar para Windows x64**](https://github.com/lippdev/PSFlow/releases/latest/download/PSFlow-Setup.exe) · [Notas da versão](docs/releases/0.1.0-beta.7.md) · [![Testes na main](https://github.com/lippdev/PSFlow/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/lippdev/PSFlow/actions/workflows/ci.yml?query=branch%3Amain)

![Tela inicial do PSFlow com o vínculo do PlayStation 5 e os controles de qualidade da imagem](docs/images/visao-geral.png)

O aplicativo abre em inglês. Para usar português, abra **Settings → Language → Português (Brasil)**. A escolha vale imediatamente para o aplicativo e para os testes com vídeo local e fica salva para a próxima vez. [Contribuir com outro idioma](https://github.com/lippdev/PSFlow/issues/19)

## Primeira conexão

1. No Windows x64 com GPU e driver compatíveis com Direct3D 12, execute `PSFlow-Setup.exe`. O instalador adiciona o PSFlow ao menu Iniciar da sua conta e abre o aplicativo. Se o Windows informar que falta uma DLL `VCRUNTIME` ou `MSVCP`, instale o [Visual C++ Redistributable x64 da Microsoft](https://learn.microsoft.com/pt-br/cpp/windows/latest-supported-vc-redist).
2. Conecte o PC e o PS5 à mesma rede. No console, abra **Configurações → Sistema → Uso remoto**, ative o recurso e escolha **Emparelhar dispositivo** para obter o código temporário. [Guia do PlayStation](https://www.playstation.com/pt-br/support/games/remote-play-settings/)
3. No PSFlow, escolha **Vincular console**. Selecione o PS5 encontrado ou informe o IP. Digite o Account ID da sua conta PSN e os oito dígitos exibidos na TV. Depois do vínculo, use **Conectar**. O Windows protege o perfil salvo em `%LOCALAPPDATA%\PortalPS5`.

**Pareamento local.** Se já tem o ID da conta do usuário ativo, pule a consulta online. Informe o ID em decimal, Base64 do Chiaki (mantenha o `=` final) ou hexadecimal com o prefixo `0x`. O PSFlow interpreta apenas dígitos como decimal e converte o ID no PC. O PS5 precisa permitir o Uso remoto para esse usuário e emitir um código válido. Isso também vale para consoles modificados. A compatibilidade depende do console e do firmware.

Para conhecer o player com um vídeo do PC, use **Visão geral → Testar vídeo local**. Você também pode executar `psflow.exe --test-video "C:/videos/teste.mp4"`. Esse modo tem preferências e registros próprios. [Teste com vídeo local](docs/teste-local-windows.md)

Antes de conectar, escolha a resolução da transmissão (720p ou 1080p), o codec (H.265 ou H.264), a faixa dinâmica e o bitrate. HDR requer H.265. O PSFlow lembra suas escolhas na próxima conexão.

## Atualizações e feedback

Quando há uma versão nova, o launcher mostra um aviso. Selecione **Ver atualização → Baixar atualização** para baixar pelo PSFlow. Quando puder, escolha **Instalar e reiniciar**. O aplicativo verifica o instalador, abre novamente e mantém o vínculo com o console e suas configurações. Você também pode verificar a versão em **Configurações → Atualizações do aplicativo**.

Em **Configurações → Enviar feedback no GitHub**, o navegador abre uma nova issue com a versão do PSFlow, a plataforma e o idioma da interface. Você pode editar o título e a descrição antes de publicar pela sua conta do GitHub.

## Durante a partida

| Controle | O que ele faz |
|---|---|
| **F10** ou borda esquerda do vídeo | Abre os **Ajustes rápidos**. O alfinete mantém a lateral visível enquanto você joga. |
| **Transmissão** | Mostra bitrate recebido no último segundo, limite da conexão, FPS recebidos e decodificados e quadros perdidos desde o início da sessão. Alterar o seletor salva o limite para a próxima conexão. |
| **Conexão instável** | Aparece sobre o vídeo quando há perdas ou interrupções na chegada dos quadros. Desaparece após três segundos de recepção estável. |
| **F11** | Alterna a tela cheia sem bordas. |
| **F9** | Volta ao painel com o vídeo em PiP e pausa a captura externa até você expandir o vídeo. Use **Expandir** para voltar ao player. |
| **Espaço** | Pausa ou retoma o vídeo quando o motor permite. O quadro atual continua visível durante a pausa. |

Na lateral, **Tab** percorre os controles, **Page Up/Down** rola o painel e **Esc** fecha primeiro o seletor e depois o painel.

### Imagem e geração de quadros

O pacote Windows traz o player, a ponte nativa de Remote Play, as bibliotecas de mídia e os shaders. Modos que usam modelos ou runtimes de fabricantes dependem da instalação desses componentes e de uma GPU compatível.

| Ajuste | Onde usar |
|---|---|
| Super-resolução e antisserrilhamento | Em **Filtros e Upscale** ou nos **Ajustes rápidos**. Quando a SR é preparada durante uma sessão compatível, o player continua apresentando o vídeo original. |
| DLSS NR | Na aba **DLSS 5**. O pacote local permite escolher a variante otimizada para RTX 20/30/40 ou a original indicada para RTX 50. |
| NVIDIA VFG interno | Em **Frame Generation → Interno**. A proteção opcional do HUD trata elementos detectados nos quadros gerados. [Motor, runtimes e verificação de VFG](docs/frame-gen-vfg.pt-BR.md) |
| Captura Next Boost | O instalador para Windows inclui o motor. Em **Frame Generation → Externo · Next Boost**, escolha multiplicadores de 2× a 6×, proteção do HUD, fila de menor atraso ou FPS final. Fixar a lateral conserva as dimensões da captura. [Configuração e medição do Next Boost](docs/frame-gen-next-boost.pt-BR.md) |

<details>
<summary>Medir a cadência de uma partida</summary>

Em **Ajustes rápidos → Medir cadência · 15 s**, o PSFlow usa ETW para registrar apresentações submetidas ao Windows pelo renderer e pelo Next Boost. **Abrir relatório** leva à pasta com `apresentacoes.csv`, `resumo.csv` e `sessao.log`. O resumo contém mediana, P95 e máximo por processo e janela. O log registra ajustes aplicados, FPS e a superfície de vídeo em `videoHwnd`. A captura sinaliza perdas de eventos ou falta de permissão para rastreamento.

Para comparar duas execuções de DLSS e Next Boost, coloque o `stream.log` e o `frames.log` correspondentes em cada pasta e execute `python scripts/medir-dlss-next-boost.py rodada-A rodada-B`. Use o mesmo clipe, GPU, resolução de saída e multiplicador. As medições de apresentação descrevem a cadência no PC. A latência física do controle requer instrumentação no monitor e no controle. [Protocolo de comparação a 1440p](docs/frame-gen-vfg.pt-BR.md)

</details>

## Desenvolvimento

A interface usa Rust e GPUI. A ponte `portal_media` liga o player ao motor D3D12 em C++, ao Chiaki, ao FFmpeg e ao SDL. O workflow Windows recompila a ponte e os shaders com MSVC. [Receita com as dependências fixadas](docs/frame-gen-vfg.pt-BR.md)

Com `portal_media.lib` e a DLL correspondentes já compiladas, execute em um terminal x64 do Visual Studio:

```powershell
$env:PORTAL_NATIVE_DIR = 'C:/build/portal-native'
$env:PATH = "$env:PORTAL_NATIVE_DIR;C:/build/media-assets;$env:PATH"
cargo test --locked --release
cargo build --locked --release
```

Para montar uma instalação local com os modelos e runtimes que você já possui, use `package.ps1 -NativeBuild 'C:/build/portal-native' -RuntimeAssets 'C:/build/media-assets'`. Acrescente `-NextBoostEngine 'C:/caminho/framegen/engine'` para incluir o gerador externo. O resultado fica em `dist/psflow.exe`. Preserve as DLLs, os modelos e os shaders ao lado dele. [Estrutura dos runtimes locais](docs/frame-gen-vfg.pt-BR.md)

### Testes e releases

- PRs para `develop` e `main` e pushes nas duas branches executam a CI. Linux testa o receptor com dados controlados. Windows executa os testes Rust e nativos, compila em modo release e verifica a instalação, a atualização, o executável instalado e a desinstalação.
- Cada execução guarda os resultados por commit em JSON, JUnit e logs. O resumo no GitHub mostra contagens, falhas, duração e tamanho do pacote. A suíte de medição usa uma captura sintética de 1440p para verificar os cálculos. Desempenho de GPU e comportamento no PS5 são medidos em hardware. [Execuções e artefatos da CI](https://github.com/lippdev/PSFlow/actions/workflows/ci.yml)
- Abra `feature/<nome>` a partir de `develop` e envie um PR de volta. Para lançar, prepare `release/<versão>` a partir de `develop`, atualize `Cargo.toml`, `Cargo.lock` e `docs/releases/<versão>.md`, integre a preparação em `develop` e abra o PR **develop → main**. Correções urgentes partem de `hotfix/<nome>` e voltam para ambas as branches.
- Após o merge, a CI testa o commit de `main` e publica a tag, as notas, o instalador testado e `SHA256SUMS.txt`. Por padrão, tags beta geram pré-releases. Para publicar uma beta como **Latest** e oferecer a quem a instalar as próximas versões regulares, inclua a versão na [lista de releases regulares](docs/releases/regular-versions.txt). Repetir a publicação preserva o download existente. Os commits seguem Conventional Commits. [Workflow de publicação](.github/workflows/release.yml)

## Créditos

PSFlow deriva de **Veyra-NRVideo**, de Likely7 e colaboradores. Chiaki fornece o protocolo de Remote Play. O código do PSFlow é publicado sob a GPLv3. Os componentes distribuídos conservam seus avisos e licenças. [Proveniência e fontes correspondentes](docs/proveniencia.md) · [Licença do PSFlow](LICENSE)
