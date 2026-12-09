# NVIDIA VFG interno: fonte, build e QA

[English](frame-gen-vfg.md) · **Português (Brasil)**

O PSFlow compila a ponte `portal_media` contra o renderer D3D12 de [Veyra 2.2.2](https://github.com/Likely7/Veyra-NRVideo/releases/tag/v2.2.2), commit `52481824847b6ad20c9872af1fa3575ff8b74141`. O [arquivo de fonte correspondente](https://github.com/Likely7/Veyra-NRVideo/releases/tag/v2.2.2-sources) contém o motor, o adaptador VFG e os shaders. Não contém o SDK binário nem os modelos da NVIDIA. O build do PSFlow não usa o launcher, a interface Qt, o atualizador ou uma DLL de ponte do upstream.

## O que roda

- **Proteção do HUD:** no VFG interno e acima de 1×, a opção existente habilita os quatro passes do motor: HUD estático, HUD dinâmico, mira central e legendas embutidas. Eles detectam sobre os próprios quadros A/B e recompõem só os pixels detectados nos sintéticos, antes da transformação de apresentação, na mesma grade de trabalho. A opção não ativa a restauração de HUD em todos os efeitos nem recolore quadros reais. Máscaras são heurísticas: HUD discreto, legendas fora da região de detecção e mira fora do centro podem não ser protegidos. O editor upstream de regiões manuais não é exposto aqui.
- **Prazo no Remote Play:** mantém a fase do quadro real B. Um sintético pode expirar pela sua própria janela ou um milissegundo antes de B, o que vier primeiro. A admissão não empilha outra geração VFG se a anterior ainda estiver no GPU, ou se a previsão já estourar a reserva do real. A fila existente mantém a ordem e a revisão/época; o descarte não libera texturas cujas fences ainda não concluíram. Isso não cancela trabalho de GPU já submetido. Em vídeo local, usa-se a agenda de arquivo original; a política nova é específica ao Remote Play com VFG ativo.
- **Warmup:** o motor 2.2.2 separa o primeiro A/B real de reset e de custo estável. A heurística de fase do 60→30 HDMI não foi portada para Remote Play. Não há novo suporte a Reflex, AL2, novos ajustes de driver ou mudança feita na rede/polling do PSFlow.
- **Estado aplicado:** `vfg-state` no `stream.log` informa 2×/1× aplicado, se o VFG chegou a submeter sintéticos, passes inicializados, Presents reais/sintéticos e expirações, por revisão. O estado de um passe não garante que ele detectou um elemento no quadro. Esses Presents são submissões de software, não latência física nem garantia de exibição.

O motor oficial não oferece o ID 8 (`XeFG XMX`) da ponte anterior. Uma preferência antiga com esse ID abre com FG desligado; o Intel XeSS FG padrão continua separado. A rotina de controle SDL da ponte usa os mesmos dois arquivos da versão anterior, verificados contra [Veyra 2.2.1](https://github.com/Likely7/Veyra-NRVideo/releases/tag/v2.2.1-sources), commit `b9cc86aa9f68462ea740afe6104db4d5ce227aeb`. O adaptador de PIN passa o ID do prompt exigido pela ABI nova. A troca do motor traz as demais diferenças upstream do núcleo; uma compilação não substitui regressão em um console real.

## Compilar sem Qt (Windows x64)

Em um terminal de desenvolvedor x64 do VS 2022, com Windows SDK/DXC, CMake 3.24+, Ninja, Python 3, Git e Rust MSVC:

```powershell
$work = 'C:/build/psflow-vfg'
$engine = ./native/prepare-engine.ps1 -Destination "$work/engine"
cmake -S native -B "$work/native" -G Ninja -DCMAKE_BUILD_TYPE=Release `
  "-DVEYRA_SOURCE_DIR=$engine" `
  "-DVEYRA_FFMPEG_ROOT=$ffmpeg" "-DVEYRA_LIBDOVI_ROOT=$dovi" `
  "-DVEYRA_RP_CHIAKI_SOURCE_DIR=$chiakiStage" "-DVEYRA_RP_CHIAKI_VERIFY_DIR=$chiakiClean" `
  "-DCMAKE_PREFIX_PATH=$nativePrefixes" "-DPKG_CONFIG_EXECUTABLE=$pkgconf" `
  "-DOPENSSL_ROOT_DIR=$openssl" "-DSDL3_DIR=$sdlConfig" `
  "-DVEYRA_CUDA_DRIVER_INCLUDE_DIR=$cudaHeaders" "-DVEYRA_NVENC_HEADERS_ROOT=$nvencHeaders" `
  "-DVEYRA_DLSS_SDK_ROOT=$dlssSdk" "-DVEYRA_NVOF_SDK_ROOT=$opticalFlowSdk" `
  -DVEYRA_ENABLE_D3D12_DEBUG=OFF -DVEYRA_ENABLE_EXPERIMENTAL_DLSSNR=ON
cmake --build "$work/native" --target portal_media remote_vfg_policy_test remote_connection_test
ctest --test-dir "$work/native" -R '^remote_(vfg_policy|connection)$' --output-on-failure
$env:PORTAL_NATIVE_DIR = "$work/native"
cargo build --locked
```

Na reprodução remota, o player mantém o vídeo original em movimento enquanto prepara a super-resolução em segundo plano ao partir de uma cadeia sem efeitos. A troca ocorre quando o novo processamento está pronto. O FG externo recebe a mesma superfície de vídeo durante a preparação.

Em `stream.log`, `present-cost` informa se a SR estava ativa e divide o tempo de preparação entre a consulta ao cliente da janela, o estado da janela, a preparação de escala e HDR, a leitura da superfície e a atualização de tamanho e metadados. Uma apresentação de 80 ms ou mais gera uma amostra imediata. Esses tempos de CPU ajudam a investigar travadas entre quadros durante a partida.

Para reproduzir a ativação, compile também o alvo `remote_sr_replay_test` e coloque o executável ao lado das dependências do pacote. Execute `remote_sr_replay_test.exe <vídeo-1080p60> <arquivo-de-log>` com um clipe de pelo menos 20 segundos e uma GPU compatível com RTX Video SR. O teste usa o agendador ao vivo, solicita saída 2560×1440, conta apresentações do vídeo original durante a preparação, espera a primeira apresentação ampliada e exercita cancelamento e reabertura.

Os caminhos acima apontam para prefixos de desenvolvimento x64, não para uma instalação do app:

| Componente | Fonte e versão |
| --- | --- |
| FFmpeg e libdovi | Prefixo FFmpeg 9 com headers, `.lib` e `share/ffmpeg/FindFFMPEG.cmake` para avcodec, avformat, avutil, avfilter, swresample, swscale; [FFmpeg 9.0.2 com patches oficiais e libdovi](https://github.com/Likely7/Veyra-NRVideo/releases/tag/v2.2.2-sources). Use as DLLs da mesma ABI e inclua dav1d. |
| Chiaki e SDL | `scripts/remoteplay/dependency-lock.json` e `verify-chiaki-stage.py` da fonte fixada para a revisão `0e16950165f06e5c3291537c2eeba6e852be7120`, patches e submódulos. O prefixo MSVC inclui SDL 3.4.14 estático, Opus, OpenSSL, libevent, miniupnpc, json-c; disponibilize `protoc` e o módulo Python `protobuf` para nanopb. O build oficial 2.2.2 reutiliza o arquivo de fonte correspondente de Remote Play de 2.2.1. |
| APIs GPU | CUDA Driver headers 12.9, NVENC headers `n13.0.19.1`, SDK DLSS/NGX 310.7 e Optical Flow 5.0.7; o build usa a DLL CUDA do driver, nunca copia `nvcuda.dll`. Outros SDKs do motor são opcionais e configurados pelos parâmetros upstream. |

O empacotador existente recebe `-NativeBuild "$work/native"`, `-RuntimeAssets` e um `-Destination` novo. Monte `RuntimeAssets` com as dependências da ponte e com os shaders compilados em `$work/native/veyra/shaders`. Não reutilize shaders de uma versão diferente. Para VFG, extraia **sem instalar** o [wheel Maxine Windows](https://pypi.nvidia.com/nvidia-vfx/nvidia_vfx-0.2.0.0-cp311-cp311-win_amd64.whl), SHA-256 `5aaf6a42bc6b6dbbf52fcb714194c994a6893cbbf7ada38bc2165a1f83e4a6fc`. De `nvvfx/libs`, coloque `NVVideoEffects.dll`, `NVCVImage.dll`, `nvVFXVideoFrameGeneration.dll`, `nvngxruntime.dll` e `cudart64_12.dll` em `runtime/nvidia-vfg`; mantenha os avisos e termos do wheel em `licenses/nvidia-vfg`. A inicialização ainda depende de adaptador, driver, modelo, resolução e memória; RTX 30 (SM86) usa a compatibilidade experimental do upstream.

**Licenças.** A fonte do motor e os passes de HUD são GPL-3.0; veja `LICENSE` e `THIRD_PARTY_NOTICES.md` na fonte correspondente, incluindo a atribuição ao PushFPS (`GPL-3.0-or-later`). O [exemplo oficial Maxine](https://github.com/NVIDIA-Maxine/VFX-SDK-Samples/tree/52011f89c1741d06b40ea312af1f20be8be9ec62) é MIT e não é incorporado. O SDK binário (inclusive a DLL de efeito com modelos), runtime CUDA e pesos não herdam MIT ou GPL: o wheel inclui os termos NVIDIA de software, de produtos de IA, a licença de modelo e avisos de terceiros. Termos de modelo não autorizam, por si sós, a publicação de um pacote com o SDK. O repositório não inclui esses arquivos. Montar um pacote de QA para teste local não concede autorização de redistribuição.

## Teste simples com o mesmo vídeo

Para medir a apresentação isoladamente, compile o alvo upstream `veyra_present_scaling_tests` e execute `veyra_present_scaling_tests.exe --shader-dir dist/shaders` com os shaders do pacote que está sendo avaliado. O teste usa tempos de GPU e verifica a imagem em ampliação, redução, rotação e HDR. Na redução de 4K para 720p o apresentador pula linhas de peso zero. O passe de redução da Super Resolução também calcula apenas os pesos que cada pixel usa. Ao comparar builds, mantenha o adaptador, as dimensões e o conteúdo iguais e alterne a ordem das rodadas.

Para comparar Frame Gen e Super Resolução no player, use o mesmo clipe de 1080p60, saída de 1440p e geração 2×. Faça quatro rodadas na ordem anterior, nova, nova, anterior. Confirme no `stream.log` qual gerador, upscaler e provedor de fluxo óptico foram usados. Entre os quadros 240 e 660, compare a mediana dos valores de `gpuFlowP95Ms`, `gpuFgBatchP95Ms` e `gpuSrP95Ms` por rodada. Confira também as submissões e expirações no fechamento da sessão.

Na RTX 3070, o FSR 3.1 usou fluxo óptico NVIDIA e manteve 119–120 submissões/s nas quatro rodadas com a mudança em `FlowFill`. O P95 do fluxo variou de 7,30 a 7,61 ms antes e de 7,15 a 7,65 ms depois. O ganho isolado apareceu em regiões de cor repetida, onde a busca pôde terminar cedo. Nos testes D3D12, os dois modos de `FlowFill` produziram os mesmos vetores da versão anterior em cinco cenas. O passe `FlowClaim` do FidelityFX também manteve os resultados nas cinco cenas. Para validar desempenho em Radeon, repita a comparação nesse hardware com o provedor de fluxo FidelityFX ativo.

Abra `psflow.exe --test-video "C:/QA/30fps-hud.mp4"`. No painel **Frame Generation**, selecione **Interno** e **NVIDIA VFG (interno)**. Compare **Desligado (1×)**, **2× com Proteção automática do HUD desligada** e **2× com a proteção ligada**. Para não perder o início do vídeo, escolha a condição, encerre e abra o mesmo clipe de novo. Mantenha janela, monitor e restantes filtros iguais. Aguarde a confirmação no painel ou confira `vfg-state` em `%LOCALAPPDATA%/VeloraNR-test-video/stream.log`; se não houver `vfgPresented=true` nas rodadas 2×, não compare o resultado como NVIDIA VFG. Use a pista sem HUD como referência visual, não como se fosse um canal de HUD do console. Teste perdas de prazo e a cadência do Remote Play separadamente; o arquivo não passa pela fila de rede/decodificação do PS5.
