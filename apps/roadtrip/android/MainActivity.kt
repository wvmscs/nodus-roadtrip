// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//
// Roadtrip's activity on Android (dioxus-cli's default one, `Dioxus.toml`
// `android_main_activity`), and the phone's services that the screen uses
// (src/device/native.rs, through JNI). The phone does the work, with Android's own
// services:
//
// - the position: LocationManager, provider GPS;
// - the voice: AudioRecord, the AAC-LC encoder and decoder of MediaCodec, AudioTrack, with
//   the settings of the voice on the air given by the app (roadtrip-core, voice::air);
// - the voice commands: Vosk for Android, with the model of the phone's language unpacked
//   once from the APK's assets into the app's private storage;
// - reading aloud: TextToSpeech;
// - the headset buttons: MediaSession;
// - the ride with the screen locked: RideService, a foreground service of types location
//   and microphone.
//
// A permission is asked when the function needs it; a refusal is given back to the app,
// which says it in one line (A14). Everything stays in the app's private storage (A15).
package dev.dioxus.main

import android.Manifest
import android.annotation.SuppressLint
import android.app.Activity
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.location.Location
import android.location.LocationListener
import android.location.LocationManager
import android.media.AudioAttributes
import android.media.AudioDeviceInfo
import android.media.AudioFormat
import android.media.AudioManager
import android.media.AudioRecord
import android.media.AudioTrack
import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaFormat
import android.media.MediaRecorder
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.HandlerThread
import android.os.IBinder
import android.os.Looper
import android.os.SystemClock
import android.speech.tts.TextToSpeech
import android.util.Base64
import android.util.Log
import android.view.KeyEvent
import androidx.annotation.Keep
import androidx.core.app.ActivityCompat
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import org.json.JSONArray
import org.json.JSONObject
import org.vosk.Model
import org.vosk.Recognizer
import org.vosk.android.StorageService
import java.util.Locale
import kotlin.math.PI
import kotlin.math.min
import kotlin.math.sin

// The Gradle project's namespace is the bundle identifier of `Dioxus.toml`.
typealias BuildConfig = org.nodusretis.roadtrip.BuildConfig

class MainActivity : WryActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        RoadtripDevice.attach(this)
    }

    // Back puts the app in the background instead of closing the activity: the ride goes
    // on (position, voice), and a closed activity would stop the screen's Rust runtime.
    override fun onKeyDown(keyCode: Int, event: KeyEvent?): Boolean {
        if (keyCode == KeyEvent.KEYCODE_BACK) {
            moveTaskToBack(true)
            return true
        }
        return super.onKeyDown(keyCode, event)
    }

    @Deprecated("Deprecated in Java")
    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray,
    ) {
        @Suppress("DEPRECATION")
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        val granted = grantResults.isNotEmpty() && grantResults.all { it == PackageManager.PERMISSION_GRANTED }
        RoadtripDevice.permissionAnswered(requestCode, granted)
    }
}

/** The settings of the voice on the air, from the app (roadtrip-core, voice::air). */
private class Air(json: String) {
    private val o = JSONObject(json)
    val mime: String = o.getString("androidMime")
    val sampleRate: Int = o.getInt("sampleRate")
    val channels: Int = o.getInt("channels")
    val bitRate: Int = o.getInt("bitRate")
    val frameSamples: Int = o.getInt("frameSamples")
    val asc: ByteArray = Base64.decode(o.getString("asc"), Base64.DEFAULT)
    val frameUs: Long = frameSamples * 1_000_000L / sampleRate
}

@Keep
@SuppressLint("MissingPermission") // Each function checks its permission first.
object RoadtripDevice {
    private const val LOG = "Roadtrip"
    private const val LOCATION_REQUEST = 5101
    private const val MIC_REQUEST = 5102
    private const val NOTIFY_REQUEST = 5103

    private val main = Handler(Looper.getMainLooper())
    @Volatile private var activity: Activity? = null

