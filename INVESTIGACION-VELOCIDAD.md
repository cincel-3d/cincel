# Investigación: cómo hacer que la IA termine un modelo más rápido y con menos tokens

Fecha: 8 de diciembre de 2026. Solo investigación web; no se tocó código.

Cómo leer las pruebas (evidencia):
- **Fuerte:** número medido y publicado por quien hizo el experimento.
- **Media:** número medido, pero en otra tarea (no 3D), o lo publica un tercero.
- **Débil:** opinión, ejemplo suelto o deducción mía. Lo marco como "estimación".

---

## 1. Resumen en 5 líneas

1. El tiempo se va en **turnos de la IA**, no en el motor. Cada turno ahorrado vale más que cualquier optimización del motor. Lo que más ahorra es **hacer más trabajo por llamada**: el script de `run` ya puede crear, medir y comprobar todo junto (Anthropic midió 150.000 → 2.000 tokens con este patrón).
2. La IA tarda sobre todo en **escribir** (tokens de salida, unos 70-240 por segundo). Hay que dejarla **cambiar parámetros o parches** en vez de reescribir el script entero en cada vuelta.
3. **El servidor debe comparar con la referencia por su cuenta** (número de parecido por vista y dónde falla). La imagen solo cuando hace falta. Los jueces visuales fallan en diferencias pequeñas; los números no.
4. **Prefijo estable para el caché:** 6 herramientas fijas, descripciones que no cambian, documentación cargada a pedido. El caché baja la latencia hasta 85 % en prompts largos y cobra la relectura al 10 %.
5. **Llamadas en paralelo sí; subagentes por pieza, no por defecto.** Los subagentes gastan unas 15 veces más tokens que un chat y fallan cuando las partes dependen unas de otras (como las piezas de un modelo).

---

## 2. Técnicas ordenadas por impacto esperado

### T1. Más trabajo por llamada: "hacer y comprobar" en el mismo `run`

**Qué es.** En vez de llamar una herramienta, leer, llamar otra, leer... la IA escribe un solo script que hace varias cosas. El script también mide y comprueba, y devuelve solo el resultado final.

**Evidencia.**
- Anthropic, "Code execution with MCP": un flujo pasó de unos 150.000 a unos 2.000 tokens (98,7 % menos). Además dice que los bucles y condiciones en código evitan esperar a que el modelo decida cada paso. **Fuerte, pero es un solo ejemplo, no un benchmark.**
- Anthropic, "Programmatic tool calling": 37 % menos tokens de media (43.588 → 27.297) en tareas de investigación complejas. Con 20 llamadas en un bloque de código se ahorran 19 o más pasadas del modelo. **Fuerte (medido por Anthropic, otra tarea).**
- LLMCompiler (ICML 2024): ejecutar llamadas como un plan, no una por turno, fue hasta 3,7 veces más rápido y hasta 6,7 veces más barato que el patrón "pensar-actuar" de un paso por turno. **Media (no 3D).**
- CADSmith (2026, CAD con CadQuery y Claude): el motor devuelve medidas exactas (caja envolvente, volumen, sólido válido) junto con la ejecución. 88 de 100 piezas salieron bien en la primera vuelta; media de 0,13 vueltas de corrección por pieza. **Fuerte para CAD.**

**Cómo aplicarlo en Cincel.**
- `run` ya recibe TypeScript. Dar al script funciones de comprobación que se ejecutan dentro: `expect(part).height.near(120, 1)`, `expect(a).touches(b)`, `expect(model).silhouette("front").above(0.9)`. El resumen de ~100 tokens dice solo qué comprobaciones fallaron.
- Opción `run({ ..., then: { look: "overlay-front" } })`: si la IA ya sabe que va a mirar, que la imagen venga en la misma respuesta. Ahorra un turno entero cada vez.
- Las comprobaciones automáticas que ya están en DISEÑO.md (estanqueidad, choques, ficha, operaciones vacías) van siempre en `run`. Bien.
- **Variantes en una llamada:** el script puede construir 2-4 versiones (por ejemplo, tres grosores de cañón) en ramas de `history`. El servidor las puntúa contra la referencia y devuelve una tabla corta. La IA elige sin gastar un turno por variante. El motor es rápido, así que esto sale casi gratis.

---

### T2. Menos tokens de salida: parámetros y parches, no reescribir

**Qué es.** Cada token que escribe la IA cuesta tiempo. Reescribir un script de 2.000 tokens para cambiar un número es el mayor desperdicio de tiempo por turno.

