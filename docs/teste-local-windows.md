# Revisar a build local do PSFlow no Windows

[English](local-playback.md) · **Português (Brasil)**

Monte o pacote local com `package.ps1`, como indicado no [README](../README.pt-BR.md), e copie-o para uma pasta descartável, como `target\qa-pip\native`. Use seu próprio clipe sintético `qa-motion.mp4` junto de `psflow.exe` e da ponte `portal_media.dll`. Para comparar com a ponte antiga, se já tiver uma cópia compatível, prepare outra pasta com o mesmo EXE e a ponte de controle. Nenhum desses arquivos é distribuído neste repositório. Não substitua arquivos da instalação ou do Lipp Portal.

O pacote incorpora a marca e a arte ASCII do protótipo aprovado. As fontes e os ícones licenciados são identificados em [Proveniência](proveniencia.md).

No PowerShell, na raiz do worktree, execute:

```powershell
$pkg = (Resolve-Path '.\target\qa-pip\native').Path
$qa = Join-Path ([IO.Path]::GetTempPath()) ('PSFlow-revisao-' + [guid]::NewGuid())
New-Item -ItemType Directory -Path $qa | Out-Null
$original = $env:PSFLOW_PROFILE_DIR
try {
    $env:PSFLOW_PROFILE_DIR = $qa
    Start-Process -FilePath (Join-Path $pkg 'psflow.exe') -WorkingDirectory $pkg -ArgumentList @(
        '--test-video', ('"' + (Join-Path $pkg 'qa-motion.mp4') + '"')
    )
} finally {
    $env:PSFLOW_PROFILE_DIR = $original
}
Join-Path $qa 'test-video'
```

Quando definida, a variável `PSFLOW_PROFILE_DIR` direciona o perfil e as preferências de Remote Play para a pasta indicada. O teste de vídeo usa a subpasta `test-video`. Sem essa variável, os caminhos históricos em `LOCALAPPDATA` continuam em uso.

O modo de vídeo usa a pasta indicada para log, ajustes e perfil, sem iniciar descoberta de consoles. F9 abre o PiP e pausa o Next Boost. Expandir retoma a captura. Você pode navegar pelo painel, cancelar ou confirmar um reset e verificar `quality.json` e `bitrate.txt` no diretório descartável. O limite de banda só vale na próxima conexão; sem um PS5, verifique o valor salvo, não o tráfego.

Com a ponte atualizada, pressione **Espaço** para pausar. Confira a indicação **Pausado** e aguarde duas amostras de `session-sample` com o mesmo contador de quadros. Pressione **Espaço** novamente e confira que o contador volta a avançar no mesmo `videoHwnd`.

Para testar a confirmação de desvinculação sem console, use uma **nova** pasta `$qa`. Antes de abrir o app, crie `test-video` dentro dela e grave um arquivo de texto sintético chamado `console.dat` nesse diretório. Na linha do `Start-Process`, use um nome de vídeo inexistente dentro de `$qa` em vez de `qa-motion.mp4`. Isso abre o painel sem uma sessão ativa. Em **Configurações**, cancelar preserva o arquivo; confirmar remove só o `console.dat` descartável. Não use **Conectar**, **Acordar** ou **Vincular** com a fixture, e não copie um perfil real para o teste.
