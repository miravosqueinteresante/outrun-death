# Spec: Outrun Death â€” MVP (Arena FPS Android con nÃºcleo Rust)

## Objective
Construir el MVP jugable de **Outrun Death**: un FPS de arena retro para Android, offline-first, con partidas de 45â€“90 segundos, raycasting 2D DDA a 60 FPS, controles tÃ¡ctiles sin fricciÃ³n y feedback arcade; con **nÃºcleo determinista en Rust** y **capa Android en Kotlin/Canvas**, APK < 5 MB, distribuido vÃ­a GitHub Releases y presentado en GitHub Pages.

**Usuario:** jugador mÃ³vil que busca acciÃ³n arcade inmediata en sesiones cortas.

**Ã‰xito del MVP:**
- Se puede jugar una run completa en un dispositivo Android: moverse/strafear, girar, auto-fire, dash, matar Imp/Ojo/Barril, encadenar combo, sobrevivir oleadas, morir y reiniciar al instante.
- El APK release pesa **< 5 MB**.
- El juego corre a **60 FPS** (frame time â‰¤ 16,6 ms) en un dispositivo Android medio.
- La mÃ¡quina de estados se prueba de forma determinista con `cargo test`.
- La landing de GitHub Pages presenta el juego y descarga el APK desde GitHub Releases.

## Assumptions (a confirmar si algo no coincide)
1. Repositorio GitHub pÃºblico: `miravosqueinteresante/outrun-death`; Pages en `https://miravosqueinteresante.github.io/outrun-death/`; no hay juego web online.
2. Application ID: `com.outrundeath.game`; `minSdk 26`, `compileSdk 37.1`, `targetSdk 36`.
3. MVP solo `arm64-v8a` (si el APK queda holgado, se agrega `armeabi-v7a`).
4. Sin Compose ni librerÃ­as Android pesadas: `SurfaceView`/`Canvas` + APIs oficiales.
5. Sin assets externos: texturas/sprites procedurales y audio sintetizado por cÃ³digo (osciladores/ruido).
6. Pantalla en orientaciÃ³n **landscape** (arena FPS horizontal); se ignora el eje vertical de cÃ¡mara.
7. Rust se instala localmente (stable) + targets Android + `cargo-ndk`; NDK se instala vÃ­a `sdkmanager`/Android CLI.
8. Nombre **Outrun Death** es de trabajo; la verificaciÃ³n de marca/tiendas queda pendiente.

## Tech Stack
- **NÃºcleo:** Rust (stable, ediciÃ³n 2021/2024) â€” crate `outrun-core`, `crate-type = ["cdylib", "rlib"]`.
- **Android:** Kotlin + Android Views (`SurfaceView`, `Canvas`, `Choreographer`), Gradle (wrapper), AGP 9.5.3, JDK 21; `cargo-ndk` para compilar `.so`; NDK LTS instalado por SDK Manager.
- **Rust crates:** mÃ­nimos; JNI solo si hace falta (`jni` crate o FFI C con `#[no_mangle] extern "C"`); sin motores grÃ¡ficos.
- **CI/CD:** GitHub Actions (`pages.yml`, `android-release.yml`).
- **Landing:** HTML + CSS + JS estÃ¡tico en `site/`.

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
â”œâ”€â”€ contexto_del_proyecto_outrun_death.md
â”œâ”€â”€ docs/
â”‚   â”œâ”€â”€ decisions/
â”‚   â”‚   â”œâ”€â”€ ADR-001-nombre-de-trabajo-outrun-death.md
â”‚   â”‚   â””â”€â”€ ADR-002-arquitectura-rust-kotlin.md
â”‚   â”œâ”€â”€ specs/2026-12-30-outrun-death-mvp.md
â”‚   â””â”€â”€ plans/2026-12-30-outrun-death-mvp.md
â”œâ”€â”€ core/                                  # Rust
â”‚   â”œâ”€â”€ Cargo.toml
â”‚   â””â”€â”€ src/
â”‚       â”œâ”€â”€ lib.rs                         # API pÃºblica + tests
â”‚       â”œâ”€â”€ state.rs                       # GameState, tick determinista
â”‚       â”œâ”€â”€ config.rs                      # constantes de balance
â”‚       â”œâ”€â”€ map.rs                         # arena 16x16, colisiÃ³n
â”‚       â”œâ”€â”€ player.rs                      # movimiento, dash, vida
â”‚       â”œâ”€â”€ entities.rs                    # Imp, Ojo/Torreta, Barril, proyectiles
â”‚       â”œâ”€â”€ waves.rs                       # oleadas, spawner, combo, score
â”‚       â”œâ”€â”€ raycast.rs                     # DDA + framebuffer 320x180
â”‚       â””â”€â”€ ffi.rs                         # API C/JNI mÃ­nima
â”œâ”€â”€ android/                               # Gradle/Kotlin
â”‚   â”œâ”€â”€ settings.gradle.kts
â”‚   â”œâ”€â”€ build.gradle.kts
â”‚   â”œâ”€â”€ gradle/libs.versions.toml
â”‚   â””â”€â”€ app/
â”‚       â”œâ”€â”€ build.gradle.kts
â”‚       â””â”€â”€ src/main/
â”‚           â”œâ”€â”€ AndroidManifest.xml
â”‚           â”œâ”€â”€ java/com/outrundeath/game/
â”‚           â”‚   â”œâ”€â”€ MainActivity.kt
â”‚           â”‚   â”œâ”€â”€ GameSurfaceView.kt     # SurfaceView + Canvas + loop
â”‚           â”‚   â”œâ”€â”€ GameBridge.kt          # JNI a outrun-core
â”‚           â”‚   â”œâ”€â”€ HudRenderer.kt         # HUD, minimapa, controles
â”‚           â”‚   â”œâ”€â”€ TouchInput.kt          # joystick, swipe, DASH
â”‚           â”‚   â””â”€â”€ AudioSynth.kt          # AudioTrack + SFX procedurales
â”‚           â””â”€â”€ res/ (icono, tema, strings)
â”œâ”€â”€ site/                                  # GitHub Pages (landing)
â”‚   â”œâ”€â”€ index.html
â”‚   â”œâ”€â”€ styles.css
â”‚   â””â”€â”€ assets/
â””â”€â”€ .github/workflows/
    â”œâ”€â”€ pages.yml
    â””â”€â”€ android-release.yml
