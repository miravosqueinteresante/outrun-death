# Diseño v0.2 — «Fuga con muro de muerte» (A→B, disparo manual, arte profesional)

- **Fecha:** 2026-12-30
- **Estado:** aprobado en conversación (opciones recomendadas); revisado con builder check.
- **Reemplaza:** bucle de arena única con auto-fire y dash de v0.1.0 (spec MVP `docs/specs/2026-12-30-outrun-death-mvp.md`).

## 1. Intención y por qué

Auditoría de v0.1.0 (game-design-core, character-design, pixel-art):

- La arena 16×16 simétrica con spawns en 360° convierte el juego en una torreta: el único verbo espacial es girar hasta que algo cruce la mira. No hay destino ni avance; todas las zonas son iguales.
- El auto-fire elimina el verbo del género: el bucle *apuntar → disparar → matar → avanzar* queda en *mirar y andar*.
- El dash (130 ms, cd 900 ms, sin invulnerabilidad, sin amenaza que esquivar) no aporta decisiones; contradice «quedarse quieto = morir».
- Sprites 8×8 de bloques planos sin silueta propia ni animación; a 0,6 celdas un texel ocupa ~200 px. Arma = ~12 rects sin perspectiva, sin manos ni bombeo.

**Idea rectora:** *«Corre hacia la extracción; la sangre compra distancia.»* El jugador avanza de A (entrada) a B (compuerta de extracción) mientras un muro de fuego avanza detrás; cada baja lo empuja hacia atrás. Quedarse a matar da combo, orbes y tiempo; correr da seguridad pero peor puntuación.

## 2. Objetivos / No-objetivos / Anti-objetivos

**Objetivos**
- Run con principio y final claros: 5 sectores lineales A→B, extracción final en 45–90 s.
- Disparo manual con botón (sustituye al dash), apuntado con swipe, retícula y escopeta con perdigones.
- Muro de muerte visible, legible y justo; los kills lo empujan (sangre = combo = supervivencia).
- Salto visual profesional: sprites 24×24 animados con contorno y paleta limitada, texturas procedurales 32×32, muro de fuego animado, escopeta 2D con perspectiva/manos/bombeo/fogonazo/humo, HUD y pantallas de fin rediseñadas.
- Mantener APK < 5 MB, 60 fps, offline, determinismo y tests.

**No-objetivos**
- Multijugador, online, cuentas, anuncios, compras.
- Mapas procedurales aleatorios (los 5 sectores son plantillas autoradas; el determinismo viene de la plantilla + semilla para partículas).
- Selector de dificultad, tienda, progresión permanente más allá de mejor puntuación local.
- Nuevos enemigos o armas.

**Anti-objetivos (fallo aunque funcione)**
- Volver al auto-fire o a una arena sin destino.
- Un botón cuya acción no cambie ninguna decisión (como el dash).
- Sprites de bloques planos sin silueta ni animación.
- Romper el presupuesto de 16,6 ms o superar 5 MB.

## 3. Restricciones

- Stack actual: núcleo Rust (`core/`, `cdylib`) + shell Kotlin/Canvas con `lockHardwareCanvas` (`android/`); JNI mínima; `minSdk 26`, `targetSdk 36`, `compileSdk 37.1`; ABIs `arm64-v8a` + `armeabi-v7a`; sin permisos de red; solo `VIBRATE`; sin archivos de audio; sin librerías nuevas.
- Render: framebuffer RGBA 320×180 en Rust; HUD/arma/radar en Canvas; sin asignaciones por frame en régimen estable.
- Núcleo determinista (misma semilla + inputs ⇒ mismo estado); tests `cargo test` y JUnit; `cargo clippy -D warnings` y `lintDebug` limpios.
- Distribución actual: landing GitHub Pages + release GitHub Actions con asset `outrun-death.apk`.

## 4. Enfoques considerados (estructura A→B)

- **A · Asalto por sectores:** la compuerta se abre al limpiar la sala. Clásico; riesgo de «buscar al último enemigo».
- **B · Fuga con muro de muerte y extracción (elegido):** la salida está abierta; un muro de fuego avanza detrás y cada baja lo empuja. Decisión constante entre luchar por combo/orbes/tiempo y correr. Encaja con el nombre y con «Sangre = Combo».
- **C · Avance infinito:** sectores sin fin; sin clímax de run. Descartado para v0.2 (se puede añadir como modo después).

