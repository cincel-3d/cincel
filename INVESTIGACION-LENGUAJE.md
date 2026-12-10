# Investigación: ¿en qué lenguaje debe escribir la IA los scripts de Cincel?

Fecha: 8 de diciembre de 2026. Solo investigación web; no se tocó código.

Cómo leer las pruebas:
- **Fuerte:** número medido y publicado por quien hizo el experimento.
- **Media:** número medido, pero en otra tarea, con pocos casos, o lo publica un tercero.
- **Débil:** opinión, ejemplo suelto o deducción mía. Lo marco como "deducción".

---

## 1. Veredicto

1. **Seguir con TypeScript/JavaScript en QuickJS-ng (rquickjs).** Es la mejor opción hoy. Confianza: **media-alta**.
2. Para las IAs de punta, Python, JavaScript y TypeScript están casi empatados en precisión. Ninguno gana con claridad. Lua, Rhai o un lenguaje propio sí son peores.
3. En 3D, **lo que más pesa es el diseño de la API, no el lenguaje**. En P3D-Bench (2026), OpenSCAD (primitivas + booleanos) gana a CadQuery (Python) en todos los modelos, y Three.js (JavaScript) empata con OpenSCAD en los mejores modelos.
4. Python en Rust solo es viable con **Monty** (de Pydantic, MIT). No aporta precisión probada. Vale como **brazo de prueba en nuestro benchmark**, no como segundo lenguaje público por ahora.
5. Aceptar JS y TS sin distinción, escribir los ejemplos **sin tipos**, y dar la API como un **`.d.ts` corto**. Es el formato que usan Anthropic y Cloudflare para que la IA conozca una API nueva.

---

## 2. Comparación

| Opción | Precisión de la IA | Tokens por script | Integración en Rust | Licencia | Velocidad / arranque |
|---|---|---|---|---|---|
| **TS/JS en QuickJS-ng (rquickjs)** — actual | Alta (lenguaje de mucho uso) | JS ≈ Python; TS con tipos +10–30 % | Muy buena: un solo binario, sandbox natural | MIT | Arranque < 0,3 ms (dato del proyecto); intérprete suficiente para orquestar |
| JS en Boa (Rust puro) | Igual que arriba | Igual | Buena, 100 % Rust | MIT / Unlicense | Más lento que QuickJS; ~6 MB; 94 % de test262 |
| JS en V8 (deno_core) | Igual | Igual | Pesada: binario grande, compilar V8 | MIT / BSD | La más rápida ejecutando; más pesada al arrancar (deducción) |
| **Python en Monty** (Pydantic) | Alta (Python), pero es un subconjunto | La más baja (≈ 5 % menos que JS) | Buena: Rust, hecho para código de IAs | MIT | < 1 ms desde un pool (dato del proyecto) |
| Python en RustPython | Alta | Baja | Regular: no listo para producción | MIT | ~10 veces más lento que CPython; pasa menos de la mitad de los tests de CPython |
| CPython embebido (PyO3) | La más alta en Python completo | Baja | Mala: necesita librería compartida, binario grande, **no se puede aislar dentro del proceso** | PSF (permisiva, pero no MIT/Apache/BSD) | Arranque de decenas de ms (deducción) |
| Starlark (starlark-rust) | Media: parece Python, pero sin clases, sin `while` ni recursión | Baja | Muy buena: determinista, aislado | Apache-2.0 | Buena |
| Lua / Luau (mlua) | Media-baja: lenguaje "de pocos recursos" en los benchmarks | Baja | Muy buena: Luau está hecho para sandbox | MIT | Muy rápida |
| Rhai | Baja (casi nadie lo escribe; sin datos) | Baja | Excelente, Rust puro | MIT / Apache | Lenta comparada con Luau o QuickJS |
| DSL propio (estilo Sculta) | Riesgosa en tareas complejas | La más baja en scripts simples | Total | La nuestra | — |

---

## 3. Evidencia por punto

### 3.1 ¿En qué lenguaje escribe mejor la IA?

- **AutoCodeBench (Tencent, 2025), 20 lenguajes, ~196 problemas cada uno.** Pass@1 (**fuerte**, pero cada lenguaje tiene problemas distintos, así que comparar lenguajes es aproximado):

  | Modelo | Python | JavaScript | TypeScript |
  |---|---|---|---|
  | Claude Opus 4 | 40,3 | 38,6 | 47,2 |
  | Claude Sonnet 4 | 37,2 | 34,8 | 44,2 |
  | o3-high | 40,8 | 40,8 | 47,2 |
  | Gemini 2.5 Pro | 40,3 | 37,0 | 41,7 |
  | GPT-4.1 | 37,2 | 34,8 | 46,2 |

  TypeScript sale mejor en todos los modelos. Los autores dicen que entre lenguajes populares la diferencia es pequeña, y que crece mucho en lenguajes de pocos recursos. Lua no está en este benchmark.
