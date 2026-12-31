# Outrun Death

FPS de fuga minimalista para Android: acción retro en primera persona, **5 sectores lineales A→B** con un **muro de muerte** que avanza detrás de ti, escopeta de disparo manual y runs de 45–90 segundos. Raycasting 2D (DDA) a 60 FPS en un APK release de **~0,66 MB**.

- **Núcleo:** Rust (`core/`) — máquina de estados determinista, 5 sectores autorados, muro de muerte, raycasting a framebuffer RGBA 320×180, sprites pixel-art 24×24, entidades, combo, extracción y eventos.
- **Android:** Kotlin + `SurfaceView`/Canvas con `lockHardwareCanvas()` (`android/`) — presentación del framebuffer, HUD, radar con salida, viewmodel de escopeta con manos/bombeo/fogonazo/humo, controles táctiles (joystick + FIRE con *fire-and-drag*), audio sintetizado y hápticos.
- **Distribución:** GitHub Releases (APK) + GitHub Pages (landing de presentación, sin juego online).

> **Estado:** v0.2.0 «Fuga con muro de muerte». Landing: https://miravosqueinteresante.github.io/outrun-death/ · Release: https://github.com/miravosqueinteresante/outrun-death/releases/tag/v0.2.0 · Nombre de trabajo *Outrun Death* (ver ADR-001).

## Jugabilidad

- **Fuga A→B en 5 sectores:** cada sector es un mapa 16×16 autorado con entrada al oeste y compuerta de salida al este. Entrar en la zona de salida cierra el sector (+500) y carga el siguiente; tras el 5.º se extrae (bonus +1000 y bonus de tiempo).
- **Muro de muerte:** una cortina de fuego avanza desde detrás a `0,65 + 0,08 × (sector − 1)` celdas/s (0,65 → 0,97). Cada baja lo empuja **0,75 celdas** hacia atrás (mínimo 0,4): la sangre compra distancia. Si te alcanza, mueres quemado (`BURNED`).
- **Escopeta manual (sin auto-fire, sin dash):** el botón `FIRE` dispara mientras se mantiene pulsado y para al soltarlo. 5 perdigones en cono (`−6°…+6°`), 6 de daño cada uno, alcance 14, radio `entity.radius × 1,15` y **600 ms de bombeo** entre disparos. Cada perdigón es un rayo independiente: un barril puede comerse solo parte del cono.
- **Entidades:**
  - **Imp (rojo):** persigue en línea recta (2,3 celdas/s) y golpea al contacto (12 de daño cada 700 ms).
  - **Ojo / Torreta (amarillo):** estático; dispara proyectiles lentos y esquivables (2,2 celdas/s, 8 de daño) solo con línea de visión.
  - **Barril (naranja):** estático; al recibir un disparo explota en área (radio 2,5 celdas, hasta 45 de daño) y encadena otros barriles.
- **Sangre = Combo:** cada baja sube el multiplicador (`COMBO x2`, `x3`, …) y reinicia su barra de 3 s; cada baja suelta un orbe de energía que cura 8 HP. Puntuación = `base × combo` (Imp 100, Ojo 150, Barril 75).
- **Extracción, rango y récord:** rango D/C/B/A/S según puntuación final (`<2000 / <3500 / <5500 / <8000 / ≥8000`); mejor puntuación local en `SharedPreferences` con aviso `NEW BEST`.
- **Fin de run:** overlay `EXTRACTION` (verde) o `GAME OVER` con causa `BURNED`/`KILLED`, sector, puntuación, tiempo en décimas, bajas, rango y récord; cualquier toque reinicia en el siguiente frame (~16 ms).

### Controles táctiles

| Zona | Gesto | Acción |
|---|---|---|
| Mitad izquierda | Joystick flotante (donde apoyes el dedo) | Moverse y hacer *strafe* |
| Mitad derecha | Deslizar horizontalmente | Girar la cámara (sin eje vertical) |
| Inferior derecha | Botón `FIRE` (mantener) | Disparar mientras se mantiene; el arco del botón marca el bombeo de 600 ms |
| Botón `FIRE` | Arrastrar con el mismo dedo | **Fire-and-drag**: apuntar y disparar a la vez con dos pulgares |
| Fin de run | Cualquier toque | Reiniciar |

Multi-touch: joystick, FIRE y giro usan punteros independientes por id.

## Capturas

Capturas reales del dispositivo incluidas en la landing (`site/assets/`) y en [`docs/metrics.md`](docs/metrics.md).

## Descarga

