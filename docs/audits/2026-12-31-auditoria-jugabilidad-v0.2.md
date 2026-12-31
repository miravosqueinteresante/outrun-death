# Auditoría de jugabilidad — Outrun Death v0.2 «Fuga con muro de muerte»

- **Fecha:** 2026-12-31
- **Alcance:** core Rust (`core/`) + capa Android (`android/`) del commit actual, sin modificar código del juego.
- **Insumo cualitativo:** feedback real del jugador:
  1. «Todo es muy caótico, apenas empieza el juego y ya muero.»
  2. «El disparo de la escopeta es muy lamentable, debería ser más una metralleta con disparos múltiples.»
  3. «Hay como una pared amarilla que me sigue y que me mata.»
- **Regla de esta auditoría:** toda afirmación de balance sale de código citado (`archivo:línea`), de `cargo test` o de un harness determinista ad hoc ejecutado fuera del repo. Las cifras están verificadas; las expectativas de la propuesta están marcadas como **esperadas** y sujetas a playtest.

---

## 1. Resumen ejecutivo

- **El problema principal no es «que sea difícil», sino que la primera experiencia castiga sin enseñar.** En S1, quieto, el primer golpe llega a **2,19 s** y la muerte por fuego a **3,01 s**; un Imp empieza fuera del FOV (`−79,7°`) y alcanza al jugador en **2,16 s** (`core/src/sectors.rs:42`, `core/src/config.rs:30-49`). No hay margen real para leer controles, HUD ni objetivo.
- **La «pared amarilla que me sigue» es el muro de muerte, pero está mal comunicado y se confunde con un atasco de mapa.** De frente en el spawn el muro pinta **0 px**; al girarse 180° a ≤4 celdas ocupa el **100 %** de la pantalla y el **83–85 %** de sus píxeles son **crema/amarillo** (89–94 % tonos cálidos), no rojo de peligro (`core/src/raycast.rs:39-45,379-425`). El HUD ya lo marca en rojo desde el frame 0 (`DEATH 2.1 m`, barra al **47,5 %**) y el radar no lo dibuja (`core/src/ffi.rs:120-162`), así que la señal no informa.
- **Hay un bug de geometría que convierte el muro en verdugo invisible en S2 y S4.** El jugador nace en `y = 8.0`, que es el **borde** entre las filas 7 y 8, no el centro de la fila 8 (8.5). Con radio 0,25 su círculo roza los bloques `%` de las filas 6–7 y se atasca en `x = 5.73` (S2) y `x = 6.75` (S4); el muro lo alcanza por detrás. Con `y = 8.5` cruza recto en **3,54 s** por sector. Es la causa mecánica de «me sigue y me mata» cuando el jugador solo avanza.
- **La escopeta ya dispara en automático al mantener FIRE** (`core/src/combat.rs:53`; test `holding_fire_shoots_at_shotgun_cadence`, `combat.rs:197-209`), aunque README y spec digan «sin auto-fire». El problema es el **ritmo y el cono**: 600 ms entre disparos, 5 perdigones en ±6° y daño **no monótono** con la puntería (a 8 c centrar hace 6 de daño; desviarse 1,5° hace 12). A 8–12 c un Imp tarda **2,43 s** (5 disparos). «Lamentable» describe bien la sensación: ni contundente como escopeta ni rápida como metralleta.
- **El bucle premia huir sin combatir.** Un bot que solo corre por el camino BFS extrae **10/10 en 18,0 s con 88 HP y 0 bajas**; un bot que se planta a disparar extrae **10/10 en 50,4 s con 38 bajas**. El muro (0,65→0,97 c/s) es 3,3–4,9 veces más lento que el jugador (3,2 c/s), y cada baja solo compra **1,15 s** en S1 (**0,77 s** en S5), además de perderse por el tope `WALL_MIN_X = 0.4` durante el primer segundo. El muro es hoy un temporizador anti-camping, no un perseguidor; «la sangre compra distancia» es marginal.
- **Recomendación principal:** rediseño acotado v0.3 «fuga armada legible»: (1) corregir `START_Y/EXIT_Y` a **8.5**; (2) re-autorar S1 para un primer encuentro frontal y legible con cadena barril→Imp; (3) **escopeta automática** 5×6, cono **±4°** (paso 2°), cooldown **300 ms**, sin munición en v0.3; (4) muro con **gracia de 2,5 s**, velocidad **0,55 + 0,10×(sector−1)** (0,55→0,95), empuje **1,0 celda** y mínimo **−2,0**; (5) legibilidad del muro: paleta roja/naranja con crema mínimo, HUD con **tiempo hasta impacto** en vez de distancia cruda, radar/audio/háptico de proximidad. W2/W3 (muro más perseguidor) quedan como experimento P1/P2 con constante propia.
- **Veredicto de diversión del core loop:** **hay potencial, pero v0.2 todavía no es divertido de forma fiable.** La fantasía (huir de una cortina de fuego mientras disparas en movimiento) es fuerte y el juice visual/audio existe; sin embargo, la primera partida enseña a base de castigos invisibles, la mecánica insignia (el muro) no se ve ni se oye, el arma se siente lenta e impredecible y el camino óptimo demostrado por bots es ignorar el combate. No está lista para jugadores nuevos; sí está lista para un rediseño pequeño y medible.

---

## 2. Metodología y evidencia de primera mano

### 2.1 Qué se hizo

