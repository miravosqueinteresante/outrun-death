# Spec: Outrun Death — MVP (Arena FPS Android con núcleo Rust)

## Objective
Construir el MVP jugable de **Outrun Death**: un FPS de arena retro para Android, offline-first, con partidas de 45–90 segundos, raycasting 2D DDA a 60 FPS, controles táctiles sin fricción y feedback arcade; con **núcleo determinista en Rust** y **capa Android en Kotlin/Canvas**, APK < 5 MB, distribuido vía GitHub Releases y presentado en GitHub Pages.

**Usuario:** jugador móvil que busca acción arcade inmediata en sesiones cortas.

**Éxito del MVP:**
- Se puede jugar una run completa en un dispositivo Android: moverse/strafear, girar, auto-fire, dash, matar Imp/Ojo/Barril, encadenar combo, sobrevivir oleadas, morir y reiniciar al instante.
- El APK release pesa **< 5 MB**.
- El juego corre a **60 FPS** (frame time ≤ 16,6 ms) en un dispositivo Android medio.
- La máquina de estados se prueba de forma determinista con `cargo test`.
- La landing de GitHub Pages presenta el juego y descarga el APK desde GitHub Releases.

## Assumptions (a confirmar si algo no coincide)
1. Repositorio GitHub público: `miravosqueinteresante/outrun-death`; Pages en `https://miravosqueinteresante.github.io/outrun-death/`; no hay juego web online.
2. Application ID: `com.outrundeath.game`; `minSdk 26`, `compileSdk 37.1`, `targetSdk 36`.
3. ABIs del MVP: `arm64-v8a` y `armeabi-v7a` (el dispositivo de prueba Xiaomi 2312CRNCCL es 32-bit; APK release 0,59 MB, debug ~1,4–1,7 MB).
4. Sin Compose ni librerías Android pesadas: `SurfaceView`/`Canvas` + APIs oficiales.
5. Sin assets externos: texturas/sprites procedurales y audio sintetizado por código (osciladores/ruido).
6. Pantalla en orientación **landscape** (arena FPS horizontal); se ignora el eje vertical de cámara.
7. Rust se instala localmente (stable) + targets Android + `cargo-ndk`; NDK se instala vía `sdkmanager`/Android CLI.
8. Nombre **Outrun Death** es de trabajo; la verificación de marca/tiendas queda pendiente.

## Tech Stack
- **Núcleo:** Rust (stable, edición 2021/2024) — crate `outrun-core`, `crate-type = ["cdylib", "rlib"]`.
- **Android:** Kotlin + Android Views (`SurfaceView`, `Canvas`, `Choreographer`), Gradle (wrapper), AGP 9.5.3, JDK 21; `cargo-ndk` para compilar `.so`; NDK LTS instalado por SDK Manager.
- **Rust crates:** mínimos; JNI solo si hace falta (`jni` crate o FFI C con `#[no_mangle] extern "C"`); sin motores gráficos.
- **CI/CD:** GitHub Actions (`pages.yml`, `android-release.yml`).
- **Landing:** HTML + CSS + JS estático en `site/`.

## Commands
```bash
# Rust: tests / lint / build (host)
cargo test --manifest-path core/Cargo.toml
cargo clippy --manifest-path core/Cargo.toml --all-targets -- -D warnings

# Rust -> Android (desde core/, output a jniLibs de Android)
cargo ndk -t arm64-v8a -o ../android/app/src/main/jniLibs build --release
cargo ndk -t arm64-v8a -o ../android/app/src/main/jniLibs build   # debug

# Android: debug/release APK (desde android/)
./gradlew.bat :app:assembleDebug
./gradlew.bat :app:assembleRelease
./gradlew.bat :app:lintDebug

# Landing local (desde site/)
npx serve .          # o: python -m http.server 8080

# Repo / release
git status
gh release view --repo miravosqueinteresante/outrun-death
```