**Evidencia.**
- Documentación de Anthropic sobre latencia: menos tokens de entrada y sobre todo de salida = respuesta más rápida. **Fuerte (cualitativo).**
- Velocidades publicadas por Artificial Analysis (varían según el modo de razonamiento): Haiku 5.5 entre ~137 y ~235 tokens/s; Opus 5.5 entre ~73 y ~97 tokens/s. **Media (números de terceros, cambian con la configuración).**
- Estimación mía: un script de 2.000 tokens a ~75 tokens/s son ~27 segundos solo escribiendo. Si eso pasa 60 veces, son ~27 minutos. Eso se parece mucho a los 30-40 minutos de Sculta y Blender-MCP. **Débil (cálculo, no medido).**
- LL3M (2025, agentes que escriben código de Blender): crear un objeto nuevo tardó ~10 minutos; cada edición posterior, ~38 segundos. Editar es unas 15 veces más rápido que regenerar. **Fuerte para 3D.**

**Cómo aplicarlo en Cincel.**
- El servidor guarda el último script de cada pieza. `run` acepta tres formas:
  1. script completo (primera vez);
  2. `params: { "canon.largo": 120 }` para cambiar valores con nombre y volver a ejecutar;
  3. un parche corto (reemplazar una función o una pieza por nombre).
- Animar a la IA a declarar medidas como parámetros con nombre desde el inicio (`const P = param({...})`).
- API del TypeScript corta y de alto nivel (por ejemplo `tube(len, r)`, `mirror()`, `array()`), para que los scripts sean cortos.
- Respuestas del motor cortas (ya está: ~100 tokens). La entrada también importa: Saltline gastó 445 M de entrada contra 2,7 M de salida, como dice DISEÑO.md.

---

### T3. Comparación automática con la referencia en el servidor

**Qué es.** El servidor calcula cuánto se parece la silueta del modelo al arte (por ejemplo, IoU = área común dividida por área total, por vista) y dice dónde está el error ("la culata sobresale 8 mm arriba a la izquierda"). La IA no necesita mirar una imagen en cada vuelta.

**Evidencia.**
- CADSmith: medidas exactas del motor + imágenes. Sin imágenes, el error medio (distancia Chamfer) subió de 0,74 a 18,19; en piezas complejas, de 1,42 a 49,68. Conclusión: **los números solos no bastan, las imágenes solas tampoco; lo mejor es la mezcla.** **Fuerte para CAD.**
- CADSmith también usa un modelo más fuerte (Claude Opus) como juez que el que genera (Sonnet), para que no se dé la razón a sí mismo. **Fuerte (decisión de diseño, sin ablación numérica).**
- BlenderGym (CVPR 2025): los modelos de visión que juzgan si una edición es mejor coinciden con humanos solo 0,66 (Claude 3.5 Sonnet, el mejor); entre humanos, 0,79; al azar, 0,5. Fallan sobre todo en cambios pequeños y continuos. **Fuerte.**
- Anthropic (visión): se puede pedir que las imágenes vayan antes del texto; funciona mejor. **Fuerte (cualitativo).**

**Cómo aplicarlo en Cincel.**
- Cada `run` devuelve, si hay referencia, una línea como: `silueta: frente 0,93 (+0,04) | lado 0,88 (−0,01) | peor zona: lado, arriba-izq, 8 mm de más`.
- El servidor avisa cuando la mejora se estanca: "2 vueltas sin mejorar; mira el overlay del lado". Así la IA mira la imagen justo cuando sirve.
- Umbral de "listo" claro (por ejemplo, todas las vistas > 0,95 y sin choques). Evita vueltas de pulido que no mejoran nada.
- `look` sigue existiendo para lo que los números no captan (forma rara con buena silueta, el "falso acierto" de CADSmith).

---

### T4. Llamadas en paralelo dentro de un mismo turno

**Qué es.** Claude puede pedir varias herramientas a la vez en una sola respuesta. El servidor las ejecuta juntas.

**Evidencia.**
- Documentación de Anthropic: los modelos Claude 4 y posteriores ya lo hacen solos cuando conviene. Se refuerza con esta frase en las instrucciones: *"For maximum efficiency, whenever you need to perform multiple independent operations, invoke all relevant tools simultaneously rather than sequentially."* Todos los resultados deben volver en un solo mensaje; si no, el modelo deja de hacerlo. **Fuerte.**
- Sistema de investigación multiagente de Anthropic: paralelizar redujo el tiempo hasta 90 % en consultas complejas. **Media (tarea de búsqueda, no 3D).**

