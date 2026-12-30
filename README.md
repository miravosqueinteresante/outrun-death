# Outrun Death

Arena FPS minimalista para Android: acción retro en primera persona, partidas de 45–90 segundos, raycasting 2D (DDA) a 60 FPS y un APK release de **~0,6 MB**.

- **Núcleo:** Rust (`core/`) — máquina de estados determinista, raycasting a framebuffer RGBA 320×180, entidades, oleadas, combo y eventos.
- **Android:** Kotlin + `SurfaceView`/Canvas con `lockHardwareCanvas()` (`android/`) — presentación del framebuffer, HUD, radar, viewmodel de escopeta, controles táctiles, audio sintetizado y hápticos.
- **Distribución:** GitHub Releases (APK) + GitHub Pages (landing de presentación, sin juego online).

> **Estado:** MVP v0.1.0 publicado. Landing: https://miravosqueinteresante.github.io/outrun-death/ · Release: https://github.com/miravosqueinteresante/outrun-death/releases/tag/v0.1.0 · Nombre de trabajo *Outrun Death* (ver ADR-001).

## Jugabilidad

- **Sangre = Combo:** cada baja sube el multiplicador (`COMBO x2`, `x3`, …) y reinicia su barra de 3 s; quedarse quieto o dejar de matar lo resetea. Cada baja suelta un orbe de energía que cura 8 HP.
- **Auto-fire:** la escopeta dispara sola cuando un enemigo cruza el centro de la mira (cadencia 280 ms, daño 12). No hay botón de disparo.
- **Dash:** esquiva rápida (130 ms, 9 celdas/s) con cooldown de 900 ms; botón circular con progreso visible.
- **Entidades:**
  - **Imp (rojo):** persigue al jugador y golpea al contacto (12 de daño cada 700 ms).
  - **Ojo / Torreta (amarillo):** estático; dispara proyectiles lentos y esquivables (2,2 celdas/s, 8 de daño) solo con línea de visión.
  - **Barril (naranja):** estático; al recibir un disparo explota en área (radio 2,5 celdas, hasta 45 de daño) y encadena otros barriles.
- **Oleadas infinitas:** composición creciente y determinista por semilla (`wave_plan`), spawns lejos del jugador e intermisión de 1,5 s entre oleadas.
- **Muerte y reinicio:** overlay `GAME OVER` con resumen; cualquier toque reinicia la partida en el siguiente frame (~16 ms).

### Controles táctiles

| Zona | Gesto | Acción |
|---|---|---|
| Mitad izquierda | Joystick flotante (donde apoyes el dedo) | Moverse y hacer *strafe* |
| Mitad derecha | Deslizar horizontalmente | Girar la cámara (sin eje vertical) |
| Inferior derecha | Botón `DASH` | Dash con cooldown visible |
| Game over | Cualquier toque | Reiniciar |

Multi-touch: joystick, giro y botón DASH usan punteros independientes.

## Capturas

Capturas reales del dispositivo incluidas en la landing (`site/assets/`) y en [`docs/metrics.md`](docs/metrics.md).

## Descarga

- **Landing:** https://miravosqueinteresante.github.io/outrun-death/
- **APK (última Release):** https://github.com/miravosqueinteresante/outrun-death/releases/latest/download/outrun-death.apk
- **Release v0.1.0:** https://github.com/miravosqueinteresante/outrun-death/releases/tag/v0.1.0

