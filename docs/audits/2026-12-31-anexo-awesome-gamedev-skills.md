# Anexo — Qué aporta `awesome-gamedev-agent-skills` a Outrun Death v0.3

- **Fecha:** 2026-12-31
- **Fuente evaluada:** <https://github.com/gamedev-skills/awesome-gamedev-agent-skills> (commit `1963ef1e45628f2e7ade9acf23ef5f2cb09c0c74`, licencia Apache-2.0).
- **Uso:** solo se adoptan **conceptos, checklists y criterios de aceptación**; no se copia código ni texto del repo, así que Outrun Death sigue siendo MIT sin obligaciones de atribución. Los ejemplos de código del repo (Godot, Unity, Unreal, Roblox, Web, Ebitengine) no se usan: el núcleo es Rust + Kotlin/Canvas.
- **Alcance:** complementa la auditoría `2026-12-31-auditoria-jugabilidad-v0.2.md`; no modifica código ni cambia las 9 decisiones pendientes de confirmación. Cada técnica se etiqueta con la prioridad P0/P1/P2 de esa auditoría.

## 1. Veredicto

**Sí sirve, como marco de método y criterios de aceptación, no como recetario de motor.** Su skill `genres/fps-shooter` y la disciplina `game-feel` son directamente aplicables a un arena FPS; `game-ui-ux`, `input-systems`, `level-design`, `audio-design`, `game-ai`, `performance-optimization` y `workflows/game-loop` aportan controles concretos que la auditoría ya intuía pero no había convertido en tests. Las skills de motores, 3D/animación/Steam/itch no aplican y se descartan.

## 2. Mapa skill → uso en Outrun Death

| Skill del repo | ¿Aplica? | Uso concreto aquí |
|---|---|---|
| `genres/fps-shooter` | **Sí** | Tabla TTK como test de diseño; reloj de cadencia sin deriva; telegrafía de enemigos; presupuesto de frames |
| `disciplines/game-feel` | **Sí** | Shake por trauma (suma de impulsos al cuadrado), hit-stop corto opcional, feedback por niveles, toggles de accesibilidad |
| `disciplines/game-ui-ux` | **Sí** | HUD/radar legibles sin depender del color; ETA del muro; safe areas; HUD dirigido por eventos |
| `disciplines/input-systems` | **Sí** | Deadzone radial en `InputMapper`; buffer de acción 100–200 ms; joystick flotante; tamaños táctiles |
| `disciplines/level-design` | **Sí** | Estructura enseñar→desarrollar→girar→probar; S1 re-autorado; ritmo con respiro antes del clímax (S5); pruebas de alcanzabilidad BFS (ya existen) |
| `disciplines/game-ai` | **Sí (P1)** | Retardo de reacción/telegrafía del Imp y del Ojo; guardas anti-atasco; una pasada de percepción por tick |
| `disciplines/audio-design` | **Sí** | Bus maestro/SFX, volumen percibido (cuadrado→dB), variación de SFX, objetivo ~−18 LUFS, drone de proximidad del muro |
| `disciplines/game-visuals` | **Sí** | Fogonazo/impacto legibles, contraste de peligro rojo/naranja, no depender solo del color |
| `disciplines/camera-systems` | **Parcial** | Recoil/trauma contenido y desactivables; sin FOV ni cámara 3D |
| `disciplines/performance-optimization` | **Sí** | Presupuesto de 16,67 ms, build release, sesión sostenida, sin alocaciones por frame, perfil de 30 min |
| `workflows/game-loop` (+ `playtesting`) | **Sí** | Protocolo de playtest de la auditoría; bots como cotas, no como jugadores; runs pasiva/arriesgada/normal; reinicio y segunda run |
| `workflows/game-docs` | **Sí** | Constantes espejo Rust↔Kotlin en una sola tabla; README/spec/métricas sincronizados |
| `workflows/prototype-fast` | **Parcial** | Ya se cumplió: v0.1/v0.2 son prototipos jugables; no aplica rehacer el prototipo |
| Motores (Godot/Unity/Unreal/Roblox/Web/Ebitengine), 3D, animación/IK/navmesh, multijugador, Steam/itch, arte/pipeline | **No** | Outrun Death es 2.5D por raycasting en Rust con shell Kotlin; no hay motor externo ni tienda que publicar |