- **MultiPL-E / MultiPL-T:** clasifican a Python, JavaScript y TypeScript como lenguajes de **muchos recursos**, y a **Lua** y Racket como de **muy pocos recursos**. Ejemplo: StarCoderBase-1B sacó 51,4 en Lua; con datos extra subió a 68,5. **Media** (modelo pequeño y viejo).
- **"Tokenmaxxing" (Wu, Anderson, Guha, 2026):** en lenguajes poco conocidos, los agentes escriben código que no compila, gastan más turnos y a veces **prueban primero en Python** y luego traducen. OCaml costó entre 1,28 y 1,69 veces más tokens que Python en todos los modelos. Python, Java y Rust quedaron parecidos. Con GPT-5.5, Python resolvió 100 %, Java 99 %, Rust 98 %. **Fuerte.**
- **Multi-SWE-bench (2025):** Python resolvió mucho más que JS/TS (Claude 3.7: 45,8 % Python contra 11,2 % TS y 4,8 % JS). **Media:** son repositorios reales y distintos; mide dificultad del repositorio más que el lenguaje. No aplica a scripts cortos.
- **GitHub Octoverse 2025:** TypeScript pasó a ser el lenguaje más usado en GitHub en agosto de 2025 (2,64 millones de colaboradores al mes). GitHub lo atribuye en parte a la IA. **Media** (uso, no precisión).
- **Conclusión:** para los modelos de punta, Python, JS y TS están dentro de unos pocos puntos. No hay prueba seria de que Python sea mejor para scripts cortos. Lua y lenguajes raros sí son peores.

### 3.2 CAD y 3D por código

- **P3D-Bench (junio 2026):** mismas tareas en JSON, OpenSCAD, CadQuery (Python) y Three.js (JavaScript). Modelos: GPT-5.5, Gemini 3.1 Pro, Claude Opus 4.6, Kimi K2.6 y otros. **Fuerte.**
  - Los autores: "OpenSCAD es el formato más fuerte".
  - Validez (el programa corre): OpenSCAD 1,000 en todos; CadQuery 0,88–0,94; Three.js 1,000 con GPT-5.5.
  - Imagen a 3D, nota del juez: GPT-5.5 OpenSCAD 0,592 / Three.js 0,569 / CadQuery 0,526. Gemini 3.1 Pro: OpenSCAD 0,576 = Three.js 0,576 > CadQuery 0,469.
  - Ensamblajes: Claude Opus 4.6 OpenSCAD 0,423 contra CadQuery 0,330.
  - "CadQuery a menudo produce programas inválidos que no corren."
- **3DCodeBench (2026):** la mayoría de los fallos vienen de **usar mal la API**, no del lenguaje. **Fuerte.**
- **Text-to-CadQuery (2025):** sus propios autores advierten que el modelo base ya sabía Python y eso puede favorecer a CadQuery; no se puede separar el efecto del formato. Los papers de CAD (Text-to-CadQuery, CAD-Coder, CAD-Recode) **ajustan el modelo con miles de ejemplos**, cosa que nosotros no podemos hacer con una API nueva.
- **Zoo KCL:** Zoo creó su propio lenguaje para CAD pensando en ingenieros, no en programadores. No publica una comparación de precisión contra Python. **Débil.**
- **¿Se transfiere la ventaja de CadQuery a una API nueva?** No hay evidencia de que sí. Lo que se transfiere es saber el lenguaje base (bucles, listas, funciones). La ventaja de "haber visto muchos ejemplos de CadQuery" no existe para nuestra API, en ningún lenguaje. Y P3D-Bench muestra que una API simple de primitivas y booleanos (como la nuestra) gana a la API de Python más conocida. **Deducción apoyada en datos fuertes.**

### 3.3 Tokens

- **Mediciones de terceros** (pocos problemas, distintos tokenizadores, **media-débil**):
  - 7 problemas, cl100k: Python 118, JavaScript 124, TypeScript 133 tokens.
  - Otra prueba: JavaScript 287, TypeScript 377 (TS +31 %).
  - Otra: Python 92,9, JavaScript 94,9, TypeScript 114,6 por tarea.
