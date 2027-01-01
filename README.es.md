# PSFlow

[English](README.md) · [Português (Brasil)](README.pt-BR.md) · **Español**

Juega con tu PlayStation 5 desde un PC Windows a través de la red local. PSFlow procesa el vídeo con la GPU del PC. Durante la partida puedes ajustar la imagen o abrir el panel lateral para comprobar cuánto vídeo llega de la consola.

[**Descargar para Windows x64**](https://github.com/lippdev/PSFlow/releases/latest/download/PSFlow-Setup.exe) · [Notas de la versión en inglés](docs/releases/0.1.0-beta.7.md) · [Pruebas en main](https://github.com/lippdev/PSFlow/actions/workflows/ci.yml?query=branch%3Amain)

## Conecta tu PS5

1. En un PC Windows x64 con GPU y controlador compatibles con Direct3D 12, ejecuta `PSFlow-Setup.exe`. El instalador añade PSFlow al menú Inicio de tu cuenta y abre la aplicación. Si Windows indica que falta una DLL `VCRUNTIME` o `MSVCP`, instala el paquete redistribuible de Visual C++ para x64. [Descarga de Microsoft](https://learn.microsoft.com/es-es/cpp/windows/latest-supported-vc-redist)
2. PSFlow se abre en inglés. Selecciona **Settings → Language → Español**. El cambio es inmediato y se conserva al volver a abrir el programa y al probar vídeos locales.
3. Conecta el PC y el PS5 a la misma red. En la consola, abre **Ajustes → Sistema → Uso a distancia**, activa la función y selecciona **Emparejar dispositivo** para obtener un código temporal. [Guía de PlayStation](https://www.playstation.com/es-es/support/games/remote-play-settings/)
4. En PSFlow, selecciona **Emparejar consola**. Elige el PS5 que aparece en la red o introduce su dirección IP. Escribe el ID de tu cuenta de PSN y los ocho dígitos que aparecen en el televisor. Selecciona **Conectar** para empezar a jugar. Windows protege el perfil en `%LOCALAPPDATA%\PortalPS5`.

**Emparejamiento local.** Si ya tienes el ID de la cuenta del usuario activo, omite la consulta en línea. Introduce el ID en decimal, Base64 de Chiaki (conserva el `=` final) o hexadecimal con el prefijo `0x`. Si solo contiene dígitos, PSFlow lo interpreta como decimal. La conversión se realiza en el PC. El PS5 debe permitir el Uso a distancia para ese usuario y emitir un código válido. Esto también se aplica a las consolas modificadas. La compatibilidad depende de la consola y del firmware.

Para probar el reproductor con un archivo, selecciona **Vista general → Probar vídeo local** o ejecuta `psflow.exe --test-video "C:/videos/prueba.mp4"`. Este modo guarda por separado los ajustes de vídeo y los registros. [Guía de reproducción local en inglés](docs/local-playback.md)

Antes de conectar, elige la resolución de la transmisión (720p o 1080p), el códec (H.265 o H.264), el rango dinámico y el bitrate. HDR requiere H.265. PSFlow recuerda tus ajustes en la próxima conexión.

## Actualizaciones y comentarios

Cuando hay una versión nueva, PSFlow muestra un aviso en la pantalla principal. Selecciona **Ver actualización → Descargar actualización** para descargarla desde la aplicación. Cuando quieras instalarla, elige **Instalar y reiniciar**. PSFlow verifica el instalador, vuelve a abrirse y conserva el emparejamiento y los ajustes. También puedes buscar una versión nueva en **Ajustes → Actualizaciones de la aplicación**.

En **Ajustes → Enviar comentarios en GitHub**, el navegador abre un informe con la versión de PSFlow, la plataforma y el idioma de la interfaz. Edita el título y la descripción antes de publicarlo con tu cuenta de GitHub.

## Durante la partida

| Control | Función |
|---|---|
| **F10** o borde izquierdo del vídeo | Abre **Ajustes rápidos**. Usa la chincheta para mantener visible el panel lateral. |
| **Transmisión** | Muestra la tasa de bits recibida durante el último segundo, el límite actual, los fotogramas por segundo recibidos y decodificados y los fotogramas perdidos desde el inicio de la sesión. El nuevo límite se aplica en la próxima conexión. |
| **Conexión inestable** | Aparece sobre el juego cuando se detectan pérdidas o interrupciones. Desaparece tras tres segundos de recepción estable. |
| **F11** | Alterna la pantalla completa sin bordes. |
| **F9** | Vuelve al panel con imagen en imagen y pausa la captura externa hasta que amplíes el vídeo. Selecciona **Ampliar** para volver al reproductor. |
| **Espacio** | Pausa o reanuda la reproducción cuando el motor lo permite. El fotograma actual sigue visible. |

**Tab** recorre los controles del panel lateral. **Re Pág/Av Pág** desplaza el contenido y **Esc** cierra primero el selector y después el panel.

### Imagen y generación de fotogramas

El instalador incluye el reproductor, el puente de Uso a distancia, las bibliotecas de vídeo y los shaders. Las funciones que emplean modelos o componentes de los fabricantes requieren una GPU compatible y esos archivos instalados.

| Función | Dónde se ajusta |
|---|---|
| Superresolución y suavizado de bordes | En **Filtros y escalado** o **Ajustes rápidos**. El vídeo original sigue reproduciéndose mientras una sesión compatible prepara la superresolución. |
| Reducción de ruido DLSS | En **DLSS 5**. Con los componentes instalados puedes elegir la variante optimizada para RTX 20/30/40 o la original para RTX 50. |
| NVIDIA VFG interno | En **Generación de fotogramas → Interno**. La protección del HUD conserva los elementos detectados de la interfaz en los fotogramas generados. [Guía de VFG en inglés](docs/frame-gen-vfg.md) |
| Captura Next Boost | En **Generación de fotogramas → Externo · Next Boost**, con el motor externo instalado. Puedes elegir de 2× a 6×, protección del HUD, cola de baja latencia y contador de FPS finales. [Configuración y mediciones en inglés](docs/frame-gen-next-boost.md) |

En **Ajustes rápidos → Medir la cadencia · 15 s**, PSFlow registra las presentaciones de fotogramas enviadas a Windows. **Abrir informe** muestra la carpeta con `apresentacoes.csv`, `resumo.csv` y `sessao.log`. Para comparar dos ejecuciones a 1440p, usa el mismo vídeo, GPU, resolución y multiplicador. [Procedimiento en inglés](docs/frame-gen-vfg.md)

## Desarrollo y traducciones

La interfaz usa Rust y GPUI. El puente C++ conecta el reproductor con D3D12, Chiaki, FFmpeg y SDL. Las pruebas se ejecutan en cada cambio de `develop` y `main`. Cuando pasan en `main`, el flujo de publicación sube el instalador probado y su suma SHA-256. [Compilación y pruebas](README.md#development) · [Proponer otro idioma](https://github.com/lippdev/PSFlow/issues/19)

PSFlow deriva de **Veyra-NRVideo**, de Likely7 y colaboradores. Chiaki proporciona el protocolo de Uso a distancia. El código de PSFlow se publica bajo la GPLv3. Los componentes conservan sus licencias. [Créditos y fuentes](docs/provenance.md) · [Licencia](LICENSE)
