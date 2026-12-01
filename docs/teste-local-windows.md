# Revisar a build local do PSFlow no Windows

Monte o pacote local com `package.ps1`, como indicado no [README](../README.md), e copie-o para uma pasta descartável, como `target\qa-pip\native`. Use seu próprio clipe sintético `qa-motion.mp4` junto de `psflow.exe` e da ponte `portal_media.dll`. Para comparar com a ponte antiga, se já tiver uma cópia compatível, prepare outra pasta com o mesmo EXE e a ponte de controle. Nenhum desses arquivos é distribuído neste repositório. Não substitua arquivos da instalação ou do Lipp Portal.

A foto aprovada é opcional em `assets\ps5-studio.jpg`, relativa à pasta do executável. Ela não faz parte do Git. Sem a foto, o painel usa o fundo padrão e o EXE funciona normalmente.

No PowerShell, na raiz do worktree, execute:

```powershell
$pkg = (Resolve-Path '.\target\qa-pip\native').Path
$qa = Join-Path ([IO.Path]::GetTempPath()) ('PSFlow-revisao-' + [guid]::NewGuid())
New-Item -ItemType Directory -Path $qa | Out-Null
$original = $env:LOCALAPPDATA
try {
    $env:LOCALAPPDATA = $qa
    Start-Process -FilePath (Join-Path $pkg 'psflow.exe') -WorkingDirectory $pkg -ArgumentList @(
        '--test-video', ('"' + (Join-Path $pkg 'qa-motion.mp4') + '"')
    )
} finally {
    $env:LOCALAPPDATA = $original
}
Join-Path $qa 'VeloraNR-test-video'
```

O nome histórico dessa pasta de vídeo de teste foi mantido por compatibilidade. O modo Remote Play continua usando `PortalPS5`, separado dela.

O modo de vídeo usa a pasta indicada para log, ajustes e perfil, sem iniciar descoberta de consoles. F9 abre PiP quando Next Boost está desligado. Você pode navegar pelo painel, cancelar ou confirmar um reset e verificar `quality.json` e `bitrate.txt` no diretório descartável. O limite de banda só vale na próxima conexão; sem um PS5, verifique o valor salvo, não o tráfego.

Para testar a confirmação de desvinculação sem console, use uma **nova** pasta `$qa`. Antes de abrir o app, crie `VeloraNR-test-video` dentro dela e grave um arquivo de texto sintético chamado `console.dat` nesse diretório. Na linha do `Start-Process`, use um nome de vídeo inexistente dentro de `$qa` em vez de `qa-motion.mp4`. Isso abre o painel sem uma sessão ativa. Em **Configurações**, cancelar preserva o arquivo; confirmar remove só o `console.dat` descartável. Não use **Conectar**, **Acordar** ou **Vincular** com a fixture, e não copie um perfil real para o teste.
