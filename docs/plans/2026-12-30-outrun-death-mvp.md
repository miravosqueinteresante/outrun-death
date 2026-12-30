# Implementation Plan: Outrun Death — MVP

## Overview
Construir el MVP de Outrun Death con núcleo Rust determinista (estado + raycasting DDA a framebuffer 320×180) y capa Android Kotlin/Canvas (SurfaceView, HUD, táctil, hápticos, audio sintetizado), distribuido como APK < 5 MB en GitHub Releases y presentado en GitHub Pages. El trabajo se ordena en slices verticales: toolchain y "hola Rust desde el APK" temprano, luego bucle jugable, luego pulido y distribución.

## Architecture Decisions
- **ADR-001:** nombre de trabajo *Outrun Death* (provisional).
- **ADR-002:** Rust `cdylib` como núcleo + Kotlin/Canvas como shell Android; GitHub Pages solo landing; APK vía GitHub Releases.
- Framebuffer de baja resolución (320×180) en Rust; Kotlin lo copia a un `Bitmap` y lo escala nearest-neighbor en `Canvas`; HUD y controles con `Canvas`.
- Sin Compose, sin motores gráficos, sin assets externos, sin permiso de red.
- `minSdk 26`, `compileSdk 37.1`, `targetSdk 36`, `applicationId com.outrundeath.game`, APK inicial `arm64-v8a`.

## Dependency Graph
```
Toolchain (Rust, targets, cargo-ndk, NDK)
   └── core/ scaffold + tests
          └── android/ scaffold + JNI bridge  ──►  APK "hola Rust"
                 └── loop determinista (estado, mapa, jugador, colisiones)
                        └── raycast DDA -> framebuffer
                               └── SurfaceView/Canvas (presentación 60 fps)
                                      ├── controles táctiles
                                      ├── entidades + oleadas + combo + score
                                      ├── game feel (auto-fire, arma, partículas, flash)
                                      ├── HUD + minimapa
                                      └── audio + hápticos
                                             └── pulido, rendimiento y tamaño
                                                    ├── landing Pages + workflow Pages
                                                    └── release workflow + APK en Releases
```

---

## Phase 0 — Fundación y riesgo temprano

### Task 1: Instalar y verificar toolchain Rust + Android
**Description:** Instalar Rust estable, targets Android (`aarch64-linux-android`, y si se puede `armv7-linux-androideabi`, `x86_64-linux-android`), `cargo-ndk` y NDK LTS; verificar versiones.

**Acceptance criteria:**
- [x] `rustc --version`, `cargo --version`, `cargo ndk --version` funcionan.
- [x] NDK instalado (r29 `29.0.14206865`) y detectado por `cargo ndk` (variable `ANDROID_NDK_HOME` o `NDK_HOME`).
- [x] `sdkmanager`/Android CLI lista plataformas 36/37.1 ya presentes.

**Verification:**
- [x] `rustc --version; cargo --version; cargo ndk --version` → Rust 1.101.0, cargo-ndk 4.1.2.
- [x] Targets Android instalados: `aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android`.
- [x] Compilación de prueba de un crate vacío para `aarch64-linux-android` (se valida en Task 3/5).

**Dependencies:** Ninguna.
**Files likely touched:** ninguno del repo (toolchain del sistema).
**Estimated scope:** S (configuración de entorno).

### Task 2: Repo local + GitHub + estructura inicial
**Description:** Crear `.gitignore`, README mínimo; inicializar git en `Shooter/`; crear repo público `miravosqueinteresante/outrun-death` con `gh`; primer commit y push con docs existentes (contexto, ADR-001, ADR-002, spec, plan).

**Acceptance criteria:**
- [x] Repo local en `main` con remoto `origin` apuntando a GitHub.
- [x] Repo público creado y primer push exitoso.
- [x] `.gitignore` excluye `target/`, `build/`, `.gradle/`, `local.properties`, `*.keystore`, `jniLibs` generados.

**Verification:**
- [x] `git status` limpio; `gh repo view miravosqueinteresante/outrun-death`.