## 3. Técnicas adoptadas y traducción a este proyecto

### 3.1 Arma y combate (P0.3, P0.6, P1.6)

- **Reloj de cadencia sin deriva.** El `fire_cooldown_ms` actual hace `saturating_sub(dt)` y reinicia a `SHOTGUN_COOLDOWN_MS`; a 16 ms/frame un cooldown de 300 ms dispara cada 304–320 ms según fase. Adoptar un acumulador que conserve el sobrante (`cooldown -= dt` y al disparar `cooldown += 300`, permitiendo como mucho un disparo por tick) para que 1600 ms de FIRE den exactamente 5–6 disparos según el instante del primer gatillo, sin deriva. Test Rust de cadencia con `dt` variable (16, 17 y 33 ms) y presupuesto de disparos idéntico.
- **Tabla TTK como contrato.** Las cifras del harness I (Imp/Ojo/Barril a 5/8/12 c) pasan a ser tabla de diseño y tests deterministas: con arma A, a 8 c un Imp cae en 2 disparos (0,30 s) y a 5 c en 1 (0,00 s); el centro siempre rinde ≥ que cualquier desvío (propiedad monótona, con tolerancia de 1°). Cualquier cambio futuro de perdigones/ángulos/cooldown que rompa la tabla rompe el test.
- **Dispersión muestreada en disco.** El repo recomienda muestrear la dispersión en un disco en lugar de ángulos fijos para evitar agrupamientos. **No se adopta en v0.3**: la firma de Outrun Death es un abanico fijo y determinista (`−4°…+4°`), que hace el arma aprendible y los tests reproducibles. Se anota como P2 si el playtest pide menos rigidez.
- **Feedback de impacto por perdigón.** El hit marker debe distinguir 1 vs ≥3 perdigones impactados (ya en P0.6/P1.6) y el sonido de impacto diferenciar barril/Imp/Ojo. El fogonazo y el bombeo (70/100/120 ms) deben caber en el ciclo de 300 ms; el SFX de disparo se acorta a ~90 ms para no embarrar la ráfaga.

### 3.2 Enemigos justos (P0.2, P1.7)

- **Telegrafía y reacción.** El Imp ya muestra pose de ataque en los últimos 220 ms del cooldown y el Ojo tiene `EYE_CHARGE_MS`, pero el Imp puede golpear en cuanto entra en rango. Añadir una **reacción de adquisición de 250–350 ms** antes del primer golpe y garantizar que el ataque tenga ≥220 ms de telegrafía visible en pantalla; test: un Imp colocado a rango de golpe no hace daño antes de 250 ms.
- **Guardas anti-atasco (P1).** Los Imps se mueven en línea recta hacia el jugador con `move_with_slide`; pueden quedarse pegados a esquinas. Añadir una guarda de estancamiento (si avanza <0,1 c en 800 ms, rodear o re-elegir dirección) y una sola pasada de percepción por tick (no recalcular LOS por entidad dos veces). El Ojo ya comprueba LOS; el Imp no, lo que es aceptable para un perseguidor cuerpo a cuerpo, pero no debe atravesar muros (ya no lo hace).
- **Emboscadas solo después de enseñar.** S1 sin flancos fuera de FOV (ya en P0.2); en S2 mover el primer encuentro a frontal (P1.7). El repo lo llama *telegraph before punish*: ninguna muerte debe venir de un enemigo que el jugador no pudo ver al menos 0,5 s antes.

### 3.3 Feel y accesibilidad (P0.5, P1.6)