**Sub-decisión (B):** run finita de **5 sectores** con pantalla de **EXTRACCIÓN** (recomendado, 45–90 s, «una más») y rango/puntuación; en vez de B infinito hasta morir.

## 5. Diseño detallado

### 5.1 Bucle de juego

- **Micro (segundos):** avanzar, girar con el pulgar derecho, mantener FIRE para descargar la escopeta (5 perdigones en cono), hacer strafe con el joystick; Imps cargan, Ojos disparan proyectiles lentos, Barriles detonan en cadena.
- **Meso (45–90 s):** recorrer 5 sectores antes de que el muro de fuego te alcance. Llegar a la compuerta de la celda (14,8) cierra el sector y abre el siguiente. Tras el 5.º: EXTRACCIÓN (victoria) o GAME OVER (muerte por daño o por el muro); toque para reiniciar.
- **Macro:** mejor puntuación local guardada (`SharedPreferences`), rango S/A/B/C, décimo de segundo en pantalla final.

### 5.2 Sectores (mapa y plantillas)

- Cada sector es un mapa **16×16** autorado (no aleatorio) con entrada al oeste en `(2.5, 8.0)` mirando al este y compuerta de salida en la pared este, celda `(15, 8)` (zona de salida `(14.5, 8.0)` radio 0,65). La entrada en `2.5` deja ~3 s de margen antes de que el muro alcance al jugador si se queda quieto.
- **Tiles tipados** (`core/src/map.rs`, `TILE_*` en `config.rs`): `TILE_PANEL=1` (panel metálico), `TILE_BRICK=2` (ladrillo carmesí), `TILE_HAZARD=3` (pilar de peligro con franjas), `TILE_GATE=4` (compuerta de extracción). Las plantillas se escriben como filas de caracteres (`from_rows`): `#` panel, `%` ladrillo, `=` pilar de peligro, `E` compuerta; cualquier otro carácter es piso. Cualquier tile ≠ piso bloquea movimiento y DDA.
- **Plantillas (5, únicas):** S1 «ENTRY HALL», S2 «CROSSFIRE», S3 «PILLARS», S4 «GAUNTLET», S5 «LAST GATE». Cada plantilla declara sus enemigos en las propias filas (`i` Imp, `o` Ojo, `b` Barril) → encuentros autorados y deterministas. Todas deben tener camino transitable de entrada a salida (test BFS), borde amurallado y compuerta en `(15,8)`.
- **Transición:** al entrar en la zona de salida (distancia < 0,65 a `(14.5, 8.0)`) se marca el sector como superado: +500 puntos, evento `EV_SECTOR_CLEAR`, destello/banner, se carga la plantilla siguiente, se limpian entidades/proyectiles/partículas, el jugador vuelve a `(1.5, 8.0)` y el muro se recoloca. Tras el 5.º: estado `Extracted` (victoria), bonus +1000 + `max(0, 90 - s) * 15`.
- Se elimina el spawner aleatorio de oleadas (`waves.rs` se sustituye por `sectors.rs`).

### 5.3 Muro de muerte