**Cómo aplicarlo en Cincel.**
- Las herramientas deben ser **independientes**: `measure`, `look` y `history list` no deben depender de un orden.
- El servidor debe aceptar llamadas simultáneas sin romperse: lecturas en paralelo; escrituras (`run`) en serie o en ramas distintas de `history`.
- Mejor aún: **un solo `look` que acepte varias vistas** (`views: ["front","side","top"]`) y devuelva una sola imagen en cuadrícula. Una imagen compuesta cuesta menos que tres sueltas y es un solo resultado.
- Poner la frase de arriba en las instrucciones del servidor MCP (campo `instructions`) o en la guía de uso.

---

### T5. Caché del prompt: prefijo estable

**Qué es.** El proveedor guarda la parte inicial de la conversación (herramientas, instrucciones). Si no cambia, no se vuelve a procesar.

**Evidencia.**
- Anthropic: hasta 85 % menos latencia en prompts largos (ejemplo: 100.000 tokens, de 11,5 s a 2,4 s hasta el primer token, medido con Claude 3.5 Sonnet). Leer del caché cuesta 0,1 veces el precio normal. **Fuerte.**
- Claude Code: el caché se invalida si cambia la lista de herramientas, si se cambia de modelo a mitad de sesión, al compactar, o cuando se acumulan muchas imágenes y borra las viejas. Con "tool search" (por defecto), las herramientas MCP se cargan diferidas y conectar un servidor a mitad no rompe el caché. **Fuerte.**

**Cómo aplicarlo en Cincel.**
- 6 herramientas fijas, descripciones fijas. **Nunca** enviar `tools/list_changed` ni cambiar descripciones según el estado.
- Documentación como recurso cargado a pedido (ya previsto). Así se añade al final y no rompe el caché.
- Respuestas deterministas: mismo orden de campos, sin marcas de tiempo inútiles.
- Pocas imágenes por sesión y pequeñas (ver T7), para no llegar al límite que obliga a borrar imágenes viejas.
- En la guía para el usuario: elegir modelo y esfuerzo al inicio; no cambiar de modelo a mitad.

---

### T6. Trabajo por etapas: de grande a pequeño, con presupuesto por etapa

**Qué es.** Primero las formas grandes que deciden la silueta; luego detalles; luego materiales. Cada etapa tiene un número máximo de vueltas.

**Evidencia.**
- SEIG / "Thinking in Blender" (2026, Claude Opus 4.7): etapas fijas (estructura, geometría, materiales, composición, luz). Presupuesto de vueltas: 5, 3, 3 y 2. Si se acaba, se queda la mejor versión y sigue. Ganó a VIGA en 5 de 6 métricas. No publica tiempos ni costos. **Media (sin ablación aislada de las etapas).**
- VIGA (2026): bucle escribir → ejecutar → renderizar → comparar → corregir. Memoria con ventana deslizante de las últimas vueltas (12 en sus pruebas). Dicen que borrar historia vieja casi no afecta, porque el último programa ya contiene los cambios anteriores. **Media.**
- Anthropic (multiagente): reglas de esfuerzo en el prompt evitaron sobre-trabajar tareas simples (antes llegaron a lanzar 50 subagentes para una consulta simple). **Fuerte (otra tarea).**

**Cómo aplicarlo en Cincel.**
- Guía para la IA: (1) bloqueo de todas las piezas grandes en el **primer** `run`; (2) ajustar silueta hasta el umbral; (3) detalles; (4) exportar.
- El servidor puede llevar la cuenta: "etapa silueta: vuelta 4 de 5".
- Como el estado vive en el motor (`history`), cada respuesta debe bastar sola. La IA no necesita releer respuestas viejas. Eso también facilita compactar o borrar resultados viejos sin perder nada.

---

### T7. Imágenes baratas y bien hechas

**Qué es.** Cada imagen cuesta tokens y tiempo. Hay que mandar pocas, del tamaño justo.

**Evidencia (documentación de Anthropic, fuerte).**
- Costo: cada bloque de 28 × 28 píxeles es un token. Fórmula: ⌈ancho/28⌉ × ⌈alto/28⌉.
  - 512 × 512 ≈ 361 tokens (cálculo con la fórmula).
  - 768 × 768 ≈ 784 tokens (coincide con "unos 800" de DISEÑO.md).
  - 1000 × 1000 = 1.296 tokens; 1092 × 1092 = 1.521 tokens.