- **Shake por trauma.** Sustituir cualquier temblor fijo por `trauma ∈ [0,1]` que suma impulsos (disparo +0,08, daño +0,35, explosión +0,25, muerte +0,6), decae ~1,5–2 s y aplica desplazamiento `trauma²`. Techo de amplitud baja para no romper la legibilidad del framebuffer 320×180.
- **Hit-stop opcional.** Congelar la simulación 30–45 ms en muertes de barril/explosión puede dar pegada, pero es un riesgo de accesibilidad y de frames perdidos; si se añade, será toggle y nunca en el muro de muerte. En v0.3 P0 se deja fuera.
- **Toggles persistentes** (`SharedPreferences`): vibración, sacudida de cámara, parpadeo rojo de daño. Por defecto activos. Test JVM de que el estado se guarda y que con shake=0 la capa no aplica trauma.
- **Niveles de feedback:** disparo (fogonazo+recoil+SFX+háptico), impacto (hit marker+chispa+SFX), baja (explosión/orbe+SFX), daño (flash+SFX+háptico), muerte/extracción (overlay+SFX+háptico largo). La auditoría ya pide hit marker con conteo; aquí se fija la jerarquía para que no compitan.

### 3.4 HUD, radar y UI (P0.5, P1.3)

- **Sin información solo por color.** El muro se comunica por forma+posición+texto+color: línea roja en el radar, icono/rombo de peligro, texto `FUEGO 6.0 s` y barra. El estado crítico no puede estar activo desde el frame 0; umbral en ETA < 1,5 s.
- **HUD dirigido por eventos.** Solo se redibuja/actualiza la parte que cambia (el renderer ya cachea strings); las animaciones de pulso (aviso de muro, combo) deben ser de baja frecuencia y no parpadear a >3 Hz (riesgo de fotosensibilidad y ruido visual).
- **Safe area.** En Android 16 con pantalla completa, aplicar `WindowInsets`/`displayCutout` para que FIRE, joystick y HUD no queden bajo muesca o barras; test de layout con insets simulados en `HudRendererTest`. En el dispositivo 1640×720 actual no hay muesca en landscape, pero el código no debe asumirlo.
- **Tutorial diegético, no modal (P1.3).** Banner de S1 de 1,2 s con objetivo («CORRE → LLEGA A LA SALIDA») y aviso de fuego por detrás; desaparece al primer input y no se repite en la segunda run. Esto encaja con la skill de UI y con H1 del playtest.

### 3.5 Entrada táctil (P1.3/P1.6)

- **Deadzone radial.** `InputMapper.joystick` hoy devuelve movimiento desde 1 px (no hay zona muerta), así que el pulgar genera deriva. Añadir `DEADZONE = 0.15` con reescalado del resto del recorrido (`(mag−dz)/(1−dz)`) y radio muerto de 10–12 px; tests JVM nuevos (dentro de la zona → 0; en el borde → 0; al 100 % → 1; dirección preservada).
- **Buffer de acción 100–200 ms.** Si el jugador pulsa FIRE justo antes de que termine el cooldown (o toca la pantalla en GAME OVER/EXTRACTION), se registra la intención y se ejecuta en el primer frame válido. Implementar en `InputState` (fire latch con timestamp) sin tocar el contrato FFI; test JVM de que un toque de 50 ms a 40 ms del final del cooldown dispara al estar listo.
- **Joystick flotante.** El repo recomienda que la base del joystick nazca donde toca el dedo en la mitad izquierda (o un ancla visual que sigue el primer toque), en lugar de una posición fija. Se adopta como mejora P1 si el playtest muestra que el pulgar pierde el joystick; en P0 solo deadzone+buffer, porque cambia el layout que ya está verificado en dispositivo.
- **Tamaños táctiles.** FIRE y la zona del joystick deben mantener ≥48 dp de diámetro efectivo y quedar lejos de los bordes; test de layout con la resolución 1640×720 y una 1280×720.

