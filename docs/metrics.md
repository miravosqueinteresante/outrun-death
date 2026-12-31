# Métricas y verificación — Outrun Death v0.3 «Fuga armada legible»

Fecha de medición: 2026-12-31.
Dispositivo de prueba: **Xiaomi 2312CRNCCL** (Android 16 / SDK 36, `armeabi-v7a` 32 bits, gama baja).
Build Android: release con R8 (`isMinifyEnabled = true`, `isShrinkResources = true`), ABIs `arm64-v8a` + `armeabi-v7a`.
Build Rust: `--release` con `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = true`.

## Tamaño

| Artefacto | Bytes | Tamaño |
|---|---:|---:|
| `app-release-unsigned.apk` (R8, 2 ABIs) | 658 958 | **0,66 MB** |
| `outrun-death.apk` publicado en `v0.3.0` (debug CI) | 1 548 224 | 1,48 MB |
| `liboutrun_core.so` arm64-v8a | 357 752 | ~349 KB |
| `liboutrun_core.so` armeabi-v7a | 247 136 | ~241 KB |

Objetivo: APK release < 5 MB → **cumplido con ~7,6× de margen**. La release publicada usa la build debug de prueba (~1,48 MB) mientras no haya keystore propio en GitHub Secrets.

Contenido del APK release: `classes.dex`, `resources.arsc`, `AndroidManifest.xml`, `lib/arm64-v8a/liboutrun_core.so`, `lib/armeabi-v7a/liboutrun_core.so`.
Archivos de audio (`mp3/wav/ogg/m4a/aac/flac`): **0**. Permisos: solo `VIBRATE` (sin `INTERNET`).

## Frame time y FPS (60 fps objetivo)

Telemetría propia en el hilo de render (media por segundo, ventana móvil):

| Escenario | FPS | Frame medio | Rust (update+render) | Copia framebuffer | Draw (registro GPU + lock/unlock) | Peor frame |
|---|---:|---:|---:|---:|---:|---:|
| Reposo con muro acercándose (sin input adb) | 59,6–60,3 | 15,3–16,6 ms | 2,4–6,6 ms | 0,4–0,6 ms | 8,6–14,3 ms | 18–25 ms |
| Avanzando con joystick (S1→S2) | 59,9–60,3 | 7,0–8,7 ms | 1,6–3,0 ms | 0,4–0,6 ms | 3,6–5,8 ms | 8,5–18,2 ms |
| Primer segundo tras abrir la app (compilación de superficie + audio) | 47–57 | 13–16 ms | 1,2–1,7 ms | 0,4–0,7 ms | 11–16 ms | ~95–131 ms una vez |

Presupuesto a 60 fps: 16,6 ms. El hilo de render corre a prioridad `THREAD_PRIORITY_DISPLAY` y el frame se mantiene en 60 fps tras el arranque; el coste de Rust sube al acercarse el muro (cortina de fuego a pantalla completa, hasta ~6,6 ms) y sigue dentro del presupuesto. La media por segundo incluye el compás de 16,6 ms del compositor; el trabajo efectivo del frame es la suma Rust + copia + draw (~11–17 ms en caliente).

### Historial de optimización

| Cambio | Efecto medido |
|---|---|
| Canvas software inicial (v0.1) | avg 16–18 ms, ~52–57 fps |
| `SurfaceHolder.lockHardwareCanvas()` (API 26+) | draw ~1,8–3,7 ms, avg 4–9 ms, **60 fps estables** |
| Base del radar y escopeta (cuerpo + bomba) pre-renderizadas en `Bitmap` | reduce trabajo por frame; escena < 7 ms de registro |
| Audio/hápticos en hilo dedicado (`FeedbackDispatcher`) | elimina picos de 45–55 ms en frames con disparos |
| Fondo por filas + texturas/sprites en tablas estáticas (v0.2) | Rust 1,2–4,4 ms con texturas 32×32, sprites 24×24 y muro de fuego |
| Muro rojo/naranja legible, ETA/radar/banner y arma de asalto (v0.3) | Rust 1,6–6,6 ms, 60 fps estables; APK release +0,96 KB respecto a v0.2 |