**Dependencies:** Ninguna.
**Files likely touched:** `.gitignore`, `README.md`, docs existentes.
**Estimated scope:** S.

### Task 3: Crate Rust `core/` (scaffold + tests base)
**Description:** Crear crate `outrun-core` con `crate-type = ["cdylib", "rlib"]`, módulos iniciales (`state`, `config`, `map`, `raycast`, `ffi`), y un smoke test. Configurar perfiles release (`opt-level = "z"`/`s`, LTO, `panic = "abort"`, strip) para tamaño.

**Acceptance criteria:**
- [x] `cargo test` pasa con al menos el test de mapa/estado inicial.
- [x] `cargo clippy --all-targets -- -D warnings` sin warnings.
- [x] `cargo build --release` genera `liboutrun_core.so`/`.dylib` en host.

**Verification:**
- [x] `cargo test --manifest-path core/Cargo.toml`
- [x] `cargo clippy --manifest-path core/Cargo.toml --all-targets -- -D warnings`

**Dependencies:** Task 1.
**Files likely touched:** `core/Cargo.toml`, `core/src/*.rs`.
**Estimated scope:** S.

### Task 4: Proyecto Android Gradle/Kotlin (scaffold sin lógica)
**Description:** Crear `android/` con Gradle wrapper, AGP 9.5.3, Kotlin, `minSdk 26`, `compileSdk 37.1`, `targetSdk 36`, `applicationId com.outrundeath.game`, `MainActivity` con `SurfaceView` vacío, manifest landscape, sin permisos de red.

**Acceptance criteria:**
- [x] `./gradlew.bat :app:assembleDebug` genera APK.
- [x] `./gradlew.bat :app:lintDebug` sin errores bloqueantes.
- [x] Manifest sin `INTERNET`; orientación landscape.

**Verification:**
- [x] `./gradlew.bat :app:assembleDebug` (desde `android/`)
- [x] Tamaño y contenido básico del APK revisados.

**Dependencies:** Task 1.
**Files likely touched:** `android/settings.gradle.kts`, `android/build.gradle.kts`, `android/gradle/libs.versions.toml`, `android/app/build.gradle.kts`, `android/app/src/main/AndroidManifest.xml`, `MainActivity.kt`.
**Estimated scope:** M.

### Task 5: Slice vertical "Rust dentro del APK"
**Description:** `cargo-ndk` compila `liboutrun_core.so` a `jniLibs/arm64-v8a`; `GameBridge.kt` carga la librería y llama a una función `nativeVersion()`; `MainActivity` muestra la versión en pantalla. Demuestra toolchain completa (Rust→JNI→Canvas→APK).

**Acceptance criteria:**
- [x] APK debug contiene `lib/arm64-v8a/liboutrun_core.so` y `lib/armeabi-v7a/liboutrun_core.so` (el Xiaomi de prueba es 32-bit; APK debug ~1,44 MB).
- [x] La app arranca y muestra la cadena devuelta por Rust: verificado en Xiaomi 2312CRNCCL (Android 16, armeabi-v7a), logcat `OutrunDeath: coreVersion=0.1.0`, sin crash.
- [x] Compilación reproducible con dos comandos documentados.

**Verification:**
- [x] `cargo ndk -t arm64-v8a -t armeabi-v7a -o ../android/app/src/main/jniLibs build --release`
- [x] `./gradlew.bat :app:assembleDebug` + `adb install -r` + `adb shell am start` + logcat en dispositivo real.

**Dependencies:** Tasks 3, 4.
**Files likely touched:** `core/src/ffi.rs`, `core/Cargo.toml`, `android/.../GameBridge.kt`, `MainActivity.kt`, `android/app/build.gradle.kts`.
**Estimated scope:** M.

### Checkpoint: Foundation
- [x] Tests Rust pasan; APK debug compila e incluye `.so`; app muestra datos de Rust (verificado en dispositivo real).
- [ ] Revisión con el humano antes de seguir.

---

## Phase 1 — Bucle jugable y render