- Los modelos nuevos (4.7 y posteriores) aceptan hasta 2.576 px y 4.784 tokens por imagen: hasta unas 3 veces más caro si no se reduce antes.
- Comprimir mucho (JPEG fuerte) baja la latencia pero puede dañar detalles.
- Imagen antes del texto funciona mejor.

**Cómo aplicarlo en Cincel.**
- Overlay por defecto de 768 px (o menos si las pruebas lo permiten). Medir con el benchmark si 512 px basta para siluetas; no lo sé, hay que probarlo.
- Colores planos y sin sombras en el overlay (modelo en un color, referencia en otro, diferencia en un tercero). PNG, no JPEG: las imágenes planas comprimen bien sin artefactos.
- Una sola imagen en cuadrícula para varias vistas.
- Recortar a la zona del error cuando el servidor sabe dónde está ("zoom" automático).

---

### T8. Buenas descripciones, ejemplos y errores que dicen cómo arreglarse

**Qué es.** Si la IA entiende la herramienta a la primera, no gasta turnos en errores.

**Evidencia.**
- Anthropic: corregir la descripción de una herramienta MCP redujo 40 % el tiempo de tarea de agentes posteriores. **Fuerte.**
- Anthropic: dar 1-5 ejemplos de uso por herramienta subió la precisión con parámetros complejos de 72 % a 90 %. **Fuerte.**
- Anthropic: errores útiles (qué falló, ejemplo correcto) en vez de códigos o trazas. Respuestas de Claude Code limitadas a 25.000 tokens por defecto. **Fuerte (cualitativo).**
- LL3M: una base de documentación con ejemplos de Blender bajó los errores ~26 % (3,29 → 2,43 por objeto). **Media.**

**Cómo aplicarlo en Cincel.**
- 1-3 ejemplos cortos dentro de la descripción de `run` (manteniendo el total < 1.000 tokens).
- Errores de TypeScript con línea, causa y arreglo: `línea 14: boolean() recibió una malla abierta "mango". Usa close() antes o revisa el paso 12.`
- Medir con el benchmark qué descripciones provocan errores y reescribirlas (Anthropic dejó que Claude reescribiera sus propias herramientas y mejoró).

---

### T9. Subagentes por pieza: solo en casos claros

**Qué es.** Un agente principal reparte piezas (cañón, culata, mira) a varios subagentes que trabajan a la vez.

**Evidencia.**
- Anthropic: multiagente usa ~15 veces más tokens que un chat (un agente solo, ~4 veces). Ganó 90,2 % en su evaluación de investigación. Pero dicen que **la mayoría de tareas de código tienen menos partes realmente paralelas** y que el multiagente va mal cuando las partes dependen entre sí o deben compartir contexto. **Fuerte.**
- Cognition ("Don't build multi-agents"): subagentes en paralelo toman decisiones implícitas que chocan entre sí. **Media (opinión con experiencia).**
- Claude Code: un subagente empieza sin contexto y tarda en arrancar. Un "fork" hereda el contexto y el caché del padre. Varios agentes con el mismo prefijo comparten caché en un "workflow fan-out". **Fuerte.**
- No encontré ningún estudio 3D que mida si dividir por piezas acelera. LL3M usa varios agentes, pero en orden fijo, no en paralelo. **Sin evidencia directa.**

**Cómo aplicarlo en Cincel.**
- Por defecto: **un solo agente.** Las piezas de un arma comparten medidas, uniones y estilo.
- Modo opcional "piezas en paralelo" solo si hay 3 o más piezas con contrato fijo. El agente principal fija antes caja envolvente, puntos de unión y escala de cada pieza. Cada subagente trabaja en su rama de `history` y devuelve solo "pieza lista + puntuación", no un informe largo.
- Usar forks (comparten caché), no subagentes en frío.
- Decidirlo con el benchmark de Cincel: tiempo, tokens y calidad, con y sin subagentes.

---

### T10. Modelos más pequeños para tareas de verificación

**Qué es.** Usar un modelo rápido (Haiku) para tareas simples y uno grande (Opus) para planear.

**Evidencia.**
- Anthropic, "advisor": Haiku con Opus como asesor sacó 41,2 % en BrowseComp contra 19,7 % de Haiku solo, y costó 85 % menos que Sonnet solo (aunque puntuó menos). **Media (tarea de búsqueda).**
- BlenderGym: un juez pequeño consultado muchas veces superó a jueces grandes consultados una vez. Con poco presupuesto conviene generar más; con mucho, verificar más. **Fuerte, pero con modelos de 2024.**
- CADSmith eligió lo contrario: juez más fuerte que el generador. **Fuerte (decisión de diseño).**
- En Claude Code, cambiar de modelo en la misma conversación rompe el caché. **Fuerte.**