> `v0.1.0` es una **build de prueba firmada con clave debug** (aún no hay keystore de release en GitHub Secrets; ver [CI y release](#ci-y-release)). El APK release compilado con R8 pesa 0,59 MB; la build debug publicada pesa 1,43 MB.

Requisitos: Android 8.0+ (API 26), ARM (`arm64-v8a` o `armeabi-v7a`), ~2 MB de almacenamiento. Sin permisos de red; solo `VIBRATE` para feedback háptico. 100 % offline.

## Arquitectura

```
┌──────────────────────────── Android (Kotlin) ────────────────────────────┐
│ MainActivity → GameSurfaceView (hilo "OutrunRender", 60 fps)             │
│   ├─ GameBridge (JNI) ──► liboutrun_core.so (Rust)                       │
│   ├─ Bitmap 320×180 ◄── ByteBuffer directo (framebuffer RGBA de Rust)    │
│   ├─ HudRenderer / RadarRenderer / WeaponRenderer (Canvas hardware)      │
│   ├─ InputMapper / InputState (joystick, swipe, DASH)                    │
│   └─ FeedbackDispatcher (hilo aparte) ─► AudioSynth (AudioTrack) + Haptics│
└──────────────────────────────────────────────────────────────────────────┘
┌────────────────────────────── Rust (core) ───────────────────────────────┐
│ state.rs      jugador, dash, colisiones (move_with_slide), update fijo   │
│ map.rs        arena 16×16 simétrica con 4 columnas de cobertura          │
│ entities.rs   Imp, Ojo, Barril, proyectiles, explosiones en cadena       │
│ combat.rs     auto-fire (find_aim_target/hitscan), partículas, feedback  │
│ waves.rs      oleadas deterministas, combo, score, orbes                 │
│ raycast.rs    DDA + z-buffer + billboards procedurales → framebuffer RGBA│
│ ffi.rs        JNI mínima: init/shutdown/update/render/frameBuffer/state/  │
│               drainEvents/radar/version                                  │
└──────────────────────────────────────────────────────────────────────────┘
```

- **Determinismo:** toda la simulación vive en Rust con PRNG xorshift32; misma semilla + mismos inputs ⇒ mismo estado (tests).
- **Frontera JNI mínima y sin copias:** el framebuffer (320×180×4 = 230 KB) se expone como `ByteBuffer` directo; el HUD se lee con un `IntArray` de 13 enteros, los eventos con otro `IntArray` y el radar con un `FloatArray` de hasta 32 blips.
- **Render:** Canvas acelerado por hardware (`lockHardwareCanvas`, API 26+); el blit nearest-neighbor del framebuffer (`isFilterBitmap = false`) da el look pixelado. Base del radar y escopeta se pre-renderizan en `Bitmap`; textos con glyph cache de Skia.
- **Audio:** 8 SFX procedurales en PCM16 22050 Hz generados en memoria (sin archivos de audio) y reproducidos con `AudioTrack` MODE_STATIC precargado en un hilo dedicado.
- **Hápticos:** `VibratorManager`/`Vibrator` con `VibrationEffect.createOneShot` y amplitud por defecto.

## Métricas medidas

Dispositivo de prueba: **Xiaomi 2312CRNCCL** (Android 16, SDK 36, `armeabi-v7a` de 32 bits, gama baja). Build release con R8 (`minifyEnabled` + `shrinkResources`), 2 ABIs.

| Métrica | Valor |
|---|---|
| APK release (sin firmar, `arm64-v8a` + `armeabi-v7a`) | **615,6 KB (0,59 MB)** |
| APK release firmado (clave debug, prueba local) | 624,3 KB (0,61 MB) |
| APK debug (publicado en `v0.1.0`) | 1 504 872 B (1,43 MB) |
| APK debug local | 1,68 MB |
| Tamaño de `liboutrun_core.so` | ~317 KB (`arm64-v8a`), ~218 KB (`armeabi-v7a`) |
| FPS en partida (release, idle) | **60,0–60,2 fps**; avg 4,2–7,7 ms; worst 7–10 ms |
| Reparto del frame | Rust (update+render) 2,2–4,8 ms · copia framebuffer 0,25–0,4 ms · draw/registro GPU 0,9–2,7 ms |
| Archivos de audio en el APK | 0 |
| Permisos | solo `VIBRATE` |
| Tests | 69 Rust (`cargo test`) + 22 Kotlin (`testDebugUnitTest`) |
| Lints | `cargo clippy -D warnings` limpio · `lintDebug` 0 warnings |

Notas de rendimiento: el raycasting de 320×180 corre en Rust release (`opt-level="z"`, LTO, `strip`, `panic="abort"`). El render en Android usa `lockHardwareCanvas()`; con Canvas software el frame quedaba en ~17–18 ms (~55 fps) en este dispositivo. Los SFX y hápticos se despachan desde un hilo aparte para que `AudioTrack`/`Vibrator` no añadan stutter.

## Estructura

```
core/        Crate Rust `outrun-core` (cdylib + rlib)
android/     Proyecto Gradle/Kotlin (SurfaceView + Canvas, sin Compose)
site/        Landing para GitHub Pages (Fase 3)
docs/        Contexto, ADRs, spec, plan y métricas
.github/     Workflows de CI/Pages/Release (Fase 3)
```

## Toolchain

- Rust stable (probado con 1.101.0) + targets Android + `cargo-ndk 4.1.2`
- Android NDK r29 (`29.0.14206865`)
- JDK 21 (toolchain Kotlin/Java 17), Android SDK (`compileSdk 37.1`, `targetSdk 36`, `minSdk 26`)
- Gradle wrapper 9.9.2, AGP 9.5.3, Kotlin 2.4.21, JUnit 4.13.2

## Comandos

```bash
# --- Núcleo Rust ---
cargo test --manifest-path core/Cargo.toml
cargo clippy --manifest-path core/Cargo.toml --all-targets -- -D warnings

# Compilar liboutrun_core.so para Android (desde core/)
export ANDROID_NDK_HOME=/ruta/al/ndk/29.0.14206865
cargo ndk -t arm64-v8a -t armeabi-v7a -o ../android/app/src/main/jniLibs build --release

# --- Android (desde android/; en Windows: gradlew.bat) ---
./gradlew :app:testDebugUnitTest
./gradlew :app:lintDebug
./gradlew :app:assembleDebug        # app/build/outputs/apk/debug/app-debug.apk
./gradlew :app:assembleRelease      # firmado si hay variables OUTRUN_*; si no, unsigned

# --- Release firmado localmente ---
export OUTRUN_KEYSTORE=/ruta/release.keystore
export OUTRUN_KEYSTORE_PASSWORD=...
export OUTRUN_KEY_ALIAS=...
export OUTRUN_KEY_PASSWORD=...
./gradlew :app:assembleRelease

# --- Landing local ---
cd site && npx serve .        # o: node -e "servidor estático simple en :8080"

# --- Regenerar assets SVG de la landing (wordmark, sprites, favicon) ---
node site/tools/generate-assets.mjs
```

El proyecto Android necesita `android/local.properties` con `sdk.dir=...` (ignorado por git).

## CI y release

Workflows en `.github/workflows/`:

- **`pages.yml`** — en cada push a `main` que toque `site/**` (o manual): publica `site/` en GitHub Pages. Pages está configurado con `build_type=workflow`.
- **`android-release.yml`** — en tags `v*` o `workflow_dispatch` (input `version`): instala Rust + targets + `cargo-ndk` + NDK r29 + JDK 21 + Android SDK; corre `cargo test`, `cargo clippy -D warnings`, `testDebugUnitTest` y `lintDebug`; compila los `.so` de ambas ABIs; ensambla el APK; verifica que pese < 5 MB y contenga `lib/arm64-v8a/liboutrun_core.so` y `lib/armeabi-v7a/liboutrun_core.so`; y publica la Release con el asset estable **`outrun-death.apk`** más SHA-256 y notas.

### Firma del release

El workflow lee 4 secretos del repositorio (Settings → Secrets and variables → Actions):

| Secreto | Contenido |
|---|---|
| `OUTRUN_KEYSTORE_BASE64` | `base64 -w0 release.keystore` (keystore PKCS12/JKS) |
| `OUTRUN_KEYSTORE_PASSWORD` | contraseña del keystore |
| `OUTRUN_KEY_ALIAS` | alias de la clave |
| `OUTRUN_KEY_PASSWORD` | contraseña de la clave |

Comportamiento:

- **Los 4 presentes** → `assembleRelease` firmado con el keystore (R8 + shrinkResources, ~0,6 MB) y se publica ese APK.
- **Ninguno presente** → se publica el APK **debug** de prueba (~1,43 MB) con un `::warning::` y una nota en la Release (es lo que pasó con `v0.1.0`).
- **Configuración parcial** → el workflow falla con un error claro indicando qué secretos faltan.

Ejemplo para generar el keystore (guardarlo fuera del repo; p. ej. `%USERPROFILE%\.android\outrun-release.keystore`):

```bash
keytool -genkeypair -v -keystore outrun-release.keystore -alias outrun -keyalg RSA -keysize 2048 -validity 10000
base64 -w0 outrun-release.keystore   # pegar como OUTRUN_KEYSTORE_BASE64
gh secret set OUTRUN_KEYSTORE_BASE64 --repo miravosqueinteresante/outrun-death < keystore.b64
gh secret set OUTRUN_KEYSTORE_PASSWORD --repo miravosqueinteresante/outrun-death
gh secret set OUTRUN_KEY_ALIAS --repo miravosqueinteresante/outrun-death
gh secret set OUTRUN_KEY_PASSWORD --repo miravosqueinteresante/outrun-death
```

Para cortar una release: `git tag v0.1.1 && git push origin v0.1.1` (o `gh workflow run android-release.yml -f version=v0.1.1`).

## Landing (GitHub Pages)

`site/` es HTML + CSS + JS estáticos sin dependencias externas ni fuentes remotas: dirección visual arcade/brutalista (paleta sangre/naranja, pixel-art, marcos CRT), wordmark y sprites SVG generados desde los mismos patrones del juego, capturas reales del dispositivo y métricas honestas. Lighthouse (sobre HTTP): **Accesibilidad 100 · Best Practices 100 · SEO 100**.

## Documentación

- [Contexto del proyecto](contexto_del_proyecto_outrun_death.md)
- [ADR-001: nombre de trabajo](docs/decisions/ADR-001-nombre-de-trabajo-outrun-death.md)
- [ADR-002: arquitectura Rust + Kotlin/Canvas](docs/decisions/ADR-002-arquitectura-rust-kotlin.md)
- [Spec del MVP](docs/specs/2026-12-30-outrun-death-mvp.md)
- [Plan de implementación](docs/plans/2026-12-30-outrun-death-mvp.md)
- [Métricas y verificación](docs/metrics.md)

## Licencia

[MIT](LICENSE) © 2026 miravosqueinteresante