### 3.6 Niveles y ritmo (P0.1, P0.2, P1.7)

- **Enseñar → desarrollar → girar → probar.** S1 ENTRY HALL enseña (barril→Imp frontal, sin flanco invisible); S2 CROSSFIRE desarrolla; S3 PILLARS y S4 GAUNTLET giran la combinación; S5 LAST GATE prueba con el clímax y la extracción. El repo pide además un **respiro antes del clímax**: dejar en S5 una entrada con ~1 c de pasillo sin enemigos antes de la última sala (revisar plantilla en P1.7 sin cambiar el número de bajas totales si es posible).
- **Alcanzabilidad y cadenas.** Los tests BFS actuales (entrada→salida en los 5 sectores) se mantienen; añadir un test de que cada enemigo/barril es alcanzable por línea de visión desde el camino central con el FOV de 60° al menos en S1–S2.
- **Geometría del pasillo central (P0.1).** `y=8.5` es la corrección que elimina el atasco de S2/S4; los tests de "avanzar recto sin input lateral atraviesa el sector" pasan a ser permanentes para los 5 sectores.

### 3.7 Audio y hápticos (P0.5, P1.6)

- **Bus y volumen.** El sintetizador procedural actual (`AudioSynth`, `AudioTrack` por SFX) no tiene mezclador: el repo recomienda separar maestro/SFX/música y mapear el slider a dB con `gain = (v/100)²` (volumen percibido). Añadir un `volume` global en `AudioSynth`/`FeedbackDispatcher` y persistirlo; sin música en v0.3 (el hueco queda para P2).
- **Variación de SFX.** Variar ±5 % pitch/volumen por disparo (sin RNG de gameplay, solo en el sintetizador) evita el efecto ametralladora metálica; el disparo de 90 ms y el impacto ya se diferencian.
- **Objetivo de loudness.** El repo cita ~−18 LUFS para móvil; sin analizador en dispositivo, se calibra el pico de los SFX a ~−6 dBFS y se comprueba a oído en playtest. No se añade dependencia.
- **Drone de proximidad del muro.** SFX/loop procedural (ruido+fuego) que sube de volumen/pitch según ETA (<4 s, <2 s, <1 s) y háptico de pulso creciente; se corta en GAME OVER/EXTRACT. Debe ser un único loop barato (no un `play()` por frame) y desactivable con el toggle de vibración/audio. Test de que el `FeedbackDispatcher` no encola más de un pulso de muro cada 500 ms.

### 3.8 Cámara (P0.5)

- El repo pide trauma contenido y respetar el eje de lectura. En un raycaster 2D no hay cámara libre: el "shake" se aplica como offset de pitch/roll en `WeaponRenderer`/framebuffer o como desplazamiento de la vista de armas. Mantener amplitud ≤2 px en 320×180 y decaimiento 1,8 s; el retroceso de arma existente (`recoil_ms`) se conserva y se acorta a ~70 ms para el ciclo de 300 ms.

### 3.9 Rendimiento (P0/P1)

- **Presupuesto:** 16,67 ms/frame a 60 fps. La medición v0.2 da 1,2–4,4 ms de Rust, 0,3–0,9 ms de copia y 1,2–14 ms de draw; el peor frame (4–43 ms) es ruido de `adb input`/carga térmica, no del core. Criterio v0.3: **p95 de frame ≤ 16,6 ms y 0 frames > 33 ms en una sesión de 10 min** en el Xiaomi de gama baja, con telemetría propia (ya existe).
- **Sin alocaciones en régimen estable** en el bucle Kotlin (`GameSurfaceView`) y en `update/render` de Rust; `cargo clippy` ya está limpio. Revisar que el nuevo aviso de muro/ETA no cree Strings por frame (usar caché como `HudRenderer`).
- **Build release** para medir (`opt-level="z"` + LTO + R8); no medir con debug. **Sesión sostenida** de 30 min con cambios de sector/inicio-reinicio: sin crecimiento de heap, sin fugas de `AudioTrack`, FPS estables.