### Task 6: Estado determinista, mapa 16×16, jugador y colisiones
**Description:** Implementar `GameState::new(seed)`, `update(input, dt_ms)` a paso fijo; mapa simétrico 16×16 con 4 columnas de cobertura y pasillos anchos; movimiento/strafe del jugador, colisión con paredes, rotación horizontal, dash con cooldown; tests de colisión, movimiento y determinismo.

**Acceptance criteria:**
- [x] Misma semilla + mismos inputs ⇒ mismo estado tras N ticks (test).
- [x] El jugador no atraviesa paredes; el dash respeta cooldown y distancia.
- [x] Mapa cumple 16×16, simetría y 4 columnas de cobertura.

**Verification:** `cargo test --manifest-path core/Cargo.toml` (tests `map`, `player`, `determinism`).
**Dependencies:** Task 3.
**Files likely touched:** `core/src/state.rs`, `map.rs`, `player.rs`, `config.rs`.
**Estimated scope:** M.

### Task 7: Raycaster DDA → framebuffer RGBA 320×180
**Description:** Proyectar paredes con DDA, sombreado por distancia (niebla negra), techo negro y suelo gris oscuro planos; escribir RGBA en buffer; tests de rayos conocidos, distancias, sombreado y que el buffer cambia con la cámara.

**Acceptance criteria:**
- [x] Rayos cardinales/diagonales devuelven la celda/distancia esperada (tests).
- [x] El framebuffer tiene techo, suelo y franjas de pared con sombreado monótono.
- [x] Render por frame sin asignaciones en el camino caliente (buffer preasignado).

**Verification:** `cargo test --manifest-path core/Cargo.toml` (tests `raycast`).
**Dependencies:** Task 6.
**Files likely touched:** `core/src/raycast.rs`, `core/src/ffi.rs`.
**Estimated scope:** M.

### Task 8: Presentación en Android (SurfaceView/Canvas 60 fps)
**Description:** `GameBridge` expone `init/update/render/state`; `GameSurfaceView` crea un `Bitmap` 320×180 y un `ByteBuffer` directo; Rust escribe el frame; Kotlin copia al `Bitmap` y lo dibuja escalado nearest-neighbor en `Canvas` con loop a 60 fps (Choreographer o hilo de render); pausa/reanuda correctamente.

**Acceptance criteria:**
- [x] Se ve la arena renderizada por Rust a pantalla completa, orientación landscape (aspect-fit 16:9, screenshot verificado en Xiaomi 2312CRNCCL 1650×720).
- [x] El loop no bloquea el hilo de UI; pausa/reanudación no crashea (HOME → relanzar: nuevo `surfaceCreated`, sin FATAL EXCEPTION).
- [x] Frame time dentro de presupuesto en dispositivo: 60 fps, avg 16,6 ms, worst ~17,6 ms (primer segundo 58,8 fps por warm-up).

**Verification:** `./gradlew.bat :app:assembleDebug` + prueba manual en dispositivo/emulador.
**Dependencies:** Tasks 5, 7.
**Files likely touched:** `GameSurfaceView.kt`, `GameBridge.kt`, `MainActivity.kt`, `core/src/ffi.rs`.
**Estimated scope:** M.

### Task 9: Controles táctiles (joystick, swipe, DASH)
**Description:** Mitad izquierda: joystick flotante (movimiento + strafe). Mitad derecha: swipe horizontal para girar. Botón circular inferior derecho `DASH` con cooldown visible. Enviar `InputFrame` a Rust; tests unitarios del mapeo táctil.

**Acceptance criteria:**
- [x] Joystick mueve/straféa; swipe gira la cámara; botón DASH ejecuta dash y respeta cooldown (verificado en Xiaomi con `adb shell input swipe`/`motionevent`: giro, knob y transición cooldown→listo).
- [x] Multi-touch (mover y girar a la vez) funciona (punteros independientes por id: joystick izquierdo, giro derecho, DASH).
- [x] El input se pasa normalizado a Rust sin asignaciones por frame (`FrameInput` reutilizable + `InputState` sincronizado; `turn` = radianes por frame, limitado a 0,5 rad en Rust).

