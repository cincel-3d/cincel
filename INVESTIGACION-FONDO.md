# Investigación: quitar el fondo del arte conceptual

> **Descartado el 9 de diciembre de 2026.** BiRefNet se implementó y funcionó, pero se quitó del proyecto: Cincel compite por ser liviano y no usa modelos de visión. El fondo se quita por color. Este documento queda como registro.

Fecha: 8 de diciembre de 2026. Máquina de prueba: Ryzen 7 7840HS, 15 GB de RAM, RTX 4060 Laptop (8 GB), Windows 11, Rust 1.99.1 `x86_64-pc-windows-gnullvm`.

## 1. Recomendación

- **Modelo:** BiRefNet *general* (v1, Swin-L, 1024×1024, MIT). ONNX oficial `BiRefNet-general-epoch_244.onnx` (972 MB). Para arte estilo anime o caricatura: ToonOut (BiRefNet afinado, MIT), a medir con hojas reales.
- **Motor:** `tract` 0.23.11 (Rust puro, MIT/Apache). En GPU con `tract-wgpu`; si no hay GPU, `tract` en CPU con varios hilos. Todo queda dentro del único binario. Sin DLL, sin Python, sin MSVC.
- **Medido aquí:** BiRefNet general en GPU tarda **1,1 s** por imagen. ONNX Runtime en CPU tardó 35,6 s y luego se quedó sin memoria. La máscara es la misma.
- **Descarga:** al primer uso se baja solo el `.onnx` a la caché, con SHA-256 fijado en el código. La URL es la release `v1` oficial de BiRefNet en GitHub.
- **Descartados por licencia:** RMBG-1.4, 2.0 y 3.0 (no comercial), BiRefNet-V2 y BEN3 (llevan DINOv3, con su propia licencia), ISNet de onnx-community (AGPL).

## 2. Modelos

Solo cuentan los pesos con licencia permisiva. "Calidad" usa las cifras que publica cada autor; no son comparables entre sí si cambian los datos de prueba.

| Modelo | Licencia de los pesos | Tamaño ONNX | Entrada | Calidad publicada | ¿Sirve? |
|---|---|---|---|---|---|
| **BiRefNet general** (Swin-L) | MIT | 972 MB fp32 (oficial); 490 MB fp16 (onnx-community) | 1024² | DIS-VD: S 0,911, wF 0,875, HCE 1069 | **Sí, el mejor permisivo** |
| BiRefNet_lite (Swin-T) | MIT | 224 MB fp32; 115 MB fp16 | 1024² | DIS-VD: S 0,882, wF 0,830, HCE 1175 | Sí, más rápido |
| BiRefNet_HR (general, 2048²) | MIT | 1098 MB fp32 (oficial) | 2048² | DIS-VD: S 0,927, wF 0,894, HCE 881 | Sí, más calidad; ~4 veces más cómputo (estimado, no medido) |
| BiRefNet_lite-2K | MIT | 331 MB fp32 | 2560×1440 | Sin cifra comparable | Sí |
| BiRefNet_dynamic | MIT | 972 MB fp32 | 256² a 2304² | "Robusto a cualquier tamaño" (sin cifra) | Sí |
| BiRefNet-matting / HR-matting / lite-matting | MIT | 972 / 1098 MB; lite solo en safetensors (89 MB) | 1024² / 2048² | P3M-500-NP: S 0,979 | Para bordes suaves (pelo, humo) |
| ToonOut (BiRefNet afinado en anime) | MIT (datos: CC-BY 4.0) | 974 MB fp32; 492 MB fp16 (export de terceros) | 1024² | Su prueba: precisión de píxel 95,3 % → 99,5 % | **Sí, para arte estilizado** |
| IS-Net DIS (`isnet-general-use`) | Apache-2.0 (repo xuebinqin/DIS) | 178 MB | 1024² | Peor que BiRefNet en DIS5K (artículo BiRefNet) | Sí, más antiguo |
| U²-Net / U²-Netp | Apache-2.0 | 175 MB / 4 MB | 320² | Base antigua (2020) | Solo como opción mínima |
| InSPyReNet | MIT (repo plemeri/InSPyReNet) | No revisado | No revisado | Evidencia débil, sin medir aquí | Posible, más trabajo |
| MODNet | Apache-2.0 (repo ZHKKKe/MODNet) | No revisado | No revisado | Hecho solo para retratos de personas | No para objetos |
| BEN2 Base | MIT (el modelo "full" es de pago) | 219–223 MB | 1024² | Sin cifra comparable | Posible; `tract` aún no lo carga (ver riesgos) |
| BEN3 (dic. 2026) | MIT **+ licencia DINOv3** (usa el codificador DINOv3) | 434 MB (rembg) | 1024² | Sin cifras públicas aún | **No**: hereda la licencia DINOv3 |
| BiRefNet-V2 (dic. 2026) | MIT **+ licencia DINOv3** | 1252 MB fp32; lite 144 MB | 1024² | DIS5K maxF 0,936 (v1: 0,896) | **No por licencia**; además solo hay pesos académicos (DIS5K), no de "uso general" |
| RMBG-1.4 / 2.0 / 3.0 (BRIA) | Uso no comercial (CC BY-NC 4.0 en 2.0 y 3.0) | 176 / 1024 MB | 1024² | Muy buena | **No** |
| ISNet de onnx-community | AGPL-3.0 | 176 MB | 1024² | — | **No** |

