# Créditos e proveniência

[English](provenance.md) · **Português (Brasil)**

PSFlow é um trabalho derivado de [Veyra-NRVideo](https://github.com/Likely7/Veyra-NRVideo), de Likely7 e colaboradores. A base imediata é o [snapshot de VeloraNR](https://github.com/lippdev/veloranr/tree/4b95f2b9c23d09114e49365e701fa6b42d33add9) em `4b95f2b9c23d09114e49365e701fa6b42d33add9` (árvore `4e1c65e95de2289e2237527f6c7aa840e3f10d0e`). O código-fonte herdado inclui a interface Rust/GPUI, a ponte C++ e o patch do motor. A publicação em PSFlow altera nome e documentação, sem importar os commits anteriores. Os créditos dos colaboradores da base continuam registrados no repositório de origem.

- **Veyra-NRVideo:** renderer D3D12, motor e shaders da versão 2.2.2, revisão [`52481824847b6ad20c9872af1fa3575ff8b74141`](https://github.com/Likely7/Veyra-NRVideo/tree/52481824847b6ad20c9872af1fa3575ff8b74141). O build usa os dois arquivos de controle SDL da versão 2.2.1, revisão [`b9cc86aa9f68462ea740afe6104db4d5ce227aeb`](https://github.com/Likely7/Veyra-NRVideo/tree/b9cc86aa9f68462ea740afe6104db4d5ce227aeb). Veja os [avisos do upstream](https://github.com/Likely7/Veyra-NRVideo/blob/52481824847b6ad20c9872af1fa3575ff8b74141/THIRD_PARTY_NOTICES.md) e a [receita com as fontes fixadas](frame-gen-vfg.pt-BR.md).
- **PushFPS:** os passes de HUD usados via Veyra incluem trabalho de [DosukaSOL e colaboradores](https://github.com/DosukaSOL/PushFPS/tree/3be641ca70f8179838cef4a8ff6cc3117664d185), Copyright (C) 2026, GPL-3.0-or-later conforme os avisos do upstream.
- **Remote Play e mídia:** os autores de [chiaki-ng](https://github.com/streetpea/chiaki-ng/tree/0e16950165f06e5c3291537c2eeba6e852be7120) fornecem o protocolo e a sessão de Remote Play (AGPL-3.0-only com a exceção OpenSSL do upstream). [SDL 3.4.14](https://github.com/libsdl-org/SDL/tree/release-3.4.14) fornece suporte a controles. [FFmpeg](https://github.com/FFmpeg/FFmpeg), libdovi e as demais bibliotecas documentadas na receita de build fornecem componentes de mídia. As fontes e os avisos dos componentes usados pelo motor acompanham os pacotes de fonte correspondentes do Veyra.
- A interface usa GPUI. A fonte TTF Instrument Sans e sua licença OFL estão em `assets/`. O aplicativo também oferece um link para a ferramenta externa de consulta de Account ID do Pyrosoft. [GPUI](https://docs.rs/gpui/0.2.2/gpui/) · [Instrument Sans](https://github.com/Instrument/instrument-sans) · [Licença da fonte](../assets/OFL-Instrument-Sans.txt) · [Consulta de Account ID](https://pyrosoft.pro/psnid/)
- O instalador para Windows inclui o executável do PSFlow, a ponte de mídia, os shaders compilados e as bibliotecas do player. A pasta `licenses/` reúne os avisos e as licenças do build. O setup também inclui o runtime Next Boost 1.1.1 testado e os avisos dos componentes em `framegen/engine/`. O script do instalador verifica o SHA-256 do pacote. [Pacote Next Boost](https://github.com/lippdev/nextboost-updates/releases/tag/psflow-runtime-1.1.1)

### Fontes correspondentes ao pacote Windows

O arquivo `README.txt` dentro do ZIP (`LEIA-ME.txt` na primeira beta) aponta para o commit exato do PSFlow usado no build. Naquela revisão, o [script de compilação do Windows](../scripts/ci/windows-native.py) fixa o vcpkg, os SDKs e o libdovi. A [preparação do motor](../native/prepare-engine.ps1) verifica os arquivos de origem e aplica os patches locais. O [arquivo de versões do Rust](../Cargo.lock) identifica as dependências do aplicativo. Para obter seus fontes, execute `cargo vendor --locked` na revisão da release.

O upstream publica o motor, o FFmpeg com patches e as fontes de Remote Play e Dolby Vision nos [arquivos-fonte do Veyra 2.2.2](https://github.com/Likely7/Veyra-NRVideo/releases/tag/v2.2.2-sources). Os dois arquivos de controle SDL usados pelo PSFlow vêm dos [arquivos-fonte do Veyra 2.2.1](https://github.com/Likely7/Veyra-NRVideo/releases/tag/v2.2.1-sources). O arquivo `scripts/remoteplay/dependency-lock.json` dentro do motor identifica a revisão do Chiaki e as fontes das dependências de Remote Play.


## Interface aprovada

Os valores técnicos usam a [JetBrains Mono Regular v2.304](https://github.com/JetBrains/JetBrainsMono/tree/v2.304). O aplicativo incorpora o TTF original e distribui a [licença OFL da JetBrains Mono](../assets/OFL-JetBrainsMono.txt).

A marca e o ícone do aplicativo vêm do protótipo aprovado do PSFlow.

Os ícones da interface vêm de Lucide e estão cobertos por [LICENSE-Lucide](../assets/LICENSE-Lucide.txt). O app incorpora instâncias estáticas das fontes Bricolage Grotesque e Source Sans 3, derivadas dos arquivos da prévia. Consulte [OFL Bricolage Grotesque](../assets/OFL-BricolageGrotesque.txt) e [OFL Source Sans 3](../assets/OFL-SourceSans3.txt).

As instâncias vêm dos arquivos Latin `wght-normal.woff2` de `@fontsource-variable/bricolage-grotesque@5.3.0` e `@fontsource-variable/source-sans-3@5.3.1`. A família interna `PSFlow Bricolage` usa o desenho de 14 pt e a largura 100 da fonte da prévia. As instâncias novas e as Bricolage reexportadas gravam a família comum nos nomes legados e tipográficos e o peso de cada instância em `OS/2`. A remoção de `STAT` nessas instâncias evita que o nome do eixo óptico fixo participe do agrupamento de famílias pelo DirectWrite.