    // Called by Rust (src/device/native.rs).
    private external fun nativeAttach()
    private external fun nativeFix(tMs: Long, lat: Double, lon: Double, speed: Double, heading: Double)
    private external fun nativeGpsError(why: String)
    private external fun nativeSamples(pcm: FloatArray)
    private external fun nativeFrame(aac: String)
    private external fun nativeHeadset(command: Boolean)
    private external fun nativeAnswer(method: String, value: String?, error: String?)

    fun attach(a: Activity) {
        activity = a
        RoadtripDeviceContext.context = a.applicationContext
        nativeAttach()
    }

    private fun granted(p: String): Boolean {
        val a = activity ?: return false
        return ContextCompat.checkSelfPermission(a, p) == PackageManager.PERMISSION_GRANTED
    }

    /** The functions waiting for a permission, by request code. */
    private val waiting = HashMap<Int, MutableList<(Boolean) -> Unit>>()

    /** Runs `then(true)` once `permission` is granted (Android asks the user), `then(false)` on a refusal. */
    private fun withPermission(permission: String, request: Int, then: (Boolean) -> Unit) {
        val a = activity ?: return then(false)
        if (granted(permission)) return then(true)
        main.post {
            val list = waiting.getOrPut(request) { mutableListOf() }
            list.add(then)
            if (list.size == 1) ActivityCompat.requestPermissions(a, arrayOf(permission), request)
        }
    }

    fun permissionAnswered(request: Int, ok: Boolean) {
        val list = waiting.remove(request) ?: return
        list.forEach { it(ok) }
    }

    // --- Language and reading aloud --------------------------------------------------

    /** The phone's language, as a tag (fr-FR…). */
    fun lang(): String = Locale.getDefault().toLanguageTag()

    private var tts: TextToSpeech? = null
    private var ttsReady = false
    private var pending: Pair<String, String>? = null

    /** Reads `text` aloud in the language `tag`, after cutting what was being read. */
    fun speak(text: String, tag: String) {
        val a = activity ?: return
        main.post {
            val engine = tts
            if (engine == null) {
                pending = text to tag
                tts = TextToSpeech(a.applicationContext) { status ->
                    ttsReady = status == TextToSpeech.SUCCESS
                    if (!ttsReady) Log.w(LOG, "no system voice ($status)")
                    pending?.let { (t, l) -> say(t, l) }
                    pending = null
                }
            } else if (!ttsReady) {
                pending = text to tag
            } else {
                say(text, tag)
            }
        }
    }

    private fun say(text: String, tag: String) {
        val engine = tts ?: return
        if (!ttsReady) return
        engine.language = Locale.forLanguageTag(tag)
        engine.speak(text, TextToSpeech.QUEUE_FLUSH, null, "roadtrip")
    }

    // --- Position ---------------------------------------------------------------------

    private var gps: LocationListener? = null

    /** Follows the position (Android asks the user the first time), with the ride service. */
    fun gpsStart() {
        withPermission(Manifest.permission.ACCESS_FINE_LOCATION, LOCATION_REQUEST) { ok ->
            if (!ok) {
                nativeGpsError("location-refused")
                return@withPermission
            }
            main.post { startUpdates() }
        }
    }

    private fun startUpdates() {
        val a = activity ?: return
        if (gps != null) return
        val lm = a.getSystemService(Context.LOCATION_SERVICE) as LocationManager
        if (!lm.isProviderEnabled(LocationManager.GPS_PROVIDER)) {
            nativeGpsError("GPS off")
        }
        val listener = LocationListener { l: Location ->
            nativeFix(
                l.time,
                l.latitude,
                l.longitude,
                if (l.hasSpeed()) l.speed.toDouble() else -1.0,
                if (l.hasBearing()) l.bearing.toDouble() else -1.0,
            )
        }
        lm.requestLocationUpdates(LocationManager.GPS_PROVIDER, 1_000L, 0f, listener, Looper.getMainLooper())
        gps = listener
        askNotifications()
        RideService.update(a)
    }