Dónde están los ONNX de BiRefNet:
- Oficial: release `v1` de github.com/ZhengPeng7/BiRefNet (todas las variantes, fp32).
- onnx-community en Hugging Face (fp32 y fp16, MIT).
- Copias en la release `v0.0.0` de rembg (MIT).

Nota: los ONNX v1 no usan el operador nativo `DeformConv`. Lo traen desarmado en `GatherND` y otras piezas. Eso es bueno: ONNX Runtime aún no implementa `DeformConv` nativo (issues 15572 y 20810 abiertos).

## 3. Motores de inferencia en Rust

Todo medido en esta PC: una imagen de 1024², tras calentar. "GPU" es la RTX 4060 Laptop: `tract-wgpu` elige la GPU de alto rendimiento (lo confirmé con `nvidia-smi`). La Radeon 780M integrada no la probé.

| Motor | Versión | gnullvm (esta PC) | Windows MSVC | Linux | macOS | ¿Rust puro? | BiRefNet_lite | BiRefNet general |
|---|---|---|---|---|---|---|---|---|
| **`tract-wgpu`** (GPU: DX12/Vulkan/Metal) | 0.23.11 | **Compila y corre** (probado) | Sí (en teoría, sin probar) | Sí (Vulkan) | Sí (Metal) | **Sí** | **0,52 s** | **1,13 s** |
| **`tract`** CPU | 0.23.11 | **Compila y corre** (probado) | Sí | Sí | Sí, también Intel | **Sí** | 32–34 s con 1 hilo; 21–24 s con 8 hilos | Sin medir (unas 2,5× más que lite, según tract) |
| `ort` + `load-dynamic` (CPU) | 2.0.0-rc.15 (ONNX Runtime 1.31) | **Compila y corre** (probado) | Sí | Sí (los binarios de pyke piden glibc ≥ 2.39) | Solo Apple Silicon (según la web de `ort`) | No: carga una DLL de C++ de 17 MB | 6,4–7,3 s en el mejor caso; hasta 50 s con la PC cargada | 35,6 s y luego **"bad allocation"** (sin memoria) |
| `ort` + `download-binaries` | 2.0.0-rc.15 | **No**: no hay binarios gnu/gnullvm | Sí | Sí | Solo ARM | No | — | — |
| `ort` + DirectML / CUDA (GPU) | 2.0.0-rc.15 | Sin probar (necesita otra DLL) | Sí, binarios de pyke | CUDA sí | No | No | Sin medir | Sin medir |
| `ort-tract` (API de `ort` sobre tract) | 0.5.0+0.23 | Rust puro | Sí | Sí | Sí | Sí | Igual que tract CPU | — |
| `candle` (port candle-birefnet) | — | Sin probar | — | — | — | Sí | Sin cifras; repo sin licencia, 2 estrellas | — |
| `burn` (port BiRefNet-Burn) | burn 0.22.1 | Sin probar (pide Rust ≥ 1.100; aquí 1.99.1) | — | — | — | Sí | Su autor dice que es "notablemente más lento" que ONNX Runtime | — |
| `burn-onnx` (importar ONNX) | — | Sin probar | — | — | — | Sí | `DeformConv` ya implementado (issue 122 cerrado); sin prueba con BiRefNet | — |
| `wonnx` | — | — | — | — | — | — | **Archivado** desde 2024 | — |

