# Métricas y verificación — Outrun Death v0.2 «Fuga con muro de muerte»

Fecha de medición: 2026-12-31.
Dispositivo de prueba: **Xiaomi 2312CRNCCL** (Android 16 / SDK 36, `armeabi-v7a` 32 bits, gama baja).
Build Android: release con R8 (`isMinifyEnabled = true`, `isShrinkResources = true`), ABIs `arm64-v8a` + `armeabi-v7a`.
Build Rust: `--release` con `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = true`.

## Tamaño

| Artefacto | Bytes | Tamaño |
|---|---:|---:|
| `app-release-unsigned.apk` (R8, 2 ABIs) | 657 998 | **0,66 MB** |
| `app-debug.apk` | 1 530 880 | 1,46 MB |
| `liboutrun_core.so` arm64-v8a | 356 448 | ~348 KB |
| `liboutrun_core.so` armeabi-v7a | 246 176 | ~240 KB |

Objetivo: APK release < 5 MB → **cumplido con ~7,6× de margen**.

Contenido del APK release: `classes.dex`, `resources.arsc`, `AndroidManifest.xml`, `lib/arm64-v8a/liboutrun_core.so`, `lib/armeabi-v7a/liboutrun_core.so`.
Archivos de audio (`mp3/wav/ogg/m4a/aac/flac`): **0**. Permisos: solo `VIBRATE` (sin `INTERNET`).

## Frame time y FPS (60 fps objetivo)

Telemetría propia en el hilo de render (media por segundo, ventana móvil):

| Escenario | FPS | Frame medio | Rust (update+render) | Copia framebuffer | Draw (registro GPU + lock/unlock) | Peor frame |
|---|---:|---:|---:|---:|---:|---:|
| Release idle / partida (sin input adb) | 59,6–60,4 | 3,0–17 ms (varía con la carga térmica) | 1,2–4,4 ms | 0,3–0,9 ms | 1,2–14 ms | 4–43 ms |
| Release durante inyección `adb input` (proceso extra en el móvil) | 58–60 | 9–17 ms | 2–4,4 ms | 0,3–0,5 ms | 2–13 ms | hasta ~32 ms (contención de CPU por `input`) |

Presupuesto a 60 fps: 16,6 ms. El hilo de render corre a prioridad `THREAD_PRIORITY_DISPLAY` y el frame se mantiene en 60 fps; el coste de dibujo varía con la carga térmica del dispositivo (3–8 ms en frío, hasta ~15 ms en caliente, aún dentro del presupuesto). El coste de Rust subió ~0,5–1 ms frente a v0.1 (texturas 32×32, sprites 24×24, muro de fuego y gradientes de fondo) y sigue muy por debajo del objetivo (≤ 6 ms).

### Historial de optimización

| Cambio | Efecto medido |
|---|---|
| Canvas software inicial (v0.1) | avg 16–18 ms, ~52–57 fps |
| `SurfaceHolder.lockHardwareCanvas()` (API 26+) | draw ~1,8–3,7 ms, avg 4–9 ms, **60 fps estables** |
| Base del radar y escopeta (cuerpo + bomba) pre-renderizadas en `Bitmap` | reduce trabajo por frame; escena < 7 ms de registro |
| Audio/hápticos en hilo dedicado (`FeedbackDispatcher`) | elimina picos de 45–55 ms en frames con disparos |
| Fondo por filas + texturas/sprites en tablas estáticas (v0.2) | Rust 1,2–4,4 ms con texturas 32×32, sprites 24×24 y muro de fuego |

## Pruebas y lints

- Rust: **79 tests** (`cargo test --manifest-path core/Cargo.toml`) — mapa/tiles y colisión tangente, DDA, raycast (gradiente, texturas, sprites, muro), 5 sectores (BFS de entrada a salida, plantilla válida), muro de muerte (velocidad por sector, retroceso por baja con mínimo, muerte por fuego), escopeta manual (5 perdigones, cono, cooldown 600 ms, sin auto-fire, barriles que consumen parte del cono), entidades, explosiones en cadena, combo/orbes, score/bonus/extracción/rangos, determinismo, FFI (estado de 18 ints, eventos, radar con salida) y bot determinista que completa los 5 sectores y extrae.
- Kotlin: **39 tests** (`./gradlew :app:testDebugUnitTest`) — `HudRendererTest` (8: combo, snapshot de 18 ints, rango, tiempo, peligro del muro, causa de muerte, estado de bombeo), `InputMapperTest` (7), `RadarRendererTest` (6, incluye salida kind 4 y fijado al borde), `SfxGenTest` (6), `WeaponRendererTest` (5: retroceso, bombeo, fogonazo, flash de daño, tinte por muro), `InputStateTest` (4), `GameEventsTest` (3).
- `cargo clippy --all-targets -- -D warnings`: limpio.
- `./gradlew :app:lintDebug`: **0 warnings** (suprimidos con justificación: `OldTargetApi`, `DiscouragedApi`, `ChromeOsAbiSupport`, `ObsoleteSdkInt`).