    fun gpsStop() {
        main.post {
            val a = activity ?: return@post
            gps?.let { (a.getSystemService(Context.LOCATION_SERVICE) as LocationManager).removeUpdates(it) }
            gps = null
            RideService.stop(a)
        }
    }

    /** The ride service's notification (Android 13 and later ask); it runs without it. */
    private fun askNotifications() {
        if (Build.VERSION.SDK_INT >= 33) {
            withPermission(Manifest.permission.POST_NOTIFICATIONS, NOTIFY_REQUEST) { }
        }
    }

    // --- Microphone -------------------------------------------------------------------

    /** Asks for the microphone; answers the name of the microphone (a Bluetooth headset when connected). */
    fun micPrepare(): String {
        withPermission(Manifest.permission.RECORD_AUDIO, MIC_REQUEST) { ok ->
            if (!ok) {
                nativeAnswer("micPrepare", null, "microphone-refused")
                return@withPermission
            }
            activity?.let { RideService.update(it) }
            nativeAnswer("micPrepare", Capture.headsetName(), null)
        }
        return ""
    }

    /** Opens the microphone for the voice: each frame to Rust (its level), then its AAC frame. */
    fun micOpen(json: String): String {
        if (!granted(Manifest.permission.RECORD_AUDIO)) return "microphone-refused"
        val a = activity ?: return "no activity"
        val air = Air(json)
        Capture.voice(a, air)?.let { return it }
        nativeAnswer("micOpen", "", null)
        return ""
    }

    fun micClose() {
        Capture.stopVoice()
    }

    internal fun samples(pcm: FloatArray) = nativeSamples(pcm)
    internal fun frame(aac: String) = nativeFrame(aac)
    internal fun answer(method: String, value: String?, error: String?) = nativeAnswer(method, value, error)

    // --- Playback ---------------------------------------------------------------------

    /** A part of a voice message of another member: frames separated by commas, gain 0 to 1. */
    fun play(burst: String, phase: String, frames: String, gain: String, json: String) {
        Playback.play(burst, phase, frames, gain.toFloatOrNull() ?: 1f, Air(json))
    }

    /** A short sound: [[hz, ms], …]; 0 Hz is a pause. */
    fun earcon(json: String) {
        Playback.earcon(JSONArray(json))
    }

    // --- Headset buttons --------------------------------------------------------------

    private var session: MediaSession? = null

    /** Play or pause: talk (or take a call); next or previous track: a voice command. */
    fun headset() {
        val a = activity ?: return
        main.post {
            if (session != null) return@post
            val s = MediaSession(a, "Roadtrip")
            s.setCallback(object : MediaSession.Callback() {
                override fun onPlay() = nativeHeadset(false)
                override fun onPause() = nativeHeadset(false)
                override fun onStop() = nativeHeadset(false)
                override fun onSkipToNext() = nativeHeadset(true)
                override fun onSkipToPrevious() = nativeHeadset(true)
            })
            s.setPlaybackState(
                PlaybackState.Builder()
                    .setActions(
                        PlaybackState.ACTION_PLAY or PlaybackState.ACTION_PAUSE or
                            PlaybackState.ACTION_PLAY_PAUSE or PlaybackState.ACTION_STOP or
                            PlaybackState.ACTION_SKIP_TO_NEXT or PlaybackState.ACTION_SKIP_TO_PREVIOUS,
                    )
                    .setState(PlaybackState.STATE_PLAYING, 0, 1f)
                    .build(),
            )
            s.isActive = true
            session = s
        }
    }

    // --- Voice commands ---------------------------------------------------------------

    /** Unpacks (the first time) and loads the Vosk model of `lang` (fr, en). */
    fun commandsPrepare(lang: String): String {
        val a = activity ?: return "no activity"
        Commands.prepare(a, lang)
        return ""
    }