- Plano vertical en `x = wall_x` que cubre todo el ancho del mapa (visible como cortina de fuego). Estado: `wall_x ∈ [0, …]`.
- Al empezar cada sector: `wall_x = 0.4` (el jugador está en `2.5`; el plano emerge de la pared oeste y el margen inicial es de 2,1 celdas). Avanza con velocidad `0.65 + 0.08 * (sector - 1)` celdas/s (S1 0,65 → S5 0,97). La fórmula es la autoridad de ritmo: un jugador quieto muere quemado en ~3,0 s en S1; sin bajas el muro llega a la zona de salida (`wall_x = 13.85`) en ~20,7 s (S1) y ~13,9 s (S5); una run típica de 5 sectores con combate queda en 45–90 s.
- **Empuje por baja (retroceso):** cada baja **resta** `0.75` celdas a `wall_x` (`wall_x = max(0.4, wall_x - 0.75)`): la sangre compra distancia. Se aplica al morir la entidad (incluidas bajas en cadena). El muro nunca retrocede más allá de `0.4`.
- **Alcance:** el muro mata si `wall_x ≥ player.x - 0.15` (muerte por fuego → `GameOver`, evento `EV_HURT` + `EV_GAME_OVER`). Las entidades con `x < wall_x` se eliminan sin puntuar; los proyectiles que lo cruzan se eliminan.
- **Render:** por cada columna, intersección del rayo con el plano `x = wall_x`; si está delante y antes que la pared (z-buffer), se pinta una columna completa de anchura 1 px con paleta de fuego animada (ruido determinista con `tick` + coordenada `y` del impacto, gradiente rojo→naranja→amarillo, borde superior brillante, chispas/brasas con partículas). Si el plano está detrás del jugador o el rayo no lo corta, no se pinta. Al acercarse (< 4 celdas) se intensifica el brillo.
- **HUD:** indicador `DEATH` con distancia (`player.x - wall_x` en metros/celdas) y barra roja; tinte rojo en bordes (reutiliza el flash de daño) cuando la distancia < 2,5 celdas.

### 5.4 Controles y combate

- **Joystick** flotante mitad izquierda (movimiento + strafe): igual que v0.1.
- **Swipe** mitad derecha (giro horizontal en radianes): igual.
- **Botón FIRE** circular abajo a la derecha (sustituye al DASH): pulsar y mantener dispara; soltar deja de disparar. Sin auto-fire: si no se pulsa, no se dispara.
- **Fire-and-drag:** el mismo puntero que mantiene FIRE también gira la cámara al arrastrar horizontalmente (se registra su `lastX` al pulsar y cada movimiento suma `addTurn(dx * sensibilidad)`), de modo que con dos pulgares se puede apuntar y disparar a la vez; un tercer dedo o un swipe en la mitad derecha siguen girando sin disparar. Los botones/gestos usan punteros independientes por id.
- **Escopeta (hitscan):** 5 perdigones con desviación `[-6°, -3°, 0°, +3°, +6°]`, daño 6 por perdigón (30 máx.), alcance 14 celdas, radio de impacto `entity.radius * 1.15`; cada perdigón golpea a la entidad más cercana de su rayo antes de una pared. Cadencia/bombeo: cooldown 600 ms (no se dispara hasta que termina). `EV_SHOT` al disparar; `EV_HIT` + hit marker si ≥1 perdigón impacta (chispas de sangre/impacto en cada entidad golpeada).
- **Retícula** central siempre visible (4 ticks + punto) y hit marker al impactar.
- **Sin dash:** se elimina la mecánica, el input, el cooldown y el botón. `InputFrame { move_x, move_y, turn, fire }`.
- Al morir o extraer, el mundo se congela y cualquier toque reinicia.

### 5.5 Enemigos (stats base se mantienen salvo lo indicado)

| Entidad | HP | Radio | Comportamiento | Daño |
|---|---|---:|---|---|
| Imp | 30 | 0.32 | Persigue en línea recta a 2,3 celdas/s; golpea al contacto (rango 0,62) con cd 700 ms | 12 |
| Ojo/Torreta | 20 | 0.34 | Estático; dispara proyectil (2,2 celdas/s) cada 2,2 s si hay LOS; reintento 250 ms | 8 |
| Barril | 10 | 0.32 | Estático; al morir explota: radio 2,5, daño 45 con caída lineal, en cadena; empuja el muro por cada barril detonado | — |

- Los Ojos se colocan en plantillas con línea de visión a pasillos; los Barriles cerca de grupos de Imps para invitar a la cadena.
- Al morir una entidad: chispas del color de su especie (sangre roja, chispa metálica, fuego), orbe y empuje del muro.

### 5.6 Combo, orbes, puntuación y rango