Detalles de la prueba:
- Los tres caminos dan la misma salida. Medias de logits con cuatro entradas distintas: ONNX Runtime −2,1252 / −1,6854 / −1,2591 / −0,8524; tract-wgpu −2,1250 / −1,6853 / −1,2590 / −0,8524. Modelo general: 13,7009 en ambos.
- Cambié la entrada en cada corrida para descartar resultados guardados.
- Arranque (cargar y preparar): tract-wgpu 24–27 s (lite) y 33 s (general); tract CPU 12–15 s; ONNX Runtime 6–17 s. Se paga una vez por proceso.
- Con el modelo general en GPU, el proceso usó 1,9 GB de RAM. Con lite, la GPU llegó a 6,0 GB de 8 GB ocupados (incluye otros programas).
- Los tiempos de CPU varían mucho: había otros programas y compilaciones abiertas.
- `onnxruntime.dll` oficial necesita `MSVCP140.dll` y `VCRUNTIME140.dll` (Visual C++ Redistributable).
- Tamaño de los ejecutables de prueba sin quitar símbolos: tract CPU 47 MB, tract CPU+GPU 61 MB, `ort` 0,6 MB más la DLL.

Qué dicen otros (tract, noviembre 2026):
- i7-1165G7 con 1 hilo: BiRefNet_lite pasó de 52,6 s a 33,2 s tras un arreglo (PR #3160). Coincide con lo medido aquí.
- Apple M2 con tract-wgpu: lite 4,0 s y general 10,1 s, frente a 5,3 s y 11,2 s de ONNX Runtime en CPU (PR #3187).
- La máscara de tract-wgpu coincide con ONNX Runtime con un error ≤ 10/255.

Por qué `tract` y no `ort`:
- Es el único camino que cumple "un solo binario, sin Python, sin DLL" y corre en gnullvm, MSVC, Linux y Mac (también Intel).
- En GPU fue el más rápido medido. En CPU es unas 3 veces más lento que ONNX Runtime, pero no se quedó sin memoria con el modelo general.
- `ort` queda como alternativa si un día se necesita un operador que tract no tenga.

## 4. Riesgos

- **Sin GPU o con poca VRAM:** tract-wgpu puede fallar. Con lite ya vi 6 GB ocupados en una GPU de 8 GB. Hay que caer a tract CPU de forma automática y decirlo en el JSON de salida.
- **CPU lenta:** en CPU, BiRefNet general puede tardar cerca de un minuto por imagen. Para hojas de referencia (pocas imágenes) es aceptable; conviene mostrar progreso.
- **Arranque lento:** tract-wgpu tarda 24–33 s en preparar el modelo. Conviene mantener el modelo cargado en el proceso del motor si se procesan varias hojas.
- **GPU elegida:** tract-wgpu siempre pide la GPU de alto rendimiento. No vi una opción para elegir otra.
- **tract cambia rápido:** las mejoras para BiRefNet son de octubre y noviembre de 2026. Fijar la versión exacta y tener una prueba que compare la máscara con un resultado guardado.
- **`ort` (si se usa):** sigue en versión candidata (rc.15). ONNX Runtime no da soporte a MinGW; funciona solo con `load-dynamic` (issue 189, y lo confirmé aquí). Necesita Visual C++ Redistributable en Windows. No soporta Mac Intel.
- **Memoria RAM:** tract CPU llegó a 4,5 GB en M2 con lite (issue #3169). ONNX Runtime en CPU se quedó sin memoria con el modelo general en esta PC de 15 GB.
- **Licencias "escondidas":** BiRefNet-V2 y BEN3 dicen MIT, pero sus pesos incluyen DINOv3 y deben seguir su licencia. Revisar siempre el codificador, no solo la etiqueta.
- **Datos de entrenamiento:** los pesos de BiRefNet son MIT, pero algunos conjuntos de datos usados tienen licencias de investigación. Riesgo bajo y común a todos los modelos; evidencia débil, no verificado a fondo.
- **Arte conceptual no es foto.** BiRefNet se entrenó sobre todo con fotos. En hojas con líneas finas puede cortar trazos. ToonOut existe por eso. Medir con hojas reales del proyecto antes de elegir el modelo por defecto.
- **Exports de terceros:** varios exports ONNX de BiRefNet fallan en algunos motores (p. ej. `bad_alloc` en ONNX Runtime Web). Usar el ONNX oficial y fijar su SHA-256.
- **`tract` y atención fusionada:** tract no carga `MultiHeadAttention` con `attention_bias` (issue #3251, BEN2 fp16). Los ONNX v1 de BiRefNet sí cargan (probado). Los otros modelos del diseño (SAM 2.1, MoGe-2, GeoCalib) no los probé con tract.

## 5. Fuentes

- BiRefNet (código, tabla de modelos, ONNX): https://github.com/ZhengPeng7/BiRefNet y release v1: https://github.com/ZhengPeng7/BiRefNet/releases/tag/v1
- Pesos y licencias en Hugging Face: https://huggingface.co/ZhengPeng7/BiRefNet , https://huggingface.co/ZhengPeng7/BiRefNet_lite , https://huggingface.co/ZhengPeng7/BiRefNet_HR
- ONNX de onnx-community: https://huggingface.co/onnx-community/BiRefNet-ONNX , https://huggingface.co/onnx-community/BiRefNet_lite-ONNX
- BiRefNet-V2 y su licencia DINOv3: https://github.com/ZhengPeng7/BiRefNet-V2
- ToonOut: https://huggingface.co/joelseytre/toonout y https://arxiv.org/abs/2509.06839
- BEN2: https://huggingface.co/PramaLLC/BEN2 ; BEN3: https://huggingface.co/PramaLLC/BEN3
- RMBG-2.0 (CC BY-NC 4.0): https://huggingface.co/briaai/RMBG-2.0 ; RMBG-3.0: https://huggingface.co/briaai/RMBG-3.0
- ISNet AGPL en onnx-community: https://huggingface.co/onnx-community/ISNet-ONNX ; DIS original (Apache-2.0): https://github.com/xuebinqin/DIS
- Modelos de rembg: https://github.com/danielgatis/rembg/releases/tag/v0.0.0
- `ort`: https://github.com/pykeio/ort (docs en `docs/content/setup/linking.mdx`, `platforms`, `backends`; lista de binarios en `ort-sys/build/download/dist.tsv`)
- `ort` y MinGW: https://github.com/pykeio/ort/issues/189 , https://github.com/pykeio/ort/issues/331 , https://github.com/pykeio/ort/issues/561
- ONNX Runtime sin `DeformConv` nativo: https://github.com/microsoft/onnxruntime/issues/15572 , https://github.com/microsoft/onnxruntime/issues/20810
- ONNX Runtime 1.31.0 para Windows: https://github.com/microsoft/onnxruntime/releases/tag/v1.31.0
- tract con BiRefNet: https://github.com/sonos/tract/issues/3159 , https://github.com/sonos/tract/pull/3160 , https://github.com/sonos/tract/issues/3169 , https://github.com/sonos/tract/pull/3170 , https://github.com/sonos/tract/pull/3185 , https://github.com/sonos/tract/pull/3187 , https://github.com/sonos/tract/issues/3251
- Crates de tract: https://crates.io/crates/tract-onnx , https://crates.io/crates/tract-wgpu (0.23.11, 27 nov 2026)
- Port en candle: https://github.com/developer0hye/candle-birefnet ; port en Burn: https://github.com/nusu-github/BiRefNet-Burn
- burn-onnx `DeformConv`: https://github.com/tracel-ai/burn-onnx/issues/122 ; wonnx archivado: https://github.com/webonnx/wonnx
- Crates de Rust para quitar fondo: `outline-core` (https://github.com/wyh2001/outline), `rembg-rs`, `rmbg` (usa RMBG-1.4, no comercial), `keying` (https://github.com/dev-caballero/keying). Todos usan `ort`.
