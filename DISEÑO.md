# Cincel — Documento de diseño

*Motor 3D para IAs. Fecha: 2026-12-08. Licencia: MIT OR Apache-2.0.*

## 1. Qué es y por qué

Un motor de modelado 3D sin ventana, hecho para que una IA construya modelos listos para juegos (Unity, Godot, Roblox, web) e impresión 3D, rápido y gastando pocos tokens.

Compite con Sculta (antes Forma). Sculta acertó en la idea, pero falla en lo de fondo:

| Problema de Sculta | Prueba | Nuestra respuesta |
|---|---|---|
| Booleanos propios que fallan | 64 de 800 cortes al azar fallan (issue #190); placa de 400 agujeros: 4–11 s (#193) | `manifold-rust`: 0 fallos en la misma prueba, 0,16 s |
| "Modo estricto" que deja pasar mallas rotas | #1, #10, #24, #34, #93 | Validación independiente del booleano, probada contra un oráculo en CI |
| Lenguaje propio limitado (sin listas, sin `if`) | #247: un carro necesitó un script de 198 KB | TypeScript normal |
| No sirve para juegos (UV, colores, multimaterial) | #167, #65, #67, #68; el video concluye "Blender sigue haciendo falta" | Tubería de juego completa sin Blender |
| Sin referencia, regla ni comparación | Ni el motor ni sus proyectos hermanos lo traen | Receta integrada (sección 5) |
| Resultados distintos en nativo y WASM | #210 | Matemática determinista (`libm`) en todo el motor |
| Benchmark de 6 tareas, sin prompts publicados | Informe del propio autor | Benchmark abierto, con prompts, semillas y conjunto oculto |

**Regla de sala limpia:** Sculta es GPL-3 hasta que termine su cambio de licencia (#362). No se lee ni se copia su código. Las ideas y el comportamiento público sí se pueden estudiar.

## 2. Metas medibles

- **Booleanos:** 0 fallos en 800 casos al azar y en un subconjunto de Thingi10K.
- **Velocidad del motor:** recalcular un cambio típico en menos de 10 ms. Vista previa de 512 px en menos de 5 ms.
- **Tokens:** cada respuesta del motor ocupa 150 tokens o menos si no lleva imagen.
- **De arte conceptual a modelo de juego** (un arma, por ejemplo): menos de 10 minutos y menos de 1,5 M de tokens. En el video, Blender y Sculta tardaron unos 40 minutos y 3 M de tokens por modelo.
- **Parecido al arte:** 95 % o más de contorno, con cada pieza en su sitio.
- **Exportación:** el GLB pasa el validador oficial de Khronos e importa limpio en Unity 6, Godot 4 y Roblox.

## 3. Principios

1. **El motor hace las cuentas y la IA decide.** Medir, validar, cortar y desplegar UVs es matemática. La IA nunca adivina una medida que el motor puede calcular.
2. **Código normal, no un lenguaje inventado.** La IA escribe TypeScript. Las IAs actuales y futuras ya lo dominan, y los lenguajes nuevos multiplican los errores de sintaxis.
3. **Números antes que imágenes.** Primero el error, luego las medidas y por último la imagen, y solo si hace falta. Es el orden que más ayuda según los estudios (CADSmith, VISTA-CAD).
4. **Todo es una transacción.** Si un paso falla o empeora el modelo, se deshace solo.
5. **Nombres fijos.** Las piezas, caras y anclas tienen nombre y lo conservan a través de los cortes.
6. **Determinista.** El mismo script da los mismos bytes en Windows, Linux y el navegador.
7. **Solo dependencias abiertas.** `cargo-deny` bloquea GPL, LGPL y AGPL en CI.

## 4. Arquitectura

Rust, un workspace con crates por responsabilidad:

| Crate | Qué hace | Base |
|---|---|---|
| `geom` | Malla half-edge en arreglos, etiquetas, nombres persistentes, predicados exactos | Propio + `robust` |
| `kernel-mesh` | Booleanos, extrusión, revolución, casco convexo, Minkowski | `manifold-rust` con la política "exacto, y robusto de respaldo" (ver [FASE0.md](FASE0.md)) |
| `kernel-brep` | Redondeos, vaciado, barridos, lofts, STEP con superficies analíticas | `arris`, confirmado en la fase 0; `solidcore` queda de reserva |
| `kernel-sdf` | Formas orgánicas y mezclas suaves | `fidget` (MPL-2.0) → malla manifold |
| `ops` | Bisel, subdivisión con pliegues, decimado, remallado | Propio + `subdiv-kernels` + `cincel-simplify` (puerto de meshoptimizer a Rust, idéntico bit a bit) |
| `graph` | Grafo de operaciones con caché por nodo: solo se recalcula lo que cambió. Junta los cortes consecutivos en uno solo (28 veces más rápido, fase 0) | Propio |
| `script` | Ejecuta TypeScript: quita los tipos y corre el código | `oxc` (quitar tipos) + `rquickjs` (QuickJS-ng, ~1–2 MB, MIT) |
| `render` | Rasterizador CPU determinista: vistas, IDs por pieza, contornos, cámaras calibradas | Propio |
| `reference` | Importar arte, calibrar escala, regla, ficha de piezas, comparación | Propio + `imageproc`; modelos opcionales (ver 5.6) |
| `uv` | Cartas + LSCM + SLIM + empaquetado | Propio, comparado contra xatlas |
| `texture` | Paleta, pintura proyectada desde el arte, colores por vértice | Propio |
| `export` | GLB, 3MF, STL, OBJ, STEP, ajustes por motor de juego, LODs, colisiones | `gltf-json`, `lib3mf`, `cincel-simplify`, `parry3d` |
| `mcp` | Servidor MCP (biblioteca; lo arranca `cincel mcp`) | Propio |
| `wasm` | Paquete npm: el mismo motor en el navegador y en Node | `wasm-bindgen` |
| `bench` | Benchmark contra Blender, Sculta, three.js puro y CadQuery | Propio |

El código del script es solo orquestación: llama al motor y la geometría pesada corre en Rust. Por eso un intérprete pequeño como QuickJS basta. En el navegador y en Node corre con el JavaScript del anfitrión: `cincel-script` sin QuickJS (opción `quickjs` apagada) quita los tipos y registra cada llamada, y el paquete corre el preludio y el script en un contexto nuevo (`vm` en Node, un iframe oculto en el navegador).

## 5. Cómo trabaja la IA

### 5.1 Herramientas MCP (7, unos 1.800 tokens en total; el cliente las guarda en caché)

| Herramienta | Uso |
|---|---|
| `run` | Ejecuta TypeScript dentro de una transacción. Devuelve un resumen corto de cambios. |
| `look` | Vistas, cortes o superposición con el arte. Solo cuando la IA lo pide. |
| `measure` | Distancias, holguras, grosor de pared, choques entre piezas, ficha contra modelo. |
| `history` | Puntos de control, deshacer y ramas para probar variantes. |
| `reference` | Importa el arte, calibra la escala, genera la regla y guarda la ficha. |
| `export` | GLB, STL, 3MF, STEP y ajustes para Unity, Godot o Roblox; modelos de Minecraft. |
| `profile` | Muestra o cambia el perfil de destino y lo guarda en `cincel.toml`. |

La documentación se carga solo cuando se pide (recurso `docs`), para no gastar tokens en cada turno.

### 5.2 Ejemplo de script

```ts
const body = box({ width: 320, depth: 40, height: 60, name: "body" }).bevel({ edges: "vertical", radius: 4 });
const barrel = cylinder({ radius: 9, length: 220, axis: "x", name: "barrel" })
  .attach({ anchor: "-x", to: body.anchor("+x"), offset: { z: 18 } });
const grip = box({ width: 40, depth: 34, height: 110, name: "grip" })
  .attach({ anchor: "top", to: body.anchor("bottom"), at: { x: -90 } })
  .rotate({ y: -12 });
model({ units: "mm", parts: [body, barrel, grip.cut(cylinder({ radius: 4, length: 50 }))] });
```

- Las medidas se nombran por eje: `width` = X, `depth` = Y, `height` = Z. Así se evita confundir los ejes.
- Las piezas se colocan por anclas (`attach`), no con coordenadas sueltas. Colocar piezas es lo que más fallan las IAs.

### 5.3 Respuesta del motor (150 tokens como máximo)

Primera ejecución de la torreta de `examples/torreta.ts` (403 caracteres, unos 135 tokens):

```
v0 ok 71ms mm | +6 | 4758 tris
+ base 80x80x12 at [0,0,6] vol 59000 holes 24
+ ring 72x72x4 at [0,0,14] vol 4085 holes 1
+ hull 60x50x30 at [0,0,31] vol 82800
+ barrel_left 8x70x8 at [-15,-60,34] vol 2133 holes 1
+ barrel_right 8x70x8 at [15,-60,34] vol 2133 holes 1
+ radar 12x12x17.4 at [20,15,54.7] vol 444.6
touch: base-ring, ring-hull, hull-barrel_left, hull-barrel_right, hull-radar
checks 6/6 ok
```

Los triángulos van en total en el encabezado; los de cada pieza los da `measure`. Si una respuesta pasara de 450 caracteres, se quitan primero las líneas de contacto y separación y después las últimas piezas, con una línea que dice cuántas faltan. Los solapes, avisos y comprobaciones fallidas no se quitan nunca.

Los errores siguen siempre el mismo formato: causa, línea y arreglo. Si la IA escribe un nombre que no existe, el motor sugiere el correcto ("¿quisiste decir `cylinder`?") y deshace el paso solo.

### 5.4 Ahorro de tokens (el gasto real está en la entrada)

Saltline, el FPS de Fable 5.2, gastó 445 M de tokens de entrada contra 2,7 M de salida. Por eso el ahorro se busca en lo que la IA tiene que leer:

- **Estado persistente.** La IA nunca reenvía el script entero. Cambia una pieza por su nombre y solo esa rama del grafo se recalcula.
- **Respuestas en deltas.** Solo llega lo que cambió.
- **Imágenes solo a pedido.** Una sola superposición de ~768 px (unos 800 tokens) en vez de cuatro capturas.
- **Descripciones de herramientas estables.** No cambian entre turnos, así se aprovecha el caché de prompts.
- **Comprobaciones automáticas en cada `run`:** estanqueidad, choques, ficha y operaciones que no hicieron nada. La IA no gasta un turno en mirar.

### 5.5 Velocidad: menos turnos

- **Una llamada hace todo:** construir, validar, comparar con la ficha y, si se pide, renderizar.
- **Hacer y comprobar en la misma llamada:** `expect("tapa").touches("cuerpo")` en el script; solo vuelven las comprobaciones que fallan. Los cambios pequeños se mandan como parches (`edits`), no reescribiendo el script. Ver `INVESTIGACION-VELOCIDAD.md`.
- **Piezas en paralelo, solo cuando conviene.** Cada pieza vive en su propio espacio de nombres. Los subagentes por pieza gastan unas 15 veces más tokens, así que se usan solo en modelos grandes con piezas independientes.
- **Biblioteca de piezas paramétricas** (bisagras, tornillos, cajas, barriles, puertas, escaleras), para componer en vez de construir todo desde cero.

### 5.6 Receta integrada (del arte conceptual al juego)

Etapas con puerta automática. No se pasa a la siguiente sin cumplir la anterior.

1. **Referencia.** `reference add` quita el fondo, detecta las vistas de una hoja (frente, lado, arriba) y comprueba que sus escalas cuadren.
2. **Regla.** Con una sola medida conocida ("mide 1,2 m de largo") el motor calibra la escala y dibuja la regla y la cuadrícula A1–H8. Las cuadrículas duplican la precisión de las IAs al ubicar cosas (IoU de 0,27 a 0,56 en un estudio).
3. **Ficha de piezas.** La IA nombra las piezas y señala dónde están. El motor calcula con exactitud la caja, el centro y el tamaño de cada una y lo guarda en `spec.json`.
4. **Bloques.** Formas grandes primero. Cada paso se compara con el arte y solo se acepta si mejora. El paso de aceptar o deshacer sube la calidad hasta un 63 % en los estudios.
5. **Piezas y detalles.** La comparación se hace pieza por pieza, para que un contorno correcto no esconda una pieza fuera de lugar (lo que advierte el propio video). También se comparan las líneas internas.
6. **Textura.**
   - **Colores planos** sacados del arte y guardados en una paleta pequeña: un solo material y sin desplegar UVs.
   - **Pintura proyectada** desde la vista del arte, con UVs propios.
   - **Colores por vértice.**
7. **Exportar para juego.** Pivote en la base, unidades y ejes correctos, LODs, cascos de colisión con los nombres que espera cada motor y división automática para el límite de 20.000 triángulos de Roblox.

**Qué recibe la IA al comparar** (hecho, 2026-12-08). Por cada vista recibe:
- parecido (IoU) y porcentaje del contorno dentro de la tolerancia (1 % del tamaño);
- distancia media y peor en mm, y tamaño del modelo contra el arte por eje;
- si el modelo está corrido, y las 3 zonas con más error, nombradas por celdas y con la pieza culpable ("B1:D2 falta 253 mm²", "arriba de G1 sobra 200 mm² (poste)");
- las piezas que se salen del arte.

Además recibe una sola imagen: gris donde coinciden, rojo donde sobra modelo y azul donde falta. Se ignora el ruido del borde (menos que la tolerancia), así que un modelo correcto no recibe líneas de arreglo. Con `run` y `compare: true` todo llega en la misma llamada.

**Sin modelos de visión.** Decisión del 9 de diciembre de 2026: Cincel compite por ser liviano, así que no usa redes neuronales ni descargas de modelos. Se probaron y se quitaron BiRefNet (quitar fondos difíciles: programa de 34 MB más 0,2–1 GB de modelo) y SAM 2.1 (separar piezas). Todo se hace con métodos clásicos: el fondo se quita por color (arte sobre papel liso o con transparencia; si el fondo no es liso, `reference` avisa) y las piezas se separan con celdas (ver abajo). El arte en perspectiva (que pedía MoGe-2 o GeoCalib) queda fuera: la referencia son hojas de vistas ortogonales. La investigación de BiRefNet queda en `INVESTIGACION-FONDO.md` como registro.

### 5.7 Perfiles de destino (Minecraft, Roblox, Unity, impresión 3D…)

Un solo motor, varios destinos. El perfil no cambia el núcleo: cambia lo que ve la IA, lo que se revisa y cómo se exporta.

| Perfil | Piezas permitidas | Exporta (hecho, 2026-12-09) |
|---|---|---|
| `general` (por defecto) | Todas | GLB (metros) o STL, sin adaptar |
| `minecraft-java-<versión>` | Cajas, y cortes o intersecciones de cajas alineadas; giros según la versión (pasos de 22,5° hasta 1.21.5, cualquier ángulo en un eje desde 1.21.6, tres ejes desde 1.21.11) | `.json` de bloque o ítem (dentro de `assets/<ns>/models/` deja la textura y la definición del ítem donde el juego las lee), `.geo.json` (Bedrock/GeckoLib), `.bbmodel` (Blockbench); pintura plana o desde el arte, un texel por píxel |
| `roblox` | Todas; avisa piezas de más de 20.000 triángulos o de más de 2.048 studs | GLB en studs (1 stud = 0,28 m) con origen en la base; parte las mallas grandes en varias MeshParts; texturas hasta 1.024 px; Roblox no lee colisiones de archivos, así que el reporte dice qué `CollisionFidelity` usar en cada pieza (Box, Hull o PreciseConvexDecomposition) |
| `godot` | Todas | GLB con origen en la base y colisiones `OMI_physics_body` (cajas, esferas y cilindros exactos más cascos convexos), que Godot importa como cuerpos. Sin LODs: Godot los genera al importar |
| `unity` | Todas | GLB con origen en la base y LODs al 50 % y 25 % con `MSFT_lod` (UnityGLTF arma el LODGroup). Los importadores glTF de Unity no leen colisiones |
| `impresion-3d` | Todas; avisa voladizos de más de 45° que necesitan soporte | STL en milímetros |

Falta: 3MF y grosor mínimo de pared en `impresion-3d`, y FBX para Roblox (GLB basta, su importador lo lee).

**Qué hace el perfil:**
1. **Lo que ve la IA:** solo las funciones que ese destino soporta. Llegan una vez, en la respuesta que activa el perfil. Las herramientas y las instrucciones fijas no cambian, así el caché del prompt sigue sirviendo.
2. **Lo que se revisa:** cada `run` avisa con la línea exacta si algo no se puede representar ("3 piezas usan cilindros: L4, L9, L12"). Así no se descubre al exportar.
3. **Cómo se exporta:** solo el formato del destino, sin archivos de sobra. Para Minecraft se exportan cubos como cubos, leídos del grafo y no de la malla.

**El usuario casi nunca elige.** En este orden:
1. La IA lo deduce del pedido ("una espada para mi mod de Minecraft").
2. El motor lo deduce de la carpeta: `fabric.mod.json` o NeoForge → Minecraft, con su versión; `default.project.json` (Rojo) → Roblox; `project.godot` → Godot; `ProjectSettings` → Unity.
3. Se guarda en `cincel.toml` del proyecto, y la próxima sesión ya lo sabe.
4. Solo se pregunta si hay duda real. Si no, queda `general`.

**Cambiar de perfil** a mitad de trabajo lista lo que no cabe en el nuevo destino. La IA lo adapta y el historial guarda la versión anterior.

**Espacio de Minecraft.** El script trabaja en píxeles (16 por bloque): x e y van de -8 a 8 a lo ancho del bloque y z de 0 a 16 hacia arriba. El frente del script (-y) queda al norte, la cara que un modelo de bloque muestra como frente. Los ejes se convierten con un giro, no con un espejo, así que la pintura del arte cae en la cara correcta (comprobado con la linterna).

## 6. A prueba de futuro

- **Mejora sola con cada modelo.** TypeScript es lo que las IAs nuevas escriben mejor, así que el motor mejora cuando ellas mejoran.
- **Complementa el "modelo por código puro".** El mismo script puede exportarse como GLB, o quedarse como código de pocos KB que genera el modelo dentro del navegador, como Saltline. La diferencia es que aquí los booleanos no fallan y hay UVs y LODs. Una IA que escribe three.js puede importar el motor directamente.
- **Nada atado a un modelo concreto.** Las etapas de la receta se pueden desactivar si un modelo futuro ya no las necesita.
- **Benchmark con cada modelo nuevo.** Si un día three.js puro gana, el benchmark lo dirá.

## 7. Benchmark

- **Tareas:**
  - piezas con medidas exactas, en niveles de dificultad (incluye barridos, lofts y vaciados, que son los puntos débiles conocidos);
  - props de juego desde arte conceptual;
  - ensambles con contactos;
  - tareas de edición;
  - un conjunto oculto.
- **Contra qué se compara:** Blender `bpy`, Sculta, three.js puro y CadQuery, con los mismos prompts y la misma documentación.
- **Métricas:**
  - validez;
  - IoU y Chamfer contando los fallos como cero (mediana y media);
  - aserciones de la ficha (medidas, agujeros, contactos);
  - pass@1 y pass@3;
  - turnos, tokens de entrada y salida, costo y tiempo.
- **Rigor:** 3 semillas por celda o más, intervalos de confianza, ablación de cada señal de retroalimentación, prompts publicados.

## 8. Orden de construcción

Todo entra. Las fases solo marcan el orden. Las estimaciones eran orientativas y resultaron largas: la fase 0 y casi toda la fase 1 se hicieron el mismo día (2026-12-08).

**Estado de la fase 2 (2026-12-08).** Hecho:
- referencia con fondo quitado por color, vistas detectadas y numeradas, y calibración con una sola medida (avisa si las vistas no cuadran);
- cuadrícula A1–H8 y regla por celdas;
- comparación por vista con zonas y piezas culpables, e imagen de comparación;
- herramienta `reference`, y `compare` dentro de `run`;
- regiones del arte por color, numeradas; la IA asigna regiones a piezas y se compara pieza contra pieza;
- ajustes de cada hoja guardados en `<arte>.cincel.json` y restaurados al reabrirla;
- líneas internas: bordes entre regiones y trazos de tinta del arte contra aristas del modelo, con zonas y largo de lo que falta o sobra;
- fondo no liso: `reference` avisa que parte del fondo puede contar como dibujo.

- ficha de piezas: al asignar regiones, el motor junta las vistas en la caja 3D de cada pieza (promedia las vistas que coinciden; si no, une y avisa), separa en la mitad de la tinta las piezas vecinas y guarda `<arte>.spec.json`. En el script, `spec("pieza")` da tamaño, centro, mínimo y máximo, así que los bloques salen sin copiar números. Con la linterna el error es ≤ 0,8 mm, menos que el grosor de la tinta.

Peso medido (perfil `dist`): `cincel-mcp` 7,0 MB (3,2 MB comprimido). Los tipos de TypeScript se quitan con espacios, como Node.js, sin transformador.

La prueba con una hoja de linterna midió:
- abrir y calibrar: unos 100 ms cada paso;
- medir celdas: 2 ms;
- ejecutar y comparar 3 vistas: unos 150 ms.

- piezas por celdas, sin IA: cuando el color no separa las piezas, la IA marca una celda en cada una (`"hoja": "front E3 -E5"`; un rango es una caja y `-` marca una celda de otra cosa). El motor cierra los huecos de las líneas como el relleno de dibujos de GIMP (alarga cada trazo abierto hasta la tinta que tiene delante, hasta media celda) y reparte el dibujo desde las celdas por cuencas, sin cruzar tinta. Con `examples/referencia/linterna-gris.png` (todo gris, líneas cortadas) da las mismas medidas que la linterna de colores, en 25 ms para tres vistas.

La fase 2 está completa.

**Estado de la fase 3 (2026-12-09).** Hecho:
- UV por cartas y empaquetado; pintura con paleta (un material y una textura mínima), proyectada desde el arte o como colores por vértice. Una vista opuesta solo se copia si la pieza aparece en ella, y el reporte dice qué parte de la superficie se copió;
- LODs con meshoptimizer sobre los vértices ya partidos (normales, UV y color pesan en la simplificación), escritos con `MSFT_lod`; un nivel que ahorra menos de 20 % no se escribe;
- colisiones leídas del grafo: cajas, esferas y cilindros exactos mientras los giros sean de 90°; cortes y extrusiones como casco si son convexos y, si no, V-HACD (`parry3d`). Se escriben con `OMI_physics_body`;
- perfiles (crate `cincel-profile`): detección por carpeta, `cincel.toml`, aviso una sola vez al activarse, revisiones en cada `run` y exportación según el destino (tabla de 5.7);
- Minecraft (crate `cincel-minecraft`): cubos leídos del grafo con sus giros, cortes de cajas convertidos en cajas, caras tapadas descartadas, `cullface` en los lados del bloque y tres formatos. Cada `run` dice qué línea no cabe ("1 cylinder (models hold only boxes): L6", "L7: turned 30°; 1.21.4 allows only ±22.5° and ±45°").

Peso medido tras la fase 3 (perfil `dist`): `cincel-mcp` 7,9 MB (3,6 MB comprimido); la fase 2 dejaba 7,0 MB. Lo nuevo es meshoptimizer, V-HACD (`parry3d`) y los formatos de juego.

**Estado de la fase 4 (2026-12-09).** Hecho:
- B-rep exacto con `arris` 0.14: barridos (con curvas y hélices), lofts, redondeo y chaflán por nombre de cara (`fillet(2, "tapa.top")`), y vaciado con caras abiertas. Las piezas se siguen construyendo en malla; solo los nodos exactos pasan por `arris`, se teselan y vuelven con sus nombres de cara;
- exportación STEP (`.step`): cada pieza como producto con nombre, con superficies exactas (cilindros, toros, B-splines) y en las unidades de la sesión;
- campos implícitos propios (crate `cincel-field`, sin dependencias) en lugar de `fidget`: primitivas, uniones suaves, tallado, simetría, ruido y grosor. Se mallan con el level set de Manifold y se simplifican hasta el error de cuerda;
- subdivisión Catmull-Clark propia (crate `cincel-subdivide`) con pliegues (reglas de OpenSubdiv) y proyección a la superficie límite: `smooth({ sharp: "jabon.top" })` o por ángulo. Se detiene cuando el error de cuerda baja del pedido;
- biblioteca `lib`: tornillos (cabeza hexagonal, Allen o avellanada, rosca opcional), tuercas y arandelas ISO, rodamientos del catálogo, engranajes de evolvente, resortes, bisagras, cajas con tapa, barriles con duelas y aros, puertas con paneles y manija, y escaleras macizas o abiertas. Las piezas que van juntas se tocan sin solaparse;
- `group(...)` junta cuerpos que no deben tocarse (bolas, aros) sin avisar.

Límites conocidos:
- `arris` falla al cruzar dos superficies NURBS (un loft suave cortado por otro, o el vaciado de un loft suave). El error nombra las caras; la pieza sigue exportando GLB y STL;
- campos y superficies suavizadas solo existen en malla: STEP las rechaza con el motivo;
- la rosca real tarda segundos por vuelta en STEP (unión de hélice y núcleo en `arris`); en malla, 1 s.

Peso medido tras la fase 4 (perfil `dist`): `cincel-mcp` 15,0 MB (6,9 MB comprimido). Casi todo lo nuevo es `arris` (unos 5 MB); el paralelismo de Manifold (`rayon`) suma poco. `cargo deny` y clippy quedan limpios.

**Estado de la fase 5 (2026-12-09).** Hecho:
- banco del motor completo (`bench/results/engine.json`): 0 fallos en 4.200 booleanas (2.400 sintéticas y 1.800 sobre 200 modelos de Thingi10K), ediciones de 4,2 a 6,2 ms, vista de 512 px en 3,8 ms, respuestas de 134 tokens como máximo y exportaciones repetibles byte a byte. 80 GLB (cada perfil y opción) pasan el validador de Khronos sin avisos y Godot 4.7 los importa todos iguales;
- banco de IA listo: 16 tareas públicas y 5 ocultas, calificación por IoU de volumen y por pieza (cada pieza en su propio STL) y Chamfer, pass@k e intervalos. Falta correrlo con modelos reales (cuesta dinero; necesita permiso);
- `cincel-simplify`: puerto propio de meshoptimizer a Rust, idéntico bit a bit al original en mallas con costuras, bordes y aristas duras. Quita el compilador de C++ y permite WebAssembly;
- un solo ejecutable `cincel`: `cincel mcp` arranca el servidor y `cincel guion.ts --export x.glb|x.stl|x.step` ejecuta un guion;
- `@cincel-3d/engine`: el motor en WebAssembly. Los guiones corren en el JavaScript del anfitrión y las exportaciones dan los mismos bytes que el motor nativo. Pesa 7,6 MB (2,7 MB comprimido). La pasada final de LTO va en `opt-level = "s"`: en `-O3` tardaba 42 horas con LLVM 23.1. Ahora tarda 3 minutos y corre igual de rápido, porque cada dependencia ya llega optimizada en `-O3` (medido el 2026-12-11);
- paquetes npm `cincel` (lanzador de 7 kB) y `@cincel-3d/<plataforma>` (8 compilaciones), `server.json` para el registro MCP y flujos de GitHub para pruebas y publicación con *trusted publishing* (sin claves guardadas);
- informe más corto: los triángulos van en total en el encabezado y un informe largo se recorta solo (ver 5.3);
- render: el contorno y la resolución recorren solo las columnas con piezas. La vista de 512 px pasó de 4,4 a 3,6 ms de mediana con los mismos bytes;
- README en inglés y español, y `docs/exports.md`.

Publicado el 2026-12-14: repositorio https://github.com/cincel-3d/cincel, versión v0.1.0 con binarios para 8 plataformas, 10 paquetes en npm (cuenta `cincel-3d`, con *trusted publishing* activo para las próximas versiones) y `io.github.cincel-3d/cincel` en el registro MCP. Pendiente, con permiso: correr el banco de IA con modelos reales e importar a mano en Unity 6 y Roblox Studio.

Nota de versiones: desde 26.1 Mojang numera por año (26.4 salió el 2026-12-08); `minecraft-java-26.4` se compara bien con las 1.21.x.

| Fase | Contenido | Estimación |
|---|---|---|
| 0 | Repo, CI, `cargo-deny`. Prueba de aceptación de núcleos: `manifold-rust` (800 casos + Thingi10K) y `arris` contra `solidcore` y `monstertruck` (30 piezas, STEP leído por un lector de referencia) | 2–3 días |
| 1 | Malla, booleanos, grafo incremental, TypeScript, MCP (`run`, `measure`, `history`), resúmenes en deltas, GLB y STL, render CPU | 2 semanas |
| 2 | Receta: referencia, calibración, regla, ficha, comparación por pieza, render de IDs | 2 semanas |
| 3 | Juego: UV, paleta, pintura proyectada, LODs, colisiones, perfiles de destino (Minecraft y Roblox primero, ver 5.7). **Hecha** (2026-12-09) | 2 semanas |
| 4 | B-rep y STEP (`arris`), SDF (campos propios), bisel, subdivisión, biblioteca de piezas. **Hecha** (2026-12-09) | 2–3 semanas |
| 5 | Benchmark completo, paquete npm, documentación, publicación. **Hecha** (publicada el 2026-12-14) | 1 semana |

## 9. Riesgos

| Riesgo | Cómo se controla |
|---|---|
| `manifold-rust` es joven y rompe su API seguido | Versión fija; en CI se compara contra el Manifold original de C++ |
| `arris` es muy nuevo | Interfaz propia para poder cambiar de núcleo; prueba de aceptación antes de adoptarlo. Falla al cruzar dos NURBS: la malla sigue sirviendo y el error nombra las caras |
| QuickJS es más lento que V8 | El script solo orquesta; la geometría corre en Rust; en el navegador se usa V8 |
| Sculta pasa a MIT | Competimos en calidad: booleanos, juego, receta, tokens y benchmark honesto |
| OneDrive sincronizando gigas de compilación | La carpeta `target` de Cargo vive fuera de OneDrive |
| Modelos de visión no entrenados en arte estilizado | Se prefieren hojas ortográficas; la perspectiva queda como extra con aviso del error residual |

## Fuentes principales

- Sculta: https://github.com/wrong-nebula/sculta (issues #190, #193, #210, #247, #167, #362)
- manifold-rust: https://github.com/larsbrubaker/manifold-rust
- arris: https://github.com/arris-labs/arris
- Video de la receta: https://www.youtube.com/watch?v=Q7XLUqsApeQ
- CADDesigner/ECIP: https://arxiv.org/html/2508.01031
- CADSmith: https://arxiv.org/abs/2603.26512
- VISTA-CAD: https://arxiv.org/html/2612.02631
- LEGO-Anything: https://arxiv.org/html/2609.36380v1
- OmniCAD: https://arxiv.org/html/2608.22637
- Cuadrículas sobre imágenes: https://arxiv.org/html/2411.18270v1
- Saltline: https://help.apiyi.com/en/ai-built-3d-game-saltline-550-dollars-8-hours-en.html