## Verificación funcional en dispositivo

- **JNI:** `OutrunDeath: surfaceCreated; core v0.2.0`.
- **Render:** capturas reales (`site/assets/screenshot-*.png`, 1640×720): texturas 32×32 (panel, ladrillo, peligro naranja/negro, compuerta verde), sprites 24×24 (Imp, Ojo, Barril), orbe 12×12, escopeta en perspectiva con cañones dobles, punto de mira, recámara con remaches y desgaste, bomba de madera y guantes; fogonazo en capas en la boca de los cañones; retícula central e hit marker.
- **Controles:** joystick (knob visible y desplazamiento del jugador), botón `FIRE` con estado pulsado naranja y arco de bombeo, **fire-and-drag** (arrastrar el dedo sobre FIRE gira la cámara mientras dispara), giro con swipe derecho.
- **Combate manual:** mantener FIRE dispara y soltar para; telemetría `kills=1 score=75` con un Imp abatido de un disparo; HUD `SHELLS PUMPING` → `SHELLS READY` según `FIRE_COOLDOWN_MS`.
- **HUD:** `SECTOR n/5`, `DEATH x.x m` con barra roja de peligro, `COMBO xN` + barra de 3 s, `SCORE`, `HP %`, estado de escopeta, radar con enemigos/barriles/orbes y rombo verde-ámbar de salida (fijado al borde si queda lejos).
- **Muerte y reinicio:** dejar pasar el muro lleva a `GAME OVER · BURNED · SECTOR 1/5` (a los ~3,0–3,7 s sin moverse, ~3 s de margen); toque → `run restarted seed=...`, HUD de vuelta, sin crashes.
- **Récord local:** `BEST 000075 · NEW BEST` guardado en `SharedPreferences` y visible en partidas siguientes tras reiniciar la app.
- **Extracción (build temporal de verificación):** con la salida adelantada al primer sector y la run forzada a terminar en él, entrar en la zona de salida dispara `EXTRACTED`: overlay `EXTRACTION` verde con `SECTOR`, `SCORE 002338` (1000 extracción + bonus de tiempo), `TIME`, `KILLS`, `RANK C`, `BEST · NEW BEST` y `TAP TO RESTART`. El build final restaura la salida en `(14.5, 8.0)` y los 5 sectores (verificado con `git diff` y 79 tests).
- **Audio:** `audio synth listo: 8/8 pistas (22050 Hz PCM16)` en logcat (shot, hit, explosion, hurt, pickup, sector clear, game over, extract); sin fallos de `play()`. Escucha manual pendiente de confirmación.
- **Hápticos:** permiso `VIBRATE`; pulsos en disparo (10 ms), explosión (24 ms), daño (30 ms), extracción (40 ms) y game over (60 ms) (percepción manual pendiente).
- **Pausa/reanudación:** HOME → relanzar recrea la superficie y el hilo sin crash.

## Distribución (v0.2.0)

| Elemento | Resultado |
|---|---|
| Landing GitHub Pages | https://miravosqueinteresante.github.io/outrun-death/ (workflow `pages.yml`) |
| Release | https://github.com/miravosqueinteresante/outrun-death/releases/tag/v0.2.0 |
| Asset estable | `outrun-death.apk` |
| Firma de `v0.2.0` | Fallback debug (sin secretos de firma configurados); nota visible en la Release |
| Workflow de release | `android-release.yml`: Rust tests+clippy, cargo-ndk (2 ABIs), Gradle tests+lint, verificación < 5 MB y `.so`, publicación |
| Verificación del APK descargado | Descargado de la URL estable (1 530 880 B, SHA-256 `d2ecc28fef2dd37c23944b36f32f059c9f0985c03e87b583f580e33c33221636`) → `adb install` en Xiaomi 2312CRNCCL → logcat `core v0.2.0`, `audio synth listo: 8/8`, 59,6–60,4 fps, GAME OVER y reinicio con toque |

El APK release firmado con keystore propio (~0,66 MB con R8) se publicará cuando se configuren los 4 secretos `OUTRUN_KEYSTORE_BASE64`, `OUTRUN_KEYSTORE_PASSWORD`, `OUTRUN_KEY_ALIAS` y `OUTRUN_KEY_PASSWORD` (ver README → CI y release).

## Pendiente / limitaciones conocidas

- Verificación auditiva y háptica manual por el usuario (no medible por ADB).
- La orientación landscape fija puede ser ignorada por Android 16 en pantallas grandes (comportamiento del sistema; en teléfono funciona).
- Solo ABIs ARM; sin x86_64/ChromeOS.
- Firma de release con keystore propio pendiente (GitHub Secrets).
- La extracción real de los 5 sectores está verificada por el bot determinista en Rust (test) y su overlay en dispositivo con build temporal; una run humana completa en dispositivo queda como prueba manual.
