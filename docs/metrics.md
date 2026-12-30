# Métricas y verificación — Outrun Death MVP

Fecha de medición: 2026-12-30.
Dispositivo de prueba: **Xiaomi 2312CRNCCL** (Android 16 / SDK 36, `armeabi-v7a` 32 bits, gama baja).
Build Android: release con R8 (`isMinifyEnabled = true`, `isShrinkResources = true`), ABIs `arm64-v8a` + `armeabi-v7a`.
Build Rust: `--release` con `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = true`.

## Tamaño

| Artefacto | Bytes | Tamaño |
|---|---:|---:|
| `app-release-unsigned.apk` (R8, 2 ABIs) | 615 606 | **0,59 MB** |
| `outrun-release-test.apk` (release + firma debug + zipalign) | 624 313 | 0,60 MB |
| `app-debug.apk` | 1 684 177 | 1,61 MB |
| `liboutrun_core.so` arm64-v8a | ~316 728 | ~309 KB |
| `liboutrun_core.so` armeabi-v7a | ~218 392 | ~213 KB |

Objetivo del MVP: APK release < 5 MB → **cumplido con ~8× de margen**.

Contenido del APK release: `classes.dex`, `resources.arsc`, `AndroidManifest.xml`, `lib/arm64-v8a/liboutrun_core.so`, `lib/armeabi-v7a/liboutrun_core.so`.
Archivos de audio (`mp3/wav/ogg/m4a/aac/flac`): **0**. Permisos: solo `VIBRATE` (sin `INTERNET`).

## Frame time y FPS (release, 60 fps objetivo)

Telemetría propia en el hilo de render (media por segundo, ventana móvil):

| Escenario | FPS | Frame medio | Rust (update+render) | Copia framebuffer | Draw (registro GPU + lock/unlock) | Peor frame |
|---|---:|---:|---:|---:|---:|---:|
| Release idle / combate (sin input adb) | 60,0–60,2 | 4,2–7,7 ms | 2,2–4,8 ms | 0,24–0,38 ms | 0,9–2,7 ms | 7–10 ms |
| Release durante inyección `adb input` (proceso extra en el móvil) | 58–62 | 9–17 ms | 2,3–3,8 ms | 0,3–4,3 ms | 2–13 ms | hasta ~190 ms (contención de CPU por `input`) |

Presupuesto a 60 fps: 16,6 ms. En régimen normal el trabajo por frame queda en **4–8 ms**, con el hilo de render a prioridad `THREAD_PRIORITY_DISPLAY`.

### Historial de optimización

| Cambio | Efecto medido |
|---|---|
| Canvas software inicial (320×180 → 1280×720, drawBitmap + HUD/arma/radar en software) | avg 16–18 ms, ~52–57 fps (`blit` 6,3 ms + present 4,7 ms + escena 2,9 ms + HUD 1,2 ms) |
| `CachedText` (bitmaps de texto) y limpieza de barras con rects | **descartado**: peor que el glyph cache de Skia y que `drawColor` |
| `PixelFormat.OPAQUE` (canvas RGB_565) | **descartado**: conversión por píxel, blit 26 ms, ~25 fps |
| `SurfaceHolder.lockHardwareCanvas()` (API 26+) | draw ~1,8–3,7 ms, avg 4–9 ms, **60 fps estables** |
| Base del radar y escopeta pre-renderizadas en `Bitmap` | reduce trabajo por frame (escena < 0,7 ms de registro) |
| Audio/hápticos en hilo dedicado (`FeedbackDispatcher`) | elimina picos de 45–55 ms en frames con disparos |

## Pruebas y lints

- Rust: **69 tests** (`cargo test --manifest-path core/Cargo.toml`) — mapa, colisiones, dash, DDA, billboards, entidades, barriles en cadena, oleadas, combo, orbes, auto-fire, bot que despeja la oleada 1, determinismo, FFI (estado, eventos, radar).
- Kotlin: **22 tests** (`./gradlew :app:testDebugUnitTest`) — `InputMapperTest` (6), `InputStateTest` (3), `HudRendererTest` (3), `RadarRendererTest` (3), `WeaponRendererTest` (2), `SfxGenTest` (5).
- `cargo clippy --all-targets -- -D warnings`: limpio.
- `./gradlew :app:lintDebug`: **0 warnings** (suprimidos con justificación: `OldTargetApi`, `DiscouragedApi`, `ChromeOsAbiSupport`, `ObsoleteSdkInt`).

## Verificación funcional en dispositivo

- **JNI:** `OutrunDeath: surfaceCreated; core v0.1.0` (también en release con R8).
- **Render:** capturas con paredes sombreadas por niebla, techo negro, suelo gris, billboards Imp/Ojo/Barril, proyectiles, orbes y chispas. Colores verificados por muestreo de píxeles.
- **Controles:** joystick (knob visible y desplazamiento), swipe de giro (cambio de perspectiva), DASH (estado cooldown → listo).
- **Combate:** telemetría `kills=1 score=75 combo=1`, barriles en cadena, hit marker/flash; bot determinista completa oleada 1 → oleada 2.
- **Muerte/reinicio:** overlay GAME OVER, `run restarted seed=62102`, HUD de vuelta, sin crashes.
- **Audio:** `audio synth listo: 8/8 pistas (22050 Hz PCM16)` en logcat; sin fallos de `play()`. Escucha manual pendiente de confirmación.
- **Hápticos:** permiso `VIBRATE: granted=true`; pulsos implementados (percepción manual pendiente).
- **Pausa/reanudación:** HOME → relanzar recrea la superficie y el hilo sin crash.

## Distribución (v0.1.0, 2026-12-30)

| Elemento | Resultado |
|---|---|
| Landing GitHub Pages | https://miravosqueinteresante.github.io/outrun-death/ — HTTP 200; workflow `pages.yml` en verde (run 52785531350 con Node 24) |
| Lighthouse (sobre HTTP) | Accesibilidad **100** · Best Practices **100** · SEO **100**, 0 fallos |
| Release | https://github.com/miravosqueinteresante/outrun-death/releases/tag/v0.1.0 |
| Asset estable | `outrun-death.apk` — 1 504 872 bytes (1469 KB en notas de release) |
| Firma de `v0.1.0` | **Fallback debug** (sin secretos de firma configurados); nota visible en la Release |
| SHA-256 del APK | `bde9d54c3d4537903d9fe4dbcf3169eec7d957795908d51c59320ab47dc44880` |
| Workflow de release | run 52786746006 en verde: Rust tests+clippy, cargo-ndk (2 ABIs), Gradle tests+lint, verificación < 5 MB y `.so`, publicación |
| Verificación del APK descargado | Descargado de la URL estable → `adb install` OK en Xiaomi 2312CRNCCL → logcat `core v0.1.0`, `audio synth listo: 8/8`, 60 fps, bajas y score |

El APK release firmado con keystore propio (~0,6 MB con R8) se publicará cuando se configuren los 4 secretos `OUTRUN_KEYSTORE_BASE64`, `OUTRUN_KEYSTORE_PASSWORD`, `OUTRUN_KEY_ALIAS` y `OUTRUN_KEY_PASSWORD` (ver README → CI y release).

## Pendiente / limitaciones conocidas

- Verificación auditiva y háptica manual por el usuario (no medible por ADB).
- La orientación landscape fija puede ser ignorada por Android 16 en pantallas grandes (comportamiento del sistema; en teléfono funciona).
- Solo ABIs ARM; sin x86_64/ChromeOS.
- Firma de release con keystore propio pendiente (Fase 3, GitHub Secrets).