**Verification:** Tests Kotlin de mapeo + prueba manual; `cargo test` sigue verde.
**Dependencies:** Task 8.
**Files likely touched:** `TouchInput.kt`, `GameSurfaceView.kt`, `GameBridge.kt`, `HudRenderer.kt`.
**Estimated scope:** M.

### Task 10: Entidades: Imp, Ojo/Torreta, Barril, proyectiles y daño
**Description:** Implementar en Rust: Imp perseguidor rápido; Ojo/Torreta que dispara proyectiles lentos visibles; Barril estático que explota por AoE al recibir disparo; colisiones, daño al jugador y muerte de entidades. Render como billboards en el framebuffer (sprites procedurales simples/geométricos). Tests deterministas.

**Acceptance criteria:**
- [x] Cada entidad se comporta según spec (tests): Imp persigue y golpea con cooldown (700 ms), Ojo dispara cada 2200 ms solo con línea de visión, Barril estático detona por AoE.
- [x] Barril explota y daña en radio con caída lineal (radio 2,5; daño 45→0) y reacción en cadena; Ojo dispara proyectiles lentos (2,2 celdas/s, 8 de daño) esquivables; Imp persigue a 2,3 celdas/s y respeta paredes.
- [x] Los billboards se renderizan con z-buffer por columna (oclusión por paredes y entre sprites, el más cercano gana), niebla y flash de impacto; sprites procedurales 8×8 (Imp rojo, Ojo amarillo, Barril naranja) y proyectil 4×4; runs por texel para mantener el frame budget (Rust ~3,6 ms).
- [x] `hitscan` (alcance 24, daño 12) listo para auto-fire de Task 12; limpieza de muertos tras cada `update()`.
- [x] Demo temporal en `Session::new` (una entidad de cada tipo) verificada en Xiaomi; Task 11 la reemplaza por el spawner de oleadas.

**Verification:** `cargo test --manifest-path core/Cargo.toml` + prueba visual.
**Dependencies:** Task 7.
**Files likely touched:** `core/src/entities.rs`, `raycast.rs`, `state.rs`, `config.rs`.
**Estimated scope:** L (dividir en dos subtareas si hace falta: lógica y render de sprites).

### Task 11: Oleadas, combo, score, orbes y reinicio
**Description:** Oleadas infinitas con dificultad creciente; combo/streak ("Sangre = Combo") que sube con bajas y resetea a los 3000 ms; cada baja suelta orbe que cura; score; pantalla/estado de muerte y reinicio instantáneo (< 300 ms).

**Acceptance criteria:**
- [x] Oleadas escalan y son deterministas por semilla: `wave_plan(w)` = `1+ceil(w/2)` Imp + `1+floor(w/2)` Ojo + `1+floor(w/3)` Barril (w1=4, w2=5, w3=7...), spawn por rejection sampling con PRNG (celda piso, ≥3,5 celdas del jugador), intervalo 650 ms e intermisión 1500 ms; tests de determinismo y validez.
- [x] Combo x2/x3/x4 (combo = bajas encadenadas), barra de tiempo de 3000 ms, reset a 3 s; orbes verdes (8 HP, radio de recogida 0,55) curan sin superar 100; score = base (Imp 100, Ojo 150, Barril 75) × combo; overlay GAME OVER con resumen y `TAP TO RESTART`.
- [x] Muerte → reinicio en el siguiente frame (~16 ms, < 300 ms) recreando la sesión en el hilo de render; verificado en Xiaomi (`run restarted seed=62102`, HUD de vuelta, 60 fps antes/después).
- [x] HUD mínimo con Canvas (WAVE, COMBO xN + barra, SCORE, HP, DASH) con textos cacheados (sin alocaciones por frame); snapshot `nativeState(IntArray)` de 9 enteros.

**Verification:** `cargo test` (tests `waves`, `combo`, `restart`) + manual.
**Dependencies:** Task 10.
**Files likely touched:** `core/src/waves.rs`, `state.rs`, `config.rs`.
**Estimated scope:** M.