- **Combo:** +1 por baja, ventana 3 s (barra); reinicia a 0 al agotarse. Multiplicador visible `xN` (mín. x1).
- **Score:** `base(kind) * combo_actual` con Imp 100, Ojo 150, Barril 75; +500 por sector superado; +1000 extracción + bonus de tiempo en décimas: `max(0, 900 - elapsed_ds) * 3 / 2` (equivale a 15 puntos por segundo restante hasta 90 s, redondeo entero hacia abajo).
- **Orbes:** +8 HP al recogerlos (máx. 100), como hasta ahora.
- **Rango (sobre puntuación final):** D < 2000, C < 3500, B < 5500, A < 8000, S ≥ 8000 (ajustable en `config.rs`).
- **Mejor puntuación:** se guarda en Android (`SharedPreferences`, clave `best_score`); la pantalla final muestra `BEST` y `NEW BEST` si se supera.

### 5.7 Fin de run

- **EXTRACCIÓN (victoria):** overlay oscuro con `EXTRACTION` en verde/ámbar, `SECTOR 5/5`, `SCORE`, `TIME`, `KILLS`, `RANK` y `BEST`; `TAP TO RESTART`.
- **GAME OVER (derrota):** overlay con `GAME OVER` en rojo, causa visible (`BURNED` si fue el muro / `KILLED` si fue daño, leída de `state[17]`), `SECTOR n/5`, `SCORE`, `RANK`, `BEST`; `TAP TO RESTART`. El tiempo se muestra en décimas (`MM:SS.d`) a partir de `elapsed_ds`.
- Reinicio: cualquier toque → nueva sesión en el siguiente frame (~16 ms), semilla nueva.

### 5.8 Arte y presentación

**Paleta global (≈24 colores):** fondo `#0a0a0e`, contorno `#120c10`, metal oscuro `#1e1e28`, metal `#3a3a4a`, metal claro `#7a7a94`, ladrillo oscuro `#3a0f12`, ladrillo `#7a1d1d`, rojo `#d9342f`, rojo vivo `#ff5a45`, naranja `#ff6d00`, ámbar `#ffb020`, amarillo `#ffe066`, hueso `#e8d6b0`, crema `#f4e6c8`, verde extracción `#2dff8a`, verde oscuro `#0f5c3a`, marrón `#8a4f26`, marrón oscuro `#5c2f14`, acero claro `#c9c9d6`, blanco `#ffffff`, marfil sombra `#c9b48a`, púrpura grisáceo `#5a5560`, púrpura claro `#8a8494`, fuego profundo `#5a0f0c`.

**Sprites de entidades (pixel art 24×24, contorno oscuro, sin antialiasing):**
- *Imp* (3 frames: trote A/B + ataque): demonio encorvado; cuernos de hueso curvados, antebrazos/garras grandes, torso rojo con sombra y luz superior, ojos rasgados amarillos incandescentes, patas cortas. Silueta: cuernos + joroba + garras.
- *Ojo* (2 frames: abierto / carga): globo ocular flotante con párpado blindado púrpura, esclerótica crema con sombra, iris ámbar con anillo brillante y pupila negra; en «carga» el iris brilla más y la pupila se dilata. Silueta: esfera + párpado superior.
- *Barril* (2 frames: reposo / pulso): bidón industrial naranja con bandas de peligro amarillo/negro, aros metálicos, válvula superior con brillo; el pulso ilumina la válvula y las bandas.
- *Proyectil* (8×8, 2 frames): orbe de plasma ámbar con núcleo blanco y halo naranja.
- *Orbe* (12×12, 2 frames): núcleo verde con anillo giratorio y destello.
- *Partículas* (2×2): chispas por especie: sangre roja, chispa amarilla, brasa naranja, plasma ámbar.
- Animación determinista por `anim_ms`/`tick`; sin estado extra. Los sprites se dibujan con el z-buffer y la niebla actuales, con runs por texel.

**Escena:**
- Paredes con **texturas procedurales 32×32** (tabla de paleta): `panel` (placas metálicas con remaches y franja de peligro), `brick` (ladrillo carmesí con mortero oscuro y desgaste), `hazard` (franjas diagonales naranja/negro para pilares), `gate` (compuerta con chevrones y marco verde/ámbar luminoso). Sombreado por cara (X/Y) + niebla por distancia, como ahora.
- Fondo por filas: techo con gradiente casi negro (`#000`→`#0e0e16`) y suelo con gradiente (`#18181f`→`#2c2c36`) hacia el horizonte; se rellena por filas (más rápido que por columna) y las paredes se pintan encima.
- **Muro de muerte:** cortina de fuego de 1 px por columna con paleta animada (`fuego profundo`→`rojo`→`naranja`→`amarillo`), borde superior irregular, parpadeo determinista y brasas.