    /** Listens for one command of the grammar (JSON list of sentences), at most `maxMs`. */
    fun commandsListen(lang: String, grammar: String, maxMs: String, json: String): String {
        if (!granted(Manifest.permission.RECORD_AUDIO)) return "microphone-refused"
        val a = activity ?: return "no activity"
        return Commands.listen(a, lang, grammar, maxMs.toLongOrNull() ?: 5_000L, Air(json)) ?: ""
    }
}

/**
 * The microphone: one AudioRecord thread, for the voice (the AAC encoder) and for the
 * voice commands (Vosk) at once.
 */
@SuppressLint("MissingPermission")
private object Capture {
    private const val LOG = "RoadtripCapture"
    private var thread: Thread? = null
    @Volatile private var running = false
    @Volatile private var encoder: MediaCodec? = null
    @Volatile var listener: ((ShortArray, Int) -> Unit)? = null
    @Volatile private var air: Air? = null

    /** The Bluetooth headset's microphone when one is connected, as the call's device. */
    fun headsetName(): String {
        val a = RoadtripDeviceContext.context ?: return ""
        val am = a.getSystemService(Context.AUDIO_SERVICE) as AudioManager
        if (Build.VERSION.SDK_INT >= 31) {
            val bt = am.availableCommunicationDevices.firstOrNull { it.type == AudioDeviceInfo.TYPE_BLUETOOTH_SCO }
            if (bt != null) return bt.productName.toString()
        }
        return ""
    }

    private fun route(c: Context) {
        val am = c.getSystemService(Context.AUDIO_SERVICE) as AudioManager
        am.mode = AudioManager.MODE_IN_COMMUNICATION
        if (Build.VERSION.SDK_INT >= 31) {
            am.availableCommunicationDevices
                .firstOrNull { it.type == AudioDeviceInfo.TYPE_BLUETOOTH_SCO }
                ?.let { am.setCommunicationDevice(it) }
        }
    }

    private fun unroute(c: Context) {
        val am = c.getSystemService(Context.AUDIO_SERVICE) as AudioManager
        if (Build.VERSION.SDK_INT >= 31) am.clearCommunicationDevice()
        am.mode = AudioManager.MODE_NORMAL
    }