### 3.10 Playtest y game loop (P1.5, sección 7 de la auditoría)

- **Bots ≠ humanos.** El bot runner (D1) y el combativo (D3) son cotas; no se usan para declarar "divertido". Ya es la regla del informe; se refuerza.
- **Perfiles de run:** pasiva (no dispara), arriesgada (se queda a combatir), normal (avanza y dispara). Por sesión: 3 runs, con **reinicio inmediato** y **segunda ronda** para detectar fricción de reinicio/repetición (banner que no se va, estado que no se limpia, aburrimiento). El repo lo llama *awkward second-round check*; en la auditoría se añade como criterio de P1.3/P1.5.
- **Métricas "time to fun" y recuperación:** tiempo hasta el primer input (<1,5 s), primer disparo, primera baja, primera vez que mira atrás; si el jugador muere, si entiende por qué en ≤2 intentos. La telemetría local de P1.5 registra lo mismo sin red.

### 3.11 Documentación viva (P0.x)

- **Tabla única de constantes espejo** Rust↔Kotlin en `docs/metrics.md` o en la spec v0.3: cooldown (300 ms), ángulos de perdigones, `WALL_GRACE_MS`, velocidades, empuje, mínimo, umbrales de ETA y tintes. El repo insiste en que el diseño y el código no se separen; la auditoría ya detectó que el README y la spec mienten sobre "sin auto-fire". Cada cambio de constante actualizará README, spec, este anexo/métricas y tests en el mismo commit.
- **Decisión documentada:** las 9 decisiones de la sección 8 de la auditoría se registrarán como ADR o en la spec v0.3 antes de tocar código.

## 4. Qué se descarta explícitamente

- Todo el código de ejemplo y las referencias a Godot/Unity/Unreal/Roblox/Web/Ebitengine.
- Skills de 3D, animación, IK, navmesh, multijugador, Steam/itch, arte/pipeline y prototipado desde cero.
- Dispersión aleatoria en disco para el arma (se mantiene el abanico fijo determinista).
- Hit-stop como comportamiento por defecto (solo toggle opcional futuro).
- Cualquier técnica que añada dependencias, red, permisos o peso al APK: el repo es solo fuente de método.

## 5. Checklist de aceptación añadido a la auditoría

| Área | Criterio verificable | Fase |
|---|---|---|
| Cadencia | Test Rust: FIRE mantenido 1600 ms con `dt` 16/17/33 ms → mismo número de disparos y sin deriva >1 tick | P0.3 |
| TTK | Tabla Imp/Ojo/Barril @5/8/12 c como test; centro ≥ cualquier desvío | P0.3 |
| Enemigos | Imp a rango no golpea antes de 250 ms; telegrafía visible ≥220 ms | P0.2/P1.7 |
| HUD | Sin rojo crítico en spawn; ETA visible; sin información solo por color | P0.5 |
| Input | Deadzone 0,15 con tests JVM; buffer de FIRE ≥120 ms | P1.3/P1.6 |
| Audio | Volumen global persistido; drone de muro ≤1 pulso/500 ms; sin fugas de AudioTrack | P0.5/P1.6 |
| Accesibilidad | Toggles de vibración/sacudida/parpadeo persistidos; con shake=0 no hay trauma | P1.6 |
| Niveles | Avance recto sin atasco en los 5 sectores; S1 sin flanco fuera de FOV; respiro antes de S5 | P0.1/P0.2/P1.7 |
| Rendimiento | 10 min en release: p95 ≤16,6 ms, 0 frames >33 ms, heap estable | P0/P1 |
| Playtest | Protocolo sección 7 + segunda ronda/reinicio; 8–10 personas | P1 |

**Estado:** anexo de método; no implementado. La implementación de P0 sigue esperando la confirmación de las 9 decisiones (arma A, muro W1, alcance de S1, contrato FFI, etc.).