1. Lectura íntegra del core Rust y de los renderizadores/input Android relevantes: `core/src/{config,sectors,combat,entities,state,map,raycast,ffi}.rs`, `android/.../{GameSurfaceView,WeaponRenderer,HudRenderer,RadarRenderer,InputMapper,InputState,FeedbackDispatcher,SfxGen}.kt`, README, `docs/metrics.md` y la spec `docs/superpowers/specs/2026-12-30-rediseno-fuga-muro-muerte-design.md`.
2. `cargo test --manifest-path core/Cargo.toml`: **79 tests, 79 passed, 0 failed**.
3. Harness determinista ad hoc en `C:\Users\pc\AppData\Local\Temp\opencode\outrun-audit\` (fuera del repo; dependencia local a `core`, `dt = 16 ms`). Simula `GameState::update` real y `FrameBuffer::render` real; no modifica el juego.
4. Comprobación de determinismo: con semillas 1, 7, 42, 123 y 999 el perfil quieto produce exactamente los mismos tiempos y daños (los enemigos de plantilla no usan RNG salvo el retardo inicial del Ojo, irrelevante en S1).
5. **Limitación:** no hubo sesión de juego humano en dispositivo en esta auditoría. Los bots son cotas superiores/inferiores de habilidad, no jugadores; el feedback del usuario se usa como evidencia cualitativa de primera mano y el plan de playtest de la sección 7 cubre la validación humana.

### 2.2 Fórmulas base del balance actual

**Margen hasta muerte por fuego (jugador quieto):**

```
t_muerte(sector) = (START_X − WALL_KILL_MARGIN − WALL_START_X) / v(sector)
v(sector) = WALL_BASE_SPEED + WALL_SPEED_PER_SECTOR × (sector − 1)
= (2.5 − 0.15 − 0.4) / (0.65 + 0.08×(sector−1)) = 1.95 / v
```

| Sector | v (c/s) | Muerte quieto (s) | Valor de 1 baja (0,75/v) | Muro a la salida (s) |
|---|---:|---:|---:|---:|
| S1 | 0,65 | 3,00 | 1,15 | 20,69 |
| S2 | 0,73 | 2,67 | 1,03 | 18,42 |
| S3 | 0,81 | 2,42 | 0,93 | 16,60 |
| S4 | 0,89 | 2,19 | 0,84 | 15,11 |
| S5 | 0,97 | 2,01 | 0,77 | 13,87 |

- Simulación real (dt 16 ms), quieto en S1: muerte a **3,01 s**, causa `BURNED`, con daños `−12` a 2,19 s, `−12` a 2,90 s y `−76` al morir (el muro fija `hp = 0` en `sectors.rs:230-235`). Un jugador que atraviesa los 5 sectores a velocidad máxima tarda **3,55 s/sector** (de `x=2.5` a la zona de salida en `x≈13.85` a 3,2 c/s) = **17,73 s** en total, frente a 13,9–20,7 s por sector del muro, que además se **reinicia a 0,4 en cada `load_sector`** (`sectors.rs:176-179`).
- Empuje real según momento de la baja en S1 (harness E, `WALL_MIN_X = 0.4`, `WALL_KILL_PUSHBACK = 0.75`):

| Baja a t | wall_x antes → después | Retroceso efectivo | Margen comprado |
|---:|---:|---:|---:|
| 0,00 s | 0,400 → 0,400 | 0,000 c | 0,00 s |
| 0,25 s | 0,566 → 0,400 | 0,166 c | 0,26 s |
| 0,50 s | 0,733 → 0,400 | 0,333 c | 0,51 s |
| 1,00 s | 1,055 → 0,400 | 0,655 c | 1,01 s |
| ≥1,50 s | — | 0,750 c | 1,15 s |

El primer segundo de bajas (justo cuando el jugador novato dispara al barril de S1) **no compra distancia**: el tope absorbe el empuje.

### 2.3 S1: qué pasa en los primeros 3 segundos

Posiciones de spawn en S1 (`sectors.rs:39-56`), jugador en `(2.5, 8.0)`, ángulo 0 (este), FOV 60° (±30°):

| Entidad | Posición | Distancia | Ángulo relativo | Visible en spawn | Llega a rango de golpe (0,62) |
|---|---|---:|---:|---|---:|
| Imp #0 | (3.5, 2.5) | 5,59 c | −79,7° | **No** (fuera de FOV) | 2,16 s → golpea a 2,19 s |
| Imp #1 | (12.5, 2.5) | 11,41 c | −28,8° | Sí, borde izquierdo | 4,69 s |
| Barril | (6.5, 7.5) | 4,03 c | −7,1° | Sí, centro-izquierda | Estático |

- DPS de un Imp: `12 / 0,7 s = 17,14 HP/s` (`IMP_DAMAGE = 12`, `IMP_ATTACK_COOLDOWN_MS = 700`, `config.rs:66-69`). Dos Imps en rango = 34,3 HP/s teóricos; en S1 solo el #0 llega antes de que el muro mate.
- Daño de explosión del barril (`explosion_damage`, `entities.rs:75-81`): `ceil(45 × (1 − d/2,5))` → d=0: **45**; 0,5: **36**; 1,0: **28** (27 exacto, 28 por el redondeo de `ceil` en f32); 1,5: **18**; 2,0: **9**; 2,4: **2**; ≥2,5: **0**. El barril de S1 está a 4,03 c del spawn, así que detonarlo desde el inicio no daña al jugador.
- **Perfiles de entrada simulados (dt 16 ms):**

| Perfil | Resultado |
|---|---|
| Quieto (sin input) | Muere **3,01 s** `BURNED`; primer daño 2,19 s (Imp), segundo 2,90 s |
| Quieto + FIRE recto | Mata el barril a 0,02 s; muere **3,02 s** `BURNED` |
| Avanzar recto + FIRE desde t=0 | Barril muere a 0,02 s; entra en S2 a 3,55 s; **atascado en x=5,73**; muere **≈10,65 s** `BURNED` (calculado: 3,55 + (5,58−0,4)/0,73 = 10,65 s; harness previo 10,66 s) |
| Avanzar recto sin disparar | Entra en S2 a 3,55 s, atascado en x=5,73; perfil S2 aislado con enemigos: muere **6,83 s** `KILLED`; sin enemigos, el muro llega a x=5,58 a los 7,10 s de S2 |
| Avanzar recto, FIRE tras retardo de 0–400 ms | Barril muere a los 0,02–0,42 s; **0 daño**; 1 baja |
| Avanzar recto, FIRE tras retardo ≥500 ms | **0 bajas**: al disparar desde x≈4,1 el barril queda a −11,8°, solo impacta el perdigón de −6° (6 de daño, le quedan 4 HP) y el segundo disparo a 600 ms ya pasa de largo |
| 1,0 s quieto y luego avanzar + FIRE | Muere **11,66 s** `BURNED` (S2, atasco) |
| 1,5 s quieto y luego avanzar + FIRE | Muere **12,16 s** `BURNED` |
| 2,5 s quieto y luego solo avanzar | Muere **12,19 s** `KILLED` |
| Avanzar con 50 % del joystick sin disparar | Muere **6,22 s** `KILLED` en S1 (9 golpes de Imp) |
| Avanzar con 20 % del joystick sin disparar | Muere **5,74 s** `KILLED` en S1 (x=6,18) |
| Girar 180° y mirar atrás 3,2 s | Muere **3,01 s** `BURNED` sin moverse |

Conclusión de S1: el «margen de ~3 s» del que habla la spec (`2026-12-30-...design.md:64,73`) es cierto solo para el reloj del muro, pero **no es una ventana de aprendizaje**: el primer daño ocurre a 2,19 s por un enemigo que no está en pantalla, y cualquier pausa de 1–2 s para orientarse desemboca en el atasco de S2 y en muerte por fuego a los 11–12 s.

### 2.4 Escopeta actual: TTK, cono y sensibilidad

Constantes (`config.rs:97-114`): 5 perdigones × 6 de daño (máx. 30), ángulos `−6°, −3°, 0°, +3°, +6°`, alcance 14, cooldown 600 ms, radio de impacto `radio_entidad × 1,15`. `update_weapon` dispara mientras `fire` esté pulsado y el cooldown sea 0 (`combat.rs:43-56`); `fire_shot` procesa los perdigones en orden y cada uno busca el objetivo vivo más cercano antes de una pared (`combat.rs:60-119`). La UI de Android usa además `FIRE_COOLDOWN_MS = 600f` hardcodeado (`GameSurfaceView.kt:589`) y `SHOTGUN_COOLDOWN_MS = 600` (`WeaponRenderer.kt:459`), por lo que cualquier cambio de cadencia hay que replicarlo en Kotlin.

**TTK con objetivo congelado, jugador en (2, 8) y FIRE mantenido desde el primer tick (harness A):**

| Distancia | Imp (30 HP) | Ojo (20 HP) | Barril (10 HP) |
|---:|---|---|---|
| 1,0–3,5 c | 1 disparo [30] · 0,00 s (5 perdigones) | 1 disparo [20] · 0,00 s | 1 disparo [10] · 0,00 s |
| 3,8–7,0 c | 2 disparos [18, 30] · 0,61 s (3 perdigones) | 2 disparos [18, 20] · 0,61 s | 1 disparo [10] · 0,00 s |
| 7,5–12 c | 5 disparos [6, 12, 18, 24, 30] · **2,43 s** (1 perdigón) | 4 disparos [6, 12, 18, 20] · **1,82 s** | 2 disparos [6, 10] · 0,61 s |

Semiancho angular de impacto (`atan(radio × 1,15 / d)`): Imp/Barril 0,368 c → **±6,01° a 3,5 c**, **±4,21° a 5 c**, **±3,01° a 7 c**, **±2,63° a 8 c**, **±1,76° a 12 c**; Ojo 0,391 c → ±6,39° a 3,5 c, ±2,80° a 8 c. Esto produce **saltos bruscos** en los umbrales 3,5 c (5→3 perdigones) y 7,0–7,5 c (3→1 perdigón).

**Sensibilidad a la puntería (Imp, desviación angular del centro, harness A):**

| d | 0° | 1,5° | 2° | 3° | 4° | 6° | 8° | 10° | 12° |
|---:|---|---|---|---|---|---|---|---|---|
| 5 c | 18 / 0,61 s | **12 / 1,22 s** | **18 / 0,61 s** | 18 / 0,61 s | 18 / 0,61 s | 12 / 1,22 s | 6 / 2,43 s | 6 / 2,43 s | 0 (fallo) |
| 8 c | **6 / 2,43 s** | **12 / 1,22 s** | 12 / 1,22 s | 6 / 2,43 s | 12 / 1,22 s | 6 / 2,43 s | 6 / 2,43 s | 0 (fallo) | 0 (fallo) |

A 5 c, apuntar 1,5° desviado hace **la mitad** de daño que apuntar 2° desviado; a 8 c, apuntar al centro hace 6 y fallar 1,5° hace **el doble** (12). El jugador no puede aprender una regla estable («centra y dispara») porque el cono de 5 perdigones discretos muestrea el objetivo de forma irregular. Con el Imp persiguiendo (IA activa) el TTK a 5 c es 0,62 s centrado y 1,23 s a 6°; a 8 c sube a 1,23 s incluso centrado (3 disparos [6, 24, 30]), porque el Imp se acerca durante el bombeo.

Nota de diseño: la spec vende «disparo manual, sin auto-fire» (`README.md:15`, spec `:83`), pero el test de `combat.rs:197-209` demuestra que **mantener FIRE dispara automáticamente** a ritmo de 600 ms. La queja «debería ser más una metralleta» no pide añadir auto-fire (ya está): pide que el disparo sostenido **se sienta** como una ráfaga multiperdigón, no como un bombeo lento.

### 2.5 Bots: qué estrategia gana y cuál muere

Bots deterministas con BFS al objetivo (el mismo enfoque del test `bot_aims_fires_and_extracts_through_all_sectors`, `combat.rs:407-479`), 10 semillas, dt 16 ms:

| Bot | Extracciones | Tiempo | Bajas | HP final | Observación |
|---|---:|---:|---:|---:|---|
| D1 Solo correr (BFS, sin disparar, sin parar) | **10/10** | **18,0 s** | 0 | 88 | Un único golpe de Imp en S5 a 15,46 s; el muro nunca aparece |
| D2 Perfecto (reacción 0 ms, giro instantáneo, engage ≤6,5 c, se planta) | 10/10 | 45,6 s | 38 | 51–75 | Mata todo lo que ve; el muro tampoco aparece |
| D3 Promedio (reacción 300 ms, giro 4 rad/s, engage ≤6,5 c, umbral 2,5°) | 10/10 | 50,4 s | 38 | 71–100 | Todas las muertes de enemigos se concentran en S5 |
| D4 Promedio que dispara desde 10 c | 0/10 | 25,3 s (muere en S3) | 18 | 0 | **BURNED**: desperdicia tiempo disparando a distancia donde solo acierta 1 perdigón |
| D5 Lento (reacción 500 ms, giro 2,2 rad/s) | 0/10 | 51,4–52,2 s (muere en S5) | 32–33 | 0 | **KILLED** en S5; los enemigos, no el muro, son el verdugo |

Lectura:
- **Correr sin disparar es la estrategia más rápida, segura y barata**: 18 s, 88 HP, 0 bajas. El muro no puede alcanzar a un jugador que se mueve a velocidad plena (3,2 vs 0,65–0,97 c/s); solo lo hace si se queda quieto o atascado.
- El bot que combate demuestra que el contenido es completable y que los enemigos sí pueden matar (D5, D4), pero **el juego no obliga a combatir**: el jugador puede ignorar todo el sistema de bajas/empuje/orbes y ganar.
- D4 muestra la trampa del arma: disparar a 10 c donde el cono solo entrega 6 de daño por disparo (5 disparos = 2,43 s por Imp) hace que el jugador se detenga demasiado y muera quemado en S3. El problema no es «los enemigos son duros», es que el arma invita a un rango donde es ineficaz y el HUD no lo explica.

### 2.6 Muro: visibilidad, color y señales

- `render_death_wall` (`raycast.rs:379-425`) solo pinta columnas con `t > 0.12` y `t < zbuf[x]`; si el muro está detrás del jugador **no se dibuja nada**. En el spawn real mirando al este, el muro aporta **0 píxeles** a la pantalla.
- Paleta `FIRE_PALETTE` (`raycast.rs:39-45`): `[74,15,12]` rojo oscuro, `[170,36,18]` rojo, `[255,109,0]` naranja, `[255,176,32]` ámbar, `[255,240,170]` crema. La fórmula `fire = clamp(v×2,1 + n1×0,9 + n2×1,1 − 0,45)` con `v = y/180` hace que la mayor parte de la columna caiga en los índices altos (ámbar/crema).
- Harness F (girado 180°, sin entidades, muro a distintas distancias, clasificando cada píxel al color más cercano de la paleta):

| Distancia del muro | % pantalla con muro | Rojo oscuro | Rojo | Naranja | Ámbar | Crema | Naranja+ámbar+crema |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 6,0 c | 31 % | 31 % | 0 % | 0 % | 0 % | 0 % | 0 % (sombreado oscuro) |
| 4,0 c | 100 % | 4 % | 7 % | 6 % | 0 % | **83 %** | **89 %** |
| 3,0 c | 100 % | 4 % | 3 % | 4 % | 6 % | **83 %** | **93 %** |
| 2,0 c | 100 % | 4 % | 3 % | 4 % | 6 % | **83 %** | **93 %** |
| 1,0 c | 100 % | 3 % | 3 % | 4 % | 6 % | **84 %** | **94 %** |
| 0,5 c | 100 % | 4 % | 2 % | 3 % | 6 % | **84 %** | **93 %** |
| 0,3 c | 100 % | 5 % | 2 % | 3 % | 5 % | **85 %** | **93 %** |

A distancia letal (≤4 c) el muro es literalmente una **pared crema/amarilla** que ocupa toda la pantalla: el color más claro y luminoso de la escena es el que mata. El único momento en que se ve rojo oscuro es a 6 c, cuando aún no es peligroso y además solo asoma un 31 % por el pasillo. Esto explica la percepción «pared amarilla»: no es un fallo de memoria del jugador, es el resultado exacto de la paleta y de la animación.

- **Señales de respaldo insuficientes o mal calibradas:**
  - HUD (`HudRenderer.kt:137-140,171-191`): texto `DEATH 2.1 m` y barra roja calculada como `1 − dist/4.0` (`WALL_BAR_MAX_DISTANCE_X100 = 400`, `HudRenderer.kt:294-298,330-333`). En cada spawn la distancia es 2,1 c → la barra nace al **47,5 %** y el texto ya está en color crítico porque `2.1 < 2.5` (`DANGER_DISTANCE_X100 = 250`). La señal está en «peligro máximo» desde el frame 0 y no tiene rango dinámico; además está en inglés y no dice qué es «DEATH».
  - Tinte rojo de bordes (`WeaponRenderer.kt:465,523-528`): alfa máximo 70/255 y solo por debajo de 2,5 c; en spawn (2,1 c) el alfa es **11/255 (≈4 %)**, prácticamente invisible; a 0,5 c sube a 56/255 (≈22 %), cuando ya es tarde.
  - Radar (`ffi.rs:120-162`, `RadarRenderer.kt`): solo envía salida, entidades y orbes; **el muro no existe en el radar**.
  - Audio/hápticos (`SfxGen.kt:31-40`, `FeedbackDispatcher.kt:32-39`): 8 SFX puntuales (shot, hit, explosion, hurt, pickup, sector clear, game over, extract) y pulsos de 10–60 ms; no hay bucle de fuego, latido ni vibración proporcional a la cercanía del muro. Nada avisa de que el muro está detrás hasta que quema.
- **Cronología típica del jugador que hace caso al feedback:** aparece → ve «DEATH 2.1 m» y una barra medio llena → duda o gira para ver qué es → a los 2,19 s le pega un Imp que no estaba en pantalla → a los 3,01 s muere quemado por una pared que nunca vio de frente. Si en cambio avanza recto, a los 3,55 s entra en S2, se atasca en x=5,73 y muere a los ~10,7 s por el mismo muro, que sigue sin ver.

### 2.7 Atasco de S2/S4: bug de coordenada, no de dificultad

- Plantillas (`sectors.rs:58-78,100-120`): S2 tiene bloques `%` en columnas 6–9, filas 6–7 y 9–10 (la fila 8 queda libre); S4 tiene bloques en columnas 7–12, filas 6–7 y 9–10. La fila 8 es el pasillo central en los 5 sectores y la compuerta `E` está en la fila 8, columna 15.
- `START_Y = 8.0` y `EXIT_Y = 8.0` (`config.rs:31,34`) sitúan al jugador en el **límite** entre las filas 7 y 8. `can_stand` comprueba las celdas que toca el círculo de radio 0,25 (`map.rs:69-83`): en `y = 8.0` el círculo ocupa `y ∈ [7.75, 8.25]`, así que toca la fila 7 (bloque `%`) y la fila 8 (piso). `move_with_slide` (`map.rs:87-99`) bloquea el eje X si el círculo toca la fila 7; el eje Y no se mueve porque no hay input lateral, y el jugador queda clavado en `x = 6 − 0.25 ≈ 5.73` en S2 (y `x = 7 − 0.25 = 6.75` en S4).
- Harness G (sin enemigos, muro lejos, avanzando recto):

| Sector | y inicial | Resultado | x final | Tiempo hasta x≥13,8 |
|---|---:|---|---:|---:|
| S2 | 8,0 | Atascado | 5,73 | nunca (5,01 s de tope) |
| S2 | **8,5** | Pasa | 13,82 | **3,54 s** |
| S4 | 8,0 | Atascado | 6,75 | nunca |
| S4 | **8,5** | Pasa | 13,82 | **3,54 s** |

Con `START_Y/EXIT_Y = 8.5` (el centro real de la fila 8) el círculo ocupa `y ∈ [8.25, 8.75]`, cabe en la fila 8 y el pasillo central es transitable recto en los 5 sectores. En la simulación a `y=8.5` con el `EXIT_Y=8.0` actual la zona de salida no se dispara por 0,03 c; al cambiar también `EXIT_Y` a 8.5, el siguiente tick entra en la zona (distancia 0,63 ≤ 0,65). **Esto no requiere ensanchar mapas ni quitar bloques.**

### 2.8 Evidencia de soporte del core (tests y citas)

- `cargo test --manifest-path core/Cargo.toml`: **79 passed; 0 failed**.
- El test de «manual sin auto-fire» solo comprueba que sin botón no se dispara (`combat.rs:186-195`); el siguiente test confirma que **mantener FIRE dispara a cadencia** (`combat.rs:197-209`). La documentación y el comportamiento divergen; conviene alinearlos.
- El bot de test oficial usa `d² ≤ 42,25` (≤6,5 c) para plantararse a disparar (`combat.rs:424-426`) y aun así se planta con `move_y = 0` (`combat.rs:436`), lo que en S2/S4 lo obliga a rodear; el test solo verifica que existe *alguna* trayectoria, no que la experiencia sea legible.
- La explosión del barril (`explode_from`, `entities.rs:265-290`) daña al jugador y a otras entidades **sin comprobar línea de visión**: puede matar a través de paredes. No es la causa directa del feedback, pero es una fuente de «caos» percibido y una decisión de diseño a confirmar.
- El estado HUD expone 18 ints (`ffi.rs:84-106`): sector, combo, timer de combo, score, hp, fire_cooldown, game_over, kills, enemies_alive, flash, recoil, hit_marker, hurt_flash, extracted, wall_dist_x100, exit_dist_x100, elapsed_ds, death_cause. Sirve de base para el plan de métricas sin añadir instrumentación externa.

---

## 3. Diagnóstico priorizado por severidad

### Crítico 1 — «Todo es muy caótico, apenas empieza el juego y ya muero»

- **Síntoma del jugador:** no entiende qué pasa; muere en los primeros segundos sin haber podido leer controles, objetivo ni amenazas.
- **Causa raíz:** S1 concentra en 3 s una amenaza no visible (Imp #0 fuera del FOV que llega a 2,16 s), un barril ambiguo en el centro, un muro que ya está en «peligro crítico» en el HUD y un reloj que mata a 3,01 s; no hay onboarding de controles ni de objetivo. El «margen de ~3 s» es una constante de la spec (`config.rs:29-30`, spec `:64,73`) y del HUD (`docs/metrics.md:57`) que no tiene en cuenta el tiempo de lectura humana ni el flanqueo. Cualquier pausa de 1–2 s traslada la muerte a S2 (~11–12 s) por el atasco de la sección 2.7.
- **Categoría `sharp_edges`:** `punishment-over-teaching` (el juego castiga antes de enseñar), `core-loop-afterthought` (la primera experiencia se dejó como consecuencia de las constantes, no se diseñó como onboarding).
- **Evidencia:** harness idéntico en 5 semillas: primer daño 2,19 s, muerte 3,01 s `BURNED`; Imp #0 a −79,7° del FOV; retardo de FIRE ≥500 ms → 0 bajas; 1 s quieto → muerte 11,66 s `BURNED`; S1 con 2 Imps + barril y 3 s de reloj; `HudRenderer.kt:137-140,171-191`.
- **Qué NO hacer:** no poner un tutorial modal ni un muro de texto de controles que el jugador deba leer mientras el muro avanza; no bajar el daño de los Imps ni subir HP del jugador (enmascara el problema); no eliminar el muro ni hacerlo más lento «para siempre» (ya es incapaz de atrapar a quien corre); no añadir más enemigos en S1 para «compensar».

### Crítico 2 — «Hay como una pared amarilla que me sigue y que me mata»

- **Síntoma del jugador:** percibe una pared amarilla que aparece/avanza a su espalda y lo mata sin que sepa qué es ni cómo evitarla.
- **Causa raíz:** la amenaza insignia no está integrada en la lectura del juego: (a) no se renderiza cuando está detrás (0 px en spawn) y a ≤4 c ocupa el 100 % de la pantalla con **83–85 % de crema/amarillo** (89–94 % tonos cálidos); (b) el HUD usa distancia cruda, está en rojo crítico desde el spawn (2,1 c < 2,5 c), barra al 47,5 % y texto críptico `DEATH 2.1 m`; (c) el radar no lo dibuja; (d) no hay audio/háptico de proximidad; (e) el tinte de bordes solo da 11/255 en spawn; (f) en S2/S4 el atasco por `y=8.0` hace que el jugador «sienta» que el muro lo persiguió hasta clavarlo. El muro no persigue lateralmente ni sigue al jugador: es un plano en `x = wall_x` que avanza a velocidad constante y se reinicia en cada sector (`sectors.rs:226-235,179`).
- **Categoría `sharp_edges`:** `core-loop-afterthought` (la mecánica central existe en simulación pero no en la experiencia de juego), `ignoring-playtest-data` (el feedback «pared amarilla» y «me sigue» no está recogido en tests ni en el HUD), `punishment-over-teaching`.
- **Evidencia:** harness F (paleta: 83–85 % crema a ≤4 c; 89–94 % cálidos; 31 % rojo oscuro a 6 c); render del spawn: 0 px de muro; `WeaponRenderer.kt:465,523-528` (alfa 11/255 en spawn, máximo 70); `HudRenderer.kt:137-140,171-191,294-298,330-333`; `ffi.rs:120-162` (radar sin muro); `SfxGen.kt:31-40` y `FeedbackDispatcher.kt:32-39` (sin señal continua).
- **Qué NO hacer:** no limitarse a renombrar el HUD a «MURO» ni a poner la pantalla roja permanente; no hacer la paleta entera roja (se pierde el contraste con el suelo y los Ojos); no acelerar el muro antes de hacerlo legible; no convertirlo en un enemigo 2D que rodea (contradice la spec y el raycaster); no depender del tinte de bordes como única señal; no añadir un botón de «mirar atrás» si no se resuelve antes la señal pasiva (radar/audio/ETA).

### Crítico 3 — Atasco de S2/S4 por coordenada de spawn (`y = 8.0` en vez de `8.5`)

- **Síntoma del jugador:** avanza recto, se queda «pegado» en mitad de S2/S4 sin entender por qué, y el muro lo quema por detrás; se suma a «me sigue y me mata».
- **Causa raíz:** `START_Y` y `EXIT_Y` valen 8.0 (`config.rs:31,34`), que es el borde superior de la fila 8, no su centro (8.5). El círculo de radio 0,25 (`PLAYER_RADIUS`, `config.rs:14`) ocupa parte de la fila 7, donde S2 tiene `%` en columnas 6–9 y S4 en columnas 7–12 (`sectors.rs:67-71,109-113`). `move_with_slide` bloquea X contra la esquina y el jugador se detiene en x=5,73 (S2) / 6,75 (S4) (`map.rs:69-99`). El pasillo central de una celda es transitable de sobra con `y=8.5`.
- **Categoría `sharp_edges`:** bug de nivel/colisión + `punishment-over-teaching` (el mapa castiga una trayectoria que parece correcta y no da feedback del roce).
- **Evidencia:** harness G: y=8.0 atascado en 5,73/6,75; y=8.5 pasa a x=13,82 en 3,54 s; S2 con strafe inicial de 100 ms ya sale (3,60 s), lo que demuestra que es un problema de milímetros de colisión, no de diseño del laberinto; perfil desde S1 + FIRE recto muere ≈10,65 s `BURNED`; S2 aislado con enemigos muere 6,83 s `KILLED`.
- **Qué NO hacer:** no ensanchar todos los pasillos ni vaciar los bloques `%` de S2/S4 (son la identidad de CROSSFIRE y GAUNTLET); no añadir auto-strafe ni «aim assist de esquinas»; no culpar al jugador con un mensaje de «chocaste»; corregir la Y al centro real de la fila y añadir un test de paso recto por S2/S4.

### Alto 4 — «El disparo de la escopeta es muy lamentable, debería ser más una metralleta con disparos múltiples»

- **Síntoma del jugador:** mantener FIRE se siente lento y frustrante; el arma no responde a la expectativa de ráfaga multiperdigón.
- **Causa raíz:** el auto-fire **ya existe** (`combat.rs:53`; test `:197-209`), pero el ritmo es de 600 ms (1,67 disparos/s) con una animación de bombeo de 570 ms (`WeaponRenderer.kt:479-483`), el cono de 5 perdigones discretos en ±6° hace que a 8 c solo acierte 1 de 5 (6 de daño), y la distribución angular produce inversiones de daño (a 5 c 1,5° desviado = 12; 2° = 18; a 8 c centrado = 6; 1,5° = 12). El jugador recibe `EV_HIT`/hit marker aunque solo entre 1 perdigón, lo que refuerza la sensación de que «el disparo no hace nada». La documentación dice «sin auto-fire» y el test de cadencia demuestra lo contrario: el diseño se pensó como escopeta de caza manual, pero el input táctil y el HUD (`SHELLS PUMPING`) lo convierten en un arma automática lenta sin la contundencia de ninguna de las dos fantasías.
- **Categoría `sharp_edges`:** `complexity-masquerading-as-depth` (5 perdigones y ángulos fijos parecen profundidad, pero producen umbrales y no-monotonía ilegibles), `balanced-means-boring` (a distancia media el TTK se estira a 2,43 s), `designing-for-yourself` (el autor asumió que «manual 600 ms» sería satisfactorio sin medir cadencia/feedback).
- **Evidencia:** harness A completo (TTK 2,43 s a ≥7,5 c; 0,61 s a 3,8–7 c; sensibilidad no monótona); barril a 7,5–12 c requiere 2 disparos (0,61 s) y a 7,5 c con retardo de 500 ms ni siquiera muere; bots D2/D3/D4: el bot que dispara a 10 c se quema en S3 (D4 0/10); `WeaponRenderer.kt:459,479-483`; `GameSurfaceView.kt:589`; README `:15` vs `combat.rs:197-209`.
- **Qué NO hacer:** no añadir «auto-fire» (ya dispara al mantener); no convertirla en un rifle láser sin dispersión ni eliminar el bombeo visual; no subir el daño global sin tocar cono/cadencia (rompe one-shots y barriles en cadena); no añadir munición/recarga antes de arreglar cadencia y cono (más fricción sobre un arma que ya se siente mal); no balancear enemigos subiendo HP para compensar un arma más rápida sin medir el TTK.

### Alto 5 — El bucle «fuga» y «matar para retroceder el muro» tiran en direcciones opuestas

- **Síntoma del jugador:** el muro parece un castigo injusto y a la vez irrelevante; matar no se siente como una decisión de supervivencia.
- **Causa raíz:** las velocidades están desequilibradas: jugador 3,2 c/s frente a muro 0,65–0,97 c/s (el jugador es 3,3–4,9× más rápido); cada baja empuja 0,75 c (1,15 s→0,77 s de margen) y el tope `WALL_MIN_X = 0.4` desperdicia el empuje en el primer segundo; el muro se reinicia en cada sector (`load_sector`, `sectors.rs:176-179`), de modo que correr bien en un sector no da ventaja en el siguiente; el bot que solo corre extrae 10/10 en 18 s. A la vez, la puntuación de bajas crece con el combo acumulado (`sectors.rs:266-276`: `base × combo`), lo que premia quedarse a matar (bot D3: 38 bajas, 50,4 s), mientras el bonus de tiempo premia correr (`sectors/time_bonus`, `sectors.rs:241-252`): dos fantasías incompatibles sin una decisión de diseño explícita.
- **Categoría `sharp_edges`:** `core-loop-afterthought` (el muro y el combate se añadieron como capas independientes, no como una tensión), `balanced-means-boring` (la estrategia óptima de supervivencia es no usar la mecánica de combate), `ignoring-playtest-data` (no hay métrica de estrategia de jugador).
- **Evidencia:** D1 18,0 s / 88 HP / 0 bajas vs D3 50,4 s / 38 bajas vs D4 0/10; empuje efectivo tabla 2.2; `on_entity_killed` `sectors.rs:266-276`; `load_sector` `:176-179`; `WALL_BASE_SPEED`/`WALL_SPEED_PER_SECTOR` `config.rs:43-45`; recompensa de extracción `sectors.rs:241-252`; spec `:73-75` afirma «la sangre compra distancia» pero la economía real no lo respalda.
- **Qué NO hacer:** no acelerar el muro a lo bruto (p. ej. 2–3 c/s) sin telegrafía ni gracia (repetiría el «muero al empezar»); no hacer que el muro persiga instantáneamente en X/Y; no duplicar la velocidad del jugador; no obligar a matar a todos los enemigos si la fantasía es fuga; no dejar el sistema de puntuación como está mientras se cambia la supervivencia (hay que decidir qué es «jugar bien»).

### Medio 6 — Puntuación, combo y rango amplifican la fantasía equivocada

- **Síntoma:** un jugador que huye termina en rango B (4080 puntos: 4×500 de sectores + 1000 de extracción + 1080 de bonus a 18,0 s) mientras que una racha de bajas multiplica `base × combo` (el multiplicador es el número de bajas encadenadas, `sectors.rs:266-272`) y dispara la puntuación de forma cuadrática; el umbral S es 8000 (`HudRenderer.kt:311-318`).
- **Causa raíz:** el combo no tiene tope y el rango se calibró sobre puntuaciones donde las bajas dominan; el mensaje «sangre = combo» y «sangre compra distancia» conviven con un muro que no exige sangre. En D3 (38 bajas) la puntuación supera holgadamente el rango S; D1 (0 bajas) es B. No hay una decisión de diseño sobre si el rango S debe premiar velocidad, supervivencia o exterminio.
- **Categoría `sharp_edges`:** `balanced-means-boring` (una sola métrica trivializa el rango), `core-loop-afterthought`.
- **Evidencia:** fórmula `sectors.rs:266-276`, umbrales `HudRenderer.kt:311-318`, config `SCORE_*`/`SCORE_EXTRACT`/`TIME_BONUS_LIMIT_DS` `config.rs:128-137`; cálculo D1 4080.
- **Qué NO hacer:** no bajar el umbral S a ciegas; no eliminar el combo (es juice y una identidad clara); no premiar solo bajas ni solo tiempo sin probar con jugadores; no usar la puntuación como sustituto de la diversión del bucle.

### Medio 7 — Feedback de combate y explosiones: caos por señales ambiguas

- **Síntoma:** el jugador no sabe si su disparo hizo daño, cuánto, ni de dónde vino una explosión; el barril es una fuente de muerte no legible.
- **Causa raíz:** `EV_HIT` y `hit_marker_ms` se activan con ≥1 perdigón (`combat.rs:87-90`), sin indicar 1 vs 5; las chispas por impacto son 3 por perdigón (`PARTICLE_COUNT_HIT`, `config.rs:158`), pero la muerte de un Imp da 10 de sangre (`PARTICLE_COUNT_DEATH`); `explode_from` (`entities.rs:265-290`) daña al jugador y a entidades **sin LOS** y sin indicador direccional; `damage_player` solo dispara flash rojo de 130 ms (`HURT_FLASH_MS`, `config.rs:155`) y `EV_HURT`; el audio `hurt` y el háptico de 30 ms son iguales para golpe, explosión y quemadura; no hay sonido de «fuego cercano». El HUD `SHELLS READY/PUMPING` (`HudRenderer.kt:141-145,198-201`) informa del cooldown, pero no de cuántos perdigones conectaron.
- **Categoría `sharp_edges`:** `complexity-masquerading-as-depth` (feedback rico en partículas pero pobre en información), `punishment-over-teaching` (explosión a través de paredes).
- **Evidencia:** `combat.rs:60-90`; `entities.rs:74-81,265-290`; `config.rs:146-166`; `FeedbackDispatcher.kt:32-39`; `HudRenderer.kt:141-145`; harness H: barril + Imp a 0,6 c caen con un disparo y sin daño al jugador, pero a 1,0 c la explosión deja al Imp con 3 HP si no pasa un perdigón extra (dependencia fina de geometría).
- **Qué NO hacer:** no añadir screenshake fuerte ni más partículas (el juego ya es visualmente ruidoso); no ocultar la explosión o convertirla en no letal; no dar feedback de daño solo con números flotantes; no romper la cadena de barriles (es una de las mejores ideas del juego).

---

## 4. Qué mantener, ajustar y cortar

### Mantener (identidad)
- **Fuga A→B en 5 sectores 16×16 autorados**, runs de 18–60 s: el formato es correcto para móvil y para el nombre.
- **Escopeta multiperdigón + bombeo + fogonazo + humo + casquillo**: la identidad visual y sonora del arma está bien resuelta (`WeaponRenderer`, `SfxGen`); el problema es el balance, no el arte.
- **Barriles en cadena** y su combinación con Imps: es la decisión táctica más divertida del juego cuando funciona.
- **Tres enemigos con roles claros**: Imp persigue, Ojo castiga quedarse quieto a la vista, Barril invita a la cadena. No hacen falta más tipos en v0.3.
- **Controles de dos pulgares**: joystick flotante izquierdo, FIRE con fire-and-drag derecho (`GameSurfaceView.kt:30-33,497-538`): la base es buena, solo hay que enseñarla sin fricción.
- **Determinismo, 79 tests Rust y pipeline de 60 fps** (`docs/metrics.md:37-48`).
- **HUD base**: SECTOR, SCORE, COMBO con barra, HP, estado del arma, radar de salida (sin el muro), overlay de fin con causa y rango.
- **Concepto del muro como plano de fuego** que avanza desde el oeste: se queda; se cambia su lectura, no su naturaleza.

### Ajustar
- `START_Y`/`EXIT_Y`: 8.0 → **8.5** (bug de colisión).
- S1: re-autorar el primer encuentro (ver 5.3).
- Escopeta: cadencia 600 → **300 ms**, cono ±6° → **±4°** (paso 2°), mismo daño 5×6; actualizar animación de bombeo y constantes Kotlin espejo.
- Muro: añadir gracia de **2,5 s**, velocidad **0,55 + 0,10×(sector−1)**, empuje **1,0 c**, mínimo **−2,0**; explorar W2/W3 tras playtest.
- Legibilidad del muro: paleta roja/naranja con crema mínimo; HUD con **tiempo hasta impacto** (p. ej. `FUEGO 5.8 s`) y barra normalizada por tiempo; radar con línea de muro; tinte de bordes y háptico/audio por ETA; no por distancia cruda.
- Feedback de daño/explosión: distinguir 1 vs 5 perdigones, añadir LOS a la explosión, indicador direccional del golpe recibido.
- Puntuación/rango: tope de combo o redefinición de rango según la fantasía elegida.

### Cortar
- El claim «sin auto-fire» como si describiera lo que hace el arma: **ya es auto-fire al mantener**; documentarlo como «disparo sostenido con bombeo» y abrazar el diseño de escopeta automática.
- El HUD `DEATH x.x m` con barra en distancia cruda y estado crítico permanente desde spawn: sustituir por ETA y estado relativo.
- La idea de que **0,75 c de empuje** compensa detenerse a disparar: en S1 son 1,15 s y en S5 0,77 s, y se pierde al inicio por el tope. O se sube a 1,0–1,25 c con mínimo negativo, o se deja de vender «la sangre compra distancia».
- La invisibilidad del muro como única fuente de dificultad: no se corta el muro, se corta su invisibilidad y su reinicio silencioso sin aviso.
- Cualquier idea de tutorial modal, más enemigos en S1, dash o auto-apuntado: no atacan la causa raíz.

---

## 5. Propuesta de rediseño v0.3

### 5.1 Principio rector: «fuga armada legible»

El jugador debe poder contar la partida en una frase: **«Corro hacia la salida mientras disparo a lo que me cierra el paso; cada baja empuja el fuego hacia atrás, pero el fuego es un reloj visible que me castiga si me paro a dudar o a saquear».** Tres reglas de experiencia:
1. **Ningún castigo invisible en los primeros 5 s**: primera amenaza hostil frontal y ≥3,6–4 s; muro con gracia y señal de ETA.
2. **El disparo sostenido se siente como ráfaga multiperdigón** que mata en ≤2 disparos hasta 10 c y en 1 disparo hasta ~5 c; sin aleatoriedad oculta.
3. **El muro se lee en 3 canales redundantes** (mundo, HUD/radar, audio/háptico) y su reloj es **tiempo hasta impacto**, no metros.

### 5.2 Opciones de arma (mantener identidad multiperdigón)

Todas parten de `fire_shot`/`update_weapon` existentes (disparo sostenido ya funcional). El modelo geométrico del harness I usa radio de impacto `radio × 1,15` y ángulos fijos; el TTK cuenta desde el primer gatillo (`0 s` = primer disparo inmediato).

| | Actual v0.2 | **A. Escopeta de asalto (recomendada)** | B. Ráfaga de 2 cartuchos | C. Metralleta de perdigones con cargador |
|---|---|---|---|---|
| Cooldown / ciclo | 600 ms (1,67 disp/s) | **300 ms (3,33 disp/s)** | 760 ms por ráfaga: 2 disparos a 0 y 110 ms, luego 650 ms | 110 ms (9,1 disp/s) |
| Perdigones | 5 × 6 = 30 | **5 × 6 = 30** | 5 × 6 = 30 por disparo (60 por ráfaga) | 3 × 4 = 12 |
| Ángulos | −6, −3, 0, +3, +6 | **−4, −2, 0, +2, +4** | −6, −3, 0, +3, +6 | −4, 0, +4 |
| Alcance / radio | 14 / ×1,15 | 14 / ×1,15 | 14 / ×1,15 | 12 / ×1,15 |
| Munición | Infinita | Infinita en v0.3 (opcional P2: cargador 12, recarga 900 ms) | Infinita | Cargador 24, recarga 1100 ms |
| DPS máx. teórico | 50 | **100** | 79 sostenido | 109 |
| Imp 5 c | 18/disp. → 2 disp. (0,61 s) | **30/disp. → 1 disp. (0,00 s)** (hasta ~5,2 c) | 18×2 → 0,11 s | 12/disp. → 3 disp. (0,22 s) |
| Imp 8 c | 6/disp. → 5 disp. (2,43 s) | **18/disp. → 2 disp. (0,30 s)** | 6/disp. → 5 disp. (1,52 s) | 4/disp. → 8 disp. (0,77 s) |
| Imp 12 c | 6/disp. → 5 disp. (2,43 s) | **6/disp. → 5 disp. (1,20 s)** | 6/disp. → 5 disp. (1,52 s) | 4/disp. → 8 disp. (0,77 s) |
| Ojo 8 c | 6 → 1,82 s | **18 → 0,30 s** | 6 → 0,87 s | 4 → 0,44 s |
| Barril 8 c | 6 → 0,61 s | **18 → 0,00 s** | 6 → 0,11 s | 4 → 0,22 s |
| Identidad | Escopeta lenta; cono irregular | Escopeta automática, contundente y predecible; misma firma 5×6 | Escopeta de caza con doble tap; conserva one-shot y ±6° | Literalmente «metralleta»; pierde pegada de escopeta |
| Coste / riesgo | — | Cambios de constantes + bombeo más corto + tests/docs; buff fuerte a media distancia que puede facilitar el juego (compensar con ritmo del muro/enemigos) | Estado de ráfaga en core y render; sigue teniendo la no-monotonía del cono a 8 c; menos «metralleta» | HUD de munición, estado/FFI de recarga, rebalanceo de 38 enemigos y oleadas; mayor riesgo y tiempo |

**Recomendación: A.** Motivos: conserva exactamente el daño máximo (30) y el número de perdigones (5), hace que «centrar» sea la estrategia óptima en casi todo el rango (el centro a 5 c da 30 y a 8 c da 18; 1° desviado a 8 c da 12 pero ya no es mejor que centrar), elimina el salto de 3,8–7 c → 7,5 c (el nuevo umbral de 3 perdigones está en ~10,5 c, no en 7 c) y responde a la queja de «metralleta con disparos múltiples» sin convertirla en un rifle: 3,33 disparos/s con 5 perdigones cada uno es una escopeta automática. El bombeo visual de `WeaponRenderer` debe acortarse para caber en 300 ms (actuales `PUMP_START_MS=140`, `PUMP_DOWN_MS=200`, `PUMP_UP_MS=230` suman 570 ms, `WeaponRenderer.kt:479-483`; propuesta 70/100/120 = 290 ms) y el SFX de disparo (110 ms, `SfxGen.kt:42-48`) se solapa a 300 ms: aceptable como textura de ráfaga, o reducir a ~90 ms.
- **Sensibilidad residual de A (Imp, harness I):** a 5 c — 0°→30 (1 disp., 0,00 s), 1–2°→24 (0,30 s), 2,5–4°→18 (0,30 s), 6°→12 (0,60 s). A 8 c — 0° y 1,5–2,5°→18 (2 disp., 0,30 s); 1° y 3–4°→12 (3 disp., 0,60 s); 6°→6 (5 disp., 1,20 s). Queda discretización (1° rinde menos que 1,5°), pero ningún desvío cuesta más de **1,20 s** frente a los 2,43 s actuales y el centro es siempre el máximo o está empatado. El nuevo acantilado de 3→1 perdigón se desplaza de 7,0–7,5 c a **~10,54 c** (`0,368 / tan 2°`).
- **Munición:** en v0.3 **no** añadir cargador. El flujo de «fuga armada» se beneficia de no gestionar recargas; si el playtest muestra que mantener FIRE todo el rato trivializa el juego, la variante P2 es cargador de 12 cartuchos con recarga automática de 900 ms (el HUD ya tiene un slot `SHELLS` que pasaría a `SHELLS 12` y `RELOAD`). Esto responde a la pregunta de munición sin meter fricción antes de tiempo.
- **No recomendado como base:** B conserva mejor la escopeta clásica, pero la ráfaga de 2 con 650 ms de pausa sigue leyéndose como «escopeta lenta» y mantiene el cono irregular ±6°; C es la interpretación literal del feedback, pero exige rehacer UI/FFI y diluye la identidad de escopeta. Pueden quedar como variantes experimentales P2.

### 5.3 Opciones de muro y ritmo inicial

Recordatorio geométrico: el mapa mide 16 celdas y el muro nace en `WALL_START_X = 0.4`, pegado a la pared oeste. **«Empezar más lejos» no cabe** en el mundo (pondría el muro detrás del muro de ladrillo oeste, invisible e irrelevante); el equivalente limpio es una **gracia temporal** al cargar el sector y una velocidad inicial menor. «Pausarse» de forma permanente o «retroceder más» sin tope rompe la presión; la gracia y el empuje con mínimo negativo son las palancas correctas.

| | Actual v0.2 | **W1. Gracia + muro honesto (recomendada para v0.3)** | W2. Perseguidor (experimento P1) | W3. Elástico (experimento P2) |
|---|---|---|---|---|
| `WALL_START_X` | 0.4 | 0.4 | 0.4 | 0.4 |
| Gracia al cargar sector | 0 ms | **2500 ms** | 3000 ms en S1 / 2500 ms en S2–S5 | como W2 |
| Velocidad base + por sector | 0.65 + 0.08·(s−1) → 0.65–0.97 | **0.55 + 0.10·(s−1) → 0.55–0.95** | 1.25 + 0.12·(s−1) → 1.25–1.73 | como W2 |
| Empuje por baja | 0.75 c | **1.0 c** | 1.25 c | 1.25 c |
| `WALL_MIN_X` | 0.4 (desperdicia empuje inicial) | **−2.0** (el empuje temprano no se pierde; el muro queda oculto tras la pared oeste) | −2.0 | −2.0 |
| Muerte quieto S1 / S5 | 3.00 / 2.01 s | **6.05 / 4.55 s** | 4.56 / 3.63 s (3.0 s gracia S1) | 4.56 / 3.63 s |
| 1 baja en t=0: muerte S1 | 3.00 s (empuje perdido) | **7.86 s** | 5.56 s | 5.56 s |
| 1 baja compra S1 / S5 | 1.15 / 0.77 s | **1.82 / 1.05 s** | 1.00 / 0.72 s | 1.00 / 0.72 s |
| Muro a la salida S1 / S5 | 20.69 / 13.87 s | 26.95 / 16.66 s | 12.76 / 9.77 s | no aplica: el muro se mantiene a ≤4.0 c del jugador mientras avanza |
| Correr 3.55 s/sector | Seguro (muro lejos) | Seguro (muro lejos) | Seguro si no te paras; castiga camping | **Muro a ≤4.0 c mientras corres**; pararte con hueco de 4.0 c: (4.0−0.15)/1.25 = **3.08 s S1** y (4.0−0.15)/1.73 = **2.23 s S5** |
| Qué resuelve | — | Onboarding justo, muro legible y empuje con valor; no convierte el juego en fácil de leer en exceso | Presión real si el jugador se para a combatir; sigue sin atrapar a un runner puro | Perseguidor de verdad: el muro nunca queda «perdido» atrás; riesgo de sentirse goma/l trampa si no se telegrafía |
| Riesgo | 3 s invisibles | Sigue siendo un temporizador anti-camping para runners; el juego puede quedar fácil si no se ajusta el ritmo | Los 3 s de S1 aún son justos; con enemigos que llegan a 4 s puede ser duro | Rubber-banding percibido como injusto; necesita indicador/aviso de «aceleración» |

**Detalle de W1 (recomendada para v0.3):**
- Añadir `WALL_GRACE_MS: u32 = 2500` (o por sector: 2500 global; S1 ya queda en 6,05 s de muerte quieto, suficiente) y un campo `wall_grace_ms` en `GameState` inicializado en `load_sector` (`sectors.rs:156-180`) y descontado en `update_run` (`sectors.rs:216-238`) antes de avanzar `wall_x`; durante la gracia el HUD muestra `FUEGO 2.5 s` con la barra bajando y un aviso visual/audio de «encendido» del muro (aunque esté detrás).
- `WALL_KILL_PUSHBACK = 1.0`, `WALL_MIN_X = -2.0`. El render ya oculta el muro detrás de la pared oeste cuando `x < 0` por z-buffer (`raycast.rs:400-403`), así que el mínimo negativo no produce artefactos; y las bajas tempranas (barril de S1) sí empujan de verdad.
- **S1 re-autorado para onboarding (constantes de plantilla, `sectors.rs:39-56`):** retirar los dos Imps de la fila 2: el `(3.5, 2.5)` flanquea fuera de FOV (−79,7°) y el `(12.5, 2.5)` queda a **−31,0°** con el Jugador en `y=8.5`, también fuera del FOV de ±30°. Colocar en la fila 8 (centro `y=8.5`) un barril en la columna 11 `(11.5, 8.5)` y un Imp en la columna 12 `(12.5, 8.5)`, y un segundo Imp visible en `(12.5, 6.5)` (fila 6, columna 12): la plantilla conserva **2 Imps + 1 barril**. Con la opción A, un disparo recto desde el spawn (`(2.5, 8.5)`, ángulo 0) impacta el barril a 9,0 c con los perdigones −2°, 0° y +2° (18 de daño, muere), el perdigón +2° sigue de largo hasta el Imp de detrás a 10,0 c (6 de daño; el semiancho a 10 c es 2,11° > 2°), y la explosión a 1,0 c le hace 27–28: **27 + 6 = 33 ≥ 30**, dos bajas con un solo disparo. Si el jugador no dispara, el Imp de la fila 8 (10,0 c, ángulo 0°) llega al rango de golpe en `(10 − 0.62)/2.3 = 4,08 s`; el de la fila 6 está a 10,20 c, ángulo −11,3°, y llega en `(10.20 − 0.62)/2.3 = 4,16 s`; ambos visibles en el FOV. El primer contacto hostil pasa de 2,16 s a **4,08 s** y el jugador tiene 6,05 s de reloj de muro. (Con la escopeta actual ±6° la cadena de un disparo a 9–10 c no ocurre: el barril recibe solo el perdigón de 0°, 6 de daño, y necesita un segundo disparo; por eso A y el nuevo S1 van juntos.)
- **No cambiar** `MOVE_SPEED = 3.2` ni `PLAYER_RADIUS = 0.25`: el problema no es la movilidad, es la lectura y la geometría.
- **W2/W3** quedan detrás de constantes/filtro de build y se evalúan tras la primera ronda de playtest: si con W1 los jugadores siguen diciendo que el muro no importa y que pueden correr sin mirar, subir a W2; si el problema es que se acumula demasiada distancia corriendo, evaluar W3. No lanzar W2/W3 junto con el rediseño de onboarding: mezclar ambas variables impide saber qué causó cada mejora.

### 5.4 Impacto esperado de la recomendación (v0.3 P0)

| Métrica | Actual v0.2 | Esperado con P0 (A + W1 + Y=8.5 + S1 + legibilidad) |
|---|---|---|
| Muerte quieto en S1 | 3,01 s | **6,05 s** (2,5 s de gracia + 1,95/0,55) |
| Primer daño recibido quieto en S1 | 2,19 s (Imp fuera de FOV) | **≥4,08 s** (Imp visible en FOV) — no hay flanco invisible |
| Primer contacto visual con el muro | 0 px de frente; 83–85 % crema a ≤4 c | Señal de ETA desde t=0 (HUD/radar/audio) + paleta roja/naranja con crema ≤10–15 %; el muro se ve coherente con «peligro» |
| Atasco S2/S4 en línea recta | x=5,73 / 6,75 → muerte ~10,65 s `BURNED` | **Pasa en 3,54 s/sector** (y=8.5); sin muerte por atasco |
| TTK Imp a 5 c | 0,61 s (2 disparos) | **0,00 s** (1 disparo hasta ~5,2 c) |
| TTK Imp a 8 c | 2,43 s (5 disparos) | **0,30 s** (2 disparos) |
| TTK Ojo a 8 c | 1,82 s (4 disparos) | **0,30 s** (2 disparos) |
| TTK a 12 c (Imp) | 2,43 s | **1,20 s** (5 disparos a 300 ms) |
| DPS máximo teórico | 50 | 100 (techo; el juego puede compensar con más presión de enemigos en S2–S5) |
| Margen por baja (S1/S5) | 1,15 / 0,77 s (0 en el primer segundo S1) | **1,82 / 1,05 s** (sin desperdicio inicial) |
| Sensación de arma | «Lamentable», 1,67 disparos/s, hit marker con 1/5 perdigones | Ráfaga multiperdigón de 3,33 disparos/s, 3 perdigones aciertan hasta 10,5 c, hit marker con conteo |
| Estrategia óptima de supervivencia | Correr sin disparar (D1 10/10, 18 s) | Sigue siendo correr sin disparar **hasta que se valide W2/W3**; con S1 re-autorado y el muro legible, el jugador al menos entiende por qué corre y puede elegir matar por puntos/empuje |

**Advertencia de diseño honesta:** W1 hace el juego **más justo, no más difícil**. Tras el P0, un jugador que mantenga el joystick al frente y no se pare seguirá extrayendo en ~18 s con 88 HP; eso es coherente con «fuga» pero deja el muro como anti-camping. Si el objetivo es que el muro sea una amenaza real durante toda la run, la decisión de diseño pendiente es W2 o W3 (sección 8), no seguir bajando la velocidad del muro.

---

## 6. Cambios priorizados P0 / P1 / P2 (sin implementar)

> Todos los cambios de constantes de core deben reflejarse en los espejos Kotlin (`FIRE_COOLDOWN_MS`, `SHOTGUN_COOLDOWN_MS`, `WALL_TINT_DISTANCE_X100`, `DANGER_DISTANCE_X100`, `WALL_BAR_MAX_DISTANCE_X100`, `COMBO_TIMEOUT_MS`) y en tests de ambos lados. No hay que tocar el juego en esta auditoría.

### P0 — bloqueantes de experiencia para v0.3

| # | Cambio | Archivos / líneas | Constantes / funciones | Criterio de aceptación |
|---|---|---|---|---|
| P0.1 | Corregir eje Y de spawn y salida | `core/src/config.rs:31,34` | `START_Y: 8.0 → 8.5`; `EXIT_Y: 8.0 → 8.5`; actualizar comentarios/spec/README | Test nuevo: avanzar recto desde `(START_X, START_Y)` en S2 y S4 sin input lateral; llega a zona de salida / cambia de sector; harness G: x≥13.8 en ≤3.6 s |
| P0.2 | Re-autorar S1 para onboarding | `core/src/sectors.rs:39-56` (plantilla S1) | Quitar los dos Imps de la fila 2 (ambos fuera de FOV con `y=8.5`); fila 8 con `b` en col 11 e `i` en col 12; `i` extra en fila 6 col 12; sin más cambios de mapa | Test de primer contacto ≥4 s; harness: sin input, primer daño ≥4.0 s; con disparo recto + opción A, 2 bajas en 1 disparo (33 ≥ 30) y `wall_x` de 0.4 a −1.6 (−2.0 c por las dos bajas) |
| P0.3 | Escopeta automática A | `core/src/config.rs:100,106-112`; `core/src/combat.rs:43-91,186-209,239-248,304-305`; `android/.../WeaponRenderer.kt:459,479-483`; `GameSurfaceView.kt:589`; tests Kotlin `WeaponRendererTest`/`HudRendererTest`; README/spec | `SHOTGUN_COOLDOWN_MS: 600 → 300`; `SHOTGUN_PELLET_ANGLES: [-6,-3,0,3,6]° → [-4,-2,0,2,4]°`; `SHOTGUN_PELLET_DAMAGE` 6; `SHOTGUN_RANGE` 14; `SHOTGUN_HIT_RADIUS_SCALE` 1,15; `FIRE_COOLDOWN_MS = 300f`; bombeo 70/100/120 ms; `SHOT_DURATION`/SFX opcional 90 ms | Test de cadencia: con FIRE mantenido 1600 ms → 6 disparos (no 3); TTK Imp a 8 c = 2 disparos (0,30 s); hit marker y estado HUD coherentes; sin auto-fire no presionando sigue sin disparar |
| P0.4 | Muro W1: gracia, velocidad, empuje, mínimo | `core/src/config.rs:39-49`; `core/src/state.rs:37-100`; `core/src/sectors.rs:156-180,216-238,266-276`; `core/src/ffi.rs:84-106` (si se expone gracia/ETA); tests `sectors.rs`/`combat.rs:272-291` | `WALL_GRACE_MS: 2500` (nuevo); `WALL_BASE_SPEED: 0.65 → 0.55`; `WALL_SPEED_PER_SECTOR: 0.08 → 0.10`; `WALL_KILL_PUSHBACK: 0.75 → 1.0`; `WALL_MIN_X: 0.4 → -2.0`; `WALL_START_X=0.4`, `WALL_KILL_MARGIN=0.15`; campo `wall_grace_ms` en `GameState`, cargado en `load_sector` y decrementado en `update_run` | Muerte quieto S1 = 6,05 ±0,05 s; S5 = 4,55 ±0,05 s; baja en t=0 deja `wall_x = -0.6`; test de retroceso actualizado; test de gracia (wall_x no avanza durante 2500 ms) |
| P0.5 | Legibilidad del muro (mundo + HUD + radar + audio/háptico) | `core/src/raycast.rs:39-45,379-425`; `core/src/ffi.rs:84-162`; `android/.../WeaponRenderer.kt:465,523-528`; `HudRenderer.kt:137-140,171-191,294-298,330-333`; `RadarRenderer.kt`; `SfxGen.kt:31-40` (nuevo `fireLoop`/`wallPulse`); `FeedbackDispatcher.kt:32-39`; `GameSound`/`AudioSynth` | Paleta: rojo oscuro/rojo/naranja dominantes (p. ej. pesos de `fire` o paleta `[40,8,8],[130,20,14],[230,60,10],[255,120,20],[255,220,150]` con crema solo en el <10 % superior); HUD `FUEGO %.1f s` con `ETA = (player.x − WALL_KILL_MARGIN − wall_x)/wall_speed` + barra `1 − ETA/6.0`; radar: línea roja en `wall_x` (nuevo blip/kind o campo en `fill_radar`); tinte de bordes basado en ETA (<1,5 s) con alfa 0→90; háptico/audio continuo proporcional a ETA; no pintar `DANGER` rojo permanente en spawn | Captura mirando al oeste a ≤4 c: crema ≤15 % del muro, rojos/naranjas ≥70 %; captura de spawn: señal de ETA visible y coherente (p. ej. `FUEGO 6.0 s`), barra no nace al 47,5 %; radar muestra muro; prueba de audio/háptico en dispositivo |
| P0.6 | Feedback de explosión con LOS y daño | `core/src/entities.rs:265-290`; `core/src/combat.rs:60-90`; `docs/metrics.md`/spec | En `explode_from`: comprobar `cast_ray(&self.map, bx, by, ux, uy).distance >= d − ε` antes de aplicar daño al jugador y a cada entidad; `EV_HIT` + `hit_marker_ms` con contador de perdigones (nuevo campo en `hud_state` o reutilizar bits) | Test: barril + Imp separados por pilar no se dañan; barril e Imp en línea sí; hit marker distingue 1 vs 5 perdigones; 79+ tests verdes |

### P1 — siguiente iteración tras la primera ronda de playtest

| # | Cambio | Archivos / líneas | Constantes / funciones | Criterio de aceptación |
|---|---|---|---|---|
| P1.1 | W2 «perseguidor» como flag/experimento | `config.rs:39-49`; `sectors.rs:216-238`; tests | `WALL_BASE_SPEED=1.25`, `WALL_SPEED_PER_SECTOR=0.12`, `WALL_GRACE_MS_S1=3000`, `WALL_GRACE_MS_OTHER=2500`, `WALL_KILL_PUSHBACK=1.25`, `WALL_MIN_X=-2.0` | Playtest A/B contra W1: mediana de muertes por sector, % de runs con ≥1 baja, sensación «el muro importa» sin aumentar muertes en S1 >40 % |
| P1.2 | W3 «elástico» si W2 sigue sin presionar a los runners | `sectors.rs:216-238`; nuevo `WALL_MAX_GAP = 4.0`; HUD/aviso de «muro acelerando» | Sobre la base de W2 (1.25→1.73, gracia S1 3.0 s / resto 2.5 s, empuje 1.25): tras avanzar el muro, si `player.x - wall_x > WALL_MAX_GAP`, acercar `wall_x` a `player.x - WALL_MAX_GAP` solo cuando el jugador avanza y el empuje reciente no esté activo; telegrafiar con audio/brillo | Bots: correr sin parar sigue extrayendo con ≤1 golpe; pararse con hueco de 4.0 c deja ≤3.1 s antes de quemarse (S1 3.08 s, S5 2.23 s); jugadores no lo describen como «trampa» en entrevista |
| P1.3 | Onboarding sin tutorial modal y objetivo claro | `HudRenderer.kt` (banner de S1, textos), `GameSurfaceView` (primer input), `sectors.rs` (salida), `RadarRenderer.kt` | En S1, banner diegético de 1,2 s: «CORRE → LLEGA A LA SALIDA» / «El fuego viene de atrás» con icono de flecha; resaltar la compuerta/rombos de salida; mostrar estado del joystick/FIRE solo hasta el primer uso; HUD en español o iconos | ≥8/10 hacen primer input en <1,5 s; ≥7/10 explican objetivo «llegar a la puerta verde» tras 1 run; sin texto que tape la acción |
| P1.4 | Alinear puntuación/rango con «fuga armada» | `sectors.rs:266-276`, `HudRenderer.kt:311-318`, `config.rs:128-137` | Tope de multiplicador de combo (p. ej. `combo.min(10)`) o redefinir rango con pesos tiempo/bajas; mantener bonus de tiempo; medir D1 vs D3 | Con D1 (correr) y D3 (combatir) los rangos son alcanzables por ambas vías; ningún bot trivializa S con 5 bajas; decisiones de umbral validadas con usuario |
| P1.5 | Telemetría local de run (sin red) | `android/.../GameSurfaceView.kt`, `GameBridge.kt` o nuevo `RunLogger.kt`; usa `nativeState`/`nativeDrainEvents` | Log local (logcat/archivo debug) a 10–20 Hz de los 18 ints + códigos `EV_*` (1–8) con timestamp; derivar: t_primer_input, t_primer_daño, t_muerte, t_sector, causa, min_wall_dist, disparos/bajas, tiempo con FIRE mantenido, tiempo quieto | Un archivo por run en debug; sin permisos de red; métricas del plan de playtest calculables offline; no afecta fps (medido <0,5 ms/frame en debug) |
| P1.6 | Pulir feedback de arma/impacto | `combat.rs:60-90`; `WeaponRenderer.kt`; `SfxGen.kt:42-56`; `FeedbackDispatcher.kt:32-39` | Hit marker con tamaño/color según perdigones (1 vs ≥3); sonido de impacto distinto para barril/Imp/Ojo; háptico de disparo 8 ms y de impacto 15 ms; fogonazo 70 ms compatible con 300 ms | Test perceptivo en playtest: ≥7/10 describen el arma como «rápida/contundente»; no se confunde impacto parcial con muerte |
| P1.7 | Revisar S2–S5 con S1 enseñado | `core/src/sectors.rs` (plantillas), tests BFS | No tocar bloques; opcional: mover un Ojo/Imp de S2 para que el primer encuentro de S2 sea frontal y no una emboscada; mantener 38 bajas totales o ajustar | Tiempo de paso por sector de bot D3 baja de 50,4 s a ~38–44 s; ninguna muerte de bot en x≈5.7/6.7; % de muertes en S2 <25 % en playtest |

### P2 — exploraciones y deuda

| # | Cambio | Archivos / líneas | Constantes / funciones | Criterio |
|---|---|---|---|---|
| P2.1 | Variantes de arma B/C y munición | `config.rs:97-114`; `combat.rs`; `WeaponRenderer.kt`; `HudRenderer.kt`; `ffi.rs` | B: ráfaga 2 (110 ms) + 650 ms; C: 3×4, 110 ms, cargador 24/recarga 1100 ms; A con cargador 12/recarga 900 ms | Solo si el playtest muestra que A sin munición trivializa el combate; comparar en build A/B |
| P2.2 | Escalado de dificultad y oleadas | `sectors.rs` plantillas, `config.rs` enemigos | Más Ojos/Imps en S3–S5 o tiempos de aparición; no tocar S1 | Curva de muertes por sector sin picos injustos; telemetría de causa |
| P2.3 | Cambios de contrato FFI/HUD | `ffi.rs:29,84-106`; `GameBridge.kt`; `HudRenderer.kt`; tests Kotlin (39) | Añadir `WALL_ETA_MS`/`WALL_GRACE_MS`/`PELLETS_HIT` → `STATE_LEN` 18→21 (o reempaquetar); actualizar `HudRendererTest` | Todos los tests Rust/Kotlin verdes; sin alocar en el bucle; versión de contrato documentada |
| P2.4 | Explosión/LOS y consistencia de daño | `entities.rs:265-290`; tests | Ya en P0.6; P2 = revisar si la explosión debe empujar también a Imps (knockback) o solo dañar | Decisión de diseño confirmada; sin cadenas rotas |

---

## 7. Plan de playtest

### 7.1 Hipótesis a validar

- **H1 (onboarding):** con P0, un jugador nuevo sobrevive **≥15 s en su primera run sin leer instrucciones** y hace su primer input en <1,5 s; la primera muerte (si ocurre) es comprensible para él.
- **H2 (legibilidad del muro):** tras **≤2 muertes**, el jugador identifica el muro como «un fuego/pared que viene de atrás y me empuja el reloj», no como «una pared amarilla que me sigue» sin entender qué es; sabe que las bajas lo hacen retroceder.
- **H3 (arma):** el disparo sostenido se percibe como **ráfaga multiperdigón** (≥7/10 lo describen como «rápida» o «escopeta automática»), y a ≤8 c una baja típica cuesta ≤2 disparos; nadie describe el arma como «lenta» o «que no hace daño» sin poder señalar el motivo.
- **H4 (bucle):** los jugadores alternan correr y disparar; ni todos ignoran el combate ni todos se quedan parados; el tiempo de run mediano está entre **30 y 60 s**; las muertes no se concentran >70 % en S1–S2.
- **H5 (geometría):** desaparecen las muertes por atasco en S2/S4 (x≈5,7 / 6,7); el bot/observador ve paso fluido por el pasillo central.

### 7.2 Métricas de éxito (criterios de «listo»)

| Métrica | Cómo se mide | Criterio de éxito |
|---|---|---|
| Supervivencia primera run (sin leer nada) | Telemetría local: `t_muerte − t_inicio` de la primera run; observación | Mediana **≥15 s**; ≥8/10 hacen primer input en <1,5 s |
| Comprensión del muro | Entrevista tras la 2.ª muerte: «¿Qué crees que era lo que te mató? ¿Qué lo hace retroceder?» | **≤2 muertes** para entenderlo; ≥8/10 lo nombran como fuego/muro que viene de atrás y mencionan que las bajas lo empujan |
| Atascos S2/S4 | Telemetría: muertes con `x ∈ [5.4, 6.0] ∪ [6.4, 7.0]` y movimiento casi nulo en S2/S4 | **<10 % de las muertes**; ningún jugador lo describe como «me quedé pegado» sin entender |
| Sensación del arma | Entrevista + telemetría: disparos por baja a ≤8 c, tiempo con FIRE mantenido, TTK simulado | ≥7/10 lo describen como rápido/automático; disparos/baja mediana **≤2,5** a ≤8 c; ninguna queja de «lamentable» sin causa concreta |
| Bucle y rejugabilidad | Entrevista: «¿Qué harías distinto en la próxima?»; telemetría: % runs con ≥5 bajas, tiempo de run | ≥6/10 quieren jugar otra run inmediatamente; ≥50 % de runs con ≥5 bajas; mediana 30–60 s; causa de muerte repartida (ninguna causa >70 %) |
| S1 superado | Telemetría: `sector ≥2` en ≤8 s | ≥7/10 pasan de S1 en ≤2 intentos |
| Estabilidad | Tests + observación en dispositivo | 79+ tests Rust y 39+ Kotlin verdes; sin crashes; 60 fps estables (`docs/metrics.md:37-41`) |

### 7.3 Protocolo de observación

- **Muestra:** 8–10 personas: 3 novatos sin experiencia en FPS móvil, 3 casuales, 2–3 expertos. Sesiones individuales de 15–20 min.
- **Material:** build v0.2 actual y build v0.3 P0 (A + W1 + Y=8.5 + S1 + legibilidad), instaladas en el mismo dispositivo; orden contrabalanceado (mitad empieza por v0.2, mitad por v0.3) para reducir sesgo de aprendizaje; 5 min de juego o 3 runs por build.
- **Consigna:** «Juega como lo harías en casa; piensa en voz alta si te apetece; no hay forma incorrecta de jugar». El facilitador **no da instrucciones** ni explica controles; si el jugador pregunta, responde «lo que tú veas».
- **Observación:** grabar pantalla + toques (scrcpy o captura del dispositivo), cronómetro marcando: primer input, primer daño, primera muerte, primera vez que mira atrás, primera vez que dispara, primera vez que muere por fuego. Anotar frases literales sobre el muro/arma/objetivo.
- **Entrevista post-run (5 preguntas):** (1) ¿Qué intentabas hacer? (2) ¿Qué crees que te mató? (3) ¿Qué era lo amarillo/fuego de detrás? (4) ¿Cómo se sintió disparar? (5) ¿Qué cambiarías o harías distinto?
- **Cierre:** contraste con las métricas de telemetría; identificar si algún fallo es de percepción (H2/H3) o de balance (H4).

### 7.4 Métricas con la telemetría existente (sin backend)

No hay backend de analítica; se puede instrumentar en local sin tocar la red:
- **Fuente:** `hud_state` de 18 ints (`ffi.rs:84-106`) + `drain_events` con códigos `EV_SHOT=1`, `EV_HIT=2`, `EV_EXPLOSION=3`, `EV_HURT=4`, `EV_PICKUP=5`, `EV_SECTOR_CLEAR=6`, `EV_GAME_OVER=7`, `EV_EXTRACT=8` (`config.rs:176-183`), más el radar `[px,py,angle]` (`ffi.rs:120-162`) para reconstruir trayectoria a 10 Hz.
- **Derivados por run:** `t_first_input` (primer estado con `|move|>0.1` o `fire=true`), `t_first_damage` (primer `EV_HURT` con hp<100 que no sea muro), `t_burn` (game_over + death_cause=2), `t_killed` (death_cause=1), tiempos de entrada a sector (`sector` cambia), `sector_final`, `min_wall_dist_x100` (mínimo de `state[14]`), `shots` (`EV_SHOT`), `hits` (`EV_HIT`), `explosions` (`EV_EXPLOSION`), `kills` (`state[7]`), `score`, `time_fire_held` (frames con `fire`), `time_idle` (frames con `|move|<0.05`), `cause`.
- **Salida:** archivo JSON/CSV local por run (solo builds debug), p. ej. en `adb logcat -s OutrunRun` o en almacenamiento de la app; un script de escritorio agrega medianas y percentiles. Nada de datos personales ni de red.
- **Limitación conocida:** el core no expone `fire_pressed` ni la posición del joystick en `hud_state`; para `time_fire_held`/`time_idle` se puede registrar en `GameSurfaceView` el snapshot de `InputState` junto al `hud_state` en la misma muestra (sin cambiar el contrato FFI), o añadirlo en P2.3.

---

## 8. Riesgos y decisiones que requieren confirmación del usuario

1. **Fantasía del juego (decisión bloqueante):**
   - **A) Fuga pura:** correr es ganar; el muro es solo un reloj anti-camping y la puntuación premia tiempo/supervivencia (las bajas son opcionales).
   - **B) Fuga armada (recomendada):** correr es el verbo, disparar en movimiento es la decisión; las bajas empujan el muro lo suficiente para compensar ~1 s de puntería y la puntuación premia ambas.
   - **C) Supervivencia:** el muro es una amenaza constante que obliga a matar para retroceder; run más corta y tensa.
   El P0 propuesto sirve a A y B; C exige W2/W3 y probablemente rebalancear enemigos/velocidad del jugador. **Confirmar cuál es la promesa oficial antes de tocar la economía del muro y del rango.**
2. **Alcance del muro en v0.3:** W1 (gracia 2,5 s, 0,55→0,95, empuje 1,0, mínimo −2,0) es segura y arregla la lectura, pero **no hace el muro más amenazante para quien corre**. Si el usuario espera que el muro «persiga de verdad», hay que aprobar W2 (1,25→1,73, empuje 1,25) o W3 (elástico, tope 4,0 c) como experimento P1/P2, aceptando el riesgo de dificultad y de sentirse como «goma». No se recomienda introducir W2/W3 a la vez que el onboarding.
3. **Arma:** confirmar A (5×6, ±4°, 300 ms, sin munición) frente a B (ráfaga de 2) o C (metralleta 3×4 con cargador). A es un buff notable a media distancia (TTK 8 c de 2,43 s a 0,30 s); si el juego queda demasiado fácil en S3–S5, la palanca preferida es **presión del muro/enemigos o munición P2**, no volver a un cono irregular. Confirmar también si se acepta actualizar README/spec: «disparo sostenido con bombeo» en lugar de «sin auto-fire».
4. **Cambios de contrato FFI/HUD:** mostrar ETA del muro y/o gracia requieren ampliar `STATE_LEN` (18→19/20/21) o reempaquetar `hud_state`; afecta `GameBridge.kt`, `HudRendererTest` (39 tests Kotlin) y la documentación de `ffi.rs`. Confirmar presupuesto/ventana para tocar ambos lados.
5. **Re-autorado de S1 y cambio de Y:** cambia plantillas y capturas/landing/spec (la spec dice `(2.5, 8.0)` y `EXIT_Y=8.0`). Confirmar que se permite actualizar spec/README y volver a generar capturas. No cambia el tamaño del mapa ni claves de guardado.
6. **Explosión con línea de visión (P0.6):** hoy un barril puede matar a través de paredes (`entities.rs:265-290`). Añadir LOS es más justo pero elimina cadenas «a través de pilar» que quizá el jugador disfrute; confirmar si se quiere LOS estricta o solo para el jugador.
7. **Puntuación y rango:** si se limita el combo (p. ej. tope ×10) o se cambian umbrales S/A/B/C, cambian récords locales existentes y la sensación de progresión. Confirmar si se acepta resetear/versionar `best_score` o mantener compatibilidad.
8. **Validación humana:** este informe no sustituye el playtest en dispositivo (el propio `docs/metrics.md:79-83` ya marca audio/háptico y run humana como pendientes). Cualquier cambio P0/P1 debe pasar por la ronda de playtest de la sección 7 y por `cargo test` + Gradle tests/lint antes de considerarse cerrado.
9. **Riesgo de sobre-corrección:** bajar demasiado la dificultad (W1 + arma A + S1 más fácil) puede hacer que la primera run sea trivial y aburrida; el criterio de «listo» exige que los jugadores sigan queriendo rejugar y que el muro/combate sigan siendo una decisión. Si en playtest la supervivencia mediana se dispara por encima de 60 s y las bajas son casi nulas, la siguiente palanca es W2/W3 o munición P2, no revertir la legibilidad.

---

### Anexo — Reproducibilidad del harness (fuera del repo)

- Ruta temporal: `C:\Users\pc\AppData\Local\Temp\opencode\outrun-audit\` (`Cargo.toml` con dependencia path a `core`, `src/main.rs`).
- Secciones del harness: **A** TTK estático y sensibilidad angular; **B** primeros 3 s y perfiles de retardo de FIRE; **C** paso recto por sector y atasco S2; **D** bots D1–D5; **E** empuje del muro según momento de la baja; **F** píxeles y paleta del muro; **G** fix `y=8.5` en S2/S4; **H** cadena barril+Imp; **I** modelo geométrico de armas A/B/C/actual; **J** fórmulas de muro actual/W1/W2/W3.
- Salida completa: `output3.txt` (A–F) y `output4.txt` (A–J) en la misma carpeta temporal. El repositorio del juego no fue modificado por esta auditoría salvo este informe.

### Anexo de métodos externos

- [`2026-12-31-anexo-awesome-gamedev-skills.md`](2026-12-31-anexo-awesome-gamedev-skills.md): evaluación de `awesome-gamedev-agent-skills` y traducción de sus técnicas (cadencia sin deriva, TTK como test, telegrafía, deadzone/buffer táctil, shake por trauma, accesibilidad, audio, presupuesto de frames) a criterios verificables de v0.3.