**Cómo aplicarlo en Cincel.**
- La mayor parte de la verificación la hace el **servidor con números** (T3), sin modelo. Es más barata que cualquier Haiku.
- Si se quiere un juez visual, usarlo como subagente aparte con modelo `haiku` (no cambiar el modelo principal). Activarlo solo cuando el servidor detecta estancamiento.
- Probar en el benchmark si el juicio de Haiku coincide con los números del servidor. No asumirlo.

---

### T11. Adelantar trabajo en el servidor mientras la IA piensa

**Qué es.** El servidor prepara lo que probablemente se pedirá después (overlay, medidas) mientras la IA está escribiendo.

**Evidencia.**
- "Speculative Actions" (ICLR 2026): modelos rápidos adivinan la siguiente acción y se ejecuta por adelantado; aciertan hasta 55 %, sin cambiar el resultado final. **Media (juegos, compras, búsqueda).**
- AsyncLM (2024): llamadas asíncronas bajaron el tiempo total 1,6 a 5,4 veces en un benchmark de llamadas. Requiere cambios en el modelo o el cliente. **Media.**
- Tareas MCP (asíncronas): fueron experimentales en la especificación 2025-11-25 y luego pasaron a una extensión aparte. Los clientes no las soportan de forma uniforme. **Media.**

**Cómo aplicarlo en Cincel.**
- Especulación barata y sin riesgo: después de cada `run`, renderizar y guardar en memoria el overlay y las medidas típicas. Si la IA pide `look`, la respuesta es instantánea. Si no, se descarta.
- No vale la pena usar tareas MCP asíncronas para operaciones de milisegundos. Solo para exportaciones largas (LODs, STEP), con notificaciones de progreso.

---

### T12. Manejo del contexto en sesiones largas

**Qué es.** Borrar resultados viejos de herramientas o resumir para que la conversación no crezca sin control.

**Evidencia.**
- Anthropic, "context editing": en una prueba de 100 turnos, borrar resultados viejos bajó 84 % los tokens y dejó terminar tareas que antes se quedaban sin espacio. Memoria + borrado mejoró 39 %. **Fuerte, pero medido por ellos en una sola tarea.**
- Ojo: borrar resultados rompe el caché desde ese punto. **Fuerte.**
- VIGA usa ventana deslizante (T6). **Media.**

**Cómo aplicarlo en Cincel.**
- Cincel no controla al cliente, pero puede hacer que cada respuesta sea "autosuficiente" (estado actual completo y corto), para que borrar las viejas no pierda nada.
- Un comando `history summary` que devuelva en ~150 tokens el estado completo, útil después de compactar.

---

## 3. Qué NO hacer (gasta más de lo que ahorra)

1. **Muchas herramientas pequeñas** (`create_box`, `move`, `boolean` por separado). Cada una es un turno. Anthropic recomienda herramientas que hagan un flujo completo.
2. **Subagentes por pieza por defecto.** ~15 veces más tokens y choques entre piezas. Solo con contrato fijo y si el benchmark lo justifica.
3. **Imagen en cada `run`.** Mandarla solo cuando se pide o cuando el servidor detecta estancamiento. Las imágenes acumuladas además rompen el caché en Claude Code.
4. **Imágenes grandes o varias sueltas.** Una de 4K en modelos nuevos cuesta 4.784 tokens. Una cuadrícula de 768 px cuesta ~784.
5. **Cambiar la lista o las descripciones de herramientas durante la sesión.** Rompe el caché de todo lo que sigue.
6. **Cambiar de modelo en la conversación principal** para "ahorrar". Pierde el caché entero. Mejor un subagente con otro modelo.
7. **Reescribir el script completo en cada vuelta.** Es lo más lento por turno. Usar parámetros o parches.
8. **Fiarse solo del juez visual** para diferencias pequeñas. Coinciden con humanos solo ~0,66.
9. **Muestreo masivo (generar N versiones y que un modelo elija).** Mejora la calidad pero multiplica el gasto. En Cincel, las variantes se generan dentro de un `run` y las puntúa el servidor con números.
10. **Tareas MCP asíncronas para operaciones rápidas.** Añaden turnos de consulta ("¿ya terminó?") sin ganar nada.
11. **Borrar contexto a lo loco.** Rompe el caché. Solo en sesiones muy largas.
12. **Pulir sin criterio de parada.** Sin umbral de "listo", la IA sigue ajustando sin mejorar.