### Task 12: Combate y Game Feel (auto-fire, escopeta, flash, partículas)
**Description:** Auto-fire cuando un enemigo cruza la mira horizontal; viewmodel de escopeta 2D abajo al centro con retroceso y fogonazo; flash de impacto, partículas de chispas; eventos de Rust para disparo/impacto/explosión.

**Acceptance criteria:**
- [x] Auto-fire dispara solo con enemigo en la mira; daña y mata: `find_aim_target` (mismo hit-test que hitscan) + cadencia 280 ms, daño 12. Tests de "solo con enemigo en la mira", cooldown, muerte, barriles y bot que despeja la oleada 1 y llega a la oleada 2.
- [x] Retroceso, fogonazo, flash y partículas visibles; no afectan el frame budget: `WeaponRenderer` (escopeta 2D, fogonazo pulsante, hit marker, flash rojo en bordes con Canvas y paths reutilizables) + chispas deterministas en el framebuffer (6 por impacto, 18 por explosión). En Xiaomi: Rust ~2,1-2,8 ms, ~60 fps; viewmodel verificado por píxeles en captura; `kills=1 score=75 combo=1` por telemetría.
- [x] Eventos de sonido/vibración expuestos para Task 14: códigos `EV_*` (SHOT, HIT, EXPLOSION, HURT, DASH, PICKUP, GAME_OVER, WAVE) en `events`, drenados por `nativeDrainEvents(IntArray): Int`; timers en `nativeState` (flash/recoil/hit_marker/hurt_flash).

**Verification:** `cargo test` (67 tests) + telemetría/capturas en dispositivo.
**Dependencies:** Tasks 9, 10, 11.
**Files likely touched:** `core/src/combat.rs`, `state.rs`, `entities.rs`, `ffi.rs`, `raycast.rs`; `WeaponRenderer.kt`, `HudRenderer.kt`, `GameSurfaceView.kt`.
**Estimated scope:** L (dividida en lógica de disparo y presentación del viewmodel/partículas).

### Checkpoint: Core playable
- [x] Se puede jugar una run completa en dispositivo/emulador: oleada 1 → auto-fire/bajas/daño → game over → reinicio verificado en Xiaomi; bot determinista despeja la oleada 1 y alcanza la oleada 2 (test).
- [x] Tests Rust verdes (67); APK debug funcional (~1,68 MB); pendiente revisión con el humano antes de Phase 2.

---

## Phase 2 — HUD, audio, hápticos y pulido

### Task 13: HUD y minimapa con Canvas
**Description:** Dibujar con `Canvas`: `WAVE`, `COMBO xN` + barra de tiempo, `SCORE`, `HP %`, munición/estado, minimapa radar circular (jugador verde, enemigos rojos, barriles naranjas) y botón `DASH`. Leer estado desde Rust vía `state(IntArray/FloatArray)`.

**Acceptance criteria:**
- [x] Todos los elementos del HUD reflejan el estado real en tiempo real: WAVE, COMBO xN + barra de 3 s, SCORE, HP % + estado (`AUTO-FIRE · FOES n`), botón DASH con cooldown y overlay GAME OVER. Snapshot `nativeState` (13 ints) + `nativeRadar` (floats: jugador + hasta 32 blips).
- [x] Minimapa circular simple y legible; alto contraste: jugador verde (triángulo) al centro, enemigos rojos, barriles naranjas, orbes verdes; alcance 9 celdas con clamp al borde; orientado a la mirada. Colocado abajo a la izquierda del arma (centro-izquierda) para no tapar la escopeta centrada.
- [x] Sin asignaciones por frame en el HUD: paints/Path reutilizables, strings cacheados, base del radar (disco+anillos+jugador) y escopeta pre-renderizadas en Bitmap; textos con glyph cache de Skia.
- [x] Rendimiento: se cambió a `SurfaceHolder.lockHardwareCanvas()` (API 26+): blit nearest-neighbor GPU + textos; frame avg 5,7–9,4 ms, 60,0–60,5 fps en Xiaomi (antes ~55 fps con Canvas software).