- **Conclusión:** JS gasta casi lo mismo que Python (+2–5 %). Lo caro de TS son **las anotaciones de tipo**. En un script que solo llama a nuestra API, los tipos no hacen falta: QuickJS los ignora y oxc solo los borra.
- **Sculta:** dice 3,49 veces menos tokens de salida que Blender Python (294.661 contra 84.551) y código 5,6 veces más corto (mediana 644 contra 115 tokens). Datos: 67 pruebas, 12 modelos, medido por el mismo autor. **Media.** Ojo:
  - Compara su lenguaje contra `bpy`, que es una API muy larga. La ganancia viene sobre todo de **una API corta**, no de inventar un lenguaje.
  - No siempre acierta más: GLM-5.4 pasó 5 de 6 con `bpy` y solo 3 de 6 con Sculta.
  - Su lenguaje no tiene listas ni `if`; un carro necesitó un script de 198 KB (issue #247, ver DISEÑO.md).
- **DSL contra lenguaje común con una API nueva:**
  - Semantic parsing (2023): con Python más una descripción del dominio se llegó a 80 %; con DSL sin descripción, 17 %. **Media.**
  - Anka (dic. 2025): un DSL muy restringido sacó 95,8 % contra 91,2 % de Python, en solo 100 tareas. Los autores dicen que lo valioso es la sintaxis restringida, no el DSL. **Media.**
  - PyLang (2026): con un lenguaje que el modelo nunca vio, el cuello de botella es convertir una idea correcta en código que funcione. **Fuerte.**
  - **Conclusión:** un lenguaje propio ahorra tokens en tareas simples y falla en las complejas. Lenguaje común + API corta da casi todo el ahorro sin ese riesgo.

### 3.4 Meter el intérprete en Rust

- **QuickJS-ng / rquickjs:** MIT. Crear y cerrar un runtime cuesta menos de 300 µs (dato de la documentación de rquickjs). Pasa casi todo test262 (~94 fallos conocidos). Sigue la última versión de ECMAScript. **Media-fuerte.**
- **Boa:** MIT/Unlicense, Rust puro. v0.21 (octubre 2025): 94,12 % de test262. Un benchmark de terceros le da 215 puntos contra 1.227 de QuickJS; binario ~6 MB contra ~1 MB. **Media** (rendimiento no confirmado por fuente primaria).
- **V8 / deno_core:** el más rápido, pero mucho más pesado. Para scripts que solo orquestan no hace falta (la geometría ya corre en Rust). **Deducción.**
- **Monty (Pydantic):** MIT, intérprete de Python escrito desde cero en Rust (usa el parser de Ruff). Arranque < 1 ms desde un pool. Sin archivos, red ni variables de entorno. Límites de memoria y tiempo dentro de la VM. Funciones del anfitrión se pasan como "funciones externas". **Fuerte (documentación oficial).**
  - Soporta: funciones, closures, lambdas, clases simples, comprensiones, generadores, `try`, f-strings, `match`, `math`, `json`, `re`.
  - No soporta: paquetes de terceros, metaclases, clases de excepción propias, `enum`, `contextlib`, `operator`, entre otros.
  - Madurez: la documentación dice v1.0 "lista para producción"; una versión del README decía "experimental". Es un proyecto joven.
- **RustPython:** MIT. Unas 10 veces más lento que CPython; corre menos de la mitad de los tests de CPython; "no listo para producción". **Media.**
- **CPython con PyO3:** licencia PSF (permisiva, pero fuera de la regla MIT/Apache/BSD). Necesita una librería compartida o empaquetado especial (PyOxidizer). CPython no se puede aislar de forma segura dentro del mismo proceso (hecho conocido; no medido aquí). **Descartado.**
- **Starlark (starlark-rust):** Apache-2.0, determinista, usado por Buck2. Parece Python, pero no tiene clases, `while` ni recursión. La IA escribiría Python "normal" y fallaría. **Media.**
- **Luau con mlua:** MIT. Luau está diseñado para sandbox. Pero Lua es un lenguaje de pocos recursos para las IAs (ver 3.1). No encontré benchmarks de LLMs en Luau. **Media.**
- **Rhai:** MIT/Apache, Rust puro. No encontré ningún benchmark de IAs escribiendo Rhai. Al ser muy poco usado, cabe esperar errores de sintaxis (deducción, como OCaml en "Tokenmaxxing").

### 3.5 ¿Ayudan los tipos de TypeScript?

- **Anthropic, "Code execution with MCP" (nov. 2025):** cada herramienta es un archivo `.ts` con interfaces de entrada y salida. La IA lista carpetas y lee solo las firmas que necesita. Un flujo bajó de 150.000 a 2.000 tokens (98,7 % menos). **Fuerte, pero es un solo ejemplo.**
- **Cloudflare, "Code Mode":** convierte herramientas MCP en una API TypeScript con comentarios y la carga en el contexto. Dice que los modelos "han visto mucho código" y pocas llamadas a herramientas, y que así manejan más herramientas y más complejas. Sin números. **Débil-media.**
- **APIs poco vistas (CloudAPIBench, 2024):** GPT-4o usa bien 93,7 % de las APIs muy conocidas y solo **38,6 %** de las poco conocidas. Con documentación solo cuando hace falta, las poco conocidas suben a 55,4 % sin dañar las conocidas. Dar documentación de todo, siempre, bajó las conocidas a 54,6 %. **Fuerte.** Nuestra API es "poco conocida" por definición, así que la referencia en contexto es clave, y debe ser exacta.
- **Type-constrained decoding (PLDI 2025):** en TypeScript generado por IAs, **94 % de los errores de compilación son errores de tipo**. Eso dice que los tipos detectan muchos fallos, **si alguien revisa los tipos**. Nosotros solo los borramos con oxc, así que no los revisamos. **Fuerte.**
- **TypeScript 7 (tsgo, julio 2026):** 8–12 veces más rápido, pero está en Go y no tendrá API programática completa hasta la 7.1. No se puede meter en nuestro binario de Rust. **Fuerte.**
- **Conclusión:** los tipos ayudan como **documentación** (el `.d.ts`), no como código que la IA escribe. Los errores de tipo los tiene que atrapar **nuestro motor en tiempo de ejecución**, con mensajes claros.

---

## 4. Recomendación concreta para Cincel

1. **Lenguaje:** seguir con TypeScript/JavaScript en QuickJS-ng (rquickjs) y oxc. No cambiar a Boa ni a V8.
2. **Aceptar JS y TS por igual.** Ya funciona así: oxc borra los tipos y QuickJS corre JS. En la descripción de la herramienta `run` decir: "JavaScript o TypeScript; los tipos son opcionales". Escribir **todos los ejemplos de la documentación sin anotaciones de tipo**, para que la IA copie el estilo corto.
3. **Entregar un `.d.ts` como referencia de la API**, cargado a pedido (recurso `docs`), con:
   - Una línea de JSDoc por función. Unidades en el nombre del parámetro (`radiusMm`, `angleDeg`).
   - Tipos literales para opciones (`"union" | "subtract"`), que listan los valores válidos sin prosa.
   - Partido por temas (primitivas, booleanos, transformar, partes, medir), para leer solo lo que hace falta, como en el ejemplo de Anthropic.
   - Medir sus tokens y ponerle un tope (por ejemplo, menos de 2.000 en total).
4. **Revisar los tipos en ejecución, no en compilación.** Cada función del puente (`bridge.rs`) valida sus argumentos y devuelve un error corto que nombra la función, el argumento, el valor recibido y lo esperado, más una sugerencia (`suggest.rs`: "¿quisiste decir `cylinder`?"). Esto atrapa los mismos errores que atraparía `tsc`, sin traer un compilador.
5. **Hacer la API corta, no el lenguaje.** La ganancia de Sculta y la victoria de OpenSCAD vienen de pocas primitivas, booleanos y nombres obvios. Revisar que un modelo típico quepa en pocas líneas, y que bucles y listas de JS sirvan para repetir piezas (lo que a Sculta le falta).
6. **Python: sí como prueba, no como producto todavía.** Integrar **Monty** (MIT) solo como un segundo "brazo" del benchmark propio:
   - El mismo puente Rust sirve para los dos lenguajes; Monty solo cambia la capa de entrada (funciones externas en vez de funciones de QuickJS).
   - Mismos prompts, misma API, mismos modelos (Claude, GPT, Gemini). Medir: acierto al primer intento, turnos, tokens de entrada y salida.
   - Publicar Python solo si gana con claridad. Umbral propuesto: al menos 5 puntos más de acierto **o** 10 % menos tokens totales, en al menos dos familias de modelos.
   - Si no gana, se descarta: dos lenguajes duplican la documentación, los ejemplos y las pruebas, y dividen la atención del modelo.
   - Esfuerzo estimado: 2–4 días para el brazo de prueba (deducción).
7. **Descartados con motivo:** CPython (licencia PSF, no se aísla, binario grande), RustPython (lento e incompleto), Starlark (le faltan cosas que la IA usará), Lua/Luau y Rhai (pocos recursos: más errores), DSL propio (falla en tareas complejas).

**Lo que no se sabe (evidencia débil o ausente):**
- No hay un benchmark de IAs escribiendo una **API 3D nueva** en Python contra JS. Por eso el punto 6 la mide.
- No hay datos públicos de precisión de IAs en Luau o Rhai.
- Los números de tokens por lenguaje vienen de pruebas pequeñas.

---

## 5. Fuentes

Precisión por lenguaje
- AutoCodeBench (Tencent, 2025): https://arxiv.org/html/2508.09101v1
- MultiPL-E: https://arxiv.org/pdf/2208.08227
- MultiPL-T (lenguajes de pocos recursos): https://arxiv.org/pdf/2308.09895
- McEval: https://arxiv.org/abs/2406.07436
- "The Best Programming Language for Tokenmaxxing" (2026): https://arxiv.org/html/2607.22807v2
- Multi-SWE-bench: https://arxiv.org/html/2504.02605v1
- SWE-bench Multilingual: https://swebench.com/multilingual
- Aider polyglot: https://aider.chat/docs/leaderboards
- GitHub Octoverse 2025: https://github.blog/news-insights/octoverse/octoverse-a-new-developer-joins-github-every-second-as-ai-leads-typescript-to-1/

CAD y 3D
- P3D-Bench (2026): https://arxiv.org/html/2606.11152v2
- 3DCodeBench (2026): https://huggingface.co/papers/2606.01057
- Text-to-CadQuery (2025): https://arxiv.org/html/2505.06507v1
- Text2CAD-Bench (2026): https://arxiv.org/html/2605.18430v1
- CAD con modelos de visión (CADCodeVerify, 2024): https://arxiv.org/pdf/2410.05340
- Zoo KCL: https://docs.zoo.dev/research/introducing-kcl
- Sculta: https://github.com/wrong-nebula/sculta

DSL y APIs nuevas
- Python contra DSL en semantic parsing: https://arxiv.org/pdf/2311.09519
- DSL con APIs no vistas (Microsoft): https://arxiv.org/pdf/2407.02742
- Anka: https://arxiv.org/html/2512.23214v1
- PyLang (2026): https://arxiv.org/html/2605.15607v1
- CloudAPIBench (documentación y APIs poco conocidas): https://ar5iv.labs.arxiv.org/html/2407.09726

Tokens
- Costo en tokens de 5 lenguajes: https://hackernoon.com/we-measured-the-llm-token-cost-of-5-languages-typescript-costs-31percent-more-than-javascript
- Eficiencia de tokens, 16 algoritmos: https://dev.to/delimitter_8b9077911a3848/token-efficiency-16-algorithms-5-languages-zero-guesswork-4k04
- Métricas por lenguaje: https://cs01.github.io/language-explorer/metrics/ai-readiness.html

Tipos y código en vez de llamadas
- Anthropic, Code execution with MCP: https://www.anthropic.com/engineering/code-execution-with-mcp
- Cloudflare, Code Mode: https://blog.cloudflare.com/code-mode/
- Type-Constrained Code Generation (PLDI 2025): https://arxiv.org/abs/2504.09246
- TypeScript 7: https://devblogs.microsoft.com/typescript/announcing-typescript-7-0/
- TypeScript 7 sin API hasta 7.1: https://www.infoworld.com/article/4194567/revving-up-microsofts-10x-faster-typescript-7.html

Intérpretes
- Monty: https://pydantic.dev/docs/monty/ y https://pydantic.dev/docs/monty/limitations/
- Monty, artículo de lanzamiento: https://pydantic.dev/articles/pydantic-monty
- RustPython: https://raw.githubusercontent.com/RustPython/rustpython.github.io/master/index.markdown
- PyO3, distribución: https://docs.rs/crate/pyo3/0.29.2/source/guide/src/building-and-distribution.md
- starlark-rust: https://docs.rs/crate/starlark
- Boa v0.21: https://boajs.dev/blog/2025/10/22/boa-release-21
- QuickJS-ng, test262: https://www.mintlify.com/quickjs-ng/quickjs/resources/test262-compliance
- rquickjs: https://docs.rs/crate/rquickjs/0.12.1
- Benchmark de motores en Rust: https://github.com/khvzak/script-bench-rs
- QuickJS contra Boa (tamaño): https://dev.to/ahaoboy/improving-yt-dlp-ejs-with-rust-smaller-and-faster-5cnl
- Luau sandbox: https://luau.org/sandbox