**Arma (viewmodel 2D en Kotlin/Canvas, pre-renderizado por frames en Bitmaps):**
- Escopeta de corredera en perspectiva: cañones dobles que convergen hacia el centro, punto de mira, recámara metálica con remaches y desgaste, bomba de madera con estrías y grano, manos con guantes oscuros (izquierda sobre la bomba, derecha en la empuñadura).
- Animación: balanceo idle sutil, retroceso al disparar (0-170 ms), **bombeo** de la corredera (la bomba baja y sube durante los 600 ms de cooldown), fogonazo en capas (estrella ámbar + núcleo blanco + destello), humo que se disipa (2-3 puffs) y casquillo opcional. Todo con bitmaps cacheados; el fogonazo/humo se dibujan solo en su ventana.
- Sustituye al arma de rects planos de v0.1.

**HUD y controles (Canvas):**
- Superior izquierda: `SECTOR 2/5` + debajo `DEATH 8.4 m` con barra roja (llena = muro encima).
- Superior centro: `COMBO xN` + barra de 3 s. Superior derecha: `SCORE 000000`.
- Inferior izquierda: `HP 100%` + `AUTO-FIRE` se sustituye por estado `SHELLS`/`READY`/`PUMPING` (según cooldown).
- Radar circular: jugador verde, enemigos rojos, barriles naranjas, orbes verdes y **salida** como rombo verde/ámbar (fijado al borde si está fuera de alcance).
- Centro: retícula. Abajo derecha: botón `FIRE` (mismo tamaño/posición que el antiguo DASH) con estado pulsado y anillo de bombeo durante el cooldown.
- Pantallas finales rediseñadas (extracción / game over).

**Audio y hápticos:**
- SFX existentes se mantienen (shot, hit, explosion, hurt, pickup, wave→sector clear, game over) + `extract` (fanfarria ascendente). Se elimina el sonido de dash.
- Hápticos: disparo 10 ms, explosión 24 ms, daño 30 ms, game over 60 ms, extracción 40 ms; sin dash.

### 5.9 Puente FFI (JNI) — contrato v0.2

- `nativeInit(seed)`, `nativeShutdown()`, `nativeRender()`, `nativeFrameBuffer()`: iguales.
- `nativeUpdate(moveX: Float, moveY: Float, turn: Float, fire: Boolean, dtMs: Int)`: `dash` → `fire`.
- `nativeState(IntArray)` — **18 ints**: `[sector, combo, combo_timer_ms, score, hp, fire_cooldown_ms, game_over, kills, enemies_alive, flash_ms, recoil_ms, hit_marker_ms, hurt_flash_ms, extracted, wall_dist_x100, exit_dist_x100, elapsed_ds, death_cause]`. `elapsed_ds` = décimas de segundo de la run (entero); `death_cause`: 0 = ninguno, 1 = `KILLED` (daño), 2 = `BURNED` (muro). `wall_dist_x100` y `exit_dist_x100` son distancias en centésimas de celda (enteros ≥ 0).
- `nativeDrainEvents(IntArray): Int` — códigos: `EV_SHOT=1, EV_HIT=2, EV_EXPLOSION=3, EV_HURT=4, EV_PICKUP=5, EV_SECTOR_CLEAR=6, EV_GAME_OVER=7, EV_EXTRACT=8`.
- `nativeRadar(FloatArray): Int` — `[px, py, angle, count]` + `(x, y, kind)` con `kind`: 0 Imp, 1 Ojo, 2 Barril, 3 Orbe, 4 Salida (siempre presente, aunque esté lejos).
- `nativeVersion()`, `nativeDashCooldownMs()`: se elimina `nativeDashCooldownMs`.

### 5.10 Rendimiento