    /** Starts the voice: the encoder, and the capture if it is not running. A reason when it cannot. */
    @Synchronized
    fun voice(c: Context, settings: Air): String? {
        if (encoder != null) return null
        val format = MediaFormat.createAudioFormat(settings.mime, settings.sampleRate, settings.channels)
        format.setInteger(MediaFormat.KEY_AAC_PROFILE, MediaCodecInfo.CodecProfileLevel.AACObjectLC)
        format.setInteger(MediaFormat.KEY_BIT_RATE, settings.bitRate)
        format.setInteger(MediaFormat.KEY_MAX_INPUT_SIZE, settings.frameSamples * 2 * settings.channels)
        val codec = try {
            MediaCodec.createEncoderByType(settings.mime).apply {
                configure(format, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
                start()
            }
        } catch (e: Exception) {
            return "AAC encoder: ${e.message}"
        }
        air = settings
        encoder = codec
        return start(c, settings)
    }

    @Synchronized
    fun stopVoice() {
        val codec = encoder ?: return
        encoder = null
        try {
            codec.stop()
            codec.release()
        } catch (e: Exception) {
            Log.w(LOG, "encoder: ${e.message}")
        }
        stopIfIdle()
    }

    /** The capture for the voice commands (the voice may be closed). */
    @Synchronized
    fun forCommands(c: Context, settings: Air): String? = start(c, air ?: settings)

    @Synchronized
    fun stopIfIdle() {
        if (encoder == null && listener == null) {
            running = false
            thread = null
        }
    }

    private fun start(c: Context, settings: Air): String? {
        if (running) return null
        val min = AudioRecord.getMinBufferSize(settings.sampleRate, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT)
        val record = try {
            AudioRecord(
                MediaRecorder.AudioSource.VOICE_COMMUNICATION,
                settings.sampleRate,
                AudioFormat.CHANNEL_IN_MONO,
                AudioFormat.ENCODING_PCM_16BIT,
                maxOf(min, settings.frameSamples * 4),
            )
        } catch (e: Exception) {
            return "microphone: ${e.message}"
        }
        if (record.state != AudioRecord.STATE_INITIALIZED) {
            record.release()
            return "microphone not available"
        }
        route(c)
        running = true
        val t = Thread({ loop(c, record, settings) }, "roadtrip-capture")
        thread = t
        t.start()
        return null
    }

    private fun loop(c: Context, record: AudioRecord, settings: Air) {
        val n = settings.frameSamples
        val pcm = ShortArray(n)
        val bytes = ByteArray(n * 2)
        var pts = 0L
        record.startRecording()
        try {
            while (running) {
                var filled = 0
                while (filled < n && running) {
                    val r = record.read(pcm, filled, n - filled)
                    if (r <= 0) break
                    filled += r
                }
                if (filled < n) continue
                listener?.invoke(pcm, n)
                val codec = encoder ?: continue
                val floats = FloatArray(n) { pcm[it] / 32768f }
                RoadtripDevice.samples(floats)
                for (i in 0 until n) {
                    bytes[2 * i] = (pcm[i].toInt() and 0xff).toByte()
                    bytes[2 * i + 1] = (pcm[i].toInt() shr 8).toByte()
                }
                encode(codec, bytes, pts)
                pts += settings.frameUs
            }
        } catch (e: Exception) {
            Log.w(LOG, "capture: ${e.message}")
        } finally {
            record.stop()
            record.release()
            unroute(c)
        }
    }

    private fun encode(codec: MediaCodec, pcm: ByteArray, pts: Long) {
        try {
            val i = codec.dequeueInputBuffer(10_000)
            if (i >= 0) {
                val buf = codec.getInputBuffer(i)!!
                buf.clear()
                buf.put(pcm)
                codec.queueInputBuffer(i, 0, pcm.size, pts, 0)
            }
            val info = MediaCodec.BufferInfo()
            while (true) {
                val o = codec.dequeueOutputBuffer(info, 0)
                if (o < 0) break
                if (info.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG == 0 && info.size > 0) {
                    val out = codec.getOutputBuffer(o)!!
                    val frame = ByteArray(info.size)
                    out.position(info.offset)
                    out.get(frame)
                    RoadtripDevice.frame(Base64.encodeToString(frame, Base64.NO_WRAP))
                }
                codec.releaseOutputBuffer(o, false)
            }
        } catch (e: IllegalStateException) {
            // The voice was closed meanwhile.
        }
    }
}

/** The application context, for the objects that outlive a call. */
private object RoadtripDeviceContext {
    @Volatile var context: Context? = null
}

/** What the rider hears: the voice of the others (one decoder per voice message) and the short sounds. */
private object Playback {
    private const val LOG = "RoadtripPlayback"
    private val thread = HandlerThread("roadtrip-playback").apply { start() }
    private val handler = Handler(thread.looper)

    private class Voice(val codec: MediaCodec, val track: AudioTrack, var pts: Long)

    private val voices = HashMap<String, Voice>()