## Pruebas y lints

- Rust: **90 tests** (`cargo test --manifest-path core/Cargo.toml`) — mapa/tiles y colisión tangente, DDA, raycast (gradiente, texturas, sprites, muro), 5 sectores (BFS de entrada a salida, plantilla válida, avance recto con `y=8,5`), muro de muerte (gracia 2500 ms, velocidad por sector, empuje 1,0, mínimo −2,0, ETA, muerte por fuego), arma de asalto (5 perdigones × 6 de daño, ángulos fijos, cadencia 300 ms sin deriva con dt 16/17/33 ms, TTK a 5/8/12 celdas, cooldown, sin auto-fire al soltar, `pellets_hit`), entidades (Imp con telegrafía de 250 ms antes del primer golpe), explosiones con línea de visión, combo/orbes, score/bonus/extracción/rangos, determinismo, FFI (estado de 21 ints, eventos 1..9, radar con salida) y bot determinista que completa los 5 sectores y extrae.
- Kotlin: **51 tests** (`./gradlew :app:testDebugUnitTest`) — `GameEventsTest` (3), `HudRendererTest` (11: contrato de 21 ints, ETA y barra, crítico, banner S1, rango, tiempo, causa de muerte, estado de bombeo), `InputMapperTest` (9: deadzone radial 0,15 con reescalado, buffer FIRE 120 ms), `InputStateTest` (7), `RadarRendererTest` (7: salida kind 4, línea del muro, fijado al borde), `SfxGenTest` (8: 9 pistas, shot 90 ms, `WALL_WARN`), `WeaponRendererTest` (6).
- `cargo clippy --all-targets -- -D warnings`: limpio.
- `./gradlew :app:lintDebug`: **0 warnings** (suprimidos con justificación: `OldTargetApi`, `DiscouragedApi`, `ChromeOsAbiSupport`, `ObsoleteSdkInt`).

## Verificación funcional en dispositivo

- **JNI y versión:** `OutrunDeath: surfaceCreated; core v0.3.0`; `versionName=0.3.0`, `versionCode=3`; `audio synth listo: 9/9 pistas (22050 Hz PCM16)`.
- **Render y legibilidad del muro:** capturas reales en `docs/captures/v0.3/` (1650×720) y `site/assets/`: `spawn.png` (banner S1, HUD naranja `FUEGO 5.1 s`, radar con línea roja del muro detrás del jugador), `shot.png` (fogonazo, hit marker, arco de bombeo en FIRE, `SHELLS PUMPING`), `wall.png` (muro rojo/naranja a pantalla completa, chispas crema escasas, `FUEGO 1.7 s`), `critical.png` (HUD crítico rojo con ETA 1,1 s), `gameover.png` (`GAME OVER · BURNED · SECTOR 1/5`).
- **Chequeo de píxeles:** muro cálido en el 100 % de los píxeles de la vista y crema solo en el 14,7 %; línea del muro en el radar `(255, 72, 48)`; HUD crítico `(255, 90, 69)` / `(229, 57, 53)`; HUD normal naranja.
- **Muro y ETA:** al cargar S1 el muro está en `x=2,1` con `eta≈5,2–6,0 s`; sin moverse, `FUEGO` baja hasta `0,0 s` y la muerte llega a `t=6,0 s` (`wall=0,2`, `hp=0`), coherente con la gracia de 2,5 s y la ETA de ~6,05 s. La línea roja del radar permanece detrás del jugador al inicio y avanza al acercarse el fuego.
- **Arma de asalto:** pulsación corta y FIRE mantenido disparan; con el spawn alineado, un disparo abate 2 entidades (barril + Imp; test `s1_straight_shot_kills_barrel_and_imp_in_one_shot`: 275 puntos, combo x2) y empuja el muro 1,0 celda por baja; en dispositivo se observó `kills=1–2`, `score=100–250` y `FUEGO` subiendo al retroceder el muro. El botón muestra el arco de recarga de 300 ms y el estado `SHELLS READY/PUMPING`.
- **Controles:** joystick con deadzone radial de 0,15 (el knob no se mueve con toques mínimos y se reescala fuera de la zona muerta); arrastre horizontal en la mitad derecha y *fire-and-drag*; buffer de FIRE de 120 ms verificado por tests JVM.
- **Muerte y reinicio:** a los 6,0 s sin moverse aparece `GAME OVER · BURNED · SECTOR 1/5`; un toque reinicia (`run restarted seed=...`) y devuelve HUD, muro y HP a los valores iniciales sin crashes.
- **Sectores:** avance recto con joystick desde S1 cruza a S2 sin atascos (`sector=2`, `score=500`, `t=4,8 s`), validado también por el bot determinista Rust que completa los 5 sectores.
- **Récord local:** `BEST` guardado en `SharedPreferences` y visible en partidas siguientes (captura `gameover.png` con `BEST 000350 · NEW BEST`).
- **Audio:** 9 pistas en memoria (shot 90 ms, hit, explosion, hurt, pickup, sector clear, game over, extract y wall warn); sin fallos de `play()`. El aviso `WALL_WARN` se dispara como máximo cada 500 ms solo con ETA < 1,5 s (cubierto por tests; percepción auditiva manual pendiente).
- **Hápticos:** permiso `VIBRATE`; pulsos en disparo, explosión, daño, extracción, game over y aviso de proximidad del muro (18 ms) (percepción manual pendiente).
- **Pausa/reanudación:** HOME → relanzar recrea la superficie y el hilo sin crash.

