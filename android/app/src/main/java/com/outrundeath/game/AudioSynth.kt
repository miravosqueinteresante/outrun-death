package com.outrundeath.game

import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioTrack
import android.util.Log

/**
 * Reproduce los SFX procedurales de [SfxGen] con un `AudioTrack` MODE_STATIC por
 * efecto: los buffers PCM se precargan una vez y cada disparo solo rebobina y
 * reproduce (latencia mínima, sin archivos de audio, permite solapapiento entre
 * tipos de sonido).
 *
 * Todo se usa desde el hilo de render de [GameSurfaceView].
 */
class AudioSynth {
    private val tracks = arrayOfNulls<AudioTrack>(SfxGen.COUNT)
    private var opened = false
    private var playFailures = 0

    /** Crea y precarga los AudioTrack. Idempotente; no-op si el audio falla. */
    fun open() {
        if (opened) return
        opened = true
        try {
            val samples = SfxGen.all()
            var ok = 0
            for (i in 0 until SfxGen.COUNT) {
                val track = buildTrack(samples[i])
                tracks[i] = track
                if (track != null) ok++
            }
            Log.i(TAG, "audio synth listo: $ok/${SfxGen.COUNT} pistas (${SfxGen.SAMPLE_RATE} Hz PCM16)")
        } catch (t: Throwable) {
            Log.w(TAG, "Audio deshabilitado: ${t.javaClass.simpleName}", t)
            release()
        }
    }

    private fun buildTrack(pcm: ShortArray): AudioTrack? = try {
        val track = AudioTrack.Builder()
            .setAudioAttributes(
                AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_GAME)
                    .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                    .build(),
            )
            .setAudioFormat(
                AudioFormat.Builder()
                    .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                    .setSampleRate(SfxGen.SAMPLE_RATE)
                    .setChannelMask(AudioFormat.CHANNEL_OUT_MONO)
                    .build(),
            )
            .setBufferSizeInBytes(pcm.size * 2)
            .setTransferMode(AudioTrack.MODE_STATIC)
            .build()
        track.write(pcm, 0, pcm.size)
        track.setVolume(VOLUME)
        track
    } catch (t: Throwable) {
        Log.w(TAG, "No se pudo crear AudioTrack: ${t.javaClass.simpleName}")
        null
    }

    /** Reproduce el SFX `sound` (índice `SfxGen.*`). No-op si el audio no está disponible. */
    fun play(sound: Int) {
        if (!opened) return
        val track = tracks.getOrNull(sound) ?: return
        try {
            if (track.playState != AudioTrack.PLAYSTATE_STOPPED) {
                track.stop()
            }
            track.reloadStaticData()
            track.play()
        } catch (t: Throwable) {
            // No inundar el log: solo el primer fallo de cada sesión.
            if (playFailures++ == 0) {
                Log.w(TAG, "play($sound) falló: ${t.javaClass.simpleName}")
            }
        }
    }

    /** Detiene y libera los AudioTrack (llamar al terminar el hilo de render). */
    fun release() {
        for (i in tracks.indices) {
            val track = tracks[i] ?: continue
            try {
                track.stop()
            } catch (_: Throwable) {
            }
            try {
                track.release()
            } catch (_: Throwable) {
            }
            tracks[i] = null
        }
        opened = false
        playFailures = 0
    }

    companion object {
        private const val TAG = "OutrunDeath"
        private const val VOLUME = 0.85f
    }
}
