# Fase 0: prueba de los núcleos

*2026-12-08. Para repetirla: `cargo run --release -p cincel-acceptance` (booleanos y B-rep) o `-- brep` (solo B-rep). Para validar los STEP: `tools/step_oracle.py acceptance/out/step`.*

## Decisiones

| Pieza | Decisión | Por qué |
|---|---|---|
| Booleanos de malla | **`manifold-rust` 0.19.6**, con la política "exacto, y robusto de respaldo" | 0 fallos en 4.808 operaciones, error de volumen de 2e-15 y tan rápido como el modo exacto |
| Núcleo B-rep | **`arris` 0.13.0** | 34 de 35 piezas correctas, y sus 35 STEP son válidos en OpenCASCADE |
| B-rep de reserva | `solidcore` 1.0.1 | 29 de 35 piezas, pero no tiene teselado ni STEP |
| Descartado | `monstertruck` 0.4.3 | Solo 7 de 35 piezas correctas, sus booleanos son lentos (50 s) y 3 de sus STEP no los acepta OpenCASCADE |
| Modo `Auto` de manifold | **No se usa** | 100 cortes seguidos tardan 99 s, frente a 2,4 s en modo exacto |

## Booleanos (`manifold-rust`)

Cada malla resultante pasa por un validador propio, sin fiarse de la librería: superficie cerrada, aristas manifold y volumen comparado con el valor exacto.

| Política | Fallos / 4.808 | Peor error de volumen | Placa de 400 agujeros: en lote / uno a uno |
|---|---|---|---|
| Exacto | 49 | 2,0e-15 | 0,65 s / 17,6 s |
| Robusto | 0 | 2,0e-15 | 10,3 s / minutos |
| **Exacto → Robusto** | **0** | **2,0e-15** | **0,62 s** / 17,9 s |
| *Sculta (según sus propios issues)* | *64 / 800* | *1e-5* | *4–11 s* |

- **Los 49 fallos del modo exacto** son láminas planas de volumen cero. Aparecen al intersecar cajas que solo se tocan por una cara. La política Cincel las detecta (componente con volumen ≈ 0) y repite solo esa operación en modo robusto.
- **Cortar uno a uno es 28 veces más lento que en lote.** Por eso el grafo de Cincel debe juntar los cortes consecutivos sobre la misma pieza y aplicarlos en una sola operación, aunque la IA los escriba por separado. Es un requisito de la fase 1.

## B-rep (35 piezas)

| Núcleo | Correctas | Con defecto | Rechazadas | Errores | No disponible | Tiempo total |
|---|---|---|---|---|---|---|
| **arris** | **34** | 1 | 0 | 0 | 0 | 2,3 s |
| solidcore | 29 | 3 | 0 | 1 | 2 | 2,2 s |
| monstertruck | 7 | 12 | 9 | 3 | 4 | 100 s |

- **Con arris salen bien todas las operaciones:** taladros, 16 agujeros en un solo corte, tubo en T, redondeos de una arista, de una cadena y del borde de un agujero, chaflanes, vaciado (también después de redondear), desfase de caras, extrusión, revolución con arcos, barrido recto, en arco y en hélice, loft reglado y suave, espejo, corte por plano, soporte de motor, tuerca hexagonal y brida.
- **Precisión:** los volúmenes coinciden con la fórmula exacta con un error de 1e-12 o menos.
- **El único caso "con defecto"** es la unión de dos cajas que solo se tocan por una arista. Arris devuelve dos sólidos que se tocan, como indica su documentación, y la malla soldada queda no-manifold en esa arista. Cincel debe avisar a la IA de ese contacto en vez de soldar.

## STEP leído por OpenCASCADE 8.0.1

| Núcleo | Archivos | Válidos | Caras analíticas / libres |
|---|---|---|---|
| **arris** | 35 | **35** | 338 / 2 (solo el loft suave y la hélice, como corresponde) |
| monstertruck | 19 | 16 | 73 / 160 |

Sculta tiene STEP rechazados por OpenCASCADE en piezas con rosca y dobleces (su PR #369). Con arris, la hélice y el doblez salen válidos.

## Pendiente para la fase 1

1. **Grafo con cortes en lote automáticos:** la placa de 400 agujeros debe tardar menos de 1 s aunque la IA corte uno a uno.
2. **Probar la opción `parallel` de manifold-rust,** que promete el doble de velocidad con resultados idénticos bit a bit.
3. **Contactos por arista o vértice:** el resumen de `run` los informa como "toca" en vez de producir mallas no-manifold.
4. **Llevar las 35 piezas y los 4.808 booleanos a la CI** como pruebas de regresión.