## Distribución (v0.3.0)

| Elemento | Resultado |
|---|---|
| Landing GitHub Pages | https://miravosqueinteresante.github.io/outrun-death/ (workflow `pages.yml`) |
| Release | https://github.com/miravosqueinteresante/outrun-death/releases/tag/v0.3.0 |
| Asset estable | `outrun-death.apk` |
| Firma de `v0.3.0` | Fallback debug (sin secretos de firma configurados); nota visible en la Release |
| Workflow de release | `android-release.yml`: Rust tests+clippy, cargo-ndk (2 ABIs), Gradle tests+lint, verificación < 5 MB y `.so`, publicación |
| Verificación del APK descargado | Descargado de la URL estable `v0.3.0` (1 548 224 B, SHA-256 `9dcca82e3434ab3923a0996fa2b6314ded36725a7061e22451444179c5840fec`) → `adb install` en Xiaomi 2312CRNCCL → logcat `core v0.3.0`, `audio synth listo: 9/9`, 59,8–60,4 fps tras el arranque, `versionName=0.3.0` / `versionCode=3`, GAME OVER a `t=6,0 s` |

El APK release firmado con keystore propio (~0,66 MB con R8) se publicará cuando se configuren los 4 secretos `OUTRUN_KEYSTORE_BASE64`, `OUTRUN_KEYSTORE_PASSWORD`, `OUTRUN_KEY_ALIAS` y `OUTRUN_KEY_PASSWORD` (ver README → CI y release).

## Pendiente / limitaciones conocidas

- Verificación auditiva y háptica manual por el usuario (no medible por ADB).
- Sesión de rendimiento de 10 minutos (p95 ≤ 16,6 ms y 0 frames > 33 ms) pendiente de ejecución manual; las mediciones actuales cubren ventanas de 6–22 s con 60 fps estables.
- Run humana completa de los 5 sectores en dispositivo pendiente; la extracción está cubierta por el bot determinista en Rust y el overlay por pruebas previas.
- La orientación landscape fija puede ser ignorada por Android 16 en pantallas grandes (comportamiento del sistema; en teléfono funciona).
- Solo ABIs ARM; sin x86_64/ChromeOS.
- Firma de release con keystore propio pendiente (GitHub Secrets).