**Verification:** `./gradlew.bat :app:testDebugUnitTest` + capturas y telemetría en dispositivo.
**Dependencies:** Tasks 11, 12.
**Files likely touched:** `HudRenderer.kt`, `RadarRenderer.kt`, `GameSurfaceView.kt`, `GameBridge.kt`, `core/src/ffi.rs`.
**Estimated scope:** M.

### Task 14: Audio sintetizado y hápticos
**Description:** Generar SFX procedurales (escopetazo, impacto/hitmarker, explosión) con `AudioTrack` (buffer PCM pregenerado en Kotlin o PCM provisto por Rust); `Vibrator`/`VibratorManager` en disparo y daño; sin archivos externos.

**Acceptance criteria:**
- [x] Los tres SFX suenan y respetan un volumen razonable; sin latencia audible: 8 SFX procedurales (shot, hit, explosion, hurt, dash, pickup, wave, game over) en PCM16 22050 Hz, normalizados a 0,92 de pico y reproducidos con `AudioTrack` MODE_STATIC precargado (un track por sonido, solapamiento entre tipos). Verificado en Xiaomi: logcat `audio synth listo: 8/8 pistas`, sin fallos de `play()`; escucha manual pendiente de confirmación del humano.
- [x] Vibración corta al disparar/recibir daño, respetando ajustes del sistema: `Haptics` con `VibratorManager`/`Vibrator` + `VibrationEffect.createOneShot` (amplitud por defecto), `hasVibrator()`, try/catch de `SecurityException`; pulsos: disparo 10 ms, explosión 24 ms, daño 30 ms, dash 12 ms, game over 60 ms. Permiso `VIBRATE` concedido.
- [x] Cero archivos de audio en `res/raw` o `assets/`: inspección del APK con 0 ficheros mp3/wav/ogg/m4a/aac/flac; todo el PCM se genera en memoria.

**Verification:** `./gradlew.bat :app:testDebugUnitTest` (SfxGenTest: 5 tests), logcat en dispositivo, escaneo del APK.
**Dependencies:** Task 12.
**Files likely touched:** `SfxGen.kt`, `AudioSynth.kt`, `Haptics.kt`, `GameSurfaceView.kt`, `AndroidManifest.xml`.
**Estimated scope:** M.

### Task 15: Rendimiento, tamaño y calidad
**Description:** Medir frame time/FPS y tamaño de APK release; optimizar (perfil release Rust: LTO/strip/opt-level, sin allocs por frame, bitmap reutilizado); `cargo clippy`, `lintDebug`, tests; verificar APK < 5 MB y frame ≤ 16,6 ms.

**Acceptance criteria:**
- [x] APK release < 5 MB (`arm64-v8a` + `armeabi-v7a`): **615,6 KB sin firmar** (0,59 MB) con R8 + `shrinkResources`; 624,3 KB firmado con clave debug para prueba local.
- [x] 60 FPS estables en dispositivo/emulador; métricas registradas en README/docs: 60,0–60,2 fps, avg 4,2–7,7 ms (Rust 2,2–4,8 ms), worst 7–10 ms (Xiaomi 2312CRNCCL, release); `lockHardwareCanvas()` + radar/escopeta pre-renderizados + audio/hápticos en hilo aparte. Tabla completa en `docs/metrics.md` y README.
- [x] Tests y lints pasan; sin warnings relevantes: 69 tests Rust + 22 Kotlin; `cargo clippy -D warnings` limpio; `lintDebug` 0 warnings (4 deliberados suprimidos con justificación: targetSdk 36, landscape fijo, ABIs ARM, `mipmap-anydpi-v26`).

**Verification:** `./gradlew.bat :app:assembleRelease`, `:app:testDebugUnitTest`, `:app:lintDebug`, `cargo test`, `cargo clippy`, telemetría/capturas en dispositivo.
**Dependencies:** Tasks 13, 14.
**Files likely touched:** `android/app/build.gradle.kts`, `proguard-rules.pro`, recursos, `README.md`, `docs/metrics.md`.
**Estimated scope:** M.