## Project Structure
```
Shooter/
├── contexto_del_proyecto_outrun_death.md
├── docs/
│   ├── decisions/
│   │   ├── ADR-001-nombre-de-trabajo-outrun-death.md
│   │   └── ADR-002-arquitectura-rust-kotlin.md
│   ├── specs/2026-12-30-outrun-death-mvp.md
│   └── plans/2026-12-30-outrun-death-mvp.md
├── core/                                  # Rust
│   ├── Cargo.toml
│   └── src/
│       ├── lib.rs                         # API pública + tests
│       ├── state.rs                       # GameState, tick determinista
│       ├── config.rs                      # constantes de balance
│       ├── map.rs                         # arena 16x16, colisión
│       ├── player.rs                      # movimiento, dash, vida
│       ├── entities.rs                    # Imp, Ojo/Torreta, Barril, proyectiles
│       ├── waves.rs                       # oleadas, spawner, combo, score
│       ├── raycast.rs                     # DDA + framebuffer 320x180
│       └── ffi.rs                         # API C/JNI mínima
├── android/                               # Gradle/Kotlin
│   ├── settings.gradle.kts
│   ├── build.gradle.kts
│   ├── gradle/libs.versions.toml
│   └── app/
│       ├── build.gradle.kts
│       └── src/main/
│           ├── AndroidManifest.xml
│           ├── java/com/outrundeath/game/
│           │   ├── MainActivity.kt
│           │   ├── GameSurfaceView.kt     # SurfaceView + Canvas + loop
│           │   ├── GameBridge.kt          # JNI a outrun-core
│           │   ├── HudRenderer.kt         # HUD, minimapa, controles
│           │   ├── TouchInput.kt          # joystick, swipe, DASH
│           │   └── AudioSynth.kt          # AudioTrack + SFX procedurales
│           └── res/ (icono, tema, strings)
├── site/                                  # GitHub Pages (landing)
│   ├── index.html
│   ├── styles.css
│   └── assets/
└── .github/workflows/
    ├── pages.yml
    └── android-release.yml
```

## Code Style
Rust: estado puro y determinista; sin `unsafe` salvo en la frontera FFI; tests junto a cada módulo.

```rust
// core/src/state.rs
pub struct GameState {
    pub tick: u64,
    pub player: Player,
    pub entities: Vec<Entity>,
    pub wave: u32,
    pub combo: u32,
    pub comboTimerMs: u32,
    pub score: u32,
    pub rng: u32,
}

impl GameState {
    /// Avanza la simulación exactamente `dt_ms` (fixed-step desde el host).
    pub fn update(&mut self, input: InputFrame, dt_ms: u32) { /* ... */ }
}
```

Kotlin: capa fina; el hilo de UI no hace lógica de juego; el puente JNI solo mueve primitivos y buffers.

```kotlin
// android/.../GameBridge.kt
object GameBridge {
    init { System.loadLibrary("outrun_core") }
    external fun init(width: Int, height: Int, seed: Int)
    external fun update(dtMs: Int, moveX: Float, moveY: Float, turnDelta: Float, dash: Boolean)
    external fun render(buffer: java.nio.ByteBuffer)
    external fun state(out: IntArray) // wave, combo, comboTimer, score, hp, ...
}
```

Convenciones: nombres en inglés en código; constantes de balance en `config.rs`; sin `unwrap()` en FFI; comentarios solo para el *por qué*.

## Testing Strategy
- **Rust unit tests (`cargo test`)** — obligatorios para lógica:
  - Movimiento/colisión contra paredes del mapa 16×16.
  - DDA: rayos conocidos (pared a distancia conocida, dirección cardinal/diagonal, niebla).
  - Entidades: Imp persigue, Ojo dispara proyectiles lentos, Barril explota por AoE al recibir disparo.
  - Oleadas/spawner deterministas con semilla fija.
  - Combo: sube con baja, resetea a los 3000 ms, orbe cura, score.
  - Dash: cooldown, distancia, invulnerabilidad si aplica.
  - Auto-fire: dispara solo cuando enemigo cruza la mira horizontal.
  - Determinismo: misma semilla + mismos inputs ⇒ mismo estado (hash/compare) tras N ticks.