- Presupuesto: frame ≤ 16,6 ms (60 fps) en Xiaomi 2312CRNCCL; objetivo Rust ≤ 6 ms (hoy 2–4,8 ms); sin alocaciones por frame en render/HUD/arma/radar en régimen estable.
- Texturas/sprites precalculados en tablas estáticas; relleno de fondo por filas; muro como una pasada de 320 columnas; bitmaps de arma/radar cacheados por tamaño; audio/hápticos en hilo aparte (ya existente).

## 6. Lo que decide el builder

- Estructura exacta de módulos/archivos (`sectors.rs`, `render` de muro/texturas, `sprites` como datos, `WeaponRenderer`, etc.).
- Diseño pixel a pixel de los sprites/armas y composición exacta de las 5 plantillas (respetando conteos, camino A→B y compuerta).
- Tuning fino dentro de los rangos del anexo, valores de rango y umbrales de puntuación.
- Formato exacto de las animaciones (frames) y detalles de HUD.
- Estrategia de pruebas y de verificación visual en dispositivo.

## 7. Riesgos y criterios de éxito

**Riesgos:** muro demasiado rápido/lento (test de bot: una run humana típica 45–90 s; bot que avanza y dispara completa la extracción); coste del render de texturas/muro (medir Rust ≤ 6 ms y 60 fps); sprites pixel-art que no lean bien a distancia (revisión visual con capturas); reescritura grande de tests (actualizar con calma).

**Criterios de éxito (v0.2):**
1. Se completa una run A→B de 5 sectores con EXTRACCIÓN; morir por daño o por el muro lleva a GAME OVER; reinicio < 300 ms.
2. No existe auto-fire ni dash; el botón FIRE dispara solo mientras se mantiene pulsado y respeta el bombeo de 600 ms; 5 perdigones con cono.
3. El muro avanza, mata al alcanzar y retrocede 0,75 celdas por baja; visible en el framebuffer y en el HUD.
4. Sprites 24×24 animados con contorno, texturas 32×32, armas con perspectiva/manos/bombeo/fogonazo/humo visibles en capturas.
5. `cargo test` (≥ 75 tests) + Kotlin tests verdes; Clippy y lint sin warnings; APK release < 5 MB; 60 fps estables.
6. Landing, README y docs actualizados; release `v0.2.0` publicada.

## 8. Anexo — valores iniciales de balance (ajustables con tests)

| Parámetro | Valor |
|---|---|
| Sectores por run | 5 |
| Entrada / salida | `(2.5, 8.0)` mirando al este / zona `(14.5, 8.0)` radio 0,65 |
| Muro: inicio / mínimo | `0.4` / `0.4` (~3,0 s de margen inicial en S1) |
| Muro: velocidad (autoridad) | `0.65 + 0.08 * (sector - 1)` celdas/s (0,65 → 0,97); sin bajas: ~20,7 s (S1) → ~13,9 s (S5) hasta la zona de salida |
| Muro: retroceso por baja | `-0.75` celdas (`wall_x = max(0.4, wall_x - 0.75)`) |
| Muro: margen de muerte | `wall_x ≥ player.x - 0.15` |
| Escopeta: perdigones / ángulos / daño | 5 / `-6°, -3°, 0°, +3°, +6°` / 6 c/u |
| Escopeta: cooldown / alcance / radio | 600 ms / 14 celdas / `radius * 1.15` |
| Score: Imp / Ojo / Barril | 100 / 150 / 75 |
| Bonus: sector / extracción / tiempo | +500 / +1000 + `max(0, 900 - elapsed_ds) * 3 / 2` |
| Rangos (score) | D < 2000 · C < 3500 · B < 5500 · A < 8000 · S ≥ 8000 |
| Combo: ventana | 3000 ms |
| Orbe: curación / radio recogida | 8 HP / 0,55 |
| Enemigos (HP / daño / velocidades) | Imp 30 / 12 / 2,3 c/s · Ojo 20 / 8 / proj. 2,2 c/s cada 2,2 s · Barril 10 / 45 en radio 2,5 |
| Sprites | entidades 24×24; proyectil 8×8; orbe 12×12; texturas 32×32 |