---

## 4. Qué medir en el benchmark de Cincel

Para decidir con datos (no con intuición):
- Turnos totales, tokens de entrada y salida, tiempo total, tiempo medio por turno.
- Proporción de caché leído frente a caché escrito.
- Tokens de salida por turno (detecta reescrituras completas).
- Número de `look` por modelo y tamaño medio de imagen.
- Parecido final con la referencia (silueta por vista) y revisión humana.
- Comparar: con y sin "hacer y comprobar", con y sin `params`, con y sin subagentes, overlay de 512 frente a 768 px.

---

## 5. Fuentes

Anthropic (documentación y blog de ingeniería):
- [How we built our multi-agent research system](https://www.anthropic.com/engineering/multi-agent-research-system)
- [Writing effective tools for agents](https://www.anthropic.com/engineering/writing-tools-for-agents)
- [Code execution with MCP](https://www.anthropic.com/engineering/code-execution-with-mcp)
- [Advanced tool use (tool search, programmatic tool calling, ejemplos)](https://www.anthropic.com/engineering/advanced-tool-use)
- [Parallel tool use (documentación)](https://platform.claude.com/docs/en/agents-and-tools/tool-use/parallel-tool-use)
- [Programmatic tool calling (documentación)](https://platform.claude.com/docs/en/agents-and-tools/tool-use/programmatic-tool-calling)
- [Prompt caching (documentación)](https://platform.claude.com/docs/en/build-with-claude/prompt-caching)
- [Prompt caching, anuncio con cifras de latencia](https://www.anthropic.com/news/prompt-caching)
- [Cómo usa Claude Code el caché](https://code.claude.com/docs/en/prompt-caching)
- [Context management (context editing y memoria)](https://www.anthropic.com/news/context-management)
- [Vision: costo de imágenes](https://platform.claude.com/docs/en/build-with-claude/vision)
- [Reducing latency](https://platform.claude.com/docs/en/test-and-evaluate/strengthen-guardrails/reduce-latency)
- [Subagentes en Claude Code](https://code.claude.com/docs/en/sub-agents)
- [The advisor strategy](https://claude.com/blog/the-advisor-strategy)

Protocolo MCP:
- [Tareas en la especificación 2025-11-25](https://modelcontextprotocol.io/specification/2025-11-25/basic/utilities/tasks)
- [Extensión de tareas (SEP-2663)](https://modelcontextprotocol.io/seps/2663-tasks-extension)

Artículos sobre agentes 3D y CAD:
- [BlenderGym (CVPR 2025)](https://arxiv.org/abs/2504.01786)
- [LL3M: Large Language 3D Modelers (2025)](https://arxiv.org/abs/2508.08228)
- [VIGA: Vision-as-Inverse-Graphics Agent (2026)](https://arxiv.org/abs/2601.11109)
- [SEIG / Thinking in Blender (2026)](https://arxiv.org/abs/2606.02580)
- [CADSmith (2026)](https://arxiv.org/abs/2603.26512)
- [CADCodeVerify (ICLR 2025)](https://arxiv.org/abs/2410.05340)
- [CAD-Assistant (2024-2025)](https://arxiv.org/abs/2412.13810)
- [IR3D-Bench (2025)](https://arxiv.org/abs/2506.23329)

Velocidad de agentes en general:
- [LLMCompiler (ICML 2024)](https://arxiv.org/abs/2312.04511)
- [Speculative Actions (ICLR 2026)](https://arxiv.org/abs/2510.04371)
- [Asynchronous LLM Function Calling / AsyncLM](https://arxiv.org/abs/2412.07017)
- [Cognition: Don't build multi-agents](https://cognition.ai/blog/dont-build-multi-agents)
- [Artificial Analysis: velocidades de modelos Anthropic](https://artificialanalysis.ai/providers/anthropic)

Notas de honestidad:
- No encontré ningún estudio que mida tiempo o tokens por modelo en agentes 3D. LL3M es el único con tiempos (~10 min por objeto). VIGA, SEIG, CADSmith y BlenderGym miden calidad, no velocidad.
- Las velocidades de Artificial Analysis cambian mucho según el modo de razonamiento. Úsalas solo como orden de magnitud.
- Las cifras de 512 px (~361 tokens) y de "~27 s por script de 2.000 tokens" son cálculos míos, no mediciones.
