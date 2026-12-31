# ADR-002: Núcleo Rust + shell Kotlin/Canvas y distribución GitHub Pages + Releases

## Status
Accepted

## Date
2026-12-30

## Context
El proyecto se reorientó:

- GitHub + GitHub Pages se usan solo como **repositorio y página de presentación** con invitación a descargar el APK; **no** se necesita juego jugable online.
- El APK debe ser una app Android nativa liviana (< 5 MB), offline-first, con raycaster DDA a 60 FPS y máquina de estados determinista separada del render.
- El equipo quiere incluir **Rust** de forma sustantiva como diferencial técnico (lenguaje moderno, sin runtime/GC, seguro en memoria, ideal para lógica determinista y rendimiento).
- El entorno local tiene JDK 21, Android SDK 36/37.1 y `git`/`gh` autenticado; Rust y el NDK aún deben instalarse.

Opciones evaluadas:

- **R1 — Rust puro + OpenGL ES:** `android-activity` + `glow`/GLES + `oboe` + JNI manual para hápticos. Un solo lenguaje, APK chico, pero más dependiente de crates no oficiales, `NativeActivity` y variabilidad de drivers GLES; menos estándar y más frágil.
- **R2 — Rust core + Kotlin/Canvas shell:** Rust compila una `cdylib` con la lógica y el raycasting hacia un framebuffer; Kotlin usa APIs oficiales de Android (`SurfaceView`/`Canvas`, táctil, `Vibrator`, `AudioTrack`, HUD) y un puente JNI mínimo.
- **Kotlin nativo sin Rust:** la opción más conservadora y estable, pero no incorpora Rust como diferencial.
- **Web-first + WebView:** un solo código, pero el APK deja de ser nativo y depende de WebView; descartado tras la reorientación.

## Decision
Adoptar **R2**:

- **`core/` (Rust, `cdylib` + `rlib`):** máquina de estados determinista (mapa 16×16, jugador, colisiones, entidades, oleadas, combo, score, proyectiles, eventos) y raycasting DDA a un framebuffer RGBA de baja resolución (`320x180`).
- **`android/` (Kotlin, Gradle, sin Compose):** `MainActivity` + `SurfaceView`/`Canvas`; presenta el framebuffer escalado (nearest-neighbor), dibuja HUD/minimapa/controles con `Canvas`, captura táctil, emite hápticos y sintetiza audio con `AudioTrack`.
- **Puente JNI mínimo:** `init`, `resize`, `update(dt, input)`, `render`, y lectura de estado simple para el HUD. No cruzar estructuras complejas ni pánicos a través de FFI.
- **Build:** `cargo-ndk` compila `liboutrun_core.so` a `android/app/src/main/jniLibs/{arm64-v8a,armeabi-v7a}/`; Gradle ensambla el APK. `minSdk 26`, `compileSdk 37.1`, `targetSdk 36`; se incluyen `arm64-v8a` y `armeabi-v7a` (el Xiaomi de prueba es 32-bit) manteniendo el APK muy por debajo de 5 MB.
- **Distribución:** GitHub Pages sirve `site/` (landing estática con botón de descarga); un workflow de GitHub Actions compila el APK release firmado y lo adjunta a GitHub Releases; la landing enlaza al asset estable `outrun-death.apk`.

## Alternatives Considered

### R1 — Rust puro + OpenGL ES
- Pros: un solo lenguaje, control total.
- Contras: más crates comunitarios (`android-activity`, `glow`, `oboe`), `NativeActivity` con casos borde, hápticos por JNI manual, mayor superficie de fallos por dispositivo.
- Rechazado: R2 ofrece mejor estabilidad profesional manteniendo Rust como núcleo real.

### Kotlin nativo sin Rust
- Pros: máxima estabilidad, menos toolchain, iteración más rápida.
- Contras: no incorpora Rust, que el equipo quiere como diferencial técnico e innovador.
- Rechazado por decisión de producto.