- **Rust integración/FFI:** test de la API exportada (init/update/render/state) desde host.
- **Kotlin unit tests (JUnit)** para mapeo de input táctil y lectura de estado del HUD (sin Android si es posible).
- **Manual en dispositivo/emulador:** 60 fps, controles, HUD, audio, hápticos, reinicio < 300 ms.
- Sin objetivo de cobertura numérico; toda regla de juego nueva requiere test.

## Boundaries
- **Always:** correr `cargo test` antes de commitear; mantener el núcleo determinista y testeable; actualizar spec/ADR si cambia una decisión; medir tamaño de APK y frame time; mantener el APK sin permisos de red.
- **Ask first:** agregar dependencias (Rust o Gradle) fuera de las acordadas; cambiar el puente JNI/FFI; cambiar `applicationId`, `minSdk`/`targetSdk`; cambiar CI, firma de release o configuración de Pages; agregar ABIs.
- **Never:** commitear secretos/keystore; romper el límite de 5 MB sin avisar; introducir assets pesados o audio externo; reemplazar Canvas por un motor pesado; tocar la marca DOOM como nombre del producto; borrar tests fallidos sin aprobación.

## Success Criteria
1. `cargo test --manifest-path core/Cargo.toml` pasa al 100%.
2. `./gradlew.bat :app:assembleRelease` genera APK firmado < 5 MB (arm64-v8a).
3. En dispositivo/emulador: menú→partida→oleadas→muerte→reinicio funciona; combo sube y resetea a 3 s; las 3 entidades funcionan; auto-fire, dash, joystick, swipe y HUD operativos.
4. Frame time ≤ 16,6 ms (60 FPS) en dispositivo medio; sin asignaciones por frame en el camino caliente de render.
5. Audio sintetizado y hápticos funcionando; cero archivos de audio externos.
6. Landing en Pages con botón de descarga que apunta al APK de la última Release; release `v0.1.0` con `outrun-death.apk` descargable.
7. README con quick start, comandos, arquitectura y métricas medidas.

## Open Questions (resueltas el 2026-12-30)

- **Licencia:** MIT (aprobada; `LICENSE` en el repo).
- **Firma release:** APK debug para las primeras pruebas (`v0.1.0` publicada como build de prueba); keystore propio en GitHub Secrets (`OUTRUN_KEYSTORE_BASE64`, `OUTRUN_KEYSTORE_PASSWORD`, `OUTRUN_KEY_ALIAS`, `OUTRUN_KEY_PASSWORD`) pendiente de configurar por el humano para publicar el release firmado (~0,6 MB). El workflow hace fallback documentado a debug si no hay secretos y falla claro si la configuración es parcial.
- **`applicationId` y orientación:** aprobados `com.outrundeath.game` y landscape (`sensorLandscape`).
- **Marca:** "Outrun Death" aceptado como nombre de trabajo para landing y release, con descargo de afiliación en la landing; verificación formal de marca pendiente antes de difundir masivamente (ADR-001).

## Estado de éxito (2026-12-30)

1. `cargo test --manifest-path core/Cargo.toml` — **69 tests OK**.
2. `./gradlew :app:assembleRelease` — **0,59 MB** (R8, `arm64-v8a` + `armeabi-v7a`); release firmado con clave debug local 0,61 MB.
3. En dispositivo (Xiaomi 2312CRNCCL, Android 16): partida completa verificada — oleadas, 3 entidades, auto-fire, dash, combo que sube y resetea a 3 s, orbes, HUD + radar, game over y reinicio instantáneo; audio (logcat 8/8 pistas) y hápticos implementados (confirmación auditiva/táctil manual pendiente).
4. Frame time: **60,0–60,2 fps**, avg 4–8 ms en release; sin asignaciones por frame en render/HUD (bitmaps y strings cacheados).
5. Audio 100 % sintetizado en memoria; **0 archivos de audio** en el APK.
6. Landing en Pages con botón de descarga funcional → `v0.1.0` con `outrun-death.apk` (build de prueba debug) descargable e instalable.
7. README con quick start, comandos, arquitectura, métricas medidas, CI y release.