    private fun track(rate: Int): AudioTrack {
        val min = AudioTrack.getMinBufferSize(rate, AudioFormat.CHANNEL_OUT_MONO, AudioFormat.ENCODING_PCM_16BIT)
        return AudioTrack.Builder()
            .setAudioAttributes(
                AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_VOICE_COMMUNICATION)
                    .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH)
                    .build(),
            )
            .setAudioFormat(
                AudioFormat.Builder()
                    .setSampleRate(rate)
                    .setChannelMask(AudioFormat.CHANNEL_OUT_MONO)
                    .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                    .build(),
            )
            .setBufferSizeInBytes(maxOf(min, rate / 2))
            .setTransferMode(AudioTrack.MODE_STREAM)
            .build()
    }

    fun play(burst: String, phase: String, frames: String, gain: Float, air: Air) {
        handler.post {
            var v = voices[burst]
            v?.track?.setVolume(gain)
            val list = frames.split(',').filter { it.isNotEmpty() }
            // A member muted for this rider (gain 0) is not decoded at all.
            if (v == null && gain > 0f && phase != "canceled" && (phase == "started" || list.isNotEmpty())) {
                v = open(air, gain) ?: return@post
                voices[burst] = v
            }
            val voice = v ?: return@post
            for (f in list) decode(voice, Base64.decode(f, Base64.DEFAULT), air)
            if (phase == "ended" || phase == "canceled") {
                voices.remove(burst)
                close(voice)
            }
        }
    }

    private fun open(air: Air, gain: Float): Voice? = try {
        val format = MediaFormat.createAudioFormat(air.mime, air.sampleRate, air.channels)
        format.setByteBuffer("csd-0", java.nio.ByteBuffer.wrap(air.asc))
        val codec = MediaCodec.createDecoderByType(air.mime)
        codec.configure(format, null, null, 0)
        codec.start()
        val t = track(air.sampleRate)
        t.setVolume(gain)
        t.play()
        Voice(codec, t, 0)
    } catch (e: Exception) {
        Log.w(LOG, "decoder: ${e.message}")
        null
    }

    private fun decode(v: Voice, aac: ByteArray, air: Air) {
        try {
            val i = v.codec.dequeueInputBuffer(10_000)
            if (i >= 0) {
                val buf = v.codec.getInputBuffer(i)!!
                buf.clear()
                buf.put(aac)
                v.codec.queueInputBuffer(i, 0, aac.size, v.pts, 0)
                v.pts += air.frameUs
            }
            drain(v)
        } catch (e: Exception) {
            Log.w(LOG, "decode: ${e.message}")
        }
    }

    private fun drain(v: Voice) {
        val info = MediaCodec.BufferInfo()
        while (true) {
            val o = v.codec.dequeueOutputBuffer(info, 10_000)
            if (o < 0) break
            if (info.size > 0) {
                val out = v.codec.getOutputBuffer(o)!!
                val pcm = ByteArray(info.size)
                out.position(info.offset)
                out.get(pcm)
                v.track.write(pcm, 0, pcm.size)
            }
            v.codec.releaseOutputBuffer(o, false)
        }
    }

    private fun close(v: Voice) {
        try {
            v.codec.stop()
            v.codec.release()
        } catch (e: Exception) {
            Log.w(LOG, "decoder: ${e.message}")
        }
        // The track plays what it has, then is released.
        handler.postDelayed({ v.track.stop(); v.track.release() }, 1_000)
    }

    fun earcon(tones: JSONArray) {
        handler.post {
            val rate = 16_000
            val samples = ArrayList<Short>()
            for (k in 0 until tones.length()) {
                val t = tones.getJSONArray(k)
                val hz = t.getDouble(0)
                val n = (t.getInt(1) * rate) / 1000
                val ramp = rate / 100
                for (i in 0 until n) {
                    val edge = min(1.0, min(i, n - 1 - i).toDouble() / ramp)
                    val s = if (hz > 0) 0.25 * edge * sin(2 * PI * hz * i / rate) else 0.0
                    samples.add((s * 32767).toInt().toShort())
                }
            }
            val pcm = samples.toShortArray()
            val t = track(rate)
            t.play()
            t.write(pcm, 0, pcm.size)
            handler.postDelayed({ t.stop(); t.release() }, pcm.size * 1000L / rate + 200)
        }
    }
}

/** The voice commands: Vosk, with the model of the language unpacked from the APK's assets. */
private object Commands {
    private const val LOG = "RoadtripCommands"
    private val models = HashMap<String, Model>()
    private val loading = HashSet<String>()