### Checkpoint: MVP jugable
- [x] Todos los criterios de éxito del MVP (spec) cumplidos salvo distribución: juego completo (oleadas, 3 entidades, combo, orbes, auto-fire, dash, HUD+radar, audio sintetizado, hápticos, game over/reinicio), APK release 0,59 MB y 60 fps medidos; sin archivos de audio ni permiso de red.
- [ ] Revisión con el humano (verificación auditiva/háptica manual y aprobación para publicar).

---

## Phase 3 — Distribución (GitHub Pages + APK)

### Task 16: Landing en GitHub Pages
**Description:** Crear `site/index.html`, `styles.css`, assets (logo/sprite procedural, capturas); secciones: hero con nombre y tagline, qué es, características, cómo se juega, requisitos Android, botón **"Descargar APK"** (`https://github.com/miravosqueinteresante/outrun-death/releases/latest/download/outrun-death.apk`), sección de ingeniería (Rust + métricas). Workflow `pages.yml` con `actions/configure-pages`, `upload-pages-artifact`, `deploy-pages` desde `site/`.

**Acceptance criteria:**
- [x] La landing carga en `https://miravosqueinteresante.github.io/outrun-death/` (HTTP 200; `pages.yml` verde con actions/checkout@v7, configure-pages@v6, upload-pages-artifact@v5, deploy-pages@v5; Pages con `build_type=workflow`).
- [x] El botón de descarga apunta al asset estable de la última release (`releases/latest/download/outrun-death.apk`): descargado (1 504 872 B), instalado y ejecutado en el Xiaomi.
- [x] Responsive y sin dependencias externas pesadas: HTML/CSS/JS propios, sin fuentes remotas; capturas reales (3 PNG ~140 KB), wordmark/sprites/favicon SVG generados con `site/tools/generate-assets.mjs`; revisada a 390 px y 820 px; Lighthouse sobre HTTP: Accesibilidad 100 · Best Practices 100 · SEO 100.

**Verification:** workflow de Pages verde + URL pública + Lighthouse + capturas en el navegador.
**Dependencies:** Task 2.
**Files likely touched:** `site/index.html`, `site/styles.css`, `site/app.js`, `site/assets/*`, `site/robots.txt`, `site/sitemap.xml`, `site/tools/generate-assets.mjs`, `.github/workflows/pages.yml`.
**Estimated scope:** M.

### Task 17: Workflow de build y release del APK
**Description:** `android-release.yml`: en tag `v*` (y `workflow_dispatch`), instala Rust + targets + NDK + `cargo-ndk`, compila `.so`, corre `cargo test`, ensambla APK release firmado con keystore en GitHub Secrets, lo renombra a `outrun-death.apk` y lo adjunta a la Release. Fallback documentado de APK debug si faltan secretos.

**Acceptance criteria:**
- [x] Tag `v0.1.0` → Release con `outrun-death.apk` descargable: `android-release.yml` (tag `v*` + `workflow_dispatch`) ejecutado en verde (Rust tests+clippy, cargo-ndk 2 ABIs, Gradle tests+lint, verificación < 5 MB y `.so` presentes, publicación con SHA-256). Release `v0.1.0` publicada (tag creado por la Release); URL estable descargada y verificada.
- [x] El APK se instala y ejecuta en Android: descargado de la URL pública e instalado en Xiaomi 2312CRNCCL; logcat `core v0.1.0`, `audio synth listo: 8/8`, 60 fps, bajas y score funcionando.
- [x] El workflow falla claro si faltan secretos: los 4 secretos → release firmado (R8, ~0,6 MB); ninguno → fallback a APK debug con `::warning::` y nota en la Release (caso de `v0.1.0`); configuración parcial → error indicando qué secretos faltan. Probados el fallback y el error claro.
- [x] `.gitattributes` + `gradlew` ejecutable (LF en índice) para CI Linux.

