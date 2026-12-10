# Cincel

Modelado 3D sin interfaz para agentes de IA. El agente escribe un guion corto en TypeScript; Cincel
construye sólidos exactos, responde en pocas líneas, dibuja vistas de las que el agente puede leer
medidas y exporta GLB, STL y STEP que abren los motores de juego, las impresoras y los programas de
CAD.

[Read in English](README.md)

```ts
// Una caja con tapa y cuatro agujeros para tornillos.
const shell = box(60, 40, 20).cut(box(56, 36, 20).move(0, 0, 2));
const screws = [-1, 1].flatMap((x) => [-1, 1].map((y) => cylinder(1.5, 10).move(x * 25, y * 15, 0)));
part("body", shell.move(0, 0, 10), { color: "#4a7" });
part("lid", box(60, 40, 3).cut(screws).move(0, 0, 21.5));
expect("lid").touches("body").holes(4);
```

```text
v0 ok 7ms mm | +2 | 376 tris
+ body 60x40x20 at [0,0,10] vol 11710
+ lid 60x40x3 at [0,0,21.5] vol 7117 holes 4
touch: body-lid
checks 2/2 ok
```

## Por qué

- **Respuestas cortas.** Toda respuesta sin imagen cabe en 150 tokens: qué cambió, qué toca a qué,
  qué comprobaciones fallaron y en qué línea. Las piezas sin cambios se cuentan, no se listan.
- **Exacto y robusto.** Las operaciones booleanas usan Manifold; los redondeos, chaflanes, vaciados
  y la exportación STEP usan superficies exactas.
- **Errores que el agente corrige al primer intento.** Cada error dice la línea del guion y, cuando
  puede, cómo arreglarlo.
- **Listo para juegos.** Perfiles para Roblox, Unity, Godot, impresión 3D y Minecraft Java fijan
  unidades, origen, límites de triángulos, niveles de detalle y colisiones. Ver
  [docs/exports.md](docs/exports.md).
- **Determinista.** El mismo guion da los mismos bytes en Windows, Linux, macOS y el navegador.
- **Liviano y abierto.** Un ejecutable de unos 15 MB, sin GPU, sin Python, sin red. MIT o
  Apache-2.0; todas las dependencias son de código abierto y ninguna es GPL.

## Instalar

Desde un cliente MCP, por ejemplo Claude Code:

```sh
claude mcp add cincel -- npx -y cincel mcp
```

Otros clientes (`mcpServers` en su configuración):

```json
{ "mcpServers": { "cincel": { "command": "npx", "args": ["-y", "cincel", "mcp"] } } }
```

Desde una terminal: `npx cincel modelo.ts --export modelo.glb`. En el navegador o en Node sin
ejecutable nativo: [`@cincel-3d/engine`](npm/engine/README.md) (WebAssembly). Desde el código:
`cargo install --path crates/cincel-cli`.

## Herramientas MCP

| Herramienta | Qué hace |
| --- | --- |
| `run` | Ejecuta un guion, o cambios al último, como una versión que se puede deshacer; responde con lo que cambió. |
| `look` | Varias vistas ortográficas en un PNG, con la escala de cada una. |
| `measure` | Los datos exactos de una pieza, o la separación, el solape y la alineación entre dos. |
| `history` | Lista versiones, deshace, vuelve a una versión o guarda una etiqueta. |
| `export` | Escribe GLB, STL (un archivo por pieza con `{part}`), STEP o modelos de Minecraft. |
| `profile` | Muestra o cambia el destino: general, roblox, unity, godot, impresion-3d, minecraft-java-*. |
| `reference` | Abre arte conceptual, calibra sus vistas y compara la silueta del modelo con él. |

La API de guiones es un solo archivo de declaraciones TypeScript,
[crates/cincel-script/src/api.d.ts](crates/cincel-script/src/api.d.ts): primitivas, booleanas,
barridos y transiciones, redondeos y vaciados exactos, subdivisión, campos implícitos para formas
orgánicas, una biblioteca de tornillería y accesorios, y comprobaciones con `expect`. Los nombres de
la API y las respuestas del motor están en inglés, el idioma que mejor leen los modelos.

## Mediciones

Medido en una laptop (AMD Ryzen 7 7840HS, Windows 11) con `cincel-bench engine`; los resultados
están en [bench/results](bench/results).

| Meta | Resultado |
| --- | --- |
| Las booleanas no fallan | 0 fallos en 4.200 operaciones: 2.400 con cajas y sólidos curvos al azar (alineados, girados, tocándose) y 1.800 sobre 200 modelos de Thingi10K |
| Ediciones en menos de 10 ms | 4,2–6,2 ms para volver a ejecutar un guion tras cambiar un número |
| Vista de 512 px en menos de 5 ms | 3,8 ms |
| Respuestas de 150 tokens o menos | unos 134 como máximo (estimados a 3 caracteres por token) |
| Los mismos bytes en todas partes | repetir da GLB y STL idénticos; la versión WebAssembly da los mismos bytes que la nativa |
| El GLB abre en todas partes | 80 exportaciones (cada perfil y opción) pasan el validador glTF de Khronos sin errores ni avisos; Godot 4.7 importa las 80 con las mallas, triángulos, cuerpos y formas exportados |

El banco de IA ([bench/README.md](bench/README.md)) da las mismas 16 tareas publicadas, más 5 ocultas fuera del repositorio (piezas exactas, props
de juego desde arte conceptual, ensambles y ediciones) a un agente que usa Cincel, Blender,
three.js, CadQuery o Forma, y califica cada respuesta por IoU de volumen, IoU por pieza y distancia
de Chamfer contra una referencia. Los resultados con modelos reales se publicarán aquí cuando se
corran.

## Repositorio

| Carpeta | Contenido |
| --- | --- |
| `crates/` | El motor, un crate por responsabilidad (núcleo, grafo, guiones, sesión, render, exportación…). |
| `crates/cincel-cli` | El ejecutable `cincel`: `cincel mcp` y `cincel <guion>`. |
| `crates/cincel-wasm`, `npm/` | La versión WebAssembly y los paquetes npm. |
| `bench/` | Bancos de pruebas del motor y de IA; ver [bench/README.md](bench/README.md). |
| `docs/` | Notas sobre formatos. |

Compilar y probar: `cargo test --workspace --release`. Las versiones se compilan y publican con
[.github/workflows/release.yml](.github/workflows/release.yml) al subir una etiqueta `vX.Y.Z`.

## Licencia

MIT ([LICENSE-MIT](LICENSE-MIT)) o Apache-2.0 ([LICENSE-APACHE](LICENSE-APACHE)), a elección.