    fun prepare(c: Context, lang: String) {
        synchronized(this) {
            if (models.containsKey(lang)) {
                RoadtripDevice.answer("commandsPrepare", "", null)
                return
            }
            if (!loading.add(lang)) return
        }
        // The model's folder in the assets (vosk-<lang>, with its file `uuid`) is copied once
        // into the app's private storage, again only after an update of the model.
        StorageService.unpack(
            c.applicationContext,
            "vosk-$lang",
            "vosk-$lang",
            { model: Model ->
                synchronized(this) {
                    models[lang] = model
                    loading.remove(lang)
                }
                RoadtripDevice.answer("commandsPrepare", "", null)
            },
            { e: java.io.IOException ->
                synchronized(this) { loading.remove(lang) }
                Log.w(LOG, "model $lang: ${e.message}")
                RoadtripDevice.answer("commandsPrepare", null, "Vosk: ${e.message}")
            },
        )
    }

    /** Starts listening; the transcript comes in nativeAnswer. A reason when it cannot start. */
    fun listen(c: Context, lang: String, grammar: String, maxMs: Long, air: Air): String? {
        val model = synchronized(this) { models[lang] } ?: return "the model of the voice commands is not ready"
        val recognizer = try {
            Recognizer(model, air.sampleRate.toFloat(), grammar)
        } catch (e: Exception) {
            return "Vosk: ${e.message}"
        }
        val end = SystemClock.elapsedRealtime() + maxMs
        var done = false
        fun finish(json: String) {
            if (done) return
            done = true
            Capture.listener = null
            Capture.stopIfIdle()
            val text = try { JSONObject(json).optString("text") } catch (e: Exception) { "" }
            recognizer.close()
            RoadtripDevice.answer("commandsListen", text, null)
        }
        Capture.listener = { pcm, n ->
            if (recognizer.acceptWaveForm(pcm, n)) {
                finish(recognizer.result)
            } else if (SystemClock.elapsedRealtime() > end) {
                finish(recognizer.finalResult)
            }
        }
        Capture.forCommands(c, air)?.let {
            Capture.listener = null
            recognizer.close()
            return it
        }
        return null
    }
}

/**
 * The ride with the screen locked: a foreground service of type location (and microphone
 * once the microphone is granted), with its notification. Started at the start of a
 * ride, stopped at its end.
 */
class RideService : Service() {
    companion object {
        private const val CHANNEL = "ride"
        private const val ID = 1

        fun update(c: Context) {
            ContextCompat.startForegroundService(c, Intent(c, RideService::class.java))
        }

        fun stop(c: Context) {
            c.stopService(Intent(c, RideService::class.java))
        }
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val nm = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        if (Build.VERSION.SDK_INT >= 26) {
            nm.createNotificationChannel(NotificationChannel(CHANNEL, "Roadtrip", NotificationManager.IMPORTANCE_LOW))
        }
        val open = PendingIntent.getActivity(
            this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE,
        )
        val n: Notification = NotificationCompat.Builder(this, CHANNEL)
            .setContentTitle("Roadtrip")
            .setSmallIcon(applicationInfo.icon)
            .setContentIntent(open)
            .setOngoing(true)
            .build()
        var types = 0
        if (Build.VERSION.SDK_INT >= 29) {
            if (has(Manifest.permission.ACCESS_FINE_LOCATION)) types = types or ServiceInfo.FOREGROUND_SERVICE_TYPE_LOCATION
            if (Build.VERSION.SDK_INT >= 30 && has(Manifest.permission.RECORD_AUDIO)) {
                types = types or ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE
            }
        }
        ServiceCompat.startForeground(this, ID, n, types)
        return START_NOT_STICKY
    }

    private fun has(p: String) = ContextCompat.checkSelfPermission(this, p) == PackageManager.PERMISSION_GRANTED
}