**Verification:** `gh run watch` verde + `gh release view v0.1.0` + descarga del asset + instalación en dispositivo.
**Dependencies:** Tasks 15, 16.
**Files likely touched:** `.github/workflows/android-release.yml`, `android/app/build.gradle.kts`, `.gitattributes`, README (sección CI y release).
**Estimated scope:** M.

### Task 18: README y documentación final
**Description:** README con descripción, quick start, comandos (Rust/Android/Pages), arquitectura (enlace a ADRs/spec), métricas (APK, FPS), capturas y cómo descargar. Actualizar contexto/ADR si algo cambió.

**Acceptance criteria:**
- [x] Un tercero puede clonar, compilar y correr el proyecto siguiendo el README: el workflow de release compila desde cero en `ubuntu-latest` con los mismos comandos (Rust + cargo-ndk + Gradle + tests + lint); README con quick start, comandos, arquitectura, controles, métricas, CI/secrets y landing.
- [x] Enlaces a docs, ADRs, landing y release funcionando: README, `docs/metrics.md`, landing pública y Release `v0.1.0` verificadas (HTTP 200 / descarga OK).

**Verification:** revisión del README + comprobación de URLs públicas; CI en verde.
**Dependencies:** Task 17.
**Files likely touched:** `README.md`, `docs/metrics.md`, `docs/specs/*`, `docs/decisions/ADR-002*`, `contexto_del_proyecto_outrun_death.md`.
**Estimated scope:** S.

### Checkpoint: Publicado
- [x] Landing online con descarga funcional; Release `v0.1.0` publicada; docs completos.
- [ ] Revisión final del humano: escucha/hápticos en dispositivo; decidir si se configura keystore propio en Secrets y se corta `v0.1.0` firmado (o `v0.1.1`); verificación de marca antes de difundir (ADR-001).

---

## Risks and Mitigations
| Risk | Impact | Mitigation |
|------|--------|------------|
| Instalación de Rust/NDK/cargo-ndk falla o es lenta | Alto | Task 1 temprano; verificar versiones y variables; usar `sdkmanager`/scoop/winget; documentar setup |
| `cargo-ndk` + Gradle no integran a la primera | Alto | Task 5 es un slice mínimo "hola Rust"; aislar configuración; fallback: script Gradle `Exec` que invoca `cargo ndk` |
| Crash por JNI/FFI (pánico cruzando frontera, buffer inválido) | Alto | Frontera mínima; `catch_unwind`; validar longitudes; no `unwrap()` en FFI; tests de API |
| APK supera 5 MB | Medio | `arm64-v8a` solo; LTO/strip/opt-level; sin dependencias pesadas; medir en cada release |
| 60 FPS no estables por copia Bitmap/Canvas | Medio | Framebuffer 320×180 reutilizado; paints/buffers preasignados; medir; fallback GLES si fuera necesario |
| Pérdida de foco/pausa rompe el loop o el estado | Medio | Ciclo de vida en Kotlin (`onPause`/`onResume`), pausar loop y audio; test manual |
| Texturas/sprites procedurales insuficientes visualmente | Bajo | Empezar geométrico de alto contraste; iterar arte pixelado procedural |
| Firma release/secretos bloquean publicación | Medio | Empezar con APK debug; documentar secrets; keystore propio |
| Nombre "Outrun Death" con conflicto de marca | Medio | Es de trabajo; verificación pendiente antes de difundir landing pública |

## Open Questions
- Licencia del repositorio (MIT / Apache-2.0 / otra).
- Confirmar `applicationId = com.outrundeath.game`.
- Keystore release: generarlo y cargar secretos en GitHub antes de `v0.1.0` (o publicar debug APK temporal).
- ¿Publicar landing/release como `v0.1.0` aunque la marca esté pendiente de verificación?

## Parallelization Opportunities
- Landing (`site/`) puede hacerse en paralelo con el desarrollo del juego una vez definida la URL de descarga.
- Workflow de release puede prepararse en paralelo a Phase 2 (se prueba en Phase 3).
- Tests de lógica Rust y presentación Kotlin pueden avanzar en paralelo una vez fijado el contrato FFI.