- **Landing:** https://miravosqueinteresante.github.io/outrun-death/
- **APK (última Release):** https://github.com/miravosqueinteresante/outrun-death/releases/latest/download/outrun-death.apk
- **Release v0.2.0:** https://github.com/miravosqueinteresante/outrun-death/releases/tag/v0.2.0

> `v0.2.0` es una **build de prueba firmada con clave debug** (aún no hay keystore de release en GitHub Secrets; ver [CI y release](#ci-y-release)). El APK release compilado con R8 pesa 0,66 MB; la build debug publicada pesa ~1,46 MB.

Requisitos: Android 8.0+ (API 26), ARM (`arm64-v8a` o `armeabi-v7a`), ~2 MB de almacenamiento. Sin permisos de red; solo `VIBRATE` para feedback háptico. 100 % offline.

## Arquitectura

```
┌──────────────────────────── Android (Kotlin) ────────────────────────────┐
│ MainActivity → GameSurfaceView (hilo "OutrunRender", 60 fps)             │
│   ├─ GameBridge (JNI) ──── liboutrun_core.so (Rust)                      │
│   ├─ Bitmap 320×180 ←── ByteBuffer directo (framebuffer RGBA de Rust)    │
│   ├─ HudRenderer / RadarRenderer / WeaponRenderer (Canvas hardware)      │
│   ├─ InputMapper / InputState (joystick, swipe, FIRE + fire-and-drag)    │
│   ├─ ScoreStore (SharedPreferences: mejor puntuación)                    │
│   └─ FeedbackDispatcher (hilo aparte) → AudioSynth (AudioTrack) + Haptics│
└──────────────────────────────────────────────────────────────────────────┘
┌───────────────────────────── Rust (core) ────────────────────────────────┐
│ config.rs      constantes de balance v0.2 (autoridad de ritmo)           │
│ state.rs       jugador, colisiones (move_with_slide), update fijo        │
│ map.rs         tiles tipados, from_rows, colisiones                       │
│ sectors.rs     5 plantillas 16×16, muro de muerte, orbes, combo, score,  │
│                extracción y rangos                                        │
│ entities.rs    Imp, Ojo, Barril, proyectiles, explosiones en cadena      │
│ combat.rs      escopeta manual de 5 perdigones, partículas, eventos      │
│ sprite_data.rs pixel-art 24×24 generado por core/tools/spritegen.mjs     │
│ raycast.rs     DDA + z-buffer + paredes 32×32 + sprites + muro de fuego  │
│ ffi.rs         JNI mínima: init/shutdown/update/render/frameBuffer/state/ │
│                drainEvents/radar/version                                  │
└──────────────────────────────────────────────────────────────────────────┘
```

- **Determinismo:** toda la simulación vive en Rust con PRNG xorshift32; misma semilla + mismos inputs ⇒ mismo estado (tests). Las plantillas de sector son autoradas; la semilla solo afecta a partículas y detalles cosméticos.
- **Frontera JNI mínima y sin copias:** el framebuffer (320×180×4 = 230 KB) se expone como `ByteBuffer` directo; el HUD se lee con un `IntArray` de **18 enteros**, los eventos con otro `IntArray` y el radar con un `FloatArray` de hasta 32 blips (incluye la salida como kind 4).
- **Render:** Canvas acelerado por hardware (`lockHardwareCanvas`, API 26+); el blit nearest-neighbor del framebuffer (`isFilterBitmap = false`) da el look pixelado. Paredes procedurales 32×32, sprites 24×24 con contorno oscuro, muro de fuego animado. Base del radar y escopeta (cuerpo + bomba) se pre-renderizan en `Bitmap`; textos con glyph cache de Skia.
- **Audio:** 8 SFX procedurales en PCM16 22050 Hz generados en memoria (sin archivos de audio: shot, hit, explosion, hurt, pickup, sector clear, game over, extract) y reproducidos con `AudioTrack` MODE_STATIC precargado en un hilo dedicado.
- **Hápticos:** `VibratorManager`/`Vibrator` con `VibrationEffect.createOneShot` y amplitud por defecto; pulsos en disparo, explosión, daño, extracción y game over.

## Métricas medidas

Dispositivo de prueba: **Xiaomi 2312CRNCCL** (Android 16, SDK 36, `armeabi-v7a` de 32 bits, gama baja). Build release con R8 (`minifyEnabled` + `shrinkResources`), 2 ABIs.

| Métrica | Valor |
|---|---|
| APK release (sin firmar, `arm64-v8a` + `armeabi-v7a`) | **657 998 B (0,66 MB)** |
| APK debug (publicado en `v0.2.0`) | 1 530 944 B (1,46 MB) |
| Tamaño de `liboutrun_core.so` | ~356 KB (`arm64-v8a`), ~246 KB (`armeabi-v7a`) |
| FPS en partida | **60,0–60,3 fps**; avg 3,0–8,2 ms en régimen normal; worst 4–20 ms |
| Reparto del frame | Rust (update+render) 1,2–4,4 ms · copia framebuffer 0,3–0,5 ms · draw/registro GPU 1,2–6,8 ms |
| Archivos de audio en el APK | 0 |
| Permisos | solo `VIBRATE` |
| Tests | 79 Rust (`cargo test`) + 39 Kotlin (`testDebugUnitTest`) |
| Lints | `cargo clippy -D warnings` limpio · `lintDebug` 0 warnings |

Notas de rendimiento: el raycasting de 320×180 corre en Rust release (`opt-level="z"`, LTO, `strip`, `panic="abort"`). El render en Android usa `lockHardwareCanvas()`; con Canvas software el frame quedaba en ~17–18 ms (~55 fps) en este dispositivo. Los SFX y hápticos se despachan desde un hilo aparte para que `AudioTrack`/`Vibrator` no añadan stutter. Detalle completo en [`docs/metrics.md`](docs/metrics.md).

## Estructura

```
core/        Crate Rust `outrun-core` (cdylib + rlib) + core/tools/spritegen.mjs
android/     Proyecto Gradle/Kotlin (SurfaceView + Canvas, sin Compose)
site/        Landing para GitHub Pages
docs/        Contexto, ADRs, spec, plan y métricas
.github/     Workflows de CI/Pages/Release
```

## Toolchain

- Rust stable (probado con 1.101.0) + targets Android + `cargo-ndk 4.1.2`
- Android NDK r29 (`29.0.14206865`)
- JDK 21 (toolchain Kotlin/Java 17), Android SDK (`compileSdk 37.1`, `targetSdk 36`, `minSdk 26`)
- Gradle wrapper 9.9.2, AGP 9.5.3, Kotlin 2.4.21, JUnit 4.13.2
- Node.js (solo para regenerar `core/src/sprite_data.rs` y los SVG de la landing)

## Comandos

```bash
# --- Núcleo Rust ---
cargo test --manifest-path core/Cargo.toml
cargo clippy --manifest-path core/Cargo.toml --all-targets -- -D warnings

# Regenerar pixel-art 24×24 (core/src/sprite_data.rs) desde el generador
node core/tools/spritegen.mjs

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

- **Los 4 presentes** → `assembleRelease` firmado con el keystore (R8 + shrinkResources, ~0,66 MB) y se publica ese APK.
- **Ninguno presente** → se publica el APK **debug** de prueba (~1,46 MB) con un `::warning::` y una nota en la Release (es lo que pasó con `v0.1.0` y `v0.2.0`).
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

Para cortar una release: `git tag v0.2.1 && git push origin v0.2.1` (o `gh workflow run android-release.yml -f version=v0.2.1`).

## Landing (GitHub Pages)

`site/` es HTML + CSS + JS estáticos sin dependencias externas ni fuentes remotas: dirección visual arcade/brutalista (paleta sangre/naranja, pixel-art, marcos CRT), wordmark y sprites SVG generados desde los mismos datos pixel-art del juego (`core/src/sprite_data.rs`), capturas reales del dispositivo y métricas honestas. Lighthouse (sobre HTTP): **Accesibilidad 100 · Best Practices 100 · SEO 100**.

## Documentación

- [Contexto del proyecto](contexto_del_proyecto_outrun_death.md)
- [ADR-001: nombre de trabajo](docs/decisions/ADR-001-nombre-de-trabajo-outrun-death.md)
- [ADR-002: arquitectura Rust + Kotlin/Canvas](docs/decisions/ADR-002-arquitectura-rust-kotlin.md)
- [Spec v0.2: Fuga con muro de muerte](docs/superpowers/specs/2026-12-30-rediseno-fuga-muro-muerte-design.md)
- [Plan v0.2](docs/superpowers/plans/2026-12-30-rediseno-v0.2-fuga-muro-muerte.md)
- [Spec del MVP v0.1](docs/specs/2026-12-30-outrun-death-mvp.md)
- [Métricas y verificación](docs/metrics.md)

## Licencia

[MIT](LICENSE) © 2026 miravosqueinteresante