```

## Code Style
Rust: estado puro y determinista; sin `unsafe` salvo en la frontera FFI; tests junto a cada mÃ³dulo.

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
    /// Avanza la simulaciÃ³n exactamente `dt_ms` (fixed-step desde el host).
    pub fn update(&mut self, input: InputFrame, dt_ms: u32) { /* ... */ }
}
```

Kotlin: capa fina; el hilo de UI no hace lÃ³gica de juego; el puente JNI solo mueve primitivos y buffers.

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

Convenciones: nombres en inglÃ©s en cÃ³digo; constantes de balance en `config.rs`; sin `unwrap()` en FFI; comentarios solo para el *por quÃ©*.

## Testing Strategy
- **Rust unit tests (`cargo test`)** â€” obligatorios para lÃ³gica:
  - Movimiento/colisiÃ³n contra paredes del mapa 16Ã—16.
  - DDA: rayos conocidos (pared a distancia conocida, direcciÃ³n cardinal/diagonal, niebla).
  - Entidades: Imp persigue, Ojo dispara proyectiles lentos, Barril explota por AoE al recibir disparo.
  - Oleadas/spawner deterministas con semilla fija.
  - Combo: sube con baja, resetea a los 3000 ms, orbe cura, score.
  - Dash: cooldown, distancia, invulnerabilidad si aplica.
  - Auto-fire: dispara solo cuando enemigo cruza la mira horizontal.
  - Determinismo: misma semilla + mismos inputs â‡’ mismo estado (hash/compare) tras N ticks.
- **Rust integraciÃ³n/FFI:** test de la API exportada (init/update/render/state) desde host.
- **Kotlin unit tests (JUnit)** para mapeo de input tÃ¡ctil y lectura de estado del HUD (sin Android si es posible).
- **Manual en dispositivo/emulador:** 60 fps, controles, HUD, audio, hÃ¡pticos, reinicio < 300 ms.
- Sin objetivo de cobertura numÃ©rico; toda regla de juego nueva requiere test.

## Boundaries
- **Always:** correr `cargo test` antes de commitear; mantener el nÃºcleo determinista y testeable; actualizar spec/ADR si cambia una decisiÃ³n; medir tamaÃ±o de APK y frame time; mantener el APK sin permisos de red.
- **Ask first:** agregar dependencias (Rust o Gradle) fuera de las acordadas; cambiar el puente JNI/FFI; cambiar `applicationId`, `minSdk`/`targetSdk`; cambiar CI, firma de release o configuraciÃ³n de Pages; agregar ABIs.
- **Never:** commitear secretos/keystore; romper el lÃ­mite de 5 MB sin avisar; introducir assets pesados o audio externo; reemplazar Canvas por un motor pesado; tocar la marca DOOM como nombre del producto; borrar tests fallidos sin aprobaciÃ³n.

## Success Criteria
1. `cargo test --manifest-path core/Cargo.toml` pasa al 100%.
2. `./gradlew.bat :app:assembleRelease` genera APK firmado < 5 MB (arm64-v8a).
3. En dispositivo/emulador: menÃºâ†’partidaâ†’oleadasâ†’muerteâ†’reinicio funciona; combo sube y resetea a 3 s; las 3 entidades funcionan; auto-fire, dash, joystick, swipe y HUD operativos.
4. Frame time â‰¤ 16,6 ms (60 FPS) en dispositivo medio; sin asignaciones por frame en el camino caliente de render.
5. Audio sintetizado y hÃ¡pticos funcionando; cero archivos de audio externos.
6. Landing en Pages con botÃ³n de descarga que apunta al APK de la Ãºltima Release; release `v0.1.0` con `outrun-death.apk` descargable.
7. README con quick start, comandos, arquitectura y mÃ©tricas medidas.

## Open Questions
- Â¿Licencia del repo? (MIT / Apache-2.0 / sin licencia) â€” pendiente de decisiÃ³n del humano.
- Â¿Firma release: keystore propio en GitHub Secrets (recomendado) o APK debug para primeras pruebas?
- Â¿Se aprueba `applicationId = com.outrundeath.game` y orientaciÃ³n landscape?
- Â¿VerificaciÃ³n de marca de "Outrun Death" antes de publicar la landing pÃºblica? (provisional aceptado)