### Web-first + WebView
- Pros: un solo código para web y APK.
- Contras: ya no se requiere juego online; WebView no es nativo puro y el APK depende del motor del sistema.
- Rechazado tras la reorientación.

### KMP (Kotlin Multiplatform)
- Pros: lógica compartida entre Android y web.
- Contras: complejidad de build innecesaria para un MVP solo Android; sin requisito web.
- Rechazado.

## Consequences
- **Positivo:** Rust hace trabajo sustantivo (simulación + raycasting + tests con `cargo test`), la capa Android usa APIs oficiales y estables, el APK puede quedar muy por debajo de 5 MB, y el proyecto tiene un diferencial técnico real y medible.
- **Negativo / riesgos:** hay que instalar Rust + targets Android + NDK y configurar `cargo-ndk` + Gradle + CI; el puente JNI debe mantenerse pequeño y robusto; la compilación cruzada y el debugging nativo requieren más cuidado.
- **Rendimiento:** el framebuffer de 320×180 en Rust es barato; Kotlin solo copia un `Bitmap` y lo dibuja escalado; HUD por `Canvas`. Objetivo: 60 FPS estables con frame time ≤ 16,6 ms en dispositivo medio.
- **Distribución:** el APK se publica en GitHub Releases; GitHub Pages solo aloja la landing; no hay demo online jugable.
- **Pendiente:** instalar toolchain y NDK, crear el repo, scaffold de `core/` y `android/`, y validar la compilación de punta a punta antes de desarrollar el juego.

## Actualización 2026-12-30 — decisiones tomadas durante la implementación

La arquitectura R2 se mantiene; estos ajustes concretos se validaron en dispositivo real y CI:

- **Puente JNI final:** `nativeVersion`, `nativeInit(seed)`, `nativeShutdown`, `nativeUpdate(moveX, moveY, turn, dash, dtMs)`, `nativeRender`, `nativeFrameBuffer(): ByteBuffer` (directo sobre el framebuffer de Rust, sin copia), `nativeState(IntArray)` (13 ints), `nativeDrainEvents(IntArray): Int`, `nativeRadar(FloatArray): Int` y `nativeDashCooldownMs`. `turn` es delta de ángulo en radianes por frame (limitado a 0,5 rad); sin `resize` (resolución fija 320×180 y aspect-fit en Android).
- **Presentación:** `SurfaceHolder.lockHardwareCanvas()` (API 26+) resultó decisivo: con Canvas software el frame quedaba en 16–18 ms (~55 fps) en el Xiaomi de pruebas; con Canvas hardware, 60 fps estables y avg 4–8 ms. Se mantiene `RGBA_8888` (OPAQUE/RGB_565 multiplicaba el blit por 4).
- **Tamaño:** release con R8 (`isMinifyEnabled` + `isShrinkResources`) y regla `-keep` solo para `GameBridge`: **0,59 MB** con las dos ABIs.
- **Audio/hápticos:** SFX PCM16 sintetizados en memoria (`AudioTrack` MODE_STATIC por efecto) y `VibrationEffect`; se despachan desde un hilo dedicado para no añadir stutter al hilo de render.
- **Distribución:** Pages con `build_type=workflow` (`pages.yml`); `android-release.yml` firma con `OUTRUN_KEYSTORE*` si existen los 4 secretos y, si no hay ninguno, publica un APK debug de prueba con aviso explícito (caso de `v0.1.0`); configuración parcial falla con error claro.
- **Verificación:** 69 tests Rust + 22 Kotlin, Clippy y lint sin warnings; métricas en `docs/metrics.md`.

## Actualización 2026-12-31 — rediseño v0.2 «Fuga con muro de muerte»

Se mantiene R2 sin cambios estructurales; cambia el contrato y se añaden piezas:

- **Juego:** 5 sectores lineales A→B (`sectors.rs` reemplaza a `waves.rs`), muro de muerte que avanza y retrocede con cada baja, escopeta manual de 5 perdigones (se elimina auto-fire) y botón `FIRE` con *fire-and-drag* (se elimina dash). Fin de run por `EXTRACTION` o `GAME OVER` (`BURNED`/`KILLED`), rango D–S y récord local (`ScoreStore` con `SharedPreferences`).
- **Puente JNI v0.2:** `nativeUpdate(moveX, moveY, turn, fire, dtMs)`; `nativeState(IntArray)` pasa a **18 ints** (`sector, combo, combo_timer_ms, score, hp, fire_cooldown_ms, game_over, kills, enemies_alive, flash_ms, recoil_ms, hit_marker_ms, hurt_flash_ms, extracted, wall_dist_x100, exit_dist_x100, elapsed_ds, death_cause`); se elimina `nativeDashCooldownMs`. `nativeDrainEvents` usa códigos 1..8 (`SHOT, HIT, EXPLOSION, HURT, PICKUP, SECTOR_CLEAR, GAME_OVER, EXTRACT`); `nativeRadar` añade kind 4 = salida (siempre presente).
- **Arte:** pixel-art 24×24 generado por `core/tools/spritegen.mjs` → `core/src/sprite_data.rs` (el render lo consume directamente y la landing genera sus SVG desde los mismos datos); paredes procedurales 32×32, muro de fuego animado, fondo con gradientes por filas, viewmodel de escopeta en perspectiva con manos, bombeo, fogonazo y humo.
- **Audio:** 8 SFX (se sustituye `dash` por `extract` y `wave` por `sector clear`); hápticos con pulso de extracción.
- **Tamaño y verificación:** release con R8 **0,66 MB** (2 ABIs); 79 tests Rust + 39 Kotlin, Clippy y lint limpios; 60 fps en Xiaomi 2312CRNCCL; métricas en `docs/metrics.md`.

## Actualización 2026-12-31 — rediseño v0.3 «Fuga armada legible»

Se mantiene R2; se ajustan balance, legibilidad y contrato:

- **Juego:** muro de muerte W1 (gracia de 2,5 s, velocidad `0,55 + 0,10·(sector−1)`, empuje 1,0 celda por baja, mínimo `x = −2,0`), arma de asalto de 5 perdigones × 6 de daño con ángulos fijos `−4°…+4°` y cadencia 300 ms sin deriva (acumulador), Imp con telegrafía de 250 ms, explosiones con línea de visión, S1 rediseñado y `START_Y = EXIT_Y = 8,5`.
- **Puente JNI v0.3:** se mantiene `nativeUpdate(moveX, moveY, turn, fire, dtMs)`; `nativeState(IntArray)` pasa a **21 ints** añadiendo `[18] wall_eta_ms`, `[19] wall_grace_ms` y `[20] pellets_hit`; `nativeDrainEvents` usa códigos 1..9 (nuevo `WALL_WARN = 9`); `nativeRadar` conserva su layout y la capa Android deriva la línea del muro.
- **Legibilidad y entrada:** HUD `FUEGO x.x s` con barra referida a 6 s y estado crítico solo por debajo de 1,5 s; radar con línea roja del muro; banner diegético de 1,2 s en S1; deadzone radial de 0,15 con reescalado; buffer de FIRE de 120 ms; pulso sonoro/háptico de proximidad ≤1 cada 500 ms con ETA < 1,5 s.
- **Audio:** 9 SFX (shot acortado a 90 ms y nuevo `WALL_WARN`).
- **Tamaño y verificación:** release con R8 **0,66 MB** (658 958 B, 2 ABIs), debug 1,48 MB; **90 tests Rust + 51 Kotlin**, Clippy y lint limpios; 60 fps en Xiaomi 2312CRNCCL; capturas en `docs/captures/v0.3/` y métricas en `docs/metrics.md`.
